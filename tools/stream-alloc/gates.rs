//! Per-Toffoli census of a finished op stream: which CCX/CCZ could be cheaper, judged on random shots.
//!
//! For every CCX and CCZ, over all simulated shots, with `cond` the op's effective condition:
//!
//! | column | never set means | cut |
//! |---|---|---|
//! | `fired` | the product (CCZ: with the target) is always 0 | delete the gate |
//! | `need1` | `cond & c2 & !c1` is always 0 (CCZ: `cond & c2 & t & !c1`) | drop control1: CX(c2) / CZ(c2, t) |
//! | `need2` | the same with the controls swapped | drop control2 |
//! | `needt` | CCZ only: `cond & c1 & c2 & !t` always 0 | drop the target: CZ(c1, c2) |
//! | `nonconst` | CCX only: `cond & !(c1 & c2)` always 0, the product equals the condition | X under the condition |
//! | `noterase` | CCX only: the target before the gate differs from the product somewhere | if never: the gate clears its
//!   target, so it is an uncompute that a measurement can do (Hmr + conditioned CZ, no Toffoli) |
//!
//! plus `charge`, the mean executed count per shot (what the scorer bills), `uncond` (the condition was all-ones on
//! every shot) and `hash`, a fingerprint of the product on every shot, equal for two gates iff (with high
//! probability) their products agree on every simulated shot: the input to the repeated-product search.
//!
//! A flag that is never set on N shots only says the event is rarer than about 3/N. Every row this prints is a
//! candidate, not a certificate.
//!
//! Build: cp tools/stream-alloc/gates.rs src/bin/gates.rs && cargo build --release --bin gates && rm src/bin/gates.rs
//! Usage: gates --ops ops.bin [--batches B] --out gates.tsv
use quantum_ecc::circuit::{analyze_ops, BitId, Op, OperationType as K, QubitId, NO_BIT, NO_QUBIT};
use quantum_ecc::weierstrass_elliptic_curve::WeierstrassEllipticCurve;
use ruint::aliases::U256;
use std::io::{BufReader, Read, Write};

include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tools/stream-alloc/common.rs"));

#[derive(Clone, Copy, Default)]
struct G {
    fired: bool,
    need1: bool,
    need2: bool,
    needt: bool,
    nonconst: bool,
    noterase: bool,
    cond_partial: bool,
    charge: u64,
    hash: u64,
}

fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn main() {
    let mut ops_path = "ops.bin".to_string();
    let mut batches = 16usize;
    let mut out = "gates.tsv".to_string();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--ops" => ops_path = args.next().unwrap(),
            "--batches" => batches = args.next().unwrap().parse().unwrap(),
            "--out" => out = args.next().unwrap(),
            o => panic!("unknown {o}"),
        }
    }
    let ops = load_ops(&ops_path);
    let (nq, nb, _, regs) = analyze_ops(ops.iter());
    let (nq, nb) = (nq as usize, nb as usize);
    // dense index of the Toffoli-class ops
    let tof: Vec<usize> = (0..ops.len()).filter(|&i| matches!(ops[i].kind, K::CCX | K::CCZ)).collect();
    let mut slot = vec![u32::MAX; ops.len()];
    for (k, &i) in tof.iter().enumerate() {
        slot[i] = k as u32;
    }
    eprintln!("gates: {} ops, {} CCX/CCZ, {nq} qubits, {batches} batches of {} shots", ops.len(), tof.len(), L * 64);
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1).min(batches);
    let stats = std::thread::scope(|sc| {
        let hs: Vec<_> = (0..threads)
            .map(|th| {
                let (ops, regs, slot, n) = (&ops, &regs, &slot, tof.len());
                sc.spawn(move || {
                    let mut st = vec![G::default(); n];
                    for bi in (th..batches).step_by(threads) {
                        simulate(ops, nq, nb, regs, 0x6A7E ^ (bi as u64) << 24, |i, op, cond, q| {
                            let k = slot[i];
                            if k == u32::MAX {
                                return;
                            }
                            let g = &mut st[k as usize];
                            let (c1, c2, t) = (&q[op.q_control1.0 as usize], &q[op.q_control2.0 as usize], &q[op.q_target.0 as usize]);
                            let mut h = mix(bi as u64 + 1);
                            for l in 0..L {
                                let c = cond[l];
                                g.charge += c.count_ones() as u64;
                                g.cond_partial |= c != u64::MAX;
                                let p = c & c1[l] & c2[l];
                                if op.kind == K::CCX {
                                    g.fired |= p != 0;
                                    g.need1 |= c & c2[l] & !c1[l] != 0;
                                    g.need2 |= c & c1[l] & !c2[l] != 0;
                                    g.nonconst |= c & !(c1[l] & c2[l]) != 0;
                                    g.noterase |= c & (t[l] ^ (c1[l] & c2[l])) != 0;
                                } else {
                                    g.fired |= p & t[l] != 0;
                                    g.need1 |= c & c2[l] & t[l] & !c1[l] != 0;
                                    g.need2 |= c & c1[l] & t[l] & !c2[l] != 0;
                                    g.needt |= c & c1[l] & c2[l] & !t[l] != 0;
                                }
                                h = mix(h ^ p ^ (l as u64) << 58);
                            }
                            g.hash ^= h;
                        });
                    }
                    st
                })
            })
            .collect();
        let mut st = vec![G::default(); tof.len()];
        for h in hs {
            for (a, b) in st.iter_mut().zip(h.join().unwrap()) {
                a.fired |= b.fired;
                a.need1 |= b.need1;
                a.need2 |= b.need2;
                a.needt |= b.needt;
                a.nonconst |= b.nonconst;
                a.noterase |= b.noterase;
                a.cond_partial |= b.cond_partial;
                a.charge += b.charge;
                a.hash ^= b.hash;
            }
        }
        st
    });
    let shots = (batches * L * 64) as f64;
    let mut f = std::io::BufWriter::new(std::fs::File::create(&out).unwrap());
    writeln!(f, "op\tkind\tc2\tc1\tt\tcondbit\tfired\tneed1\tneed2\tneedt\tnonconst\tnoterase\tuncond\tcharge\thash").unwrap();
    let (mut tot, mut dead, mut down, mut erase, mut konst) = (0f64, 0f64, 0f64, 0f64, 0f64);
    for (k, &i) in tof.iter().enumerate() {
        let (o, g) = (&ops[i], &st_get(&stats, k));
        let ch = g.charge as f64 / shots;
        tot += ch;
        let ccx = o.kind == K::CCX;
        if !g.fired {
            dead += ch;
        } else if !g.need1 || !g.need2 || (!ccx && !g.needt) {
            down += ch;
        } else if ccx && !g.nonconst {
            konst += ch;
        } else if ccx && !g.noterase {
            erase += ch;
        }
        writeln!(
            f,
            "{i}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.6}\t{:016x}",
            if ccx { "CCX" } else { "CCZ" },
            o.q_control2.0,
            o.q_control1.0,
            o.q_target.0,
            if o.c_condition == NO_BIT { "-".to_string() } else { o.c_condition.0.to_string() },
            g.fired as u8,
            g.need1 as u8,
            g.need2 as u8,
            if ccx { "-".to_string() } else { (g.needt as u8).to_string() },
            if ccx { (g.nonconst as u8).to_string() } else { "-".to_string() },
            if ccx { (g.noterase as u8).to_string() } else { "-".to_string() },
            (!g.cond_partial) as u8,
            ch,
            g.hash
        )
        .unwrap();
    }
    println!(
        "charge per shot: total {tot:.3}  never-fire {dead:.3}  drop-a-control {down:.3}  const-one {konst:.3}  clears-target {erase:.3}  ({} shots)",
        shots as u64
    );
    let _ = (BitId(0), QubitId(0), NO_QUBIT);
}

fn st_get(s: &[G], k: usize) -> G {
    s[k]
}
