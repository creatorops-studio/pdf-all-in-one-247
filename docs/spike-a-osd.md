# Spike A — Tesseract OSD verification for Auto-Rotate (T-ORG-09)

**Date:** 2026-12-04 · **Spike agent:** A · **Status:** complete
**Spec inputs:** `organize-manage.md` T-ORG-09 (rules 5–14, vectors 1–6),
`architecture-spec.md` §2.7, §3.2, §10 item U16.
**Work dir:** `spikes/spike-a-osd/` · **Fixtures:** `fixtures/` (+ `MANIFEST.md`)
**Raw results:** `spikes/spike-a-osd/osd-results.json`
**Clean-room:** only the spec, public docs, and system binaries were used.
No file under `cit-pdf-fork/` and no prior-team handover was opened.

## VERDICT: GO

Tesseract OSD is accepted as the Auto-Rotate scanned-page detector, with the
conditions in §5. On this corpus OSD answered 8/8 pages that contain enough
text, all 8 correct (4/4 full scanned pages, 2/2 threshold probes, 2/2
cross-checks on text-page renders), and refused to answer — rather than
guessing — on the two pages with too little text. The corrected mapping rules
in the spec were verified end-to-end on real renders (4/4 checks pass).

**Exact versions used** (record these next to the threshold; the confidence
scale is tesseract-internal and may shift with a different tessdata):
- `tesseract 5.3.4`, Leptonica 1.82.0, `/usr/bin/tesseract`
- tessdata dir `/usr/share/tesseract-ocr/5/tessdata/`:
  `osd.traineddata` 10,562,727 B (Debian package `tesseract-ocr-osd`
  1:4.1.0-2, file dated 2019-10-30), `eng.traineddata`
  (`tesseract-ocr-eng` 1:4.1.0-2). Both were already installed; **no install
  was needed**. `tesseract --list-langs` reports `eng`, `osd`.
- `pdftoppm` / `pdftotext` (poppler-utils 24.02.0), Python 3.12.3, PIL 10.2.0,
  DejaVu Sans for raster fixtures. No Rust build was used.

## 1. Results table

Render: `pdftoppm -r 150 -gray -png` (spec pipeline: ~150 dpi grayscale).
OSD: `tesseract <image> stdout --psm 0`. "True" = displayed rotation,
clockwise from upright (ground truth verified visually on renders).
"Delta" = (360 − OSD) mod 360, the rotation rule 8 says to apply.

| File / page | Type | True | OSD orientation | OSD confidence | Implied delta | Correct? |
|---|---|---|---|---|---|---|
| scan-4rot.pdf p1 | scanned, full text | 0° | 0° | 15.47 | 0° | YES |
| scan-4rot.pdf p2 | scanned, full text | 90° | 90° | 15.71 | 270° | YES |
| scan-4rot.pdf p3 | scanned, full text (upside down) | 180° | 180° | 12.51 | 180° | YES |
| scan-4rot.pdf p4 | scanned, full text | 270° | 270° | 15.31 | 90° | YES |
| scan-lowtext-90.pdf p1 | scanned, 1 short line ("See page 12.") | 90° | — (no answer) | — | — | NO ANSWER |
| scan-nearblank-0.pdf p1 | scanned, blank white page | 0° | — (no answer) | — | — | NO ANSWER |
| scan-fewlines-90.pdf p1 | scanned, 3 lines (~19 words) | 90° | 90° | 5.92 | 270° | YES |
| scan-oneline-270.pdf p1 | scanned, 1 sentence (~13 words) | 270° | 270° | 2.20 | 90° | YES |
| text-4rot.pdf p1 | text layer (OSD cross-check only) | 0° | 0° | 20.95 | 0° | YES |
| text-4rot.pdf p2 | text layer (OSD cross-check only) | 90° | 90° | 19.69 | 270° | YES |
| text-4rot.pdf p3 | text layer (OSD cross-check only) | 180° | 180° | 21.86 | 180° | YES |
| text-4rot.pdf p4 | text layer (OSD cross-check only) | 270° | 270° | 26.35 | 90° | YES |

Notes:
- **No wrong answer was observed at any confidence.** Every page OSD was
  willing to answer, it answered correctly — including the lowest-confidence
  page (one sentence, 2.20).
