# Docs index

**Start here**

1. [`lessons.md`](lessons.md): nine lessons on optimizing a circuit, most important first, each
   with its evidence.
2. [`../toy/`](../toy/README.md): a circuit small enough to check on every input, where five of
   the lessons can be run in 90 seconds.
3. [`run-it-yourself.md`](run-it-yourself.md): reproduce the score and the failure rate on one
   computer.

The top-level [README](../README.md) has the summary. Project write-up:
[amissah.net](https://amissah.net).

> **Every document names the commit it measured, and none is rewritten to look current.** The
> contest circuit has been replaced four times since this work began: trailmix/dialog (July),
> ping-pong division (2026-08-23), Skywalk (2026-09-29), Leapfrog (2026-10-07), and a rewrite of
> the Leapfrog generator (2026-12-06). The score metric throughout is average executed Toffoli ×
> peak qubits.

## Findings

Nothing here has moved or been renamed. This is a map over the same paths.

**The current circuit** (Leapfrog, upstream `1d3bf2b`, score 874,660,248):

| | |
|---|---|
| [`frontier-2026-12-17.md`](frontier-2026-12-17.md) | **the field from August to December.** Three construction changes, 68 promotion notes read, where the 24% came from, how λ went from a cap of 19.5 to about 24.7, and fourteen things the improvements have in common |
| [`cost-map-1d3bf2b.md`](cost-map-1d3bf2b.md) | **where the cost is.** 96% of the executed Toffoli are in the two modular inversions and 73% in two passes of them; written and executed gates differ by stage, from 0.905 to 1.000 |
| [`phase-failures-1d3bf2b.md`](phase-failures-1d3bf2b.md) | **the phase failures, traced.** Each of the 5.6 phase-only failures per seed at `1d3bf2b` comes from one measurement at a truncated comparison; 5.0 more shots per seed pass only on a coin; two sites of about 2,500 are sixty times worse than the rest |
| [`replication-2026-12-21.md`](replication-2026-12-21.md) | **the solvers' numbers, re-measured.** 23 figures from the notes of the last three record circuits: 21 hold, one is borderline, one (the phase-only rate at `50481ef`) comes out twice what its note says |
| [`forecast-2026-12-21.md`](forecast-2026-12-21.md) | **a dated forecast** of the final score, written ten days before the close, to be graded afterward |

**Earlier circuits** (ping-pong, August to September; trailmix/dialog, July to August):

| | |
|---|---|
| [`pingpong-2026-08-23.md`](pingpong-2026-08-23.md) | **the circuit that shipped from August to September.** The ping-pong construction, the classical pre-filter built to measure it, the corrected search arithmetic, and two retractions |
| [`CONCLUSION.md`](CONCLUSION.md) | the campaign verdict, with its wrong verdicts marked in place and a [lever verdict audit](CONCLUSION.md#lever-verdict-audit) of what refuted each |
| [`lambda-6909d15.md`](lambda-6909d15.md) | **λ on the July circuit.** λ_total = 20.560 on head `6909d15`, and unchanged from `801dd20` across eight accepted submissions |
| [`syntactic-certification-is-exhausted.md`](syntactic-certification-is-exhausted.md) | the consolidated negative: three ways to certify a dead gate, all closed, each with a passing control |
| [`upstream-search-economics.md`](upstream-search-economics.md) | how the leader lands a submission every 0.88 days, and why λ is absent from its selection function |
| [`gate-hotness-census.md`](gate-hotness-census.md) | the per-gate charge census the certification work is built on |

**Working notes**: instrument builds, per-component analyses, out-of-date measurements, and
literature. Accurate for the head each names; any specific number needs to be checked against
current source.
Grouped by kind under [Current](#current-2026-08-03--08-04), [Superseded
baseline](#superseded-baseline-2026-08-02), [Frontier & literature
research](#frontier--literature-research), [Per-component
analyses](#per-component-analyses) and [Reference](#reference), below.

> **Provenance.** Everything under "Frontier & literature research" and "Per-component analyses"
> was written 2026-07-11 against commit `422f21d`. The fork was rebased onto upstream `8af8a6f`
> on 2026-08-02, 25 accepted submissions later, and the circuit changed materially (`ITERS`
> 258 → 261, `SCHED_J2` rewritten, a new occupancy tripwire, peak 1152 → 1154). Those documents
> are accurate for the circuit they describe and are kept as a record, and any specific number in
> them needs to be checked against current source. The 2026-08-03 / 08-04 documents are current;
> the 2026-08-02 group is priced against the older `801dd20` head.

## Current (2026-08-03 / 08-04)
- [`lambda-6909d15.md`](lambda-6909d15.md), **the current λ figure**: λ_total = **20.560** (95% CI
  18.007–23.016) on head `6909d15` over 199 nonces, ~8.5e8 trials/seed, ~529 wall-years at the
  measured 183 trials/hour. Bootstrapped against `801dd20`'s 20.04 the difference is +0.525 (95% CI
  −2.626 to +3.632), so **λ did not move** across eight accepted score-lowering submissions. This
  document, not [`lambda-measurement.md`](lambda-measurement.md), carries the current figure.
- [`syntactic-certification-is-exhausted.md`](syntactic-certification-is-exhausted.md), **the
  consolidated negative**: cooling, census sampling and affine relations over GF(2) all fail to
  certify any of the 46,134 never-firing gates, each with a passing control. All three reason about
  the *form* of a value, and a circuit computing modular inversion has no exploitable form. Also
  identifies the mechanism behind the census miner's 25%/43% over-observation gap.
- [`stream-agnostic-certification.md`](stream-agnostic-certification.md), can any of the 46,134
  never-firing gates be certified dead independent of the draw? **No**: zero gates have a provably
  constant control, because `build()`'s own CONSTPROP already harvested that class. Their
  non-firing is a data invariant, which is also why the census miner over-observes. Names the
  affine-relation analysis as the next rung.
- [`fire-vs-charge-cross-census.md`](fire-vs-charge-cross-census.md), 76.70% of the score is
  charge on gates that do nothing that shot, and it is unreachable, because fire depends on
  quantum controls and conditions are classical bits independent of them.
- [`gate-hotness-census.md`](gate-hotness-census.md), the per-gate charge census: zero cold
  gates, two spikes at 1.0 and a fair-coin 0.5, and charge so evenly spread that the top 100 gates
  of 1.34 M carry 0.008% of it.
- [`rebase-2026-08-03-upstream-ed4b529.md`](rebase-2026-08-03-upstream-ed4b529.md), **read this
  first, because it moves the baseline.** Upstream accepted `ed4b529`; the new head measures
  **1,486,468,554**, not the `1,487,599,474` its own `mod.rs` comment claims. Rebased with zero
  conflicts and my two source changes re-gated as exact identities. Also: "risk-3.0" is a
  provenance nickname and not a phase-risk budget, and what the 45-minute Blacksmith CI workflow
  requires of a submission. **Every λ and score figure below is priced against the older
  1,487,590,242 head.**

## Superseded baseline (2026-08-02)
- [`lambda-measurement.md`](lambda-measurement.md), λ_total = 20.04 measured on `801dd20` over 199
  nonces: the third axis that is not in the score but decides what can ship, why a clean seed costs
  ~5e8 trials **on that head** (~8.5e8 on the current one), and the λ targets that would make a
  grind feasible. Replaced as a *figure* by [`lambda-6909d15.md`](lambda-6909d15.md); still the
  reference for **method, traps and the estimator's directional caveat**.
- [`lambda-levers.md`](lambda-levers.md), **what each λ source is worth and what it costs
  on the score axis**, measured on `801dd20` at n=400 per arm. `TLM_SCHED_J2_DELTA=2` takes λ_total
  from 20.04 to 8.111 for 1.27% of score, so a clean seed goes from 279 years to 16 hours. Also:
  `ITERS` is spent, the `ITERS ≡ 0 mod 3` rule does not exist, and the deep strip is not zero-error.
- [`deep-strip-remine.md`](deep-strip-remine.md), **re-mining the deep strip against a delta-2
  stream**: recovers 0.897% of score and all of the shipped strip's 0.682 λ, harness-verified at
  0 stale keys, with held-out shards putting the residual error at ≈0.08 λ. Also closes delta 0,
  and rules the harness-order hypothesis out on cost (~40 TB of SHAKE output).
- [`census-miner-validation.md`](census-miner-validation.md), the census miner **fails its
  known-answer test** and the miner is the thing that is wrong: the keying machinery replays the
  tripwire exactly, so the gap is observation, not indexing. The upstream half of the
  over-observation result later consolidated into
  [`syntactic-certification-is-exhausted.md`](syntactic-certification-is-exhausted.md).
- [`census-stream-provenance.md`](census-stream-provenance.md), **the census stream identified as
  commit `d9ef3e9`**, and the stream difference ruled out as the cause of the re-miner's failure:
  head differs by 978 CCX in three attributable edits, which explains all 251 stale keys, none of
  which were recoverable, and none of the ~3,165 dead / ~1,727 downgrade keys the miner misses.
  Also the monotonic-append lead pointing at a non-sampling certification layer.
- [`upstream-search-economics.md`](upstream-search-economics.md), how upstream lands a submission
  every 0.88 days: the DGM controller, its 512/2,048/8,192/9,024 shot ladder, why λ is absent from
  its selection function, and what a screen can and cannot tell you.
- [`data/`](data/), raw per-trial measurements, with the integrity checks that make them citable.
- [`../tools/nonce-screen/`](../tools/nonce-screen/), the fast nonce screen, **built and gated**:
  it reproduces the full harness's per-nonce classical mismatch count on 199/199 nonces exactly.
  Classical channel only, so a hit is a candidate and never a seed.
- [`../tools/lam-screen/`](../tools/lam-screen/), the same screen with a fixed-base scalar
  multiplier and a wide-lane simulator, **14.2× the harness** and re-gated 199/199 at two lane
  widths. This is the instrument the λ-lever measurements were taken with.

## Frontier & literature research
- [`quantum-inversion-frontier-research.md`](quantum-inversion-frontier-research.md), multi-source,
  independently-checked survey of reversible modular-inversion circuits and quantum-ECDLP resource
  estimates, plus a direct mining of Schrottenloher 2026's disclosed circuit. Records the published
  figures and their scopes (per-windowed-addition and full-attack figures for Schrottenloher;
  resource estimates with withheld circuits for Google/Babbush), which are not directly comparable to
  one bare affine point addition.

## Per-component analyses
- [`profiling-notes.md`](profiling-notes.md), where the Toffolis go (per-phase breakdown; ~95% is
  two modular inversions).
- [`gcd-engine-study.md`](gcd-engine-study.md), the binary-GCD inversion engine: inner loop,
  reversibility structure, self-tests, schedule tables, and optimization candidates.
- [`schedule-widths.md`](schedule-widths.md), the per-iteration register-width schedules
  (`SCHED_J2`, `GAP_J2`) and what they control.
- [`apply-swap-analysis.md`](apply-swap-analysis.md), why the apply-swap cannot be truncated (the
  swapped register is a full-width accumulator).
- [`dead-gate-analysis.md`](dead-gate-analysis.md), the structural-dead-gate skip tables: safety
  model, saturation, and the CONSTPROP relationship.
- [`constprop-bitgrowth-feasibility.md`](constprop-bitgrowth-feasibility.md), feasibility of teaching
  CONSTPROP a GCD bit-growth invariant (≈0 net after existing coverage).
- [`squaring-analysis.md`](squaring-analysis.md), the modular squaring: Karatsuba + symmetry + NAF
  reduction, the compute/uncompute round-trip, and a measured F-fold regression.

## Reference
- [`submission-process.md`](submission-process.md), how submission to the ecdsa.fail platform works
  (CLI, auth, artifact), from the repo's own files.
