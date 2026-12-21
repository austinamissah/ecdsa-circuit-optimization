//! lamshots: failing shots per 9,024 for a list of tail nonces, read from an existing `ops.bin`.
//!
//! Copy to `src/bin/lamshots.rs` to build (`cargo build --release --bin lamshots`); it is not a
//! `[[bin]]` in `Cargo.toml` and is not meant to be committed under `src/`.
//!
//! Usage: lamshots <ops.bin> [--threads N] [--emit <nonce> <out.bin>] <nonce>...
//!
//! It does not link `point_add`. The stream is loaded once with the harness reader, the 96-op X
//! tail is rewritten for each nonce, and the shots are derived and simulated with the harness's
//! own `eval_stream` and `sim` code. Each failure class is counted per shot and per 64-shot batch,
//! the way `eval_circuit` reports them.
//!
//! Output, one TSV row per nonce:
//!   nonce shots wrong phase anc union  b_wrong b_phase b_anc b_union  avg_toffoli
//! `wrong` = shots with a wrong output point, `phase` = shots with the phase bit set, `anc` = shots
//! with a non-register qubit left set, `union` = shots failing any of the three.

use quantum_ecc::circuit::{analyze_ops, Op, QubitId, QubitOrBit};
use quantum_ecc::eval_stream::{generate_test_points, NUM_TESTS};
use quantum_ecc::ops_io::{write_ops_file, OpsReader};
use quantum_ecc::sim::Simulator;
use sha3::digest::{ExtendableOutput, Update};
use sha3::Shake256;
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

const TAIL: usize = 96;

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

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("usage: lamshots <ops.bin> [--threads N] [--emit <nonce> <out.bin>] <nonce>...");
        std::process::exit(2);
    }
    let path = args.remove(0);
    let mut threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    let mut emit: Option<(u64, String)> = None;
    let mut nonces: Vec<u64> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--threads" => {
                threads = args[i + 1].parse().expect("threads");
                i += 2;
            }
            "--emit" => {
                emit = Some((args[i + 1].parse().expect("nonce"), args[i + 2].clone()));
                i += 3;
            }
            s => {
                nonces.push(s.parse().expect("nonce"));
                i += 1;
            }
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
    let base_tail: Vec<Op> = ops.split_off(total - TAIL);
    // The tail must be 48 pairs of identical ops whose target is qubit 0 or 1.
    for b in 0..48 {
        let (x, y) = (&base_tail[2 * b], &base_tail[2 * b + 1]);
        assert!(x.kind as u8 == y.kind as u8 && x.q_target == y.q_target && x.q_target.0 <= 1, "unexpected tail");
    }
    let shipped: u64 = (0..48).map(|b| base_tail[2 * b].q_target.0 << b).sum();
    eprintln!("ops={} qubits={} bits={} shipped_nonce={}", total, nq, nb, shipped);
    let prefix = ops;

    if let Some((n, out)) = emit {
        let mut all = prefix.clone();
        all.extend(tail_for(&base_tail, n));
        write_ops_file(&all, Path::new(&out)).expect("write");
        eprintln!("wrote {} with nonce {}", out, n);
    }
    if nonces.is_empty() {
        return;
    }

    let mut prefix_hash = Shake256::default();
    prefix_hash.update(b"quantum_ecc-fiat-shamir-v2");
    prefix_hash.update(&(total as u64).to_le_bytes());
    absorb(&mut prefix_hash, &prefix);

    // Non-register qubits, for the ancilla check.
    let mut is_reg = vec![false; nq as usize];
    for r in &regs {
        for qb in r {
            if let QubitOrBit::Qubit(q) = *qb {
                is_reg[q.0 as usize] = true;
            }
        }
    }

    println!("nonce\tshots\twrong\tphase\tanc\tunion\tb_wrong\tb_phase\tb_anc\tb_union\tavg_toffoli");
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
                let mut sim = Simulator::new(nq as usize, nb as usize, &mut xof);
                let (mut w, mut p, mut a, mut u) = (0u32, 0u32, 0u32, 0u32);
                let (mut bw, mut bp, mut ba, mut bu) = (0u32, 0u32, 0u32, 0u32);
                for b in 0..n.div_ceil(64) {
                    let bs = 64.min(n - b * 64);
                    let mask: u64 = if bs == 64 { !0 } else { (1u64 << bs) - 1 };
                    sim.clear_for_shot();
                    for sh in 0..bs {
                        let i = b * 64 + sh;
                        sim.set_register(&regs[0], pts.targets[i].0, sh);
                        sim.set_register(&regs[1], pts.targets[i].1, sh);
                        sim.set_register(&regs[2], pts.offsets[i].0, sh);
                        sim.set_register(&regs[3], pts.offsets[i].1, sh);
                    }
                    sim.apply_iter(prefix.iter().chain(tail.iter()));
                    let mut wm = 0u64;
                    for sh in 0..bs {
                        let i = b * 64 + sh;
                        if sim.get_register(&regs[0], sh) != pts.expected[i].0
                            || sim.get_register(&regs[1], sh) != pts.expected[i].1
                        {
                            wm |= 1 << sh;
                        }
                    }
                    let pm = sim.phase & mask;
                    let mut am = 0u64;
                    for q in 0..nq as usize {
                        if !is_reg[q] {
                            am |= sim.qubits[q];
                        }
                    }
                    am &= mask;
                    let um = wm | pm | am;
                    w += wm.count_ones();
                    p += pm.count_ones();
                    a += am.count_ones();
                    u += um.count_ones();
                    bw += (wm != 0) as u32;
                    bp += (pm != 0) as u32;
                    ba += (am != 0) as u32;
                    bu += (um != 0) as u32;
                }
                let avg_t = sim.stats.toffoli_gates as f64 / n as f64;
                let mut o = out.lock().unwrap();
                writeln!(o, "{nonce}\t{n}\t{w}\t{p}\t{a}\t{u}\t{bw}\t{bp}\t{ba}\t{bu}\t{avg_t:.3}").unwrap();
                o.flush().unwrap();
            });
        }
    });
}