- **Sparse pages fail safe.** On the short-line and blank pages tesseract
  exits 1 and prints `Too few characters. Skipping this page` (+ `Error
  during processing.`), emitting no orientation at all. Per spec rule 5d/11
  that maps to "leave unchanged", which is the correct behaviour for both
  pages. This is a *refusal*, not a low-confidence guess.
- Script was `Latin` on every answered page.
- Determinism: the same image run twice gives byte-identical output
  (90°, 15.71 both runs).
- DPI sensitivity: the 90° scanned page at 300 dpi also reads 90°, confidence
  17.17 vs 15.71 at 150 dpi — same answer, slightly higher confidence. The
  spec's ~150 dpi is fine; higher dpi is not needed.

## 2. Confidence threshold (spec §10 U16) — proposed value: **2.0**

**Proposal:** apply the OSD rotation when OSD returns an orientation with
confidence **≥ 2.0**; otherwise (no answer, or confidence < 2.0) leave the
page unchanged and report method `unchanged`.

**Evidence:**
- Lowest observed *correct* confidence: **2.20** (one-sentence page).
  Next: 5.92 (three lines), then 12.51–15.71 (full scanned pages).
- Observed *non-answers* produce **no confidence value at all** (exit 1),
  not a low number — so the threshold does not have to separate correct
  answers from wrong ones in this corpus; OSD itself does the refusing.
  The threshold sits in the unobserved gap (0, 2.20]: any value in that
  interval behaves identically on this corpus. 2.0 is chosen just below the
  lowest observed correct value, with a small margin, while still rejecting a
  hypothetical degenerate near-zero answer.
- The threshold is **not** a probability and not on a 0–100 scale. Observed
  range on answered pages: 2.20–26.35. Do not present it to users as a
  percentage.

**Failure mode if the threshold is wrong:**
- *Too high (e.g. 10):* real rotated pages with little text stay sideways —
  a silent false negative the user must fix by hand. Measured on this
  corpus: a threshold of 10 would have discarded 2 of the 6 scanned
  detections (5.92 and 2.20) while keeping only full pages.
- *Too low (e.g. 0 — accept any answer):* a noisy real-world page could
  yield a *wrong* low-confidence answer and get rotated incorrectly, which
  is worse than leaving it unchanged. No such case exists in this corpus,
  so that risk is **unquantified here**.
- **Required follow-up (U16 is only partly closed):** re-tune on a real
  corpus before shipping — real scans (noise, skew, handwriting, forms,
  non-Latin scripts, tables, mixed orientations) may produce wrong answers
  at low confidence that this clean synthetic corpus cannot produce. If the
  real corpus shows wrong answers above 2.0, raise the threshold to sit
  above them; if it shows correct answers below 2.0, keep 2.0 and rely on
  OSD's own refusal. The threshold value must always be recorded with the
  tesseract + tessdata versions above.

  **Update 2026-12-05 (M11c) — U16 CLOSED.** The re-tune ran on a real
  corpus (tesseract 5.3.4 + osd.traineddata 1:4.1.0-2): 38 OSD
  measurements — the boss's real 6-page scan at all four displayed
  orientations (24), the same file already rotated upright (6), and the
  synthetic scan fixtures (8). Result: 35 correct, 1 wrong, 2 refusals
  (low-text and blank pages — OSD refuses, no confidence at all).
  Lowest correct confidence 2.09 (already-upright table pages),
  highest wrong 0.93 — the threshold 2.0 sits inside the measured gap
  (0.93, 2.09], accepts every correct answer and rejects the one wrong
  answer, so it is **KEPT at 2.0**. Raw results:
  `spikes/spike-a-osd/u16-retune-results.json`; full record in
  CHANGELOG M11c. Note the bundled Tesseract is 5.4.0 (M11c A2), one
  minor version above the tuned 5.3.4 — the Windows smoke test
  re-checks OSD on the boss's scan against the bundled build.

## 3. Mapping rules — both CONFIRMED (with one required clarification)

### 3a. Text vote: final `/Rotate` EQUALS θ — CONFIRMED

Convention established by this spike (see §6, issue 1 — the spec does not
state it): θ is the baseline angle measured **counter-clockwise in PDF user
space (y-up)**. Under that convention a page displaying 90° CW has
θ = 270, and the spec's rule (final `/Rotate` = θ = 270) renders it upright.

