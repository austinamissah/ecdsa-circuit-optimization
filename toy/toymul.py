"""A toy version of the contest: a reversible circuit for modular multiplication.

Task: given x and y below a prime p, compute x*y mod p into a fresh register, leaving x and y
unchanged and every helper wire back at 0. The circuit uses only X, CX (controlled NOT) and CCX
(Toffoli) gates. Score = Toffoli gates * wires, lower is better.

The real contest circuit has 1,223 wires and cannot be checked on all inputs. This one has about
50 wires and p*p inputs, so every claim about it can be checked exhaustively in milliseconds.

A wire is stored as one Python integer whose bit i is the wire's value on input number i, so one
pass over the gate list simulates every input at once.
"""

import hashlib

X, CX, CCX = "X", "CX", "CCX"


class Circuit:
    def __init__(self, n, p):
        self.n, self.p = n, p
        self.gates = []  # (kind, a, b, target, tag); unused controls are -1
        self.nwires = 0
        self.tag = ""

    def alloc(self, k):
        w = list(range(self.nwires, self.nwires + k))
        self.nwires += k
        return w

    def x(self, t):
        self.gates.append((X, -1, -1, t, self.tag))

    def cx(self, c, t):
        self.gates.append((CX, c, -1, t, self.tag))

    def ccx(self, a, b, t):
        self.gates.append((CCX, a, b, t, self.tag))

    def inverse_of(self, build):
        """Append the reverse of whatever `build` appends. Every gate is its own inverse."""
        start = len(self.gates)
        build()
        self.gates[start:] = self.gates[start:][::-1]

    def toffoli(self, deleted=()):
        return sum(1 for i, g in enumerate(self.gates) if g[0] == CCX and i not in deleted)


# ---------------------------------------------------------------- adders

def cuccaro_chain(c, a, b, anc):
    """Carry chain of a + b (Cuccaro). Afterwards a[-1] holds the carry out."""
    carry = anc
    for ai, bi in zip(a, b):
        c.cx(ai, bi)
        c.cx(ai, carry)
        c.ccx(carry, bi, ai)
        carry = ai


def cuccaro_unchain_sum(c, a, b, anc):
    """Undo the chain while leaving the sum in b."""
    for i in reversed(range(len(a))):
        carry = anc if i == 0 else a[i - 1]
        c.ccx(carry, b[i], a[i])
        c.cx(a[i], carry)
        c.cx(carry, b[i])


def add_cuccaro(c, a, b, anc):
    """b += a (mod 2^len). 2 Toffoli per bit, one helper wire."""
    cuccaro_chain(c, a, b, anc[0])
    cuccaro_unchain_sum(c, a, b, anc[0])


def greater_cuccaro(c, a, b, out, anc):
    """out ^= (a > b). b is complemented, the carry of a + ~b is copied out, all is undone."""
    for bi in b:
        c.x(bi)
    cuccaro_chain(c, a, b, anc[0])
    c.cx(a[-1], out)
    c.inverse_of(lambda: cuccaro_chain(c, a, b, anc[0]))
    for bi in b:
        c.x(bi)


def vbe_carry(c, cin, a, b, cout):
    c.ccx(a, b, cout)
    c.cx(a, b)
    c.ccx(cin, b, cout)


def add_vbe(c, a, b, anc):
    """b += a (mod 2^len), the textbook way: one helper wire per carry. 4 Toffoli per bit."""
    m = len(a)
    for i in range(m - 1):
        vbe_carry(c, anc[i], a[i], b[i], anc[i + 1])
    c.cx(a[m - 1], b[m - 1])
    c.cx(anc[m - 1], b[m - 1])
    for i in reversed(range(m - 1)):
        c.inverse_of(lambda: vbe_carry(c, anc[i], a[i], b[i], anc[i + 1]))
        c.cx(a[i], b[i])
        c.cx(anc[i], b[i])


def greater_vbe(c, a, b, out, anc):
    m = len(a)

    def chain():
        for i in range(m):
            vbe_carry(c, anc[i], a[i], b[i], anc[i + 1])

    for bi in b:
        c.x(bi)
    chain()
    c.cx(anc[m], out)
    c.inverse_of(chain)
    for bi in b:
        c.x(bi)


# ---------------------------------------------------------------- the multiplier

