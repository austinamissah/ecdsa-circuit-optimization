# lf-screen: a classical walk pre-filter for the Leapfrog nonce search

> **No target at upstream `1d3bf2b` (2026-12-17).** This screen reads its recipe from
> `src/point_add/leapfrog.rs` and `a2_rails.rs`. Both were deleted on 2026-12-06, when the generator
> was rewritten as a Scheme program (`src/point_add/lsp/leapfrog-gcd.lsp`) with its widths passed as
> flags in `mod.rs`. The walk has also changed since the last validation here: six shift letters
> instead of eight, a different record code, 125 ticks. The measurements below are for `0c3a075`
> and `2120d8a` and are kept as the record of those heads. See
> [`docs/frontier-2026-12-17.md`](../../docs/frontier-2026-12-17.md).

The circuit is validated on 9,024 inputs derived by hashing its own op stream, and the last 96
ops are an X tail that cancels itself out. Changing that tail changes no executed gate but does
change the whole test set, so it works as a free nonce: a circuit passes only if its nonce draws a
test set with no failing shot.

Most failing shots come from the two Leapfrog rail walks (the divide's on `tx - ox`, the multiply's
on `ox - x3`), and those are plain integer arithmetic. This tool replays both walks for every shot
and stops at the first one that fails, so a doomed nonce costs milliseconds instead of a two-minute
simulation.

## What is modeled

A walk fails in one of three ways, and all are certain failures of the shot:

- **Width.** Each step resizes the rails to the width table's next entry. If a value does not
  sign-extend into that width, the circuit frees a dirty wire.
- **Park.** After the last tick both rails must be +-1. The tail batch lends wires from both parked
  rails, so an unparked rail gives a wrong output, not just a random phase.
- **Record pack.** Lever A keeps a 2-bit record per triple (below). After forward tick 95 the
  records of triples 0 to 31 are packed under one measured wire, and the unpack recomputes that
  wire as a majority of the other 62. If the record's weight is past the threshold it restores a
  wrong record. About 3 walks in 1,000,000.

The choice rule changes by tick: tick 0 has its own sign test, ticks 1 to R - 2 use the 22-bit
window rule with its late schedule and veto, and the last tick has no forced steps. The screen
reads the window length, the late schedule and the width table from `install_recipe` in
`leapfrog.rs`, and refuses to run if a setting it depends on has a value it does not model.

**Lever A** (`a2_rails.rs`, on since upstream `f0c0a662`) changes the walk. It runs 122 ticks on its
own width table, anchors and window schedule (`a2_recipe`, applied after `install_recipe`). On
ticks 1 to R - 2 the choice also takes valuations 5 to 8 (a shift of 4 to 7) once per same-rail
triple of ticks {6g + r, 6g + r + 2, 6g + r + 4}; the veto still reads only valuations 2 and 3.
Lever A is switched on by a code default, `A2_DEFAULT`, not by a recipe entry, so the screen reads
that constant too and refuses to run if it is not a literal.

## How it was checked (at upstream `2120d8a`, lever A)

| | |
|---|---|
| Simulator, 14 nonces (777001 to 777014), 126,336 shots | 182 predicted failures, all 182 failed; 0 false positives |
| Simulator failures the walk model cannot see | 80 (52 wrong, 28 phase only), 5.7 per 9,024 |
| Measured failure rate | 18.7 per 9,024 = 13.0 walk + 5.7 payload |
| Submitted nonce 1231284963708 | 0 walk failures on 9,024 shots |

The per-walk failure rate is about 7.2e-4 (724 in 1,000,000 random denominators, 3 of them the
record pack). The Python model `lf_model.py` was not ported to lever A; it describes the walk at
`0c3a075`.

The screen built for `0c3a075` ran without complaint on this head, because lever A is not a recipe
entry. On the same 126,336 shots it flagged 174, of which 170 were clean, and missed 230 of the 234
wrong shots. The submitted nonce screening clean is the check that catches this.

## How it was checked (at upstream `0c3a075`)

| | |
|---|---|
| Simulator, 14 nonces (777001 to 777014), 126,336 shots | 180 predicted failures, all 180 failed; 0 false positives |
| Simulator failures the walk model cannot see | 78 (payload arithmetic), 5.6 per 9,024 |
| Measured failure rate | 18.4 per 9,024 = 12.9 walk + 5.6 payload |
| Rust against Python, same 100,000 random denominators | identical: 87 failures, same sites |
| Rust against Python, the 126,336 real shots | identical inputs and verdicts |
| Submitted nonce 1048009047001 | 0 walk failures on 9,024 shots |

The per-walk failure rate is about 7.3e-4 (740 in 1,000,000 random denominators).

## What it is worth

At `2120d8a` the screen does about 270 nonces/s on 16 threads. A nonce survives the walks with
probability about e^-13.0, so roughly one survivor every 27 minutes. Each survivor still needs
`eval_circuit`, since the payload misses (e^-5.7, about 1 in 300) are not modeled. A fully clean
nonce costs about e^18.7, or 1.3e8 draws, whatever the filter does: about 5.6 days of screening on
this machine, plus roughly 300 survivor evals. The lambda behind that figure is n = 14 (sd 4.8),
so the draw count is uncertain by more than an order of magnitude either way.

At `0c3a075` the figures were 187 nonces/s, a mean first failing shot of 696, survival e^-12.9,
payload e^-5.6 and a clean nonce at e^18.4 (about 6 days).

## Files

| | |
|---|---|
| `screen.rs` | the Rust screen: walk, recipe reader, secp256k1, Fiat-Shamir seeding |
| `lf_model.py` | the Python reference model the screen was ported from |
| `lf_model_peel139.py` | the model for the 139-tick walk at `58229f8`, kept for reference |
| `lfcheck.rs` | per-shot simulator dump (nonce, shot, inputs, wrong, phase) for validation |
| `compare2.py` | Python model against an `lfcheck` dump, broken down by failure site |

## Build and run

Neither binary lives in `src/`, so neither can end up in a submission:

```
cp tools/lf-screen/screen.rs src/bin/lf_screen.rs
cargo build --release --bin lf_screen
rm src/bin/lf_screen.rs

./target/release/lf_screen --ops ops.bin --from 0 --count 100000 --out survivors.txt
./target/release/lf_screen --ops ops.bin --nonce 777001 --full    # walk-failing shots, no early abort
./target/release/lf_screen --ops ops.bin --nonce 777001 --dump    # one line per shot with failure sites
./target/release/lf_screen --walks 1000000                        # per-walk failure rate
```

A range run prints a `PROGRESS` line to stderr every 60 seconds (`--progress S` changes it, 0 turns it off):
nonces screened, rate, survivors so far, and `resume_from`. Every nonce below `resume_from` is finished, so a
stopped run restarts with `--from <resume_from>` and repeats only the few nonces that were in flight; none is
skipped. A range is generated on the fly, and threads keep only survivors and running totals, so memory stays
flat however long the run.

`ops.bin` must be built from the same tree whose `leapfrog.rs` the screen reads (`--src`, default
`src/point_add`), because the seed is a hash of the whole stream.
