//! Write the op stream of `ops.bin` uncompressed: the input `anf_check.py` calls `body.raw`.
//!
//! `ops.bin` is a 16-byte header (magic, op count) followed by one zstd frame of fixed 56-byte records
//! (`src/ops_io.rs`). This tool checks the header, decompresses the frame to a file and checks that it wrote exactly
//! count * 56 bytes. Record k of the output is op k of the stream, at byte offset 56 * k, the same numbering
//! `gates.rs`, `leases.rs` and `plan_leases.py` use. Nothing is reordered or dropped.
//!
//! The output is large: 56 bytes per op, about 1 GB for an 18-million-op stream.
//!
//! Build: cp tools/stream-alloc/body.rs src/bin/body.rs && cargo build --release --bin body && rm src/bin/body.rs
//! Usage: body --ops ops.bin --out body.raw
use std::io::{BufReader, BufWriter, Read, Write};

const REC: u64 = 56;

fn main() {
    let (mut ops, mut out) = ("ops.bin".to_string(), "body.raw".to_string());
    let mut args = std::env::args().skip(1);
    while let Some(x) = args.next() {
        match x.as_str() {
            "--ops" => ops = args.next().unwrap(),
            "--out" => out = args.next().unwrap(),
            o => panic!("unknown {o}"),
        }
    }
    let mut f = std::fs::File::open(&ops).expect("open ops");
    let mut hdr = [0u8; 16];
    f.read_exact(&mut hdr).unwrap();
    assert_eq!(&hdr[..8], b"QECCOPSZ", "not an ops.bin");
    let n = u64::from_le_bytes(hdr[8..].try_into().unwrap());
    let mut dec = zstd::stream::read::Decoder::new(BufReader::new(f)).unwrap();
    dec.window_log_max(27).unwrap();
    let mut w = BufWriter::with_capacity(1 << 20, std::fs::File::create(&out).expect("create out"));
    let wrote = std::io::copy(&mut dec, &mut w).unwrap();
    w.flush().unwrap();
    assert_eq!(wrote, n * REC, "header says {n} ops, the frame holds {} bytes", wrote);
    eprintln!("body: {n} ops, {wrote} bytes -> {out}");
}