def build(n=8, p=251, adder="cuccaro", share_temp=False, cmp_bits=None):
    """Build x*y mod p by double-and-add, one bit of y per step, highest bit first.

    adder       "vbe" (textbook) or "cuccaro" (half the Toffoli, far fewer helper wires)
    share_temp  reuse one helper register for two jobs: fewer wires, more Toffoli
    cmp_bits    per step, how many top bits the clean-up comparison looks at (default: all).
                Fewer bits save Toffoli and make the circuit wrong on a few inputs.
    """
    assert p < (1 << n) and p % 2 == 1
    m = n + 1
    c = Circuit(n, p)
    add, greater = (add_cuccaro, greater_cuccaro) if adder == "cuccaro" else (add_vbe, greater_vbe)
    c.xr, c.yr, c.acc = c.alloc(n), c.alloc(n), c.alloc(m)
    t = c.alloc(m)                       # holds x when the current bit of y is 1, else 0
    u = t if share_temp else c.alloc(m)  # holds p when a subtraction has to be undone
    pc = c.alloc(m)                      # holds the constant p
    flag = c.alloc(1)[0]
    anc = c.alloc(1 if adder == "cuccaro" else m + 1)
    acc = c.acc
    pbits = [i for i in range(m) if p >> i & 1]
    cmp_bits = cmp_bits or [m] * n

    def load_x(ctrl):
        for i in range(n):
            c.ccx(ctrl, c.xr[i], t[i])

    def sub_p_then_fix(acc):
        """acc -= p; if that went negative, add p back. flag = 1 if it was added back."""
        c.inverse_of(lambda: add(c, pc, acc, anc))
        c.cx(acc[-1], flag)
        for i in pbits:
            c.cx(flag, u[i])
        add(c, u, acc, anc)
        for i in pbits:
            c.cx(flag, u[i])

    c.tag = "const"
    for i in pbits:
        c.x(pc[i])
    for step, bit in enumerate(reversed(range(n))):
        if step > 0:
            c.tag = f"double{step}"
            acc = [acc[-1]] + acc[:-1]   # multiply by 2: relabel the wires, no gates
            sub_p_then_fix(acc)
            # The flag is cleared for free: p is odd, so 2a mod p is odd exactly when p was
            # subtracted and kept.
            c.cx(acc[0], flag)
            c.x(flag)
        c.tag = f"add{step}"
        load_x(c.yr[bit])
        add(c, t, acc, anc)
        if share_temp:
            load_x_around = c.yr[bit]
            c.inverse_of(lambda: add(c, pc, acc, anc))
            c.cx(acc[-1], flag)
            load_x(load_x_around)        # empty the shared register so it can hold p
            for i in pbits:
                c.cx(flag, t[i])
            add(c, t, acc, anc)
            for i in pbits:
                c.cx(flag, t[i])
            load_x(load_x_around)        # and fill it again for the comparison below
        else:
            sub_p_then_fix(acc)
        # Clear the flag: the sum was reduced exactly when the result is smaller than what was
        # added. This is the comparison that `cmp_bits` truncates.
        c.tag = f"cmp{step}"
        k = cmp_bits[step]
        if k > 0:
            greater(c, t[m - k:], acc[m - k:], flag, anc)
        c.x(flag)
        c.tag = f"add{step}"
        load_x(c.yr[bit])
    c.tag = "const"
    for i in pbits:
        c.x(pc[i])
    c.out = acc
    return c


def peephole(c):
    """Remove neighboring identical gates. Each gate undoes itself, so this is exact."""
    out = []
    for g in c.gates:
        if out and out[-1][:4] == g[:4]:
            out.pop()
        else:
            out.append(g)
    removed = len(c.gates) - len(out)
    c.gates = out
    return removed


# ---------------------------------------------------------------- simulation

def all_inputs(p):
    return [(x, y) for x in range(p) for y in range(p)]


_cache = {}


def _masks(c, inputs):
    """Bit i of x, of y and of x*y mod p, across all inputs, as one integer each."""
    key = (id(inputs), c.n, c.p)
    if key in _cache:
        return _cache[key][1]
    xm, ym, rm = [0] * c.n, [0] * c.n, [0] * (c.n + 1)
    for j, (x, y) in enumerate(inputs):
        r = x * y % c.p
        for i in range(c.n):
            if x >> i & 1:
                xm[i] |= 1 << j
            if y >> i & 1:
                ym[i] |= 1 << j
            if r >> i & 1:
                rm[i] |= 1 << j
    if len(inputs) > 10000:
        _cache[key] = (inputs, (xm, ym, rm))  # keeps `inputs` alive so its id stays unique
    return xm, ym, rm


def run(c, inputs, deleted=(), count_fires=False):
    """Simulate every input at once. Returns (bitmask of failing inputs, fires per gate)."""
    N = len(inputs)
    ones = (1 << N) - 1
    xm, ym, rm = _masks(c, inputs)
    w = [0] * c.nwires
    for i in range(c.n):
        w[c.xr[i]], w[c.yr[i]] = xm[i], ym[i]
    want = list(w)
    for i, wire in enumerate(c.out):
        want[wire] = rm[i]
    fires = [0] * len(c.gates) if count_fires else None
    for gi, (kind, a, b, t, _) in enumerate(c.gates):
        if gi in deleted:
            continue
        if kind == CCX:
            v = w[a] & w[b]
            if count_fires:
                fires[gi] = v.bit_count()
            w[t] ^= v
        elif kind == CX:
            w[t] ^= w[a]
        else:
            w[t] ^= ones
    bad = 0
    for got, exp in zip(w, want):
        bad |= got ^ exp
    return bad, fires


def failures(c, inputs, deleted=()):
    return run(c, inputs, deleted)[0].bit_count()


# ---------------------------------------------------------------- the contest's test

def fingerprint(c, deleted=()):
    """A hash state that has absorbed the circuit. The test inputs depend on it."""
    h = hashlib.shake_256()
    for i, g in enumerate(c.gates):
        if i not in deleted:
            h.update(repr(g[:4]).encode())
    return h


def draw(c, fp, seed, shots):
    """The contest rule: the inputs are drawn from a hash of the circuit and a seed, so nobody
    can choose them, but anyone can try another seed."""
    h = fp.copy()
    h.update(b"seed%d" % seed)
    need, raw, out, k = shots * 2, h.digest(shots * 12), [], 0
    limit = 65536 - 65536 % c.p
    while len(out) < need:
        v = raw[k] | raw[k + 1] << 8
        k += 2
        if v < limit:
            out.append(v % c.p)
    return list(zip(out[0::2], out[1::2]))
