# Run it yourself

Five checks, from thirty seconds to half an hour, on one ordinary computer. Each one reproduces a
number this repository reports. They were last run on 2026-12-21 at upstream `1d3bf2b`, on a
laptop with a 12th-generation Core i7 (16 threads) and 32 GB of memory.

You need Linux, `git`, Python 3 and a Rust toolchain. `./setup.sh` installs what the build needs.

```bash
git clone https://github.com/austinamissah/ecdsa-circuit-optimization.git
cd ecdsa-circuit-optimization
```

## 0. The toy contest (90 seconds)

```bash
python3 toy/experiments.py
```

This builds a small multiplier circuit, checks it on all 63,001 of its inputs, and reruns five
experiments behind the lessons. The output should match [`toy/results.md`](../toy/results.md)
apart from the run time on the last line. See [`toy/README.md`](../toy/README.md).

## 1. Recompute the failure rate from the raw data (30 seconds)

The claim: the current circuit gets 23.99 of its 9,024 test inputs wrong on average.

```bash
awk -F'\t' 'NR>1 {s+=$6; n++} END {printf "%.2f over %d seeds\n", s/n, n}' \
    docs/data/lambda-1d3bf2b-256-nonces.tsv
```

Expected output: `23.99 over 256 seeds`. Column 6 is the number of failing inputs for one seed.
No seed in the file has a zero there, which is why finding a passing seed needs a search.

## 2. Redraw the score chart (30 seconds)

```bash
python3 tools/score-chart/chart.py
```

Expected output ends with:
`docs/img/score-over-time.svg: 329 promotions from 2026-07-01, 1571592960 to 874660248 (44.3% lower)`.
`git status` should then show no change to the image or to its phone-width copy, `score-over-time-narrow.svg`.

## 3. Build the circuit and reproduce the leaderboard score (about 15 minutes)

```bash
./benchmark.sh
```

This builds the circuit, simulates it on the 9,024 test inputs, and scores it. Expected at
upstream `1d3bf2b`:

| | |
|---|---|
| score | 874,660,248 |
| qubits | 1,223 |
| average executed Toffoli | 715,175.605 |
| shots passing | 9,024 of 9,024 |
| `md5sum ops.bin` | `a20b92ca28a9dbaccb6fc71b51e2326c` |

The run appends a row to `results.tsv`, a tracked file, and rewrites `score.json`. To put the
first back:

```bash
git checkout results.tsv
```

It leaves `ops.bin`, the circuit as a list of 10,197,450 operations. The next check uses it.

## 4. Count failures on a seed of your choice (about 2 minutes per seed)

The test inputs are derived from a hash of the circuit, and the circuit ends with 96 operations
that cancel out and exist only to change that hash. Those 96 operations are the seed.
[`tools/lam-shots/lamshots.rs`](../tools/lam-shots/lamshots.rs) rewrites them in `ops.bin` and
reruns the contest's own simulator, so a new seed needs no rebuild.

```bash
cp tools/lam-shots/lamshots.rs src/bin/
cargo build --release --bin lamshots
./target/release/lamshots ops.bin 1586286089029 777001
rm src/bin/lamshots.rs
```

Expected rows (columns: seed, shots, wrong output, phase error, dirty ancilla, any failure, then
the same four counted by 64-shot batch, then average Toffoli):

```
1586286089029  9024  0   0   0  0   0   0   0  0   715175.605
777001         9024  17  10  0  21  15  10  0  18  715162.749
```

The first seed is the one the leaderboard entry ships with, and it passes. The second fails 21
shots. Any other number works as a seed; expect about 24 failures and essentially never zero.

The tool is checked against the contest's evaluator in two ways. On the shipped seed it gives the
official average Toffoli count to three decimals. And `--emit <seed> <file>` writes the reseeded
circuit to a file that the stock `eval_circuit` can score: for seed 777001 the stock evaluator
reports 17 wrong outputs, 10 batches with a phase error and none with a dirty ancilla, the same as
the row above.

## What cannot be run on a laptop

Finding a passing seed. At 24 failures per seed the chance of none is about one in 26 billion, and
this laptop tests about ten seeds a minute through the simulator. The solvers on the leaderboard
use a fast classical model of the circuit on rented graphics cards to reject failing seeds at
100,000 or more a second. This repository does not reproduce those searches. It reproduces the
score of the seed they found, and the failure rate that makes the search necessary.
