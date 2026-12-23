#!/usr/bin/env python3
"""Draw docs/img/score-over-time.svg from docs/data/promoted-scores.tsv.

Also draws score-over-time-narrow.svg, the same data laid out for a phone-width
column so its labels stay readable there.

Usage: python3 tools/score-chart/chart.py   (from the repository root, no dependencies)
"""
import csv, datetime as dt

SRC, OUT = "docs/data/promoted-scores.tsv", "docs/img/score-over-time.svg"
NARROW = "docs/img/score-over-time-narrow.svg"
T0, T1 = dt.datetime(2026, 7, 1), dt.datetime(2026, 12, 24)
Y0, Y1 = 0.8e9, 1.6e9
INK, MUTED, GRID, LINE, BG = "#191919", "#666666", "#e6e6e6", "#257de0", "#ffffff"

rows = [(dt.datetime.fromisoformat(r["promoted_local_time"]), int(r["score"]), r["submission"])
        for r in csv.DictReader(open(SRC), delimiter="\t")]

def draw(out, W, H, L, R, T, B, SUBTITLE, EVENTS):
    x = lambda t: L + (W - L - R) * (t - T0) / (T1 - T0)
    y = lambda s: T + (H - T - B) * (Y1 - s) / (Y1 - Y0)

    # Best score as a step line: each score holds until the next promotion.
    before = [r for r in rows if r[0] < T0]
    cur = before[-1][1]
    d = [f"M{x(T0):.1f},{y(cur):.1f}"]
    for t, s, _ in rows:
        if t >= T0:
            d.append(f"H{x(t):.1f}V{y(s):.1f}")
            cur = s
    last_t = rows[-1][0]
    d.append(f"H{x(last_t):.1f}")

    by_id = {i: (t, s) for t, s, i in rows}
    o = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" height="{H}" '
         f'font-family="-apple-system,Segoe UI,Helvetica,Arial,sans-serif" role="img" '
         f'aria-label="Best contest score from July to December 2026, falling from 1.57 billion to 0.87 billion">',
         f'<rect width="{W}" height="{H}" fill="{BG}"/>',
         f'<text x="{L}" y="26" font-size="17" font-weight="600" fill="{INK}">Best score, July to December 2026</text>',
         *(f'<text x="{L}" y="{46 + 16 * i}" font-size="12.5" fill="{MUTED}">{line}</text>'
           for i, line in enumerate(SUBTITLE))]
    for k in range(8, 17, 2):
        yy = y(k * 1e8)
        o.append(f'<line x1="{L}" x2="{W-R}" y1="{yy:.1f}" y2="{yy:.1f}" stroke="{GRID}"/>')
        o.append(f'<text x="{L-8}" y="{yy+4:.1f}" font-size="12" fill="{MUTED}" text-anchor="end">{k/10:.1f}</text>')
    for m in range(7, 13):
        t = dt.datetime(2026, m, 1)
        o.append(f'<line x1="{x(t):.1f}" x2="{x(t):.1f}" y1="{H-B}" y2="{H-B+5}" stroke="{MUTED}"/>')
        o.append(f'<text x="{x(t)+4:.1f}" y="{H-B+18}" font-size="12" fill="{MUTED}">{t:%b}</text>')
    o.append(f'<path d="{"".join(d)}" fill="none" stroke="{LINE}" stroke-width="2" stroke-linejoin="round"/>')
    for sid, a, b, dx, dy, anc in EVENTS:
        t, s = by_id[sid]
        px, py = x(t), y(s)
        o.append(f'<circle cx="{px:.1f}" cy="{py:.1f}" r="4.5" fill="{LINE}" stroke="{BG}" stroke-width="2"/>')
        *more, a = a.split("|")
        for i, part in enumerate(more):  # extra lines of a long name, above the usual two
            o.append(f'<text x="{px+dx:.1f}" y="{py+dy-15*(len(more)-i):.1f}" font-size="12.5" font-weight="600" fill="{INK}" text-anchor="{anc}">{part}</text>')
        o.append(f'<text x="{px+dx:.1f}" y="{py+dy:.1f}" font-size="12.5" font-weight="600" fill="{INK}" text-anchor="{anc}">{a}</text>')
        o.append(f'<text x="{px+dx:.1f}" y="{py+dy+15:.1f}" font-size="12" fill="{MUTED}" text-anchor="{anc}">{b}</text>')
    s0, s1 = before[-1][1], rows[-1][1]
    o.append(f'<text x="{x(T0)+6:.1f}" y="{y(s0)-8:.1f}" font-size="12.5" font-weight="600" fill="{INK}">{s0/1e9:.3f}</text>')
    o.append(f'<circle cx="{x(last_t):.1f}" cy="{y(s1):.1f}" r="4.5" fill="{LINE}" stroke="{BG}" stroke-width="2"/>')
    o.append(f'<text x="{x(last_t)+9:.1f}" y="{y(s1)+4:.1f}" font-size="12.5" font-weight="600" fill="{INK}">{s1/1e9:.3f}</text>')
    o.append(f'<text x="{x(last_t)+9:.1f}" y="{y(s1)+19:.1f}" font-size="12" fill="{MUTED}">Dec 16</text>')
    o.append("</svg>")
    open(out, "w").write("\n".join(o) + "\n")
    return s0, s1


# (submission, label line 1, label line 2, dx, dy, anchor)
WIDE = [
    ("3616dbf", "Ping-pong division", "Aug 21: 14.8% lower in one step", 12, -14, "start"),
    ("4f0d213", "Skywalk", "Sep 29: 76 fewer qubits", 0, -38, "middle"),
    ("53986ea", "Leapfrog", "Oct 7: 9.7% lower in one step", 12, -14, "start"),
    ("db05030", "Six-letter walk and record code", "Nov 4 to 5: 2.4% lower", 14, -32, "start"),
]

# The same four events for a 360-unit-wide drawing. "|" breaks a name over two lines.
NARROW_EVENTS = [
    ("3616dbf", "Ping-pong division", "Aug 21: 14.8% lower in one step", 10, -22, "start"),
    ("4f0d213", "Skywalk", "Sep 29: 76 fewer qubits", 9, -27, "start"),
    ("53986ea", "Leapfrog", "Oct 7: 9.7% lower in one step", 10, -8, "start"),
    ("db05030", "Six-letter walk|and record code", "Nov 4 to 5: 2.4% lower", -50, 6, "end"),
]
s0, s1 = draw(OUT, 900, 470, 64, 96, 64, 44,
              ["qubits × average executed Toffoli, in billions. Lower is better. The axis starts at 0.8, not zero."],
              WIDE)
draw(NARROW, 360, 440, 36, 60, 96, 40,
     ["qubits × average executed Toffoli, in billions.", "Lower is better. The axis starts at 0.8, not zero."],
     NARROW_EVENTS)
n = sum(1 for r in rows if r[0] >= T0)
print(f"{NARROW}: the same data for a phone-width column")
print(f"{OUT}: {n} promotions from {T0:%Y-%m-%d}, {s0} to {s1} ({100*(1-s1/s0):.1f}% lower)")