Verification (render → apply `/Rotate` → re-render → OSD must read 0°):

| Variant | Content displays | Stored `/Rotate` | Re-render OSD | Result |
|---|---|---|---|---|
| text-corr-90.pdf | 90° CW | 270 (spec rule 6) | 0° (conf 23.25) | PASS |
| text-corr-270.pdf | 270° CW | 90 (spec rule 6) | 0° (conf 23.22) | PASS |
| text-wrong-90.pdf | 90° CW | 90 (the (360−θ) mapping) | 180° (conf 21.04) | PASS as negative control — the old mapping leaves the page 180° off |
| scan-corr-180.pdf | 180° | 180 (spec rule 8) | 0° (conf 15.86) | PASS |

The (360−θ) mapping is confirmed WRONG for 90°/270°: for θ = 270 it gives
90, which applied to a 90°-CW page leaves it displaying 180° (observed).
It coincides with the correct rule only at θ = 0 and θ = 180, which is why
the error is easy to miss.

### 3b. OSD: delta = (360 − O) mod 360 — CONFIRMED

Concrete example (spec step 5): a page displaying 90° CW. OSD reports
O = 90, confidence 15.71. Delta = (360 − 90) mod 360 = 270. Applying
`/Rotate` 270 (text-corr-90.pdf) renders the page upright — OSD on the
corrected render reads 0°. The same check passes for 270° (delta 90) and
180° (delta 180, scan-corr-180.pdf). Every row of the results table has
`implied delta == true rotation`.

### 3c. Text-vote input data exists — PROVED (vote itself not implemented)

`pdftotext -bbox` on text-4rot.pdf yields word boxes from which the dominant
baseline angle is recoverable for all four rotations (147/147/147/136 words):

| Page | True | Median word box (w×h) | Reading travel | Recovered angle |
|---|---|---|---|---|
| p1 | 0° | 26.0 × 12.0 | rightward (dx +169, dy 0) | 0° |
| p2 | 90° CW | 12.0 × 26.0 | downward (dx 0, dy +169) | 90° CW |
| p3 | 180° | 26.0 × 12.0 | leftward (dx −168, dy 0) | 180° |
| p4 | 270° CW | 12.0 × 25.6 | upward (dx 0, dy −119) | 270° CW |

Box aspect (wide vs tall) separates {0°, 180°} from {90°, 270°}; travel
direction separates within each pair. The vote's inputs exist; implementing
the length-weighted vote is straightforward from here.

## 4. T-ORG-09 black-box vectors (as far as this harness allows)

| Vector | Expectation | Result |
|---|---|---|
| 3 — Auto-Rotate, 4-page text PDF at 0°/90°/180°/270° | final `/Rotate` 0/90/180/270, method `text-vote`, all upright | **PASS (harness-level).** Angles provably recoverable from bbox (§3c) and the θ→`/Rotate` mapping verified end-to-end by corrected renders (§3a). The vote implementation itself is not part of this spike, so method attribution (`text-vote`) cannot be observed yet. |
| 4 — Auto-Rotate, scanned page displayed upside down | corrected to upright, method `osd` | **PASS.** scan-4rot p3: OSD 180° @ 12.51, delta 180; corrected variant renders upright (OSD 0°). |
| 6 — Auto-Rotate, already-upright text PDF | every page rotation 0, method `text-vote` | **PASS (harness-level).** p1 bbox angle is 0°; OSD cross-check reads 0° @ 20.95. Same caveat as vector 3 re method attribution. |
| 5 — damaged middle page, others rotated | job completes, good pages corrected, damaged page `failed`/unchanged | **NOT TESTED.** No tool/job implementation exists yet in this spike; page-level failure handling cannot be observed. Needs the real Auto-Rotate job. |
| 1, 2 — manual rotate | — | Not in scope for an OSD spike (no tool implementation). |

## 5. Conditions on the GO verdict

1. Threshold **2.0** is adopted with the versions in the header, and U16 is
   re-tuned on a real scanned corpus before ship (§2).
2. The OCR adapter treats an OSD **no-answer** (nonzero exit, no orientation
   line — observed as `Too few characters. Skipping this page`) as a normal
   "unchanged" outcome, never as a job failure (see §6, issue 5).
3. The spec is amended to define θ's convention (§6, issue 1) before the
   text-vote is implemented — this is the one place a misreading silently
   produces 90°/270° swaps.

