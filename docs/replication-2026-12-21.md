# Checking the solvers' numbers: three leaderboard entries, re-measured

**Measured 2026-12-21** on one laptop. Every accepted submission comes with a public note stating
what it achieved. This document takes the notes for the last three record-setting circuits and
re-measures every figure in them that needs only a build and a simulator.

| | upstream commit | submission | author | score |
|---|---|---|---|---|
| A | `1d3bf2b` | `39ffed2` | bket7 | 874,660,248 (current record) |
| B | `50481ef` | `9c687fb` | Meganpark980320 | 875,884,800 |
| C | `104b3f2` | `474bacf` | odinfree | 876,983,625 |

**Result: 21 of 23 figures hold.** Twelve match exactly and nine agree within the stated or
measured uncertainty. One is borderline. One I could not reproduce: phase-only failures at B are
about twice as frequent as its note says.

## The table

"Exact" means identical to the last digit quoted. Uncertainties are one standard error.

| # | circuit | claim in the note | my measurement | verdict |
|---|---|---|---|---|
| 1 | A | score 874,660,248 = 1,223 qubits × 715,175.605 Toffoli, 9,024 of 9,024 shots pass | the same | exact |
| 2 | A | `ops.bin` is 38,571,666 bytes with SHA-256 `20c472f6…4583` | the same | exact |
| 3 | A | 10,197,450 operations, 1,743 classical bits | the same | exact |
| 4 | A | average executed Clifford 8,347,148.803 | the same | exact |
| 5 | A | seed 1586286089029 | recovered from the last 96 operations of the built file | exact |
| 6 | A | the generator emits 11,827,376 operations, reduced to 10,187,078 by the first post-pass | the same in my build log | exact |
| 7 | A | 760,292 Toffoli as written before the sampled cut, which removes 283 | I count 760,009 in the built file, which is 760,292 − 283 | exact |
| 8 | A | the cut is worth 273.5 executed Toffoli off 715,443.2, so 715,169.7 on a fresh seed | 715,169.78 ± 0.36 over 256 seeds | agrees |
| 9 | A | average executed Toffoli on 100 fresh seeds: 715,170.324 | 715,169.78 ± 0.36 | agrees |
| 10 | A | 24.66 ± 0.48 failing shots per seed (100 seeds) | 23.99 ± 0.31 (256 seeds) | agrees, 1.2 standard errors apart |
| 11 | A | 18.71 wrong-output shots per seed | 18.46 ± 0.27 | agrees |
| 12 | A | 14.42 batches with a phase error per seed | 14.01 ± 0.23 | agrees |
| 13 | A | no dirty helper qubits, and no passing seed among the 100 | none in 256 seeds, and no passing seed | agrees |
| 14 | B | score 875,884,800 = 1,225 × 715,008.417 | the same | exact |
| 15 | B | `ops.bin` SHA-256 `3b5aa408…3107` | the same | exact |
| 16 | B | average executed Toffoli on other seeds: 715,010 | 715,010.18 ± 0.48 over 128 seeds | exact |
| 17 | B | λ = 23.6 ± 0.8 by the note's batch formula (57 seeds) | 23.90 ± 0.45 by the same formula (128 seeds) | agrees |
| 18 | B | three settings lowered by one step remove 1,690 Toffoli as written | 760,299 in C's file against 758,608 in B's: 1,691 | exact (see note 1) |
| 19 | B | "executed Toffoli moves by roughly half of the static change" | executed fell 890.5 for 1,691 written: 0.53 | agrees |
| 20 | B | phase-only failures, "about 3.5 per nonce" | **7.15 ± 0.25** shots per seed fail with a correct output | **not reproduced** |
| 21 | B | those failures cluster on physical qubits 1223 and 1224 | 459 of 824 traced faults (56%) are on those two wires | agrees |
| 22 | C | score 876,983,625, `ops.bin` SHA-256 `462077ef…6e25` | the same | exact |
| 23 | C | λ = 22.4 by the batch formula, average Toffoli 715,900 (36 seeds, quoted in B's note) | λ = 20.77 ± 0.53, Toffoli 715,900.67 ± 0.63 (64 seeds) | Toffoli exact; λ borderline |

Notes:

1. The note counts the 1,690 before the post-optimizer runs and I count after it, in the files
   as shipped. The two agree to one gate.
2. Rows 6 and 7 partly check that the build is deterministic, since my build runs the author's
   code. The count of 760,009 in row 7 is independent: it comes from my own reader.
3. For row 23 the note gives no uncertainty. With 36 seeds its standard error is about 0.8, which
   puts the two figures about 1.7 standard errors apart.

## The one that did not reproduce

B's note says phase-only failures run at about 3.5 per seed. Counting shots that give the correct
output and still fail, I get 7.15 ± 0.25 over 128 seeds. The trace tool, which finds the
measurement behind each one, gives 7.23 over a separate count on 64 of those seeds. The note's
other figures for this circuit all hold, including the total failure rate, so the two numbers
probably count different things. The note does not define its unit, and I do not know what would
give 3.5.

The same trace confirms the note's other statement exactly: more than half of these faults sit on
wires 1223 and 1224, the two highest in that circuit. One measurement alone, at operation
3,557,129, accounts for 41 of the 824.

## Three things the re-measurement adds

- **The phase-only rate fell from B to A,** from 7.15 to 5.54 per seed, while the total failure
  rate stayed at 24. A's settings add one bit to the comparisons at about 55 of the walk's steps and
  spend failures elsewhere, which would explain it, but I have not tested that. The note for A
  does not mention the change in phase failures.
- **C leaves helper qubits dirty and its successors do not.** At C, 3.58 ± 0.23 shots per seed
  end with a helper qubit not returned to 0. At B and A the count is zero in 128 and 256 seeds.
  B differs from C in three settings only. I have not looked for the reason.
- **Executed Toffoli varies little from seed to seed:** a standard deviation of 5.0, 5.4 and 5.8
  at C, B and A. The notes say 5 to 6.

## Not checked

- **The seed searches.** Each note reports finding its passing seed with a fast filter on rented
  graphics cards. I verified the seed each one found and not the search that found it.
- **The filters' error rates,** such as "151 of 151 flagged shots were true failures".
- **The cost of A's sampled cut on fresh inputs** (0.516 changed shots per seed). Checking it needs
  the circuit rebuilt without the cut.
- **Proof claims,** such as 181 equivalences proved by a SAT solver in A's build.

## Method

Each circuit was built from its upstream commit with the stock `./benchmark.sh`, in its own
checkout. Builds took 5 to 14 minutes. Failure counts come from
[`tools/lam-shots`](../tools/lam-shots/lamshots.rs), which reseeds the built file and runs the
contest's own simulator. On each circuit's shipped seed it reports no failures and the official
Toffoli average to three decimals. Phase faults were traced with
[`tools/phase-trace`](../tools/phase-trace/phasetrace.rs), described in
[`phase-failures-1d3bf2b.md`](phase-failures-1d3bf2b.md), and written gates were counted with the
same tool (`PT_COUNT=1`). Seeds are 777001 upward in every case.

Data: [`data/lambda-1d3bf2b-256-nonces.tsv`](data/lambda-1d3bf2b-256-nonces.tsv),
[`data/lambda-50481ef5-128-nonces.tsv`](data/lambda-50481ef5-128-nonces.tsv),
[`data/lambda-104b3f2d-64-nonces.tsv`](data/lambda-104b3f2d-64-nonces.tsv),
[`data/phase-trace-50481ef5-64-nonces.tsv`](data/phase-trace-50481ef5-64-nonces.tsv).
