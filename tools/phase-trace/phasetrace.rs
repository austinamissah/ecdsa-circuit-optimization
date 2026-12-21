//! phasetrace: find the measurement or reset that causes each phase failure, from an existing
//! `ops.bin`.
//!
//! Copy to `src/bin/phasetrace.rs` to build (`cargo build --release --bin phasetrace`); it is not
//! a `[[bin]]` in `Cargo.toml` and is not meant to be committed under `src/`.
//!
//! Usage: phasetrace <ops.bin> [--threads N] <nonce>...
//!        phasetrace <ops.bin> --describe <op_index>...
//!
//! `--describe` prints, for each measurement, the gates that last wrote its qubit and the later
//! gates conditioned on its outcome bit, one summary row per measurement.
//!
//! Four environment switches: `PT_PROFILE=1` with one nonce prints executed Toffoli per shot in
//! bins of 1,000 written Toffoli; `PT_COUNT=1` counts the gates of each kind as written; `PT_SCAN=1` lists every measurement immediately followed by a
//! conditional block, with the block's Toffoli count; `PT_DUMP=1` with two op indexes prints the
//! ops between them.
//!
//! Background. The harness tracks one phase bit per shot. A measurement (`Hmr`) or reset (`R`) of
//! a qubit that holds 1 flips that bit when the simulated outcome coin is 1. A correct circuit
//! undoes every such flip later with a correction conditioned on the recorded outcome, and never
//! resets a qubit that holds 1. A measurement whose flip is not undone is called a *kick* here.
//!
//! Method. This tool carries its own copy of the harness gate semantics so that the outcome coins
//! can be replaced. Candidates are found by two bisections over the measurement index `k`:
//!   * `real`: the real coins for the first `k` measurements and 0 for the rest. The final phase
//!     at `k = all` is the real one, so the points where it changes add up exactly to the phase
//!     the harness sees.
//!   * `ones`: coins forced to 1 for the first `k` and 0 for the rest. This also reaches
//!     measurements whose real coin was 0, which the harness cannot see.
//! Each candidate is then tested on its own: the run is repeated with the real coins and only that
//! one coin flipped. `flip_phase` = 1 means that single outcome decides the shot's phase bit, and
//! `flip_wrong` = 1 means it also changes whether the output is right.
//!
//! Controls, reported on stderr per nonce:
//!   * real coins reproduce the harness: wrong/phase/union counts equal `lamshots` on the same nonce;
//!   * with every coin 0 the final phase is 0 on every shot.
//!
//! Output, one TSV row per candidate:
//!   nonce shot meas_index op_index kind q_target coin shot_wrong shot_phase found_by flip_phase flip_wrong
//! and one summary row per nonce on stderr.

use quantum_ecc::circuit::{analyze_ops, Op, OperationType, QubitId, QubitOrBit, NO_BIT};
use quantum_ecc::eval_stream::{generate_test_points, NUM_TESTS};
use quantum_ecc::ops_io::OpsReader;
use quantum_ecc::sim::Simulator;
use sha3::digest::{ExtendableOutput, Update, XofReader};
use sha3::Shake256;
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};

const TAIL: usize = 96;

#[derive(Clone, Copy, PartialEq)]
enum Coins {
    Real,
    Ones,
}

fn tail_for(base_tail: &[Op], nonce: u64) -> Vec<Op> {
    let mut t = base_tail.to_vec();
    for b in 0..48 {
        let q = QubitId((nonce >> b) & 1);
        t[2 * b].q_target = q;
        t[2 * b + 1].q_target = q;
    }
    t
}

fn absorb(h: &mut Shake256, ops: &[Op]) {
    let mut buf = Vec::with_capacity(1 << 20);
    for chunk in ops.chunks(1 << 15) {
        buf.clear();
        for op in chunk {
            buf.push(op.kind as u8);
            buf.extend_from_slice(&op.q_control2.0.to_le_bytes());
            buf.extend_from_slice(&op.q_control1.0.to_le_bytes());
            buf.extend_from_slice(&op.q_target.0.to_le_bytes());
            buf.extend_from_slice(&op.c_target.0.to_le_bytes());
            buf.extend_from_slice(&op.c_condition.0.to_le_bytes());
            buf.extend_from_slice(&op.r_target.0.to_le_bytes());
        }
        h.update(&buf);
    }
}