No alternative engine is needed: the spec's fallbacks (ocrs 4-rotation
scoring) are not required. ocrs remains fallback-only per §3.2 — it has no
orientation API and would cost 4× the OCR work.

## 6. Spec issues found (do not silently work around)

1. **θ's angle convention is undefined (T-ORG-09 rule 6, arch §2.7 rule 7).**
   Rule 6 ("final `/Rotate` EQUALS θ") is correct only if θ is the baseline
   angle measured counter-clockwise in PDF user space (y-up). If an
   implementer instead measures θ clockwise from upright on screen (θ =
   displayed rotation O), rule 6 is wrong and swaps 90°/270°. The spec must
   state the convention explicitly, e.g.: "θ is the angle of the text
   baseline direction in PDF user space, measured counter-clockwise from the
   +x axis; equivalently, the angle such that a page whose text displays R°
   clockwise has θ = (360 − R) mod 360."
2. **U16 only partly closed.** The threshold 2.0 is tuned on 8 answered
   synthetic pages, all correct; the false-positive side is unmeasured
   (§2). Keep U16 open until a real-corpus re-tune.
3. **§3.2 "40 out of 40 pages upright in independent testing" is unverifiable
   from the spec** — no source, corpus, or version is cited. This spike's
   8/8 is consistent with it but far smaller; do not treat 40/40 as
   established evidence.
4. **U-03 (text-vote tie-breaking) still UNDETERMINED** — untouched by this
   spike; a tie must still never rotate a page without a defined rule.
5. **OSD no-answer is not named in the spec.** Tesseract refuses sparse
   pages with exit 1 and no orientation output. The spec should state that
   this is a normal "no answer → unchanged" outcome (rules 5d/11), not a
   per-page `failed` and not a job error.
6. **U-20 (confidence values) still UNDETERMINED.** The per-page result
   (rule 12) requires a `confidence` for `text-vote` pages too, but a vote
   has no natural confidence. This spike does not resolve it; suggest
   defining it as vote share or marking text-vote confidence separately.
7. **Confidence scale undocumented.** OSD confidence here spans 2.20–26.35
   (tesseract-internal scale, not 0–100). Any spec text quoting the
   threshold must name the tesseract + tessdata versions with it.

## 7. Fixture manifest & reproduction

Full manifest (files, pages, rotations, ground truth, md5): `fixtures/MANIFEST.md`.

```sh
# 1. Check OSD data is present (already installed on this VM; no install needed)
tesseract --list-langs        # must list: eng, osd
tesseract --version           # 5.3.4, leptonica-1.82.0

# 2. Rebuild fixtures (fresh generation, no copied files)
cd ~/workspace/pdf-all-in-one-247/spikes/spike-a-osd
python3 gen_fixtures.py

# 3. Run the whole harness (renders 150 dpi gray, runs OSD, builds mapping
#    variants, writes osd-results.json)
python3 run_osd.py

# 4. Single-page manual check
pdftoppm -r 150 -gray -png -f 2 -l 2 ~/workspace/pdf-all-in-one-247/fixtures/scan-4rot.pdf /tmp/p2
tesseract /tmp/p2-2.png stdout --psm 0
# expect: Orientation in degrees: 90 / Orientation confidence: 15.71 / Script: Latin

# 5. Text-vote input check
pdftotext -bbox ~/workspace/pdf-all-in-one-247/fixtures/text-4rot.pdf /tmp/bbox.html
```

## 8. Harness notes (for the record)

- One self-inflicted harness bug occurred and was fixed: the first
  `scan-corr-180.pdf` was built without a stored `/Rotate` (the scanned-PDF
  builder initially had no rotate-entries parameter), so it re-read 180° and
  looked like a spec failure. After the fix it reads 0° (conf 15.86). The
  corrected value is what `osd-results.json` now holds.
- Fixture text pages draw rotation inside the content stream with `/Rotate`
  0; scanned pages rotate the raster and use a matching landscape/portrait
  MediaBox. Both are realistic ways a rotated page occurs in the wild, and
  OSD sees only the rendered pixels, so the difference does not affect the
  OSD results. The text-page renders were also OSD-run as a cross-check
  (spec runs OSD only when the text vote has no answer; the cross-check is
  extra evidence, not the specified path).
