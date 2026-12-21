# Where the cost is, at upstream `1d3bf2b`

**Measured 2026-12-21** on the leaderboard circuit of 2026-12-16: 1,223 qubits × 715,176 average
executed Toffoli. The earlier breakdown in this repository
([`profiling-notes.md`](profiling-notes.md)) describes the July circuit, which has since been
replaced three times.

![Executed Toffoli gates by stage: the two inversions take 96%](img/cost-map-1d3bf2b.svg)

| stage | written | executed per shot | share of executed | executed / written |
|---|---|---|---|---|
| Inversion 1: walk forward, applying each step to a 256-bit value | 275,508 | 259,792 | 36.3% | 0.943 |
| Inversion 1: walk undone | 83,013 | 81,602 | 11.4% | 0.983 |
| Squaring | 27,451 | 27,158 | 3.8% | 0.990 |
| Inversion 2: walk forward | 83,199 | 83,161 | 11.6% | 1.000 |
| Inversion 2: walk undone, applying each step to a 256-bit value | 289,539 | 261,850 | 36.6% | 0.905 |
| Coordinate arithmetic (three places) | 1,646 | 1,613 | 0.2% | 0.981 |
| **total** | 760,356 | 715,176 | 100% | 0.941 |

## What it says

- **96% of the cost is the two modular inversions.** In July the figure was about 95%, on a
  circuit of 1,288,101 Toffoli. Five months and three new constructions made the whole circuit 44%
  cheaper and left the proportions where they were. Every large gain in that time was a better
  way to do the inversion.
- **73% is two passes.** Each inversion walks through about 125 steps of a greatest-common-divisor
  computation and has to apply every step to a 256-bit value once. Those two passes cost 521,642
  Toffoli. Walking the same steps without the 256-bit value, which happens twice more, costs
  164,763, or 23%.
- **Everything else is 4%.** The squaring is 3.8% and the coordinate additions and subtractions
  are 0.2%. Removing the squaring entirely would lower the score by less than half of what the
  Leapfrog change did in one submission.
- **Written and executed differ by stage.** Across the circuit 94.1% of the written gates run on an
  average shot, but the ratio runs from 1.000 (inversion 2, walk forward) to 0.905 (inversion 2,
  walk undone). In bins of 1,000 written gates the lowest ratio is 0.74. A written gate saved in
  one stage is not worth the same as one saved in another, which is lesson 7 in
  [`lessons.md`](lessons.md).

## Method

- **Executed gates.** [`tools/phase-trace`](../tools/phase-trace/phasetrace.rs) with
  `PT_PROFILE=1` simulates the 9,024 official shots and sums the executed Toffoli in bins of 1,000
  written Toffoli. Its total is 715,175.6 per shot, the official figure. The bins are in
  [`data/toffoli-profile-1d3bf2b.tsv`](data/toffoli-profile-1d3bf2b.tsv).
- **Stages.** The generator prints the number of Toffoli it writes in each named phase. I grouped
  its 22 phases into the six rows above. The stage descriptions are my reading of the phase names
  (`lf-fwd-fused`, `lf-rev-rails` and so on) and of the solvers' notes.
- **One approximation.** The generator's counts are taken before its clean-up passes, which remove
  347 of the 760,356 written gates. I placed the stage boundaries in the final circuit in
  proportion, so a boundary can be off by a few hundred gates, under 0.1% of the total.

[`tools/cost-map/costmap.py`](../tools/cost-map/costmap.py) rebuilds the table and the chart from
the data file.