/// The harness's gate semantics (`sim.rs`, `apply_chunk`), with the coin of measurement `j`
/// taken from `real[j]` or forced to all ones when `j < cut`, and 0 otherwise.
fn run<'a>(
    ops: impl Iterator<Item = &'a Op>,
    q: &mut [u64],
    b: &mut [u64],
    real: &[u64],
    coins: Coins,
    cut: usize,
    flip: (usize, u64),
    mut profile: Option<&mut Vec<u64>>,
) -> u64 {
    let mut phase = 0u64;
    let mut stack: Vec<u64> = Vec::new();
    let mut base = u64::MAX;
    let mut j = 0usize;
    let mut written = 0usize;
    for op in ops {
        let mut cond = base;
        if op.c_condition != NO_BIT {
            cond &= b[op.c_condition.0 as usize];
        }
        if matches!(op.kind, OperationType::CCX | OperationType::CCZ) {
            if let Some(p) = profile.as_deref_mut() {
                p[written / 1000] += cond.count_ones() as u64;
            }
            written += 1;
        }
        match op.kind {
            OperationType::CCX => {
                let v = cond & q[op.q_control1.0 as usize] & q[op.q_control2.0 as usize];
                q[op.q_target.0 as usize] ^= v;
            }
            OperationType::CX => {
                let v = cond & q[op.q_control1.0 as usize];
                q[op.q_target.0 as usize] ^= v;
            }
            OperationType::Swap => {
                let mut c1 = q[op.q_control1.0 as usize];
                let mut t = q[op.q_target.0 as usize];
                c1 ^= t;
                t ^= cond & c1;
                c1 ^= t;
                q[op.q_control1.0 as usize] = c1;
                q[op.q_target.0 as usize] = t;
            }
            OperationType::X => q[op.q_target.0 as usize] ^= cond,
            OperationType::CCZ => {
                phase ^= cond
                    & q[op.q_target.0 as usize]
                    & q[op.q_control1.0 as usize]
                    & q[op.q_control2.0 as usize];
            }
            OperationType::CZ => phase ^= cond & q[op.q_target.0 as usize] & q[op.q_control1.0 as usize],
            OperationType::Z => phase ^= cond & q[op.q_target.0 as usize],
            OperationType::Neg => phase ^= cond,
            OperationType::Hmr | OperationType::R => {
                let r = if j < cut {
                    match coins {
                        Coins::Real => real[j],
                        Coins::Ones => u64::MAX,
                    }
                } else {
                    0
                } ^ if j == flip.0 { flip.1 } else { 0 };
                j += 1;
                if op.kind == OperationType::Hmr {
                    let c = &mut b[op.c_target.0 as usize];
                    *c &= !cond;
                    *c ^= r & cond;
                }
                phase ^= q[op.q_target.0 as usize] & r & cond;
                q[op.q_target.0 as usize] &= !cond;
            }
            OperationType::BitInvert => b[op.c_target.0 as usize] ^= cond,
            OperationType::BitStore0 => b[op.c_target.0 as usize] &= !cond,
            OperationType::BitStore1 => b[op.c_target.0 as usize] |= cond,
            OperationType::AppendToRegister | OperationType::Register | OperationType::DebugPrint => {}
            OperationType::PushCondition => {
                stack.push(base);
                base &= b[op.c_condition.0 as usize];
            }
            OperationType::PopCondition => {
                if let Some(v) = stack.pop() {
                    base = v;
                }
            }
        }
    }
    phase
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("usage: phasetrace <ops.bin> [--threads N] <nonce>...");
        std::process::exit(2);
    }
    let path = args.remove(0);
    let mut threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    let mut nonces: Vec<u64> = Vec::new();
    let mut describe = false;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--describe" {
            describe = true;
            i += 1;
        } else if args[i] == "--threads" {
            threads = args[i + 1].parse().expect("threads");
            i += 2;
        } else {
            nonces.push(args[i].parse().expect("nonce"));
            i += 1;
        }
    }

    let mut reader = OpsReader::open(&path).expect("open ops.bin");
    let total = reader.total_ops() as usize;
    let mut ops: Vec<Op> = Vec::with_capacity(total);
    let mut buf = Vec::new();
    loop {
        let n = reader.read_chunk(&mut buf, 1 << 20, true).expect("read");
        if n == 0 {
            break;
        }
        ops.extend_from_slice(&buf);
    }
    assert_eq!(ops.len(), total);
    let (nq, nb, _, regs) = analyze_ops(ops.iter());
    let (nq, nb) = (nq as usize, nb as usize);
    let base_tail: Vec<Op> = ops.split_off(total - TAIL);
    for b in 0..48 {
        let (x, y) = (&base_tail[2 * b], &base_tail[2 * b + 1]);
        assert!(x.kind as u8 == y.kind as u8 && x.q_target == y.q_target && x.q_target.0 <= 1, "unexpected tail");
    }
    let prefix = ops;
    // Op index of every measurement or reset, in stream order. The tail has none.
    let meas: Vec<u32> = prefix
        .iter()
        .enumerate()
        .filter(|(_, o)| matches!(o.kind, OperationType::Hmr | OperationType::R))
        .map(|(i, _)| i as u32)
        .collect();
    let m = meas.len();
    let n_r = meas.iter().filter(|&&i| prefix[i as usize].kind == OperationType::R).count();
    eprintln!("ops={} qubits={} bits={} measurements={} (Hmr {}, R {})", total, nq, nb, m, m - n_r, n_r);

    if std::env::var("PT_COUNT").is_ok() {
        // Gate counts as written in the stream: kind, total, how many sit under a classical condition
        // (their own or an enclosing block's).
        let mut tot = std::collections::BTreeMap::<String, (u64, u64)>::new();
        let mut depth = 0i64;
        for o in prefix.iter().chain(base_tail.iter()) {
            match o.kind {
                OperationType::PushCondition => depth += 1,
                OperationType::PopCondition => depth -= 1,
                _ => {}
            }
            let e = tot.entry(format!("{:?}", o.kind)).or_default();
            e.0 += 1;
            e.1 += (depth > 0 || o.c_condition != NO_BIT) as u64;
        }
        println!("kind\tcount\tconditioned");
        for (k, (n, c)) in &tot {
            println!("{k}\t{n}\t{c}");
        }
        return;
    }
    if std::env::var("PT_SCAN").is_ok() {
        // Every measurement whose outcome bit opens a conditional block within the next two ops:
        // op index, qubit, Toffoli count inside the block.
        println!("op_index\tq_target\trepair_block_ccx");
        for &mi in &meas {
            let oi = mi as usize;
            let ct = prefix[oi].c_target;
            for first in 1..=2usize {
                let o = &prefix[oi + first];
                if o.kind == OperationType::PushCondition && o.c_condition == ct {
                    let (mut depth, mut ccx) = (0i32, 0usize);
                    for o in &prefix[oi + first..] {
                        match o.kind {
                            OperationType::PushCondition => depth += 1,
                            OperationType::PopCondition => depth -= 1,
                            OperationType::CCX | OperationType::CCZ => ccx += 1,
                            _ => {}
                        }
                        if depth == 0 {
                            break;
                        }
                    }
                    println!("{oi}\t{}\t{ccx}", prefix[oi].q_target.0);
                    break;
                }
            }
        }
        return;
    }
    if std::env::var("PT_DUMP").is_ok() {
        // Debug aid: print ops [lo, hi) compactly.
        for k in nonces[0] as usize..nonces[1] as usize {
            let o = &prefix[k];
            let f = |v: u64| if v == u64::MAX { "-".to_string() } else { v.to_string() };
            println!("{k}\t{:?}\tq={},{},{}\tc={}\tif={}", o.kind, f(o.q_control2.0), f(o.q_control1.0), f(o.q_target.0), f(o.c_target.0), f(o.c_condition.0));
        }
        return;
    }
    if describe {
        println!("op_index\tq_target\twrites_since_free\tlast_write\tlast_write_gap\tcorrections\tcorrection_kinds\tfirst_correction_gap\tlast_correction_gap\trepair_block_ops\trepair_block_ccx");
        for &oi in &nonces {
            let oi = oi as usize;
            let op = &prefix[oi];
            let (qt, ct) = (op.q_target, op.c_target);
            // Walk back to the previous measurement or reset of this qubit, noting writes to it.
            let (mut writes, mut last, mut gap) = (0usize, String::from("-"), 0usize);
            for k in (0..oi).rev() {
                let o = &prefix[k];
                if matches!(o.kind, OperationType::Hmr | OperationType::R) && o.q_target == qt {
                    break;
                }
                let w = match o.kind {
                    OperationType::CCX | OperationType::CX | OperationType::X => o.q_target == qt,
                    OperationType::Swap => o.q_target == qt || o.q_control1 == qt,
                    _ => false,
                };
                if w {
                    if writes == 0 {
                        last = format!("{:?}", o.kind);
                        gap = oi - k;
                    }
                    writes += 1;
                }
            }
            // Walk forward over gates conditioned on the outcome bit, until the bit is rewritten.
            let (mut n, mut kinds, mut first, mut lastc) = (0usize, std::collections::BTreeMap::<String, usize>::new(), 0usize, 0usize);
            for k in oi + 1..prefix.len() {
                let o = &prefix[k];
                if o.c_target == ct
                    && matches!(o.kind, OperationType::Hmr | OperationType::BitStore0 | OperationType::BitStore1 | OperationType::BitInvert)
                {
                    break;
                }
                if o.c_condition == ct {
                    if n == 0 {
                        first = k - oi;
                    }
                    lastc = k - oi;
                    n += 1;
                    *kinds.entry(format!("{:?}", o.kind)).or_default() += 1;
                }
            }
            // If the first conditioned gate opens a block, measure the block.
            let (mut blk_ops, mut blk_ccx) = (0usize, 0usize);
            if n > 0 && prefix[oi + first].kind == OperationType::PushCondition {
                let mut depth = 0i32;
                for o in &prefix[oi + first..] {
                    match o.kind {
                        OperationType::PushCondition => depth += 1,
                        OperationType::PopCondition => depth -= 1,
                        OperationType::CCX | OperationType::CCZ => blk_ccx += 1,
                        _ => {}
                    }
                    blk_ops += 1;
                    if depth == 0 {
                        break;
                    }
                }
            }
            let ks: Vec<String> = kinds.iter().map(|(k, v)| format!("{k}:{v}")).collect();
            println!("{oi}\t{}\t{writes}\t{last}\t{gap}\t{n}\t{}\t{first}\t{lastc}\t{blk_ops}\t{blk_ccx}", qt.0, ks.join(","));
        }
        return;
    }

    let mut prefix_hash = Shake256::default();
    prefix_hash.update(b"quantum_ecc-fiat-shamir-v2");
    prefix_hash.update(&(total as u64).to_le_bytes());
    absorb(&mut prefix_hash, &prefix);

    if std::env::var("PT_PROFILE").is_ok() {
        // Executed Toffoli on one nonce's 9,024 shots, summed over bins of 1,000 written Toffoli.
        let nonce = nonces[0];
        let tail = tail_for(&base_tail, nonce);
        let mut h = prefix_hash.clone();
        absorb(&mut h, &tail);
        let mut xof = h.finalize_xof();
        let pts = generate_test_points(&mut xof, NUM_TESTS, 1);
        let n = pts.targets.len();
        assert_eq!(n % 64, 0);
        let mut dummy = Shake256::default().finalize_xof();
        let mut io = Simulator::new(nq, nb, &mut dummy);
        let n_tof = prefix.iter().filter(|o| matches!(o.kind, OperationType::CCX | OperationType::CCZ)).count();
        let mut prof = vec![0u64; n_tof / 1000 + 1];
        let mut real = vec![0u64; m];
        for bi in 0..n / 64 {
            io.clear_for_shot();
            for sh in 0..64 {
                let i = bi * 64 + sh;
                io.set_register(&regs[0], pts.targets[i].0, sh);
                io.set_register(&regs[1], pts.targets[i].1, sh);
                io.set_register(&regs[2], pts.offsets[i].0, sh);
                io.set_register(&regs[3], pts.offsets[i].1, sh);
            }
            for r in real.iter_mut() {
                let mut eight = [0u8; 8];
                xof.read(&mut eight);
                *r = u64::from_le_bytes(eight);
            }
            let (mut q, mut b) = (io.qubits.clone(), io.bits.clone());
            run(prefix.iter().chain(tail.iter()), &mut q, &mut b, &real, Coins::Real, m, (usize::MAX, 0), Some(&mut prof));
        }
        println!("written_from\twritten\texecuted_per_shot");
        let mut total = 0u64;
        for (k, e) in prof.iter().enumerate() {
            let w = (n_tof - k * 1000).min(1000);
            total += e;
            println!("{}\t{w}\t{:.3}", k * 1000, *e as f64 / n as f64);
        }
        eprintln!("written={} executed_per_shot={:.3}", n_tof, total as f64 / n as f64);
        return;
    }

    println!("nonce\tshot\tmeas_index\top_index\tkind\tq_target\tcoin\tshot_wrong\tshot_phase\tfound_by\tflip_phase\tflip_wrong");
    let next = AtomicUsize::new(0);
    let out = std::sync::Mutex::new(std::io::stdout());
    std::thread::scope(|s| {
        for _ in 0..threads.min(nonces.len()) {
            s.spawn(|| loop {
                let k = next.fetch_add(1, Ordering::Relaxed);
                if k >= nonces.len() {
                    break;
                }
                let nonce = nonces[k];
                let tail = tail_for(&base_tail, nonce);
                let mut h = prefix_hash.clone();
                absorb(&mut h, &tail);
                let mut xof = h.finalize_xof();
                let pts = generate_test_points(&mut xof, NUM_TESTS, 1);
                let n = pts.targets.len();
                // A harness simulator used only to write and read registers.
                let mut dummy = Shake256::default().finalize_xof();
                let mut io = Simulator::new(nq, nb, &mut dummy);
                let (mut q, mut b) = (vec![0u64; nq], vec![0u64; nb]);
                let mut real = vec![0u64; m];
                let (mut w, mut p, mut u) = (0u32, 0u32, 0u32);
                let (mut zero_bad, mut cands, mut confirmed, mut hidden) = (0u32, 0u32, 0u32, 0u32);
                let mut rows = String::new();
                for bi in 0..n.div_ceil(64) {
                    let bs = 64.min(n - bi * 64);
                    let mask: u64 = if bs == 64 { !0 } else { (1u64 << bs) - 1 };
                    io.clear_for_shot();
                    for sh in 0..bs {
                        let i = bi * 64 + sh;
                        io.set_register(&regs[0], pts.targets[i].0, sh);
                        io.set_register(&regs[1], pts.targets[i].1, sh);
                        io.set_register(&regs[2], pts.offsets[i].0, sh);
                        io.set_register(&regs[3], pts.offsets[i].1, sh);
                    }
                    let (q0, b0) = (io.qubits.clone(), io.bits.clone());
                    for r in real.iter_mut() {
                        let mut eight = [0u8; 8];
                        xof.read(&mut eight);
                        *r = u64::from_le_bytes(eight);
                    }
                    let go = |coins: Coins, cut: usize, flip: (usize, u64), q: &mut Vec<u64>, b: &mut Vec<u64>| -> u64 {
                        q.copy_from_slice(&q0);
                        b.copy_from_slice(&b0);
                        run(prefix.iter().chain(tail.iter()), q, b, &real, coins, cut, flip, None) & mask
                    };
                    let none = (usize::MAX, 0u64);
                    // Real coins: what the harness sees.
                    let pm = go(Coins::Real, m, none, &mut q, &mut b);
                    io.qubits.copy_from_slice(&q);
                    let mut wm = 0u64;
                    for sh in 0..bs {
                        let i = bi * 64 + sh;
                        if io.get_register(&regs[0], sh) != pts.expected[i].0
                            || io.get_register(&regs[1], sh) != pts.expected[i].1
                        {
                            wm |= 1 << sh;
                        }
                    }
                    w += wm.count_ones();
                    p += pm.count_ones();
                    u += (wm | pm).count_ones();
                    // Control: no coins, no phase.
                    let f0 = go(Coins::Ones, 0, none, &mut q, &mut b);
                    zero_bad += f0.count_ones();
                    // Candidates: (measurement index) -> (lanes found by `real`, lanes found by `ones`).
                    let mut found: std::collections::BTreeMap<usize, (u64, u64)> = Default::default();
                    for (which, coins) in [(0, Coins::Real), (1, Coins::Ones)] {
                        let fm = if which == 0 { pm } else { go(coins, m, none, &mut q, &mut b) };
                        let mut work = vec![(0usize, m, f0, fm)];
                        while let Some((lo, hi, flo, fhi)) = work.pop() {
                            let d = flo ^ fhi;
                            if d == 0 {
                                continue;
                            }
                            if hi == lo + 1 {
                                let e = found.entry(lo).or_insert((0, 0));
                                if which == 0 { e.0 |= d } else { e.1 |= d }
                                continue;
                            }
                            let mid = (lo + hi) / 2;
                            let fmid = go(coins, mid, none, &mut q, &mut b);
                            work.push((lo, mid, flo, fmid));
                            work.push((mid, hi, fmid, fhi));
                        }
                    }
                    for (&j, &(da, db)) in &found {
                        let d = da | db;
                        // The single-coin test, in the real context.
                        let fp = go(Coins::Real, m, (j, d), &mut q, &mut b) ^ pm;
                        io.qubits.copy_from_slice(&q);
                        let oi = meas[j] as usize;
                        let op = &prefix[oi];
                        let kind = if op.kind == OperationType::R { "R" } else { "Hmr" };
                        for sh in 0..bs {
                            if d >> sh & 1 == 1 {
                                let i = bi * 64 + sh;
                                let wrong_now = (io.get_register(&regs[0], sh) != pts.expected[i].0
                                    || io.get_register(&regs[1], sh) != pts.expected[i].1) as u64;
                                let coin = real[j] >> sh & 1;
                                let by = match (da >> sh & 1, db >> sh & 1) {
                                    (1, 1) => "both",
                                    (1, 0) => "real",
                                    _ => "ones",
                                };
                                let fl = fp >> sh & 1;
                                cands += 1;
                                confirmed += fl as u32;
                                hidden += (fl == 1 && coin == 0) as u32;
                                rows.push_str(&format!(
                                    "{nonce}\t{i}\t{j}\t{oi}\t{kind}\t{}\t{coin}\t{}\t{}\t{by}\t{fl}\t{}\n",
                                    op.q_target.0,
                                    wm >> sh & 1,
                                    pm >> sh & 1,
                                    wrong_now ^ (wm >> sh & 1)
                                ));
                            }
                        }
                    }
                }
                let _ = QubitOrBit::Qubit(QubitId(0));
                let mut o = out.lock().unwrap();
                o.write_all(rows.as_bytes()).unwrap();
                o.flush().unwrap();
                eprintln!(
                    "nonce={nonce} wrong={w} phase={p} union={u} candidates={cands} single_flip_confirmed={confirmed} \
                     confirmed_hidden={hidden} control_zero_coins_bad={zero_bad}"
                );
            });
        }
    });
}
