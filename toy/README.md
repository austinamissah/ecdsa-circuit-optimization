# A toy contest you can check completely

The real contest circuit has 1,223 wires and more inputs than can ever be tried, so every claim
about it rests on samples. This directory has a circuit small enough to try on **every** input: a
reversible multiplier for numbers below 251, built from the same three gates and scored the same
way. On it, five of the [nine lessons](../docs/lessons.md) stop being things to take on trust and
become things to run.

```bash
python3 toy/experiments.py     # about 90 seconds, Python 3.10 or later, nothing to install
```

The output is in [`results.md`](results.md). The random seeds are fixed, so a rerun prints the same
numbers.

## The task

Given `x` and `y` below the prime 251, compute `x*y mod 251` into a fresh register. `x` and `y`
must come out unchanged and every helper wire must be back at 0. The gates allowed are X, CX and
CCX (Toffoli). **Score = Toffoli gates × wires**, lower is better.

As in the contest, the test is 256 inputs drawn from a hash of the circuit and a seed. The circuit
cannot be tuned to its test, but a different seed gives a different test.

The circuit is in [`toymul.py`](toymul.py): double-and-add over the 8 bits of `y`, with a modular
doubling and a modular addition per step. There are 251 × 251 = 63,001 possible inputs, and one
pass over the gate list simulates all of them at once in a quarter of a second.

## What it shows

### Changing the algorithm beats tuning it (lesson 1), and wires have a price (lesson 2)

| circuit | Toffoli | wires | score | change |
|---|---|---|---|---|
| textbook adder | 1,632 | 63 | 102,816 | |
| a better adder (Cuccaro) | 956 | 54 | 51,624 | −49.8% |
| cancel neighboring identical gates | 880 | 54 | 47,520 | −7.9% |
| share one helper register | 1,008 | 45 | 45,360 | −4.5% |
| delete the gates proven never to fire | 918 | 45 | 41,310 | −8.9% |

Every row is correct on all 63,001 inputs. One change of algorithm, swapping the adder, is worth
more than the three kinds of tuning put together.

The fourth row makes the circuit **128 Toffoli bigger** and still improves the score. The price
rule from lesson 2 predicts it: one wire is worth 880 / 54 = 16.3 Toffoli, the change removes 9
wires worth 147, and it costs 128.

### "Never seen" is not "never happens" (lesson 4)

Of the circuit's 1,008 Toffoli gates, exactly 90 never fire on any input. That can be proved here,
by trying every input. A sample cannot tell those 90 from gates that merely fire rarely:

| inputs sampled | gates that never fired | truly dead | failures per 256 shots after deleting them |
|---|---|---|---|
| 32 | 171.9 | 90 | 62.43 |
| 64 | 136.7 | 90 | 33.77 |
| 128 | 117.0 | 90 | 18.42 |
| 256 | 99.1 | 90 | 6.66 |
| 512 | 92.0 | 90 | 1.40 |
| 1,024 | 90.1 | 90 | 0.04 |
| 4,096 | 90.0 | 90 | 0.00 |

After 256 samples, nine gates on average look dead and are not. Deleting them makes the circuit
fail 6.66 of every 256 test inputs, which means it passes about one seed in 800. The count of
never-fired gates keeps falling as the sample grows, the same pattern the contest's solvers
reported at a scale where the true number cannot be known.

### Error is a budget, and where it is spent matters (lesson 3)

Each of the 8 steps ends with a comparison that can be made to look at fewer bits. That saves 2
Toffoli per bit and makes some inputs fail. Saving the same number of gates two ways:

| Toffoli saved | same width at every step | width chosen per step |
|---|---|---|
| 16 | 1.82 failures per 256 shots | 0.00 |
| 32 | 4.96 | 1.70 |
| 48 | 9.87 | 5.04 |
| 64 | 21.75 | 12.78 |

The first 16 Toffoli are free if they are all taken from the first step, where the comparison
turns out to do nothing, and cost 1.82 failures if spread evenly. At every budget, choosing per
step cuts the failures by 40% or more. This is the contest's per-step width tables in miniature.

### A failing shot multiplies the search by e (lesson 3)

A circuit that fails λ of its 256 test inputs on average should need about e^λ seeds before one
passes. Measured by actually searching, 300 times per circuit:

| λ, exact | e^λ | seeds expected, exact | seeds needed, measured |
|---|---|---|---|
| 0.00 | 1.0 | 1.0 | 1.0 |
| 1.82 | 6.1 | 6.2 | 6.3 |
| 4.96 | 142.2 | 149.3 | 137.2 |
| 5.04 | 154.3 | 162.2 | 152.8 |

The same law, at λ = 24, is what puts the real search at 26 billion seeds.

### Paired comparison (lesson 5)

Two circuits that differ by one bit of one comparison, with a true difference of 0.504 failures
per 256 shots. Each estimate uses 40 tests per circuit:

| comparison | spread of the estimate |
|---|---|
| the two circuits on different inputs | ±0.280 |
| the two circuits on the same inputs | ±0.102 |

The paired estimate is 2.7 times tighter. An unpaired test would need about 8 times as many inputs
to match it. The gain grows as the difference being measured shrinks, because the failures the two
circuits share cancel out of a paired test and not out of an unpaired one.

## What it does not show

The toy has no measurements, so it has nothing to say about lesson 7 (gates written against gates
executed) or about phase errors. It is 20,000 times smaller than the contest circuit in score, and
its rare gates fire about once in a few hundred inputs, where the contest's fire once in hundreds
of thousands. It shows that the effects exist and how they behave. It does not predict their size
in the real circuit.

## Files

- [`toymul.py`](toymul.py): the circuit builder, two adders, the all-inputs simulator, and the
  hash-derived test.
- [`experiments.py`](experiments.py): the five experiments.
- [`results.md`](results.md): the output of the last run.
