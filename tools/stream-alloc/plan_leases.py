"""Plan repeated-product leases from a gates.rs census and a busy.rs segment dump.

A lease holds an AND product on a spare wire h from its first computation (the producer, a CCX whose target gets
the product by CX from h) through later CCXs with the same product (consumers, each replaced by CX from h); after
the last consumer h is erased by an X measurement with a conditioned CZ on that consumer's controls. Only
unconditioned CCXs that fire and need both controls are used. Each consumer saves one Toffoli.

h must be idle (zero, untouched) over the lease: no busy segment of h, and no other lease on h, may meet
[producer, last consumer]. Within a group of equal products (same census hash) gates are taken in stream order and
a lease is extended to the next gate when its wire is still free; otherwise that gate starts a new lease.

Usage: plan_leases.py gates.tsv busy.tsv qubits > leases.tsv   (producer  consumers(comma)  wire)
"""
import bisect, collections, sys

gates_path, busy_path, nq = sys.argv[1], sys.argv[2], int(sys.argv[3])

rows = [l.rstrip("\n").split("\t") for l in open(gates_path)][1:]
by = collections.defaultdict(list)
for r in rows:
    op, kind, condbit, fired, need1, need2, uncond, h = int(r[0]), r[1], r[5], r[6], r[7], r[8], r[12], r[14]
    if kind == "CCX" and condbit == "-" and uncond == "1" and fired == "1" and need1 == "1" and need2 == "1":
        by[h].append(op)

busy = collections.defaultdict(list)  # wire -> sorted (start, end)
for l in open(busy_path):
    s, e, w = map(int, l.split())
    busy[w].append((s, e))
for w in busy:
    busy[w].sort()
starts = {w: [s for s, _ in v] for w, v in busy.items()}
taken = collections.defaultdict(list)  # wire -> list of (start, end) used by planned leases


def free(w, i, j):
    v, st = busy.get(w, []), starts.get(w, [])
    k = bisect.bisect_right(st, j) - 1
    if k >= 0 and v[k][1] >= i:
        return False
    return all(e < i or s > j for s, e in taken[w])


def pick(i, j):
    for w in range(nq):
        if free(w, i, j):
            return w
    return None


leases = []
for h, ops in by.items():
    if len(ops) < 2:
        continue
    ops.sort()
    k = 0
    while k + 1 < len(ops):
        prod = ops[k]
        w = pick(prod, ops[k + 1])
        if w is None:
            k += 1
            continue
        cons = [ops[k + 1]]
        k += 2
        while k < len(ops) and free(w, cons[-1], ops[k]):
            cons.append(ops[k])
            k += 1
        taken[w].append((prod, cons[-1]))
        leases.append((prod, cons, w))
leases.sort()
for prod, cons, w in leases:
    print(f"{prod}\t{','.join(map(str, cons))}\t{w}")
print(f"plan_leases: {len(leases)} leases, {sum(len(c) for _, c, _ in leases)} consumers (Toffoli saved per shot)", file=sys.stderr)
