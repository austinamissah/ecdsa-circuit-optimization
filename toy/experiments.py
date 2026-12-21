#!/usr/bin/env python3
"""Five experiments on the toy circuit. Each one checks a lesson from docs/lessons.md against
all 63,001 inputs, which is something the real contest circuit does not allow.

Usage: python3 toy/experiments.py        (about a minute, no dependencies, fixed random seeds)
"""

import math
import random
import statistics
import time

from toymul import CCX, all_inputs, build, draw, failures, fingerprint, peephole, run

N_BITS, P, SHOTS = 8, 251, 256
INPUTS = all_inputs(P)
N = len(INPUTS)


def made(adder="cuccaro", share=True, tidy=True, cmp_bits=None):
    c = build(N_BITS, P, adder, share, cmp_bits)
    if tidy:
        peephole(c)
    return c


def row(*cells):
    print("| " + " | ".join(str(x) for x in cells) + " |")


def head(*cells):
    row(*cells)
    row(*["---"] * len(cells))


def experiment_1():
    print("\n## 1. Changing the algorithm against tuning it\n")
    head("circuit", "Toffoli", "wires", "score", "change", "failing inputs of 63,001")
    prev = None
    steps = [
        ("textbook adder", dict(adder="vbe", share=False, tidy=False)),
        ("a better adder (Cuccaro)", dict(adder="cuccaro", share=False, tidy=False)),
        ("cancel neighboring identical gates", dict(adder="cuccaro", share=False, tidy=True)),
        ("share one helper register", dict(adder="cuccaro", share=True, tidy=True)),
    ]
    for name, kw in steps:
        c = made(**kw)
        t, q = c.toffoli(), c.nwires
        change = "" if prev is None else f"{100 * (t * q / prev - 1):+.1f}%"
        row(name, t, q, f"{t * q:,}", change, failures(c, INPUTS))
        prev = t * q
    c = made()
    _, fires = run(c, INPUTS, count_fires=True)
    dead = {i for i, g in enumerate(c.gates) if g[0] == CCX and fires[i] == 0}
    t, q = c.toffoli(dead), c.nwires
    row("delete the gates proven never to fire", t, q, f"{t * q:,}", f"{100 * (t * q / prev - 1):+.1f}%", failures(c, INPUTS, dead))
    base = made(share=False)
    price = base.toffoli() / base.nwires
    shared = made(share=True)
    print(f"\nPrice check for the shared register: before it, one wire is worth {base.toffoli()} / {base.nwires} = "
          f"{price:.1f} Toffoli. Sharing removes {base.nwires - shared.nwires} wires, worth "
          f"{price * (base.nwires - shared.nwires):.0f} Toffoli, and costs {shared.toffoli() - base.toffoli()}.")
    return dead


def experiment_2(dead):
    print("\n## 2. Gates that never fire in a sample\n")
    c = made()
    tof = [i for i, g in enumerate(c.gates) if g[0] == CCX]
    print(f"The circuit has {len(tof)} Toffoli gates. Checked on all inputs, {len(dead)} of them never fire.\n")
    head("inputs sampled", "gates that never fired", "of which truly dead", "failing inputs after deleting them", "failures per 256 shots")
    rng = random.Random(2026)
    for s in (32, 64, 128, 256, 512, 1024, 4096):
        nf, fl = [], []
        for _ in range(20):
            _, fires = run(c, rng.sample(INPUTS, s), count_fires=True)
            never = {i for i in tof if fires[i] == 0}
            nf.append(len(never))
            fl.append(failures(c, INPUTS, never))
        f = statistics.mean(fl)
        row(s, f"{statistics.mean(nf):.1f}", len(dead), f"{f:,.0f}", f"{SHOTS * f / N:.2f}")
    print("\nEach row is the average of 20 random samples.")


def greedy_path(max_saving):
    """Narrow one step's comparison by one bit at a time, always the step that adds the fewest
    failing inputs. Returns {Toffoli saved: (widths, failing inputs)}. Exhaustive counts throughout."""
    widths = [N_BITS + 1] * N_BITS
    full = made().toffoli()
    path = {}
    while True:
        saving = full - made(cmp_bits=widths).toffoli()
        path[saving] = (list(widths), failures(made(cmp_bits=widths), INPUTS))
        if saving >= max_saving:
            return path
        best = None
        for i in range(N_BITS):
            if widths[i] == 0:
                continue
            trial = widths[:i] + [widths[i] - 1] + widths[i + 1:]
            f = failures(made(cmp_bits=trial), INPUTS)
            if best is None or f < best[0]:
                best = (f, trial)
        widths = best[1]


