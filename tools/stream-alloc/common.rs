// Shared by ab.rs, busy.rs, gates.rs, leases.rs, paydump.rs and rdirty.rs: ops.bin loader, secp256k1, and a bitsliced classical simulator of the op stream
// with the harness's semantics (src/sim.rs) minus the phase, which no analysis here reads.
// Pulled in with include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tools/stream-alloc/common.rs")).

/// u64 lanes per wire: 512 shots per batch.
const L: usize = 8;

fn load_ops(path: &str) -> Vec<Op> {
    let mut f = std::fs::File::open(path).expect("open ops");
    let mut hdr = [0u8; 16];
    f.read_exact(&mut hdr).unwrap();
    assert_eq!(&hdr[..8], b"QECCOPSZ");
    let n = u64::from_le_bytes(hdr[8..].try_into().unwrap()) as usize;
    let mut dec = zstd::stream::read::Decoder::new(BufReader::new(f)).unwrap();
    dec.window_log_max(27).unwrap();
    let mut ops = Vec::with_capacity(n);
    let mut rec = [0u8; 56];
    let u = |r: &[u8], o: usize| u64::from_le_bytes(r[o..o + 8].try_into().unwrap());
    for _ in 0..n {
        dec.read_exact(&mut rec).unwrap();
        let mut op = Op::empty();
        let kind = u32::from_le_bytes(rec[0..4].try_into().unwrap());
        op.kind = match kind {
            0 => K::Neg, 1 => K::Register, 2 => K::AppendToRegister, 3 => K::BitInvert, 4 => K::BitStore0,
            5 => K::BitStore1, 6 => K::X, 7 => K::Z, 8 => K::CX, 9 => K::CZ, 10 => K::Swap, 11 => K::R,
            12 => K::Hmr, 13 => K::CCX, 14 => K::CCZ, 15 => K::PushCondition, 16 => K::PopCondition,
            17 => K::DebugPrint, k => panic!("kind {k}"),
        };
        op.q_control2 = QubitId(u(&rec, 8));
        op.q_control1 = QubitId(u(&rec, 16));
        op.q_target = QubitId(u(&rec, 24));
        op.c_target = BitId(u(&rec, 32));
        op.c_condition = BitId(u(&rec, 40));
        op.r_target.0 = u(&rec, 48);
        ops.push(op);
    }
    ops
}

fn secp256k1() -> WeierstrassEllipticCurve {
    let hx = |h: &str| U256::from_str_radix(h, 16).unwrap();
    WeierstrassEllipticCurve {
        modulus: hx("FFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFEFFFFFC2F"),
        a: U256::from(0u8),
        b: U256::from(7u8),
        gx: hx("79BE667EF9DCBBAC55A06295CE870B07029BFCDB2DCE28D959F2815B16F81798"),
        gy: hx("483ADA7726A3C4655DA4FBFC0E1108A8FD17B448A68554199C47D08FFB10D4B8"),
        order: hx("FFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFEBAAEDCE6AF48A03BBFD25E8CD0364141"),
    }
}

fn splitmix(s: &mut u64) -> u64 {
    *s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *s;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Simulate one batch of 512 random shots (seeded), calling `hook(i, op, cond, wires)` just before op i applies,
/// with the op's effective condition. Returns the final wire values.
fn simulate(
    ops: &[Op],
    nq: usize,
    nb: usize,
    regs: &[Vec<quantum_ecc::circuit::QubitOrBit>],
    seed: u64,
    mut hook: impl FnMut(usize, &Op, &[u64; L], &[[u64; L]]),
) -> Vec<[u64; L]> {
    let curve = secp256k1();
    let mut s = seed;
    let mut q = vec![[0u64; L]; nq];
    let mut b = vec![[0u64; L]; nb];
    // inputs: target (x, y), offset (x, y), on-curve and distinct x
    for lane in 0..L * 64 {
        let (t, o) = loop {
            let k1 = U256::from_limbs([splitmix(&mut s), splitmix(&mut s), splitmix(&mut s), splitmix(&mut s) >> 1]);
            let k2 = U256::from_limbs([splitmix(&mut s), splitmix(&mut s), splitmix(&mut s), splitmix(&mut s) >> 1]);
            let t = curve.mul(curve.gx, curve.gy, k1);
            let o = curve.mul(curve.gx, curve.gy, k2);
            if t.0 != o.0 && !(t.0.is_zero() && t.1.is_zero()) && !(o.0.is_zero() && o.1.is_zero()) {
                break (t, o);
            }
        };
        // the target point is quantum, the offset classical: a register entry may be a qubit or a bit
        for (r, v) in regs.iter().take(4).zip([t.0, t.1, o.0, o.1]) {
            for (i, e) in r.iter().enumerate() {
                if !v.bit(i) {
                    continue;
                }
                match e {
                    quantum_ecc::circuit::QubitOrBit::Qubit(qq) => q[qq.0 as usize][lane / 64] |= 1 << (lane % 64),
                    quantum_ecc::circuit::QubitOrBit::Bit(bb) => b[bb.0 as usize][lane / 64] |= 1 << (lane % 64),
                }
            }
        }
    }
    let mut stack: Vec<[u64; L]> = Vec::new();
    let mut base = [u64::MAX; L];
    for (i, op) in ops.iter().enumerate() {
        let mut cond = base;
        if op.c_condition != NO_BIT {
            for l in 0..L {
                cond[l] &= b[op.c_condition.0 as usize][l];
            }
        }
        hook(i, op, &cond, &q);
        let (c2, c1, t) = (op.q_control2.0 as usize, op.q_control1.0 as usize, op.q_target.0 as usize);
        match op.kind {
            K::CCX => {
                for l in 0..L {
                    let v = cond[l] & q[c1][l] & q[c2][l];
                    q[t][l] ^= v;
                }
            }
            K::CX => {
                for l in 0..L {
                    let v = cond[l] & q[c1][l];
                    q[t][l] ^= v;
                }
            }
            K::Swap => {
                for l in 0..L {
                    let d = (q[c1][l] ^ q[t][l]) & cond[l];
                    q[c1][l] ^= d;
                    q[t][l] ^= d;
                }
            }
            K::X => {
                for l in 0..L {
                    q[t][l] ^= cond[l];
                }
            }
            K::Hmr => {
                for l in 0..L {
                    let r = splitmix(&mut s);
                    let ct = op.c_target.0 as usize;
                    b[ct][l] &= !cond[l];
                    b[ct][l] ^= r & cond[l];
                    q[t][l] &= !cond[l];
                }
            }
            K::R => {
                for l in 0..L {
                    q[t][l] &= !cond[l];
                }
            }
            K::BitInvert => {
                for l in 0..L {
                    b[op.c_target.0 as usize][l] ^= cond[l];
                }
            }
            K::BitStore0 => {
                for l in 0..L {
                    b[op.c_target.0 as usize][l] &= !cond[l];
                }
            }
            K::BitStore1 => {
                for l in 0..L {
                    b[op.c_target.0 as usize][l] |= cond[l];
                }
            }
            K::PushCondition => {
                stack.push(base);
                for l in 0..L {
                    base[l] &= b[op.c_condition.0 as usize][l];
                }
            }
            K::PopCondition => {
                if let Some(v) = stack.pop() {
                    base = v;
                }
            }
            // phase-only and bookkeeping ops do not change wire values
            _ => {}
        }
    }
    q
}
