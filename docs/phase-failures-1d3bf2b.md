# Where the phase failures come from, at upstream `1d3bf2b`

**Measured 2026-12-21** on the leaderboard circuit of 2026-12-16 (score 874,660,248, 1,223
qubits), over 128 seeds and 1,155,072 shots, on one laptop.

About 5.5 of the circuit's 24 failing shots per seed give the right answer and fail only the
contest's phase check. The solvers' notes describe these as not predicted by any model they have,
and their fast seed filters cannot see them. This document traces every one of them to a single
measurement.

## Findings

1. **Each phase-only failure is caused by exactly one measurement.** All 721 phase-only shots in
   the sample trace to one measurement each, and flipping that one simulated measurement outcome
   makes the shot pass.
2. **As many shots again pass only by the luck of that outcome.** In 644 more shots the same fault
   is present, the outcome happened to be 0, and the shot passed. Flipping that one outcome makes
   the shot fail. The harness cannot see these. The seed the leaderboard entry ships with has five
   of them among its 9,024 passing shots.
3. **The faults sit at one kind of place.** 97% are at a measurement whose outcome, when 1,
   triggers a conditional block of gates that repairs the phase. In 82% that block is the first
   thing the outcome triggers, and it recomputes a comparison using 17 to 19 Toffoli gates where
   the circuit's numbers are over 250 bits wide. The repair is a truncated comparison, and the
   fault is the rare input on which the truncated answer differs from the true one.
4. **Two sites out of about 2,500 are sixty times worse than the rest.** They account for 4% of
   all the faults.

## Background: what a phase failure is

The circuit often clears a helper qubit by measuring it instead of running gates in reverse. If
the qubit held 1 and the measurement outcome is 1, the state picks up an unwanted sign. The circuit
removes the sign afterward with a correction that runs only when the recorded outcome is 1. The
contest's simulator models the outcome as a coin and keeps one sign bit per shot. A shot fails the
phase check when a sign is left over at the end.

So a phase failure needs two things: a measured qubit whose value disagrees with what its
correction assumes, and a coin that lands 1. I call the first a *kick*. With the coin at 0 a kick
leaves no trace.

## Method

[`tools/phase-trace/phasetrace.rs`](../tools/phase-trace/phasetrace.rs) loads the built circuit
and carries its own copy of the simulator's gate rules, so that it can substitute the coins.

- **Finding candidates.** With the coins for the first *k* measurements left as they were and the
  rest set to 0, the final sign bit changes at exactly the measurements responsible. Bisection on
  *k* finds them among the 533,614 measurements in about 19 runs each. A second bisection with the
  coins forced to 1 reaches the kicks whose real coin was 0.
- **Confirming each one.** For every candidate the shot is rerun with the real coins and only that
  one coin flipped. A candidate counts only if that single flip changes the shot's sign bit.

Controls, all passing on all 129 seeds (the shipped seed plus 777001 to 777128):

- With the real coins, the counts of wrong-output, phase and total failing shots equal those from
  [`lamshots`](../tools/lam-shots/lamshots.rs), which uses the contest's own simulator.
- With every coin at 0, no shot has a sign left over.
- On the shipped seed, which the contest accepts, the tool reports no failure.

Of 5,839 candidates, 5,768 passed the single-flip test. The rest were found only with the coins
forced to 1 and do not reproduce with the real coins.

## Results

Shots with the correct output, 128 seeds:

| | shots | per seed |
|---|---|---|
| phase failure seen by the harness (kick, coin 1) | 721 | 5.63 |
| passes, but fails if one outcome is flipped (kick, coin 0) | 644 | 5.03 |
| total with a kick | 1,365 | 10.66 |

Every one of these shots has exactly one confirmed kick. None of the 1,365 flips changes the
output, only the sign. A fair coin would split 1,365 into two halves of about 683; the observed
split is two standard deviations off that. The search with forced coins can miss a kick, which
would lower the second row, so the true number of hidden kicks may be slightly higher.

