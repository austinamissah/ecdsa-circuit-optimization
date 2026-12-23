# Tools

Each tool was written to take one measurement and is checked against the contest's own evaluator
before its numbers are used. The Rust tools are single files: copy one into `src/bin/`, build it
with `cargo build --release --bin <name>`, and remove the copy afterward. None is part of the
contest submission.

## For the current circuit (upstream `1d3bf2b`)

| tool | what it does | checked against |
|---|---|---|
| [`lam-shots/`](lam-shots/lamshots.rs) | counts failing shots for any seed by reseeding a built `ops.bin`, with no rebuild | zero failures and the official Toffoli average on the shipped seed; same counts as the stock evaluator on a failing seed |
| [`phase-trace/`](phase-trace/phasetrace.rs) | finds the measurement behind each phase failure; also counts written gates and profiles executed gates along the circuit | same failure counts as `lam-shots` on 129 seeds; no phase with all outcomes 0; profile total equals the official average |
| [`cost-map/`](cost-map/costmap.py) | turns the executed-gate profile into the stage table and chart | total equals the official average |
| [`score-chart/`](score-chart/chart.py) | draws the score-over-time chart from the list of promoted submissions | regenerates the committed image unchanged |

The toy circuit, which needs none of the above, is in [`../toy/`](../toy/README.md).

## For earlier circuits

These read parts of the generator that have since been rewritten or deleted. They are kept as the
record of what they measured, and none runs against the current head.

| tool | circuit | what it did |
|---|---|---|
| [`stream-alloc/`](stream-alloc/) | Leapfrog at `0c3a075`, October 2026 | reads a finished `ops.bin`: which wires sit idle, which Toffoli gates repeat an earlier product, and a plan for holding those products on idle wires; includes two unbuilt drafts and has no README; not tried on the current head |
| [`lf-screen/`](lf-screen/README.md) | Leapfrog, October 2026 | classical model of the two walks, to reject a failing seed in milliseconds |
| [`pp-screen/`](pp-screen/README.md) | ping-pong, August 2026 | the same idea for the ping-pong division |
| [`lam-screen/`](lam-screen/README.md) | trailmix/dialog, August 2026 | a faster failure counter, 14 times the harness |
| [`nonce-screen/`](nonce-screen/README.md) | trailmix/dialog, August 2026 | the first seed screen, matching the harness on 199 of 199 seeds |
| [`census/`](census/README.md) | trailmix/dialog, July to August 2026 | per-gate firing counts, a re-mine of the dead-gate tables, and the gate-certification attempts |
| [`sat/`](sat/README.md) | trailmix/dialog, August 2026 | a symmetry-reduced SAT attack on an open synthesis problem from the upstream notes |
