#!/usr/bin/env python3
"""Spike A — OSD run harness.

Renders each fixture page at 150 dpi grayscale (spec pipeline: ~150 dpi),
runs `tesseract <img> stdout --psm 0` (OSD only), parses orientation degrees
+ confidence, and writes results JSON/CSV next to this script.

Also builds mapping-verification variants (in spikes/spike-a-osd/verify/):
  text-corr-90.pdf   text content displaying 90 CW, stored /Rotate 270
                     (spec rule 6: theta=270 -> final /Rotate 270)
  text-corr-270.pdf  text content displaying 270 CW, stored /Rotate 90
  text-wrong-90.pdf  text content displaying 90 CW, stored /Rotate 90
                     (the (360-theta) mapping: 360-270=90) — negative control
  scan-corr-180.pdf  scanned content displaying 180, stored /Rotate 180
Each variant is rendered and OSD-run: a correct mapping must read 0 deg
(upright) afterwards; the wrong mapping must NOT read 0.
"""
import json, os, re, subprocess, sys

BASE = os.path.expanduser("~/workspace/pdf-all-in-one-247")
FIX = os.path.join(BASE, "fixtures")
W = os.path.join(BASE, "spikes", "spike-a-osd")
REND = os.path.join(W, "renders")
VERIFY = os.path.join(W, "verify")
os.makedirs(REND, exist_ok=True)
os.makedirs(VERIFY, exist_ok=True)

def sh(cmd):
    r = subprocess.run(cmd, capture_output=True, text=True)
    return r

def osd(image_path):
    """Run Tesseract OSD-only; return dict(orientation, confidence, script, raw)."""
    r = sh(["tesseract", image_path, "stdout", "--psm", "0"])
    out = r.stdout + r.stderr
    m_o = re.search(r"Orientation in degrees:\s*(\d+)", out)
    m_c = re.search(r"Orientation confidence:\s*([\d.]+)", out)
    m_s = re.search(r"Script:\s*(\S+)", out)
    return {
        "orientation": int(m_o.group(1)) if m_o else None,
        "confidence": float(m_c.group(1)) if m_c else None,
        "script": m_s.group(1) if m_s else None,
        "exit": r.returncode,
        "raw": out.strip(),
    }

def render(pdf, prefix, pages):
    """Render given 1-based pages at 150 dpi grayscale; return {page: png}."""
    out = {}
    for p in pages:
        stem = "%s-p%d" % (prefix, p)
        r = sh(["pdftoppm", "-r", "150", "-gray", "-png", "-f", str(p), "-l", str(p),
                pdf, os.path.join(REND, stem)])
        png = os.path.join(REND, "%s-%d.png" % (stem, p))
        assert os.path.exists(png), (pdf, p, r.stdout, r.stderr)
        out[p] = png
    return out

CASES = [
    # (pdf, prefix, {page: true_displayed_rotation_cw}, kind)
    ("scan-4rot.pdf", "scan", {1: 0, 2: 90, 3: 180, 4: 270}, "scanned"),
    ("scan-lowtext-90.pdf", "lowtext", {1: 90}, "scanned-lowtext"),
    ("scan-nearblank-0.pdf", "nearblank", {1: 0}, "scanned-nearblank"),
    ("text-4rot.pdf", "text", {1: 0, 2: 90, 3: 180, 4: 270}, "text (OSD cross-check only)"),
]

results = []
for pdf, prefix, pages, kind in CASES:
    rendered = render(os.path.join(FIX, pdf), prefix, sorted(pages))
    for p, true_rot in sorted(pages.items()):
        o = osd(rendered[p])
        delta = (360 - o["orientation"]) % 360 if o["orientation"] is not None else None
        results.append({
            "file": pdf, "page": p, "kind": kind,
            "true_displayed_cw": true_rot,
            "osd_orientation": o["orientation"],
            "osd_confidence": o["confidence"],
            "osd_script": o["script"],
            "implied_delta": delta,
            "delta_corrects": (delta == true_rot) if delta is not None else False,
            "osd_correct": (o["orientation"] == true_rot),
            "image": os.path.basename(rendered[p]),
        })
        print("%-22s p%d %-28s true=%3d  OSD=%s conf=%s delta=%s correct=%s" % (
            pdf, p, kind, true_rot, o["orientation"], o["confidence"], delta,
            o["orientation"] == true_rot))

# ---- mapping verification variants (needs gen_fixtures import) ----
sys.path.insert(0, W)
import importlib.util
spec = importlib.util.spec_from_file_location("gen", os.path.join(W, "gen_fixtures.py"))
# gen_fixtures executes builds on import; avoid re-running it: re-implement
# the two calls via its functions by exec'ing only the function defs.
src = open(os.path.join(W, "gen_fixtures.py")).read()
head = src.split("# ---------------------------------------------------------------- build all")[0]
ns = {}
exec(head, ns)
make_text_pdf = ns["make_text_pdf"]
make_scan_pdf = ns["make_scan_pdf"]

make_text_pdf(os.path.join(VERIFY, "text-corr-90.pdf"), [90], rotate_entries=[270])
make_text_pdf(os.path.join(VERIFY, "text-corr-270.pdf"), [270], rotate_entries=[90])
make_text_pdf(os.path.join(VERIFY, "text-wrong-90.pdf"), [90], rotate_entries=[90])
make_scan_pdf(os.path.join(VERIFY, "scan-corr-180.pdf"), [180], )

verify_cases = [
    ("text-corr-90.pdf", 0, "spec rule 6: content 90 CW + /Rotate 270 -> upright"),
    ("text-corr-270.pdf", 0, "spec rule 6: content 270 CW + /Rotate 90 -> upright"),
    ("text-wrong-90.pdf", 180, "negative control: (360-theta)=90 mapping -> still 180 off"),
    ("scan-corr-180.pdf", 0, "spec rule 8: OSD delta 180 applied via /Rotate 180 -> upright"),
]
verify = []
for pdf, expect_osd, note in verify_cases:
    rendered = render(os.path.join(VERIFY, pdf), "v-" + pdf[:-4], [1])
    o = osd(rendered[1])
    ok = (o["orientation"] == expect_osd)
    verify.append({"file": pdf, "expect_osd": expect_osd, "got_osd": o["orientation"],
                   "confidence": o["confidence"], "pass": ok, "note": note})
    print("VERIFY %-20s expect OSD=%s got=%s conf=%s  %s  %s" % (
        pdf, expect_osd, o["orientation"], o["confidence"], "PASS" if ok else "FAIL", note))

with open(os.path.join(W, "osd-results.json"), "w") as f:
    json.dump({"results": results, "verify": verify}, f, indent=2)
print("\nwrote", os.path.join(W, "osd-results.json"))
