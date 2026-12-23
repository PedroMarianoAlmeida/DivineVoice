# SPDX-License-Identifier: GPL-2.0-or-later
# Cuts the window's type: Geist (SIL OFL 1.1) at the weights the UI uses, Latin and
# Latin Extended in one file each. DirectWrite reads plain TTFs, and a static cut per
# weight picks the same on every Windows 10 build.
#   python scripts/fonts.py <folder with the four geist*.woff2>
import os, sys
from fontTools.merge import Merger, Options
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

src, out = sys.argv[1], os.path.join(os.path.dirname(__file__), "..", "assets", "fonts")

def cut(stem, family, wght):
    parts = []
    for sub in ("latin", "latin-ext"):
        f = instantiateVariableFont(TTFont(os.path.join(src, f"{stem}-{sub}-wght-normal.woff2")), {"wght": wght})
        f.flavor = None
        for t in ("STAT", "avar", "MVAR", "HVAR", "GDEF", "GSUB", "GPOS") if sub == "latin-ext" else ("STAT", "avar", "MVAR", "HVAR"):
            if t in f: del f[t]
        p = os.path.join(out, f"_{sub}.ttf"); f.save(p); parts.append(p)
    m = Merger(options=Options(drop_tables=["DSIG"])).merge(parts)
    [os.remove(p) for p in parts]
    m["OS/2"].usWeightClass = wght
    m["OS/2"].fsSelection = 0x40 | (m["OS/2"].fsSelection & 0x80)
    m["head"].macStyle = 0
    n = m["name"]
    n.names = [r for r in n.names if r.nameID in (0, 13, 14)]
    for i, s in ((1, family), (2, "Regular"), (3, f"{family} {wght}"), (4, f"{family} {wght}"), (6, f"{family.replace(' ', '')}-{wght}")): n.setName(s, i, 3, 1, 0x409)
    p = os.path.join(out, f"{family.replace(' ', '')}-{wght}.ttf"); m.save(p)
    c = m.getBestCmap(); gs = [f.FeatureTag for f in m["GSUB"].table.FeatureList.FeatureRecord]
    print(os.path.basename(p), os.path.getsize(p), len(c), "tnum" in gs, "ł" if 0x142 in c else "NO ł")

for w in (400, 500, 550, 650, 700, 800): cut("geist", "Geist", w)
for w in (400, 600): cut("geist-mono", "Geist Mono", w)
f = TTFont(os.path.join(out, "Geist-400.ttf")); h = f["hhea"]; print("em", f["head"].unitsPerEm, "asc", h.ascent, "desc", h.descent, "gap", h.lineGap, "typo", f["OS/2"].sTypoAscender, f["OS/2"].sTypoDescender, f["OS/2"].sTypoLineGap, "win", f["OS/2"].usWinAscent, f["OS/2"].usWinDescent, "xh", f["OS/2"].sxHeight, "cap", f["OS/2"].sCapHeight)
