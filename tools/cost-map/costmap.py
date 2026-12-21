#!/usr/bin/env python3
"""Where the executed Toffoli gates are, by stage, at upstream 1d3bf2b.

Reads docs/data/toffoli-profile-1d3bf2b.tsv (executed Toffoli per shot in bins of 1,000 written
Toffoli, from `PT_PROFILE=1 phasetrace ops.bin 1586286089029`) and the stage sizes the generator
prints in its build log. Prints a table and writes docs/img/cost-map-1d3bf2b.svg.

Usage: python3 tools/cost-map/costmap.py   (from the repository root, no dependencies)
"""
import csv

PROFILE, OUT = "docs/data/toffoli-profile-1d3bf2b.tsv", "docs/img/cost-map-1d3bf2b.svg"
# Written Toffoli per stage, in circuit order, from the "Phases" block of the build log at
# 1d3bf2b (generator output, before the post-passes). They sum to 760,356.
STAGES = [
    ("Coordinate arithmetic", "start", 658),
    ("Inversion 1", "walk forward, applying each step to a 256-bit value", 486 + 1882 + 49 + 2582 + 261032 + 272 + 9112 + 93),
    ("Inversion 1", "walk undone", 82660 + 353),
    ("Coordinate arithmetic", "middle", 330),
    ("Squaring", "", 27451),
    ("Inversion 2", "walk forward", 535 + 82572 + 92),
    ("Inversion 2", "walk undone, applying each step to a 256-bit value", 9569 + 266 + 203333 + 41699 + 34319 + 353),
    ("Coordinate arithmetic", "end", 658),
]
RAW = sum(w for _, _, w in STAGES)
assert RAW == 760356

prof = [(int(r["written_from"]), int(r["written"]), float(r["executed_per_shot"]))
        for r in csv.DictReader(open(PROFILE), delimiter="\t")]
final = sum(w for _, w, _ in prof)
cum = [0.0]
for _, w, e in prof:
    cum.append(cum[-1] + e)
total = cum[-1]


def executed_upto(t):
    k = int(t // 1000)
    if k >= len(prof):
        return total
    return cum[k] + prof[k][2] * (t - prof[k][0]) / prof[k][1]


# The post-passes remove 347 of the 760,356 written gates. Stage boundaries are placed in the
# final stream in proportion, which can misplace a boundary by at most a few hundred gates.
rows, t = [], 0
for group, part, w in STAGES:
    a, t = t * final / RAW, t + w
    b = t * final / RAW
    rows.append((group, part, w, executed_upto(b) - executed_upto(a), b - a))

print(f"written {final:,} executed per shot {total:,.3f}\n")
print("| stage | written | executed per shot | share of executed | executed / written |")
print("|---|---|---|---|---|")
for group, part, w, e, span in rows:
    if group == "Coordinate arithmetic":
        continue
    print(f"| {group}: {part} |".replace(":  |", " |") + f" {w:,} | {e:,.0f} | {100 * e / total:.1f}% | {e / span:.3f} |")
cw = sum(r[2] for r in rows if r[0] == "Coordinate arithmetic")
ce = sum(r[3] for r in rows if r[0] == "Coordinate arithmetic")
cs = sum(r[4] for r in rows if r[0] == "Coordinate arithmetic")
print(f"| Coordinate arithmetic (three places) | {cw:,} | {ce:,.0f} | {100 * ce / total:.1f}% | {ce / cs:.3f} |")
print(f"| **total** | {RAW:,} | {total:,.0f} | 100% | {total / final:.3f} |")

bars = [(f"{g}: {p}" if p else g, e) for g, p, w, e, s in rows if g != "Coordinate arithmetic"]
bars.append(("Coordinate arithmetic, three places", ce))
W, H, L, R, T, ROW = 900, 330, 24, 150, 62, 44
INK, MUTED, BAR, BG = "#191919", "#666666", "#257de0", "#ffffff"
scale = (W - L - R) / max(e for _, e in bars)
o = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" height="{H}" '
     f'font-family="-apple-system,Segoe UI,Helvetica,Arial,sans-serif" role="img" '
     f'aria-label="Executed Toffoli gates by stage of the circuit: the two inversions take 96 percent">',
     f'<rect width="{W}" height="{H}" fill="{BG}"/>',
     f'<text x="{L}" y="26" font-size="17" font-weight="600" fill="{INK}">Where the 715,176 Toffoli gates are executed</text>',
     f'<text x="{L}" y="46" font-size="12.5" fill="{MUTED}">Average per shot at upstream 1d3bf2b, by stage, in circuit order. '
     f'The two inversions take 96%.</text>']
for i, (name, e) in enumerate(bars):
    y = T + i * ROW
    bw = max(e * scale, 2)
    o.append(f'<text x="{L}" y="{y + 12}" font-size="12.5" fill="{INK}">{name}</text>')
    o.append(f'<path d="M{L},{y + 18} h{bw - 4:.1f} a4,4 0 0 1 4,4 v10 a4,4 0 0 1 -4,4 h-{bw - 4:.1f} z" fill="{BAR}"/>' if bw > 8
             else f'<rect x="{L}" y="{y + 18}" width="{bw:.1f}" height="18" fill="{BAR}"/>')
    o.append(f'<text x="{L + bw + 8:.1f}" y="{y + 32}" font-size="12.5" font-weight="600" fill="{INK}">{e:,.0f}'
             f'<tspan font-weight="400" fill="{MUTED}">  {100 * e / total:.1f}%</tspan></text>')
o.append("</svg>")
open(OUT, "w").write("\n".join(o) + "\n")
print(f"\nwrote {OUT}")
