//! Per-shot correctness of one or two op streams on the same inputs, with the harness's own simulator (src/sim.rs),
//! phase included. Each 64-shot batch runs K times with independent measurement randomness, so a shot whose phase
//! depends on a measurement outcome shows up as phase-dirty in about half of the K runs, and one with a deterministic
//! phase error in all of them.
//!
//! Build: cp tools/stream-alloc/paydump.rs src/bin/paydump.rs && cargo build --release --bin paydump && rm src/bin/paydump.rs
//! Usage: paydump --ops a.bin [--ops b.bin ...] [--seed S] [--batches B] [--rng K] [--threads T]
//! TSV on stdout: shot tx ox x3, then per stream: wrong (runs of K with a wrong output) and phase (runs with phase 1).
use quantum_ecc::circuit::{analyze_ops, BitId, Op, OperationType as K, QubitId, NO_BIT, NO_QUBIT};
use quantum_ecc::sim::Simulator;
use quantum_ecc::weierstrass_elliptic_curve::WeierstrassEllipticCurve;
use ruint::aliases::U256;
use sha3::digest::{ExtendableOutput, Update, XofReader};
use sha3::Shake256;
use std::io::{BufReader, Read};

include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tools/stream-alloc/common.rs"));

fn xof(tag: &[u8], a: u64, b: u64) -> sha3::Shake256Reader {
    let mut h = Shake256::default();
    h.update(b"paydump-v1");
    h.update(tag);
    h.update(&a.to_le_bytes());
    h.update(&b.to_le_bytes());
    h.finalize_xof()
}

fn main() {
    let (mut paths, mut seed, mut batches, mut rng, mut threads) = (Vec::new(), 1u64, 16usize, 4u64, 4usize);
    let mut args = std::env::args().skip(1);
    while let Some(x) = args.next() {
        let mut v = || args.next().unwrap();
        match x.as_str() {
            "--ops" => paths.push(v()),
            "--seed" => seed = v().parse().unwrap(),
            "--batches" => batches = v().parse().unwrap(),
            "--rng" => rng = v().parse().unwrap(),
            "--threads" => threads = v().parse().unwrap(),
            o => panic!("unknown {o}"),
        }
    }
    let streams: Vec<Vec<Op>> = paths.iter().map(|p| load_ops(p)).collect();
    let lay: Vec<_> = streams.iter().map(|o| analyze_ops(o.iter())).collect();
    for l in &lay[1..] {
        assert_eq!(l.3, lay[0].3, "register layouts differ");
    }
    let curve = secp256k1();
    let mut inp = xof(b"inputs", seed, 0);
    let (mut tg, mut of, mut ex) = (Vec::new(), Vec::new(), Vec::new());
    while tg.len() < batches * 64 {
        let mut rb = [[0u8; 32]; 2];
        XofReader::read(&mut inp, &mut rb[0]);
        XofReader::read(&mut inp, &mut rb[1]);
        let t = curve.mul(curve.gx, curve.gy, U256::from_le_bytes(rb[0]));
        let o = curve.mul(curve.gx, curve.gy, U256::from_le_bytes(rb[1]));
        if t.0 == o.0 || (t.0.is_zero() && t.1.is_zero()) || (o.0.is_zero() && o.1.is_zero()) {
            continue;
        }
        ex.push(curve.add(t.0, t.1, o.0, o.1));
        tg.push(t);
        of.push(o);
    }
    // (stream, batch, run) jobs; each returns per-shot (wrong, phase) masks
    let jobs: Vec<(usize, usize, u64)> =
        (0..streams.len()).flat_map(|s| (0..batches).flat_map(move |b| (0..rng).map(move |k| (s, b, k)))).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let res = std::sync::Mutex::new(vec![[0u64; 2]; jobs.len()]);
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| loop {
                let j = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if j >= jobs.len() {
                    break;
                }
                let (s, b, k) = jobs[j];
                let (nq, nb, _, regs) = &lay[s];
                let mut r = xof(b"measure", seed, (b as u64) << 16 | k);
                let mut sim = Simulator::new(*nq as usize, *nb as usize, &mut r);
                sim.clear_for_shot();
                for l in 0..64 {
                    let i = b * 64 + l;
                    sim.set_register(&regs[0], tg[i].0, l);
                    sim.set_register(&regs[1], tg[i].1, l);
                    sim.set_register(&regs[2], of[i].0, l);
                    sim.set_register(&regs[3], of[i].1, l);
                }
                sim.apply_iter(streams[s].iter());
                let mut w = 0u64;
                for l in 0..64 {
                    let i = b * 64 + l;
                    if sim.get_register(&regs[0], l) != ex[i].0 || sim.get_register(&regs[1], l) != ex[i].1 {
                        w |= 1 << l;
                    }
                }
                res.lock().unwrap()[j] = [w, sim.phase];
                eprintln!("done stream {s} batch {b} run {k}");
            });
        }
    });
    let res = res.into_inner().unwrap();
    let ns = streams.len();
    print!("shot\ttx\tox\tx3");
    for s in 0..ns {
        print!("\twrong{s}\tphase{s}");
    }
    println!();
    for b in 0..batches {
        for l in 0..64 {
            let i = b * 64 + l;
            print!("{i}\t{:x}\t{:x}\t{:x}", tg[i].0, of[i].0, ex[i].0);
            for s in 0..ns {
                let (mut w, mut p) = (0, 0);
                for k in 0..rng {
                    let m = res[(s * batches + b) * rng as usize + k as usize];
                    w += (m[0] >> l & 1) as u32;
                    p += (m[1] >> l & 1) as u32;
                }
                print!("\t{w}\t{p}");
            }
            println!();
        }
    }
    let _ = (BitId(0), QubitId(0), NO_BIT, NO_QUBIT, K::X, splitmix as fn(&mut u64) -> u64);
}
