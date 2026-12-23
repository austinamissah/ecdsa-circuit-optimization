//! Check a lease plan (plan_leases.py output) against the op stream on many random shots.
//!
//! For every lease (producer CCX, consumer CCXs, wire h):
//! * structural: h is touched by no op from the producer through the last consumer, all of them are unconditioned
//!   CCXs outside any PushCondition, and h is none of their operands;
//! * on every shot: h is 0 at the producer, and each consumer's product equals the producer's.
//!
//! Prints per-lease violation counts (shots) and a total. A lease with zero violations on N shots is consistent
//! with exactness at about 3/N; the structural part is exact.
//!
//! Build: cp tools/stream-alloc/leases.rs src/bin/leases.rs && cargo build --release --bin leases && rm src/bin/leases.rs
//! Usage: leases --ops ops.bin --plan leases.tsv [--batches B] [--seed S]
use quantum_ecc::circuit::{analyze_ops, BitId, Op, OperationType as K, QubitId, NO_BIT, NO_QUBIT};
use quantum_ecc::weierstrass_elliptic_curve::WeierstrassEllipticCurve;
use ruint::aliases::U256;
use std::io::{BufReader, Read};

include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tools/stream-alloc/common.rs"));

struct Lease {
    prod: usize,
    cons: Vec<usize>,
    wire: usize,
}

fn main() {
    let (mut ops_path, mut plan, mut batches, mut seed) = ("ops.bin".to_string(), String::new(), 64usize, 1u64);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--ops" => ops_path = args.next().unwrap(),
            "--plan" => plan = args.next().unwrap(),
            "--batches" => batches = args.next().unwrap().parse().unwrap(),
            "--seed" => seed = args.next().unwrap().parse().unwrap(),
            o => panic!("unknown {o}"),
        }
    }
    let ops = load_ops(&ops_path);
    let (nq, nb, _, regs) = analyze_ops(ops.iter());
    let (nq, nb) = (nq as usize, nb as usize);
    let leases: Vec<Lease> = std::fs::read_to_string(&plan)
        .unwrap()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            Lease { prod: f[0].parse().unwrap(), cons: f[1].split(',').map(|x| x.parse().unwrap()).collect(), wire: f[2].parse().unwrap() }
        })
        .collect();

    // structural checks
    let mut depth = vec![0u32; ops.len()];
    let mut d = 0u32;
    for (i, op) in ops.iter().enumerate() {
        depth[i] = d;
        match op.kind {
            K::PushCondition => d += 1,
            K::PopCondition => d = d.saturating_sub(1),
            _ => {}
        }
    }
    let touches = |op: &Op, w: usize| [op.q_control2, op.q_control1, op.q_target].iter().any(|q| *q != NO_QUBIT && q.0 as usize == w);
    let mut bad_struct = 0;
    for (n, l) in leases.iter().enumerate() {
        let last = *l.cons.last().unwrap();
        let mut why = Vec::new();
        for &g in std::iter::once(&l.prod).chain(&l.cons) {
            let o = &ops[g];
            if o.kind != K::CCX || o.c_condition != NO_BIT || depth[g] != 0 {
                why.push(format!("op {g} not an unconditioned CCX"));
            }
        }
        if (l.prod..=last).any(|i| touches(&ops[i], l.wire)) {
            why.push(format!("wire {} touched in [{}, {last}]", l.wire, l.prod));
        }
        if !why.is_empty() {
            bad_struct += 1;
            println!("STRUCT\t{n}\t{}", why.join("; "));
        }
    }

    // index: op -> (lease, role) with role 0 = producer, k = k-th consumer
    let mut role: std::collections::HashMap<usize, (usize, usize)> = Default::default();
    for (n, l) in leases.iter().enumerate() {
        role.insert(l.prod, (n, 0));
        for (k, &c) in l.cons.iter().enumerate() {
            assert!(role.insert(c, (n, k + 1)).is_none(), "op {c} in two leases");
        }
    }
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1).min(batches);
    let viol = std::thread::scope(|sc| {
        let hs: Vec<_> = (0..threads)
            .map(|th| {
                let (ops, regs, role, leases) = (&ops, &regs, &role, &leases);
                sc.spawn(move || {
                    // per lease: [wire nonzero at producer, product mismatch at any consumer] shot counts
                    let mut v = vec![[0u64; 2]; leases.len()];
                    let mut held = vec![[0u64; L]; leases.len()];
                    for bi in (th..batches).step_by(threads) {
                        simulate(ops, nq, nb, regs, seed.wrapping_mul(0x9E37_79B9) ^ (bi as u64) << 32, |i, op, cond, q| {
                            let Some(&(n, r)) = role.get(&i) else { return };
                            let (c1, c2) = (&q[op.q_control1.0 as usize], &q[op.q_control2.0 as usize]);
                            if r == 0 {
                                let w = &q[leases[n].wire];
                                for l in 0..L {
                                    held[n][l] = cond[l] & c1[l] & c2[l];
                                    v[n][0] += w[l].count_ones() as u64;
                                }
                            } else {
                                for l in 0..L {
                                    v[n][1] += ((cond[l] & c1[l] & c2[l]) ^ held[n][l]).count_ones() as u64;
                                }
                            }
                        });
                    }
                    v
                })
            })
            .collect();
        let mut v = vec![[0u64; 2]; leases.len()];
        for h in hs {
            for (a, b) in v.iter_mut().zip(h.join().unwrap()) {
                a[0] += b[0];
                a[1] += b[1];
            }
        }
        v
    });
    let shots = batches * L * 64;
    let mut bad = 0;
    for (n, (l, v)) in leases.iter().zip(&viol).enumerate() {
        if v[0] + v[1] > 0 {
            bad += 1;
            println!("VIOL\t{n}\tprod={}\tcons={:?}\twire={}\twire_nonzero={}\tmismatch={}", l.prod, l.cons, l.wire, v[0], v[1]);
        }
    }
    println!(
        "leases {}: structural failures {bad_struct}, leases with shot violations {bad}, consumers {} ({} shots)",
        leases.len(),
        leases.iter().map(|l| l.cons.len()).sum::<usize>(),
        shots
    );
    let _ = (BitId(0), QubitId(0));
}
