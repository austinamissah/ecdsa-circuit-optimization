"""Prove or refute that two CCX products in a raw op stream are equal, symbolically.

Every wire and classical bit is a variable at the producer op i (its value just before i). The ops from i through
j - 1 are applied to algebraic normal forms over GF(2) (sets of monomials, a monomial a frozenset of variables):
X adds 1, CX adds, CCX adds a product, Swap swaps, R and Hmr zero the wire (Hmr writes a fresh variable into its
bit), and a conditioned op multiplies its effect by its condition (the c_condition bit and every pushed bit). Then
the product of the consumer's controls at j is compared with the producer's product at i.

Identical forms mean the products agree for every value of every wire and bit at i, reachable or not: exact.
Different forms are not a refutation (an invariant of the reachable states could still make them agree), so the
verdict there is "not proved".

Usage: anf_check.py body.raw leases.tsv     (lease rows: producer  consumers(comma)  wire)
"""
import struct, sys

NO = (1 << 64) - 1
REC = 56
ONE = frozenset()


def load(f, a, b):
    f.seek(a * REC)
    data = f.read((b - a + 1) * REC)
    return [struct.unpack_from("<IIQQQQQQ", data, k * REC) for k in range(b - a + 1)]


def add(p, q):
    return p ^ q


def mul(p, q):
    out = set()
    for m in p:
        for n in q:
            out ^= {m | n}
    return frozenset(out)


class State:
    def __init__(self):
        self.w, self.b, self.fresh = {}, {}, 0

    def wire(self, x):
        if x not in self.w:
            self.w[x] = frozenset({frozenset({("w", x)})})
        return self.w[x]

    def bit(self, x):
        if x not in self.b:
            self.b[x] = frozenset({frozenset({("b", x)})})
        return self.b[x]


def check(f, i, j, max_terms=200000):
    ops = load(f, i, j)
    s = State()
    _, _, c2, c1, _, _, _, _ = ops[0]
    target = mul(s.wire(c2), s.wire(c1))
    stack = []
    for kind, _, c2, c1, t, ct, cc, _ in ops[:-1]:
        cond = frozenset({ONE})
        for p in stack:
            cond = mul(cond, p)
        if cc != NO:
            cond = mul(cond, s.bit(cc))
        if kind == 6:  # X
            s.w[t] = add(s.wire(t), cond)
        elif kind == 8:  # CX
            s.w[t] = add(s.wire(t), mul(cond, s.wire(c1)))
        elif kind == 13:  # CCX
            s.w[t] = add(s.wire(t), mul(cond, mul(s.wire(c1), s.wire(c2))))
        elif kind == 10:  # Swap under cond: d = cond (a ^ b); a ^= d; b ^= d
            d = mul(cond, add(s.wire(c1), s.wire(t)))
            s.w[c1], s.w[t] = add(s.wire(c1), d), add(s.wire(t), d)
        elif kind in (11, 12):  # R, Hmr: wire <- wire & !cond
            s.w[t] = add(s.wire(t), mul(cond, s.wire(t)))
            if kind == 12:
                s.fresh += 1
                r = frozenset({frozenset({("r", s.fresh)})})
                old = s.bit(ct)
                s.b[ct] = add(add(old, mul(cond, old)), mul(cond, r))
        elif kind == 3:  # BitInvert
            s.b[ct] = add(s.bit(ct), cond)
        elif kind == 4:  # BitStore0
            s.b[ct] = add(s.bit(ct), mul(cond, s.bit(ct)))
        elif kind == 5:  # BitStore1: b | cond = b + cond + b cond
            b0 = s.bit(ct)
            s.b[ct] = add(add(b0, cond), mul(b0, cond))
        elif kind == 15:  # PushCondition
            stack.append(s.bit(cc) if cc != NO else frozenset({ONE}))
        elif kind == 16:
            if stack:
                stack.pop()
        # Z, CZ, CCZ, Neg, bookkeeping: no wire value changes
        for x in (t,):
            if x != NO and x in s.w and len(s.w[x]) > max_terms:
                return "blowup"
    kind, _, c2, c1, _, _, cc, _ = ops[-1]
    if kind != 13 or cc != NO or stack:
        return "consumer not an unconditioned CCX"
    got = mul(s.wire(c2), s.wire(c1))
    return "PROVED" if got == target else f"not proved ({len(got)} vs {len(target)} terms)"


def main():
    body, plan = sys.argv[1], sys.argv[2]
    with open(body, "rb") as f:
        for line in open(plan):
            p, cons, w = line.split("\t")
            p = int(p)
            for c in cons.split(","):
                print(f"{p}\t{c}\t{w.strip()}\t{check(f, p, int(c))}", flush=True)


if __name__ == "__main__":
    main()