def experiment_3():
    print("\n## 3. Spending an error budget\n")
    print("The last comparison in each of the 8 steps can look at fewer bits. That saves Toffoli and makes "
          "some inputs fail. The same number of Toffoli is saved two ways: the same width at every step, or "
          "one bit at a time wherever it adds the fewest failures.\n")
    head("Toffoli saved", "uniform widths: failures per 256 shots", "chosen per step: failures per 256 shots", "widths chosen")
    full = made().toffoli()
    path = greedy_path(64)
    out = {}
    for k in (8, 7, 6, 5):
        uni = made(cmp_bits=[k] * N_BITS)
        saving = full - uni.toffoli()
        w, fg = path[saving]
        fu = failures(uni, INPUTS)
        row(saving, f"{SHOTS * fu / N:.2f}", f"{SHOTS * fg / N:.2f}", " ".join(map(str, w)))
        out[k] = (w, fg, fu)
    return out


def experiment_4(chosen):
    print("\n## 4. The cost of finding a passing seed\n")
    print(f"The test is {SHOTS} inputs drawn from a hash of the circuit and a seed. A circuit that fails a "
          "fraction f of all inputs passes a given seed with probability (1 - f)^256, so the expected "
          "number of seeds to try is the inverse of that, close to e^λ.\n")
    head("circuit", "λ (failures per 256 shots, exact)", "e^λ", "seeds expected, exact", "seeds needed, average of 300 searches")
    cases = [("per-step widths, 16 Toffoli saved", made(cmp_bits=chosen[8][0])),
             ("uniform width 8", made(cmp_bits=[8] * N_BITS)),
             ("per-step widths, 48 Toffoli saved", made(cmp_bits=chosen[6][0])),
             ("uniform width 7", made(cmp_bits=[7] * N_BITS))]
    for name, c in cases:
        f = failures(c, INPUTS) / N
        lam = SHOTS * f
        fp = fingerprint(c)
        tries, seed = [], 0
        for _ in range(300):
            k = 0
            while True:
                k += 1
                seed += 1
                if run(c, draw(c, fp, seed, SHOTS))[0] == 0:
                    break
            tries.append(k)
        row(name, f"{lam:.2f}", f"{math.exp(lam):.1f}", f"{1 / (1 - f) ** SHOTS:.1f}", f"{statistics.mean(tries):.1f}")


def experiment_5(chosen):
    print("\n## 5. Paired against unpaired comparison\n")
    a = made(cmp_bits=[8] * N_BITS)
    wb = [8] * N_BITS
    wb[-1] = 7
    b = made(cmp_bits=wb)
    fa, fb = failures(a, INPUTS), failures(b, INPUTS)
    true = SHOTS * (fb - fa) / N
    print(f"Circuit B is circuit A with one comparison one bit narrower. On all inputs B has "
          f"{true:.3f} more failures per 256 shots. Each estimate below uses 40 tests of 256 inputs per circuit, "
          "repeated 300 times.\n")
    rng = random.Random(7)
    paired, unpaired = [], []
    for _ in range(300):
        s1 = rng.sample(INPUTS, 40 * SHOTS)
        s2 = rng.sample(INPUTS, 40 * SHOTS)
        a1, b1, b2 = failures(a, s1), failures(b, s1), failures(b, s2)
        paired.append((b1 - a1) / 40)
        unpaired.append((b2 - a1) / 40)
    head("comparison", "mean estimate", "spread of the estimate (sd)", "true difference")
    row("unpaired: A and B on different inputs", f"{statistics.mean(unpaired):.3f}", f"{statistics.stdev(unpaired):.3f}", f"{true:.3f}")
    row("paired: A and B on the same inputs", f"{statistics.mean(paired):.3f}", f"{statistics.stdev(paired):.3f}", f"{true:.3f}")
    r = statistics.stdev(unpaired) / statistics.stdev(paired)
    print(f"\nThe paired estimate is {r:.1f} times tighter, which an unpaired test would need {r * r:.0f} times as many inputs to match.")


if __name__ == "__main__":
    t0 = time.time()
    print(f"# Toy contest results: x*y mod {P}, {N:,} inputs, all checked")
    dead = experiment_1()
    experiment_2(dead)
    chosen = experiment_3()
    experiment_4(chosen)
    experiment_5(chosen)
    print(f"\nRun time {time.time() - t0:.0f} s.")
