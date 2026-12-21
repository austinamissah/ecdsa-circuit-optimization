# Nine lessons on optimizing a quantum circuit

These come from five months of one open contest: build the cheapest reversible circuit that adds
two points on the secp256k1 elliptic curve. The score is **qubits × Toffoli gates**, lower is
better. Between July and December 2026 it fell from about 1.52 billion to 874,660,248, through
more than two hundred accepted submissions, each published with its source and a note on how it
was made.

I contributed measurements, not score. Some of the lessons below I learned by being wrong in
public, and those are marked. The others I took from reading how the people who moved the score
did it. They are ordered by how much each one mattered.

Lessons 1 to 5 can be run and checked exactly on a small circuit in
[`toy/`](../toy/README.md), in about 90 seconds.

| | lesson | the evidence in one line |
|---|---|---|
| 1 | [Change the algorithm before tuning it](#1-change-the-algorithm-before-tuning-it) | 12 of 68 submissions produced 75% of the gain |
| 2 | [Give every resource a price in one currency](#2-give-every-resource-a-price-in-one-currency) | one qubit = 585 Toffoli, and decisions follow from that |
| 3 | [Treat error as a budget](#3-treat-error-as-a-budget-and-spend-it-where-it-pays-most) | removing errors first, then re-spending them, won on both axes |
| 4 | ["Never seen" is not "never happens"](#4-never-seen-is-not-never-happens) | gates silent on 577,536 inputs still broke fresh ones |
| 5 | [Compare on identical inputs, judge on unseen ones](#5-compare-on-identical-inputs-judge-on-unseen-ones) | paired tests are roughly 25 times sharper |
| 6 | [A negative result covers only what was tried](#6-a-negative-result-covers-only-what-was-tried) | I ruled out a component 20 minutes before someone improved it |
| 7 | [Optimize what is scored, not what is easy to count](#7-optimize-what-is-scored-not-what-is-easy-to-count) | 7,145 gates removed made the score worse |
| 8 | [When nothing changes, check the experiment](#8-when-nothing-changes-check-the-experiment-first) | a build script silently discarded my settings |
| 9 | [Read what others publish, especially their failures](#9-read-what-others-publish-especially-their-failures) | one setting was stuck at 37 because nobody had tried below 33 |

## Four terms

- **Toffoli gate.** The expensive gate in a fault-tolerant quantum computer. Counting them is the
  standard measure of how long a circuit runs.
- **Qubits.** The peak number of wires in use at once. This is the measure of how large a machine
  the circuit needs.
- **Shot.** One run of the circuit on one random input. The contest checks 9,024 shots and every
  one of them has to pass.
- **λ (lambda).** The average number of those 9,024 shots a circuit gets wrong. The inputs are
  derived from a hash of the circuit itself, so a solver cannot pick them, but can append a
  harmless "seed" to the circuit to get a different set. A circuit with λ = 0 always passes. One
  with λ = 20 passes about once in e^20 seeds, roughly once in 500 million.

## 1. Change the algorithm before tuning it

The large gains came from changing what the circuit computes. Tuning what it already computed
produced many submissions and little score.

![Best score from July to December 2026: long flat stretches broken by two steep drops, each a new division algorithm](img/score-over-time.svg)

*The best accepted score after each of 329 submissions since July 1. The two steepest drops are new
division algorithms. The long flat stretches between them are mostly tuning. Data:
[`data/promoted-scores.tsv`](data/promoted-scores.tsv), drawn by
[`tools/score-chart/chart.py`](../tools/score-chart/chart.py).*

- Of the 40.5 million points gained after late October, **12 submissions out of 68 produced three
  quarters**. Four of them, by one solver, changed how the circuit's main loop encodes its
  decisions and produced 52%.
- Earlier, a single submission that replaced the division algorithm (about 390 steps became 139
  steps of five decisions each) took **9.74%** off the score at once.
- At the other end, 15 submissions changed nothing but the seed. Together they moved the score by
  0.25% of the total gain.

A structural change often looks worse at first. The biggest one of November used ten more qubits
than the circuit it replaced and threw away about 100 hand-tuned tables worth 3,650 Toffoli. It
still won by 1.38%, and its author recovered the ten qubits the next day.

Tuning also decays. Most small savings were stored as lists of edits at exact positions in the
circuit, and any change upstream shifts the positions. When such lists were carried to a new
version, the surviving fraction was 176 of 340, then 27 of 340, then 12 of 151.

*How to use it:* before tuning, find where the cost is. Here 96% sits in two modular
inversions ([`cost-map-1d3bf2b.md`](cost-map-1d3bf2b.md)), so that loop is the only place a new
idea can pay much.

*On the toy circuit:* swapping the adder cuts the score 49.8%, and three kinds of tuning together
cut about 20% ([`toy/`](../toy/README.md)).

## 2. Give every resource a price in one currency

The score is a product, so its two factors can be converted into each other. At 1,223 qubits and
715,176 Toffoli, removing one qubit saves 715,176 points and removing one Toffoli saves 1,223.
So **one qubit is worth 715,176 / 1,223 ≈ 585 Toffoli.** A change that frees a qubit for less than
that is a win. One that costs more is a loss.

The solvers worked exactly this way. Over three days the qubit count went 1,229, 1,228, 1,227,
1,228, 1,226, 1,227. The steps upward were not mistakes: holding 1,226 cost 669 Toffoli, more than
the qubit was worth, so the next solver gave it back.

They priced errors the same way, in Toffoli saved per extra failing shot, and published the rates:
more than 1,000 for one technique, 776 for another, 408 for a third. A technique was used when its
rate beat the going one.

This is the method I missed. I had asked, of each idea, "is this possible on my hardware?" The
useful question was "what does one unit of this cost, and what does it buy?"

*On the toy circuit:* one change adds 128 Toffoli and still improves the score, because it frees
9 wires worth 16.3 Toffoli each.

## 3. Treat error as a budget, and spend it where it pays most

Every shortcut in this circuit (a narrower register, a skipped check, a deleted gate) saves gates
and makes a few more shots fail. Since a submission needs a seed on which all 9,024 pass, each
extra failing shot multiplies the search for that seed by e, about 2.7. Error is therefore a
budget, and the question is where to spend it.

- **Spending it well beats spending more.** One November submission began by *removing* 324
  approximations it had inherited, which cost about 900 Toffoli and cut failures from about 23 to
  about 19. It then added new approximations only where each failing shot bought 750 to 870
  Toffoli, and refused offers at 300 to 550. It finished with a better score *and* about three
  fewer failing shots than the circuit it replaced.
- **A small amount of score can buy a great deal of reliability.** On the July circuit I measured
  one setting that raised the score by 1.27% and lowered λ from 20.04 to 8.11. That changes the
  expected search on my workstation from 279 years to 16 hours
  ([`lambda-levers.md`](lambda-levers.md)).
- **The best changes cost nothing on either side.** Two structural improvements in that same
  November submission each reduced Toffoli and failures together. Only changes to the arithmetic
  did this; every trim paid for its gates with errors.

My measurement at the current head is λ = 23.99 (256 seeds, 95% interval 23.39 to 24.59), so a
passing seed turns up about once in 26 billion.

*On the toy circuit:* the e^λ law holds to within sampling error over 300 real searches, and
saving the same gates step by step instead of uniformly cuts the failures by 40% or more.

## 4. "Never seen" is not "never happens"

A natural trick is to run the circuit on many inputs, find the gates that never fire, and delete
them. In this circuit those gates are not dead. They are rare.

- 340 gates that never fired on 577,536 inputs were deleted. On fresh inputs they added 2.1
  failing shots per run, and 448 of the 449 new failures were traced to them.
- A count of never-fired gates fell from 7,789 on one seed to 928 on forty, shrinking roughly in
  proportion to the sample. There is no fixed set of dead gates underneath; watching longer keeps
  finding more that fire.
- One 40-seed selection looked free on the data it was chosen from and raised failures from 21.7
  to 34.5 on new data.
- My own count on an October version: 388 of 405 candidates that agreed on 32,768 shots failed on
  fresh ones.

I had spent August trying to *prove* gates dead, and concluded correctly that the cheap proofs do
not exist ([`syntactic-certification-is-exhausted.md`](syntactic-certification-is-exhausted.md)).
The solvers stopped trying to prove it. They accepted that a deleted gate is a small error, and
measured the price on data the selection had never seen.

What made deletion pay was a better ranking. Ranked by how often a gate fires, one list
bought 140 Toffoli for about one failing shot. Ranked by how often a gate changes a run **that
would otherwise have passed**, a list bought 258 Toffoli while failures went slightly down. A gate
that only fires on runs already failing for another reason costs nothing to remove.

*On the toy circuit:* exactly 90 gates are dead, provably. After 256 samples, 99 look dead, and
deleting all 99 makes the circuit fail 6.7 of every 256 test inputs.

## 5. Compare on identical inputs, judge on unseen ones

Two rules of measurement separated the results that held up from the ones their authors retracted.

**Pair the comparison.** Run the old and new circuit on the same inputs and the same random
measurement outcomes, and look only at the shots where they differ. That resolves a difference of
0.044 ± 0.011 failing shots. Two independent 200-seed samples have an uncertainty of about 0.3 and
cannot see it. Shared noise cancels in a paired test and adds in an unpaired one.

**Never price a choice on the data that made it.** Solvers used three separate sets: one to find
candidates, one to rank them, one to price the result, with the third never used for choosing.
Without that, estimates ran high every time: one predicted saving of 368 delivered 212, and models
overpredicted gains by 1.5 to 2 times.

My own worst error belongs here. I estimated λ from eight seeds, put the estimate through e^λ, and
published a search time of 25 to 37 days. Sixty seeds gave about 107 hours. The arithmetic was
right. A small sample pushed through an exponential was wrong by a factor of six to eight, and in
the direction that abandons a workable plan. Checking took two minutes of computing.

*On the toy circuit:* a paired comparison is 2.7 times tighter than an unpaired one on the same
number of inputs.

## 6. A negative result covers only what was tried

I have been wrong this way more than once, and each case is on the record.

- In July I listed eleven possible improvements, found each blocked, and wrote that the circuit
  could not be improved without a rewrite. In the next three weeks **25 improvements were
  accepted**, none of them a rewrite. Four of my eleven verdicts were wrong
  ([`CONCLUSION.md`](CONCLUSION.md#lever-verdict-audit)). In the clearest of the four the
  measurement was correct and the conclusion was not: I measured the qubit peak and called it a
  hard limit, when it was following a configuration cap.
- In August I priced one algorithm for the squaring step (Toom-3), found it capped near 1.3%
  because it needs reversible divisions, and wrote that *the squaring step* was bounded. **Twenty
  minutes later** a submission took 2,650 Toffoli out of it with a different algorithm (a second
  level of Karatsuba), which needs only additions. The reason I had rejected Toom-3 was the reason
  to try Karatsuba.

The pattern is the same each time: a true statement about one method, written down as a statement
about the whole problem. The honest form of a negative result names what was tried, on which
version, and what would change the answer.

## 7. Optimize what is scored, not what is easy to count

The contest scores Toffoli gates **executed**, averaged over the shots. Circuits here contain
gates that run only when an earlier measurement comes out a certain way, so the number of gates
written in the circuit and the number executed are different quantities, and they can move in
opposite directions.

- One setting removed 7,145 Toffoli from the circuit as written and **added 1,358** to the
  executed average.
- One submission **added 417** gates as written and removed 748 executed, by measuring helper
  qubits away and repairing them only on the outcome that needs it.
- A solver who tracked both found the executed count moves by about half of the written change.
  I re-measured that case and got 0.53 ([`replication-2026-12-21.md`](replication-2026-12-21.md)).
- In the current circuit the share of written gates that actually run varies by stage, from
  90.5% to 100% ([`cost-map-1d3bf2b.md`](cost-map-1d3bf2b.md)).

The written count is easy to read off a file. The executed count needs a simulation. Every solver
who optimized the easy number was eventually corrected by the real one.

## 8. When nothing changes, check the experiment first

A result of "no effect" has two explanations: the idea does nothing, or the experiment did not run
the idea.

- A whole series of my trials returned the same result. The contest's build script runs under `sudo`,
  which silently removes environment variables, including the ones carrying my settings. Every
  trial had measured the default. It looked exactly like "my change had no effect". The rule that
  caught it, taken from another solver's notes: *a null result counts only if the output file
  changed.* I reported it upstream
  ([issue #23](https://github.com/Layr-Labs/ecdsafail-challenge/issues/23)), and by November the
  solvers' notes list a clean-environment build as a routine check.
- One team inherited a fast filter for rejecting bad seeds and did not re-test it after the
  circuit changed. It had started rejecting about 80% of the *good* seeds. They searched
  2,086,000,000 candidates and found nothing.
- "No effect" can also be the lead. Three reductions in qubit count began with the observation
  that asking for one fewer qubit still produced the same circuit. Each time, one specific wire
  was holding the peak up, and finding it was the improvement. I had recorded the same symptom in
  August and moved on.

The working habits: test every instrument on a case with a known answer, break something on
purpose and confirm the test notices, and confirm the output changed before reading the result.

## 9. Read what others publish, especially their failures

The cheapest improvements of the autumn were already written down.

- One setting stood at 37 because the scan that chose it had covered 33 to 45. The best value
  turned out to be 2.
- A feature had been switched off by an unrelated guard and nobody had noticed.
- One submission was the previous author's list of "measured but rejected" options, taken at a
  slightly looser price.
- One author's note named its own bottleneck and an untested fix. A different solver shipped that
  fix within hours.

The solvers' notes list what failed, with numbers, and often end with leads for the next person.
That is why the leads were taken so quickly. Reading four lines of someone's accepted change
taught me more than a day of my own speculation.

## What I checked and what I could not

**Checked on my own workstation.** At each version I stopped at, I rebuilt the circuit and
reproduced the published score exactly: at the current head, 874,660,248 with 9,024 of 9,024 shots
passing. I measured λ on six versions of the circuit, most recently 23.99 on 256
seeds, with the tool, its two control tests and the per-seed data in this repository
([`frontier-2026-12-17.md`](frontier-2026-12-17.md#λ-and-the-cap)). I also traced each phase
failure at the current head to the measurement that causes it
([`phase-failures-1d3bf2b.md`](phase-failures-1d3bf2b.md)). Every example above that
describes my own work is from those measurements. The score and the latest λ figure can be
repeated from [`run-it-yourself.md`](run-it-yourself.md).

**Checked for the last three records.** I rebuilt the three most recent record circuits and
re-measured 23 figures from their authors' notes; 21 hold
([`replication-2026-12-21.md`](replication-2026-12-21.md)).

**Not checked.** The other gate savings and error rates attributed to solvers are theirs, taken
from their published notes and the source they shipped. I have read that source and built it, but
I have not re-run their experiments or their seed searches, because those need hardware I do not
have. At λ = 24 a passing seed takes about 26 billion tries; the solvers rent graphics cards that
test 100,000 or more a second, and my CPU filter in August managed 136, which would be about six
years. Where I report someone else's number, the submission it came from is in
[`frontier-2026-12-17.md`](frontier-2026-12-17.md), which also holds the full table of what
changed and when.
