# stream-alloc: idle wires and repeated products in a finished op stream

> **Written against upstream `0c3a075` (Leapfrog, October 2026) and not tried since.** The files
> are dated October 18 to 27, 2026. The analysis tools read a built `ops.bin`, not the generator,
> so they do not depend on the Leapfrog source that was deleted on 2026-12-06. Whether they still
> build against the current `quantum_ecc` crate has not been checked. The candidate list and the
> two drafts name op indices and wires of the `0c3a075` stream and apply to no other.
>
> One file is newer. `body.rs` was added on 2026-12-23 and was run once, on an `ops.bin` built at
> upstream `1d3bf2b`.

The score is Toffoli count times qubit count, and the scorer takes the qubit count as the highest
wire id plus one. These tools ask two questions of a finished op stream. Which wires sit at |0>
and untouched for long stretches? Which Toffoli gates compute a product that an earlier gate
already computed? If both answers line up, the earlier product can be kept on an idle wire and
each later gate becomes a copy, which saves one Toffoli per repeat.

No result is recorded in this folder. The only figure in the repo from this work is in
[`docs/frontier-2026-12-17.md`](../../docs/frontier-2026-12-17.md): on `0c3a075`, 388 of 405
repeated-product candidates that agreed on 32,768 shots failed on fresh ones. Nothing here was
submitted to the contest.

## The idea: a lease

A lease holds an AND product on a spare wire `h`.

- **Producer.** The first CCX that computes the product. It writes the product to `h`, and a CX
  copies `h` to the gate's own target.
- **Consumers.** Later CCX gates with the same product. Each is replaced by a CX from `h`.
- **Erase.** After the last consumer, `h` is measured in the X basis, and a CZ on that consumer's
  two controls, conditioned on the outcome, repairs the phase.

Only unconditioned CCX gates that fire and need both controls are used. The wire `h` must be zero
and untouched from the producer through the last consumer.

## Files

| file | what it does |
|---|---|
| `common.rs` | shared by the six October Rust tools through `include!`: the `ops.bin` loader, secp256k1, and a bitsliced classical simulator with the harness's semantics minus the phase, 512 shots per batch |
| `busy.rs` | splits each wire's timeline into busy segments and idle-zero gaps on random shots, and reports the largest number of wires busy at once |
| `gates.rs` | a census of every CCX and CCZ on random shots: whether it fires, which controls it needs, its mean executed count, and a hash of its product over all shots |
| `plan_leases.py` | groups gates by product hash and assigns each group an idle wire from the `busy.rs` output; prints one lease per line |
| `leases.rs` | checks a lease plan against the stream: the wire is untouched and zero at the producer, and each consumer's product equals the producer's on every shot |
| `body.rs` | writes the op stream of `ops.bin` uncompressed, 56 bytes per op, which is the `body.raw` file `anf_check.py` reads; checks the header and the byte count |
| `anf_check.py` | tries to prove two products equal symbolically, over GF(2), for every value of every wire and bit |
| `ab.rs` | runs two streams on the same random inputs and counts shots whose final wire values differ; also checks the output against the true sum |
| `paydump.rs` | per-shot correctness of one or two streams with the harness's own simulator, phase included, each batch run several times with fresh measurement randomness |
| `rdirty.rs` | for chosen shots, lists the ops that reset or measure a wire holding 1 |
| `candidates-0c3a075.tsv` | 14 leases on the `0c3a075` stream: producer op, consumer op, wire |
| `held_products.rs.draft` | a generator pass that applies those 14 leases; never wired in |
| `held_products.rs.held11` | a later version with 11 leases and an erase flag per row; never wired in |

Both drafts refuse to run on any other stream: they assert an input of 17,891,805 ops and its
SHA3-256 hash.

## What the checks can and cannot show

- A flag that is never set on N shots says only that the event is rarer than about 3 in N. Every
  row `gates.rs` prints is a candidate, not a certificate. The same holds for a lease with zero
  violations in `leases.rs`; only its structural check is exact.
- `anf_check.py` is exact in one direction. Identical forms mean the products agree for every
  state, reachable or not. Different forms do not refute a lease, because the states the circuit
  can reach may still make the products agree, so the verdict is "not proved".
- `ab.rs` does not compare phase. `paydump.rs` does.

## Building and running

Each Rust tool is a single file. Copy it into `src/bin/`, build, and remove the copy:

```sh
cp tools/stream-alloc/busy.rs src/bin/busy.rs
cargo build --release --bin busy
rm src/bin/busy.rs
```

The order the tools were written to run in:

```sh
busy  --ops ops.bin --out busy.tsv
gates --ops ops.bin --out gates.tsv
python3 tools/stream-alloc/plan_leases.py gates.tsv busy.tsv <qubits> > leases.tsv
leases --ops ops.bin --plan leases.tsv
body  --ops ops.bin --out body.raw
python3 tools/stream-alloc/anf_check.py body.raw leases.tsv
ab --a old.bin --b new.bin
paydump --ops old.bin --ops new.bin
```

Each file's opening comment lists its other flags.

`body.raw` is large: 56 bytes per op, 571 MB for the 10,197,450 ops of the stream at `1d3bf2b`.
On that stream the output of `body.rs` was byte-identical to decompressing the file by hand
(`tail -c +17 ops.bin | zstd -d --long=27`), and `anf_check.py` read it and returned verdicts.