The 5.63 agrees with the 5.54 phase-only failures per seed from my 256-seed count
([`frontier-2026-12-17.md`](frontier-2026-12-17.md#λ-and-the-cap)).

**Where the kicks are.** All 1,365 are at measurements, none at the circuit's one reset. They fall
on 992 different measurements out of 533,613.

| what follows the measurement | kicks | share |
|---|---|---|
| a conditional repair block, first thing triggered | 1,125 | 82% |
| a conditional repair block, after other conditioned gates | 201 | 15% |
| single conditioned gates only | 39 | 3% |

The repair blocks at the 1,125 contain 17, 18 or 19 Toffoli gates in 1,023 cases and 10 to 14 in
most of the rest. Scanning the whole circuit finds 2,494 measurements immediately followed by such
a block, 1,961 of them with 17 to 19 Toffoli. Rates per site and per shot:

| Toffoli in the repair block | sites | kicks | kicks per site per shot |
|---|---|---|---|
| 17 | 294 | 131 | 3.9e-7 |
| 18 | 971 | 501 | 4.5e-7 |
| 19 | 694 | 202 | 2.5e-7 |
| the two outliers below (17 and 18) | 2 | 57 | 2.5e-5 |

**Position.** 37% of the kicks are between 20% and 35% of the way through the circuit and 50%
between 60% and 95%. A third (432) are on the six highest-numbered wires, 1217 to 1222, which is
where these comparisons leave their result.

**The two outliers.** The measurements at operations 6,898,677 (wire 1151) and 6,925,347 (wire
1152) were hit 34 and 23 times. No other site was hit more than 4 times. Their repair blocks are
the same size as their neighbors', so the difference is in what they compare, which I have not
identified in the generator's source.

## The previous record circuit

The same trace on the circuit this one replaced (upstream `50481ef`, 64 seeds) finds 7.2
phase-only failures per seed against 5.6 here, with 56% of the faults on that circuit's two
highest wires and one site hit 41 times. Details are in
[`replication-2026-12-21.md`](replication-2026-12-21.md).

## What this suggests, untested

These follow from the measurements and from reading the simulator. I have not built or run either.

- **The two outlier sites look cheap to fix.** They produce 0.45 kicks per seed, so about 0.22
  phase failures per seed. Solvers in this contest pay 500 to 870 Toffoli to remove one failing
  shot. If widening those two comparisons by a few bits is possible, it costs a few Toffoli each.
- **Phase failures are predictable in principle.** The simulator draws one coin for every
  measurement in the circuit, whether or not the measurement's condition holds, so every shot
  consumes the same number of coins and the coin for a given shot and measurement sits at a fixed
  position in the hash output. A seed filter that models the truncated comparisons could look up
  the coin and predict the phase check as well as the output. Today's filters predict only the
  output, and at 5.5 phase failures per seed only about one filter survivor in 250 goes on to pass.

## Limits

- One circuit, at one commit. The sites are operation numbers in that build's `ops.bin`
  (`md5` `a20b92ca28a9dbaccb6fc71b51e2326c`) and mean nothing in any other.
- "Truncated comparison" is my reading of the gate pattern at the sites: a ripple of carries ending
  on a top wire, measured, then recomputed by a short chain inside the conditional block. I have
  not matched the sites to the lines of the generator that emit them.
- A truncated comparison of *k* random bits would be wrong about once in 2^*k* tries. The measured
  rates are near once in 2^21 at sites with 17 to 19 Toffoli, so the block's Toffoli count is not
  simply the number of bits compared. I do not have the exact relation.
- Shots with a wrong output are in the data but not analyzed here. Their state is already wrong,
  and they carry several kicks each.

## Data and reproduction

- [`data/phase-trace-1d3bf2b-128-nonces.tsv`](data/phase-trace-1d3bf2b-128-nonces.tsv): one row per
  candidate, with seed, shot, measurement, wire, real coin and the result of the single-flip test.
- [`data/phase-trace-1d3bf2b-128-nonces.log`](data/phase-trace-1d3bf2b-128-nonces.log): the
  per-seed control lines.
- [`data/phase-trace-1d3bf2b-repair-sites.tsv`](data/phase-trace-1d3bf2b-repair-sites.tsv): every
  measurement in the circuit that is immediately followed by a conditional block, with the block's
  Toffoli count.

To rerun, build the circuit as in [`run-it-yourself.md`](run-it-yourself.md), then:

```bash
cp tools/phase-trace/phasetrace.rs src/bin/
cargo build --release --bin phasetrace
./target/release/phasetrace ops.bin 1586286089029 777001   # about a minute
rm src/bin/phasetrace.rs
```

The second seed should report `wrong=17 phase=10 union=21 candidates=47 single_flip_confirmed=47`.
The 129 seeds took 55 minutes on 16 threads. The site table comes from
`PT_SCAN=1 ./target/release/phasetrace ops.bin 0`.
