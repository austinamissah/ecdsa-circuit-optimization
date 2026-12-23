//! A/B two op streams on identical random inputs: count shots whose final wire values differ (all wires, so both
//! the output registers and every ancilla). Phase is not compared; the harness's phase check is randomized anyway.
//!
//! Build: cp tools/stream-alloc/ab.rs src/bin/ab.rs && cargo build --release --bin ab && rm src/bin/ab.rs
//! It also checks each shot's output registers against the true sum: a change is safe if it breaks no shot that A
//! gets right.
//!
//! Usage: ab --a old.bin --b new.bin [--batches B]
use quantum_ecc::circuit::{analyze_ops, BitId, Op, OperationType as K, QubitId, NO_BIT, NO_QUBIT};
use quantum_ecc::weierstrass_elliptic_curve::WeierstrassEllipticCurve;
use ruint::aliases::U256;
use std::io::{BufReader, Read};

include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tools/stream-alloc/common.rs"));

fn main() {
    let (mut a, mut b, mut batches) = (String::new(), String::new(), 64usize);
    let mut args = std::env::args().skip(1);
    while let Some(x) = args.next() {
        match x.as_str() {
            "--a" => a = args.next().unwrap(),
            "--b" => b = args.next().unwrap(),
            "--batches" => batches = args.next().unwrap().parse().unwrap(),
            o => panic!("unknown {o}"),
        }
    }
    let (oa, ob) = (load_ops(&a), load_ops(&b));
    let (qa, ba, _, ra) = analyze_ops(oa.iter());
    let (qb, bb, _, rb) = analyze_ops(ob.iter());
    assert_eq!(ra, rb, "register layouts differ");
    let (nq, nb) = (qa.max(qb) as usize, ba.max(bb) as usize);
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1).min(batches);
    let (diff, out_diff, broke, fixed, both) = std::thread::scope(|sc| {
        let hs: Vec<_> = (0..threads)
            .map(|th| {
                let (oa, ob, ra) = (&oa, &ob, &ra);
                sc.spawn(move || {
                    let (mut d, mut od, mut broke, mut fixed, mut both) = (0u64, 0u64, 0u64, 0u64, 0u64);
                    for bi in (th..batches).step_by(threads) {
                        let seed = 0xAB ^ (bi as u64) << 28;
                        let fa = simulate(oa, nq, nb, ra, seed, |_, _, _, _| {});
                        let fb = simulate(ob, nq, nb, ra, seed, |_, _, _, _| {});
                        // regenerate this batch's inputs exactly as simulate() draws them, for the expected sums
                        let curve = secp256k1();
                        let mut s = seed;
                        let mut want = Vec::with_capacity(L * 64);
                        for _ in 0..L * 64 {
                            let (t, o) = loop {
                                let k1 = U256::from_limbs([splitmix(&mut s), splitmix(&mut s), splitmix(&mut s), splitmix(&mut s) >> 1]);
                                let k2 = U256::from_limbs([splitmix(&mut s), splitmix(&mut s), splitmix(&mut s), splitmix(&mut s) >> 1]);
                                let t = curve.mul(curve.gx, curve.gy, k1);
                                let o = curve.mul(curve.gx, curve.gy, k2);
                                if t.0 != o.0 && !(t.0.is_zero() && t.1.is_zero()) && !(o.0.is_zero() && o.1.is_zero()) {
                                    break (t, o);
                                }
                            };
                            if want.is_empty() && std::env::var_os("AB_DEBUG").is_some() {
                                eprintln!("lane0 t.x {:x}\nlane0 o.x {:x}", t.0, o.0);
                            }
                            want.push(curve.add(t.0, t.1, o.0, o.1));
                        }
                        let read = |f: &[[u64; L]], r: &Vec<quantum_ecc::circuit::QubitOrBit>, lane: usize| {
                            let mut v = U256::ZERO;
                            for (i, e) in r.iter().enumerate() {
                                if let quantum_ecc::circuit::QubitOrBit::Qubit(q) = e {
                                    if f[q.0 as usize][lane / 64] >> (lane % 64) & 1 == 1 {
                                        v.set_bit(i, true);
                                    }
                                }
                            }
                            v
                        };
                        if bi == 0 && std::env::var_os("AB_DEBUG").is_some() {
                            eprintln!("lane0 A.x {:x}\nlane0 want.x {:x}\nreg0 len {}", read(&fa, &ra[0], 0), want[0].0, ra[0].len());
                        }
                        for lane in 0..L * 64 {
                            let ok = |f: &[[u64; L]]| read(f, &ra[0], lane) == want[lane].0 && read(f, &ra[1], lane) == want[lane].1;
                            match (ok(&fa), ok(&fb)) {
                                (true, false) => broke += 1,
                                (false, true) => fixed += 1,
                                (false, false) => both += 1,
                                _ => {}
                            }
                        }
                        for l in 0..L {
                            let mut any = 0u64;
                            for w in 0..nq {
                                any |= fa[w][l] ^ fb[w][l];
                            }
                            d += any.count_ones() as u64;
                            let mut out = 0u64;
                            for r in ra.iter().take(2) {
                                for e in r {
                                    if let quantum_ecc::circuit::QubitOrBit::Qubit(q) = e {
                                        out |= fa[q.0 as usize][l] ^ fb[q.0 as usize][l];
                                    }
                                }
                            }
                            od += out.count_ones() as u64;
                        }
                    }
                    (d, od, broke, fixed, both)
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).fold((0, 0, 0, 0, 0), |s, x| (s.0 + x.0, s.1 + x.1, s.2 + x.2, s.3 + x.3, s.4 + x.4))
    });
    println!("ab: {} shots, final state differs on {diff}, output registers differ on {out_diff}", batches * L * 64);
    println!("ab: wrong output in A only {fixed}, in B only {broke}, in both {both}");
    let _ = (BitId(0), QubitId(0), NO_BIT, NO_QUBIT, K::X);
}
