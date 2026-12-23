//! Wire-occupancy analysis of a finished op stream: how many wires are really holding data at once.
//!
//! The scorer's qubit count is the highest wire id + 1 (`analyze_ops`), so a wire that is |0> and untouched over
//! an interval is free real estate. This tool simulates random shots of `ops.bin`, records for every operand of
//! every op whether that wire was nonzero just before it on any shot, and from that splits each wire's timeline
//! into busy segments (holding data or being operated on) and idle-zero gaps (|0> on every simulated shot, no op
//! touching it). The maximum number of simultaneously busy wires is the width a pure relabeling of the stream
//! could reach, if every busy segment may move to another wire.
//!
//! Build: cp tools/stream-alloc/busy.rs src/bin/busy.rs && cargo build --release --bin busy && rm src/bin/busy.rs
//! Usage: busy --ops ops.bin [--batches B] [--lanes-per-batch fixed 8 = 512 shots] [--out busy.tsv]
use quantum_ecc::circuit::{analyze_ops, Op, OperationType as K, QubitId, BitId, NO_BIT, NO_QUBIT};
use quantum_ecc::weierstrass_elliptic_curve::WeierstrassEllipticCurve;
use ruint::aliases::U256;
use std::io::{BufReader, Read, Write};

include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tools/stream-alloc/common.rs"));

/// One batch: ORs into `nz[3 i + slot]` whether operand `slot` (0 = control2, 1 = control1, 2 = target) of op i
/// was nonzero just before op i on any shot, and into `end_nz[w]` whether wire w ends nonzero.
fn batch(ops: &[Op], nq: usize, nb: usize, regs: &[Vec<quantum_ecc::circuit::QubitOrBit>], seed: u64, nz: &mut [u64], end_nz: &mut [bool]) {
    let q = simulate(ops, nq, nb, regs, seed, |i, op, _, q| {
        for (slot, w) in [op.q_control2, op.q_control1, op.q_target].into_iter().enumerate() {
            if w != NO_QUBIT && q[w.0 as usize].iter().any(|&x| x != 0) {
                nz[(3 * i + slot) / 64] |= 1 << ((3 * i + slot) % 64);
            }
        }
    });
    for w in 0..nq {
        if q[w].iter().any(|&x| x != 0) {
            end_nz[w] = true;
        }
    }
}

fn main() {
    let mut ops_path = "ops.bin".to_string();
    let mut batches = 4usize;
    let mut out: Option<String> = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--ops" => ops_path = args.next().unwrap(),
            "--batches" => batches = args.next().unwrap().parse().unwrap(),
            "--out" => out = Some(args.next().unwrap()),
            o => panic!("unknown {o}"),
        }
    }
    let ops = load_ops(&ops_path);
    let (nq, nb, _, regs) = analyze_ops(ops.iter());
    let (nq, nb) = (nq as usize, nb as usize);
    eprintln!("busy: {} ops, {nq} qubits, {nb} bits, {} registers", ops.len(), regs.len());
    let words = (3 * ops.len()).div_ceil(64);
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1).min(batches);
    let (nz, end_nz) = std::thread::scope(|sc| {
        let hs: Vec<_> = (0..threads)
            .map(|t| {
                let (ops, regs) = (&ops, &regs);
                sc.spawn(move || {
                    let mut nz = vec![0u64; words];
                    let mut end = vec![false; nq];
                    for bi in (t..batches).step_by(threads) {
                        batch(ops, nq, nb, regs, 0xB0_5E ^ (bi as u64) << 20, &mut nz, &mut end);
                    }
                    (nz, end)
                })
            })
            .collect();
        let mut nz = vec![0u64; words];
        let mut end = vec![false; nq];
        for h in hs {
            let (a, e) = h.join().unwrap();
            for i in 0..words {
                nz[i] |= a[i];
            }
            for w in 0..nq {
                end[w] |= e[w];
            }
        }
        (nz, end)
    });
    let nzb = |i: usize, slot: usize| nz[(3 * i + slot) / 64] >> ((3 * i + slot) % 64) & 1 == 1;

    // input wires start nonzero; everything else starts |0>
    let mut is_input = vec![false; nq];
    for r in regs.iter().take(4) {
        for e in r {
            if let quantum_ecc::circuit::QubitOrBit::Qubit(qq) = e {
                is_input[qq.0 as usize] = true;
            }
        }
    }
    // Busy segments per wire: [start, end] op indices. A gap between consecutive touches p < k is idle-zero iff the
    // wire was zero just before k on every shot; otherwise the wire stays busy across it.
    let mut last: Vec<Option<usize>> = vec![None; nq];
    let mut seg_start: Vec<Option<usize>> = vec![None; nq];
    let mut segs: Vec<(usize, usize, usize)> = Vec::new(); // (start, end, wire)
    for w in 0..nq {
        if is_input[w] {
            seg_start[w] = Some(0);
        }
    }
    for (i, op) in ops.iter().enumerate() {
        for (slot, wq) in [op.q_control2, op.q_control1, op.q_target].into_iter().enumerate() {
            if wq == NO_QUBIT {
                continue;
            }
            let w = wq.0 as usize;
            if last[w] == Some(i) {
                continue; // same wire twice in one op cannot happen (validate), but be safe
            }
            if !nzb(i, slot) {
                // zero just before this op: close the open segment at the previous touch
                if let (Some(s), Some(p)) = (seg_start[w], last[w]) {
                    segs.push((s, p, w));
                }
                seg_start[w] = Some(i);
            } else if seg_start[w].is_none() {
                seg_start[w] = Some(last[w].unwrap_or(0));
            }
            last[w] = Some(i);
        }
    }
    let n = ops.len();
    for w in 0..nq {
        if let Some(s) = seg_start[w] {
            let e = if end_nz[w] { n } else { last[w].unwrap_or(0) };
            segs.push((s, e, w));
        }
    }
    // sweep: max simultaneous busy segments
    let mut ev: Vec<(usize, i32)> = Vec::with_capacity(2 * segs.len());
    for &(s, e, _) in &segs {
        ev.push((s, 1));
        ev.push((e + 1, -1));
    }
    ev.sort_unstable();
    let (mut cur, mut best, mut at) = (0i32, 0i32, 0usize);
    let mut hist = std::collections::BTreeMap::<i32, usize>::new(); // ops spent at each occupancy near the top
    let mut prev_t = 0usize;
    for &(t, d) in &ev {
        if cur >= nq as i32 - 12 {
            *hist.entry(cur).or_default() += t - prev_t;
        }
        prev_t = t;
        cur += d;
        if cur > best {
            best = cur;
            at = t;
        }
    }
    println!("ops={n} qubits={nq} busy_segments={} max_busy={best} first_at_op={at}", segs.len());
    println!("ops spent at each occupancy (top 12):");
    for (k, v) in hist.iter().rev() {
        println!("  {k}\t{v}");
    }
    if let Some(p) = out {
        let mut f = std::fs::File::create(p).unwrap();
        for (s, e, w) in &segs {
            writeln!(f, "{s}\t{e}\t{w}").unwrap();
        }
    }
}
