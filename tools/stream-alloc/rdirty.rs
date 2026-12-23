//! Where a shot's garbage first appears: the ops that reset (R) or measure (Hmr) a wire holding 1, per shot. An R on
//! a 1 wire is always phase garbage; an Hmr on a 1 wire is normal when a phase fix follows, so those are only counted
//! per op, to be compared against clean shots. Inputs are regenerated exactly as paydump draws them.
//!
//! Build: cp tools/stream-alloc/rdirty.rs src/bin/rdirty.rs && cargo build --release --bin rdirty && rm src/bin/rdirty.rs
//! Usage: rdirty --ops s.bin --seed S --shots 1,2,3 (up to 512 shots of paydump's numbering)
//! Output: one line per (op, kind) with the shots (lane numbers into --shots) that touch a 1 wire there.
use quantum_ecc::circuit::{analyze_ops, BitId, Op, OperationType as K, QubitId, NO_BIT, NO_QUBIT};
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
    let (mut path, mut seed, mut shots) = (String::new(), 1u64, Vec::<usize>::new());
    let mut args = std::env::args().skip(1);
    while let Some(x) = args.next() {
        let mut v = || args.next().unwrap();
        match x.as_str() {
            "--ops" => path = v(),
            "--seed" => seed = v().parse().unwrap(),
            "--shots" => shots = v().split(',').map(|s| s.parse().unwrap()).collect(),
            o => panic!("unknown {o}"),
        }
    }
    assert!(shots.len() <= L * 64);
    let ops = load_ops(&path);
    let (nq, nb, _, regs) = analyze_ops(ops.iter());
    let (nq, nb) = (nq as usize, nb as usize);
    let curve = secp256k1();
    let mut inp = xof(b"inputs", seed, 0);
    let last = *shots.iter().max().unwrap();
    let mut pts = Vec::new();
    while pts.len() <= last {
        let mut rb = [[0u8; 32]; 2];
        XofReader::read(&mut inp, &mut rb[0]);
        XofReader::read(&mut inp, &mut rb[1]);
        let t = curve.mul(curve.gx, curve.gy, U256::from_le_bytes(rb[0]));
        let o = curve.mul(curve.gx, curve.gy, U256::from_le_bytes(rb[1]));
        if t.0 == o.0 || (t.0.is_zero() && t.1.is_zero()) || (o.0.is_zero() && o.1.is_zero()) {
            continue;
        }
        pts.push((t, o));
    }
    let mut q = vec![[0u64; L]; nq];
    let mut b = vec![[0u64; L]; nb];
    for (lane, &s) in shots.iter().enumerate() {
        let (t, o) = pts[s];
        for (r, v) in regs.iter().take(4).zip([t.0, t.1, o.0, o.1]) {
            for (i, e) in r.iter().enumerate() {
                if v.bit(i) {
                    match e {
                        quantum_ecc::circuit::QubitOrBit::Qubit(qq) => q[qq.0 as usize][lane / 64] |= 1 << (lane % 64),
                        quantum_ecc::circuit::QubitOrBit::Bit(bb) => b[bb.0 as usize][lane / 64] |= 1 << (lane % 64),
                    }
                }
            }
        }
    }
    let mut s = seed ^ 0x5EED;
    let mut stack: Vec<[u64; L]> = Vec::new();
    let mut base = [u64::MAX; L];
    for (i, op) in ops.iter().enumerate() {
        let mut cond = base;
        if op.c_condition != NO_BIT {
            for l in 0..L {
                cond[l] &= b[op.c_condition.0 as usize][l];
            }
        }
        let (c2, c1, t) = (op.q_control2.0 as usize, op.q_control1.0 as usize, op.q_target.0 as usize);
        if matches!(op.kind, K::R | K::Hmr) {
            let hit: Vec<usize> =
                (0..shots.len()).filter(|&ln| (q[t][ln / 64] & cond[ln / 64]) >> (ln % 64) & 1 == 1).collect();
            if !hit.is_empty() {
                let k = if op.kind == K::R { "R" } else { "Hmr" };
                println!("{i}\t{k}\t{t}\t{}", hit.iter().map(|h| h.to_string()).collect::<Vec<_>>().join(","));
            }
        }
        match op.kind {
            K::CCX => (0..L).for_each(|l| q[t][l] ^= cond[l] & q[c1][l] & q[c2][l]),
            K::CX => (0..L).for_each(|l| q[t][l] ^= cond[l] & q[c1][l]),
            K::Swap => (0..L).for_each(|l| {
                let d = (q[c1][l] ^ q[t][l]) & cond[l];
                q[c1][l] ^= d;
                q[t][l] ^= d;
            }),
            K::X => (0..L).for_each(|l| q[t][l] ^= cond[l]),
            K::Hmr => (0..L).for_each(|l| {
                let r = splitmix(&mut s);
                let ct = op.c_target.0 as usize;
                b[ct][l] = (b[ct][l] & !cond[l]) ^ (r & cond[l]);
                q[t][l] &= !cond[l];
            }),
            K::R => (0..L).for_each(|l| q[t][l] &= !cond[l]),
            K::BitInvert => (0..L).for_each(|l| b[op.c_target.0 as usize][l] ^= cond[l]),
            K::BitStore0 => (0..L).for_each(|l| b[op.c_target.0 as usize][l] &= !cond[l]),
            K::BitStore1 => (0..L).for_each(|l| b[op.c_target.0 as usize][l] |= cond[l]),
            K::PushCondition => {
                stack.push(base);
                (0..L).for_each(|l| base[l] &= b[op.c_condition.0 as usize][l]);
            }
            K::PopCondition => {
                if let Some(v) = stack.pop() {
                    base = v;
                }
            }
            _ => {}
        }
    }
    let _ = (BitId(0), QubitId(0), NO_QUBIT);
}
