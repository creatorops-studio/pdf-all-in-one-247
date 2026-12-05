# Fixture manifest — Spike A (Tesseract OSD verification)

Generated 2026-12-04 by `spikes/spike-a-osd/gen_fixtures.py` (pure Python + PIL;
hand-written minimal PDFs, no PDF library, no copied files). All prose is
freshly written for this spike. Regenerate with: `python3
spikes/spike-a-osd/gen_fixtures.py` (run from anywhere; paths are absolute).

Ground-truth convention: "displays R° CW" = the page as rendered on screen is
rotated R degrees clockwise away from upright. Verified visually on renders
(text p2 = 90° CW, scan p3 = 180°) and by OSD results.

| File | Pages | Content | Displayed rotation per page | md5 |
|---|---|---|---|---|
| `text-4rot.pdf` | 4 | Real text layer (Helvetica Type1, Tm rotation, `/Rotate` 0), 13 lines/page | p1 0°, p2 90°, p3 180°, p4 270° | `0b6909fd45a3aca51f6ac88f8bf122da` |
| `scan-4rot.pdf` | 4 | Image-only, no text layer (DejaVu Sans raster, FlateDecode RGB); portrait MediaBox for 0°/180°, landscape for 90°/270° | p1 0°, p2 90°, p3 180°, p4 270° | `bc750fb28b63d96210e8a8725c04fa97` |
| `scan-lowtext-90.pdf` | 1 | Image-only, one short line ("See page 12.") | p1 90° | `d38eede5b3f6a7a6e2f129e0f502808b` |
| `scan-nearblank-0.pdf` | 1 | Image-only, completely blank white page | p1 0° (nothing to detect) | `79df9664efc9fd1966c92939e8419cbb` |
| `scan-fewlines-90.pdf` | 1 | Image-only, 3 lines (~19 words) — threshold probe | p1 90° | `f62e2f0485507bc39ee780ded74c6ba4` |
| `scan-oneline-270.pdf` | 1 | Image-only, 1 full sentence (~13 words) — threshold probe | p1 270° | `d751590ca23a471aed8babbf2bea4145` |

Sizes: text-4rot 8,050 B; scan-4rot 445,033 B; lowtext 10,609 B; nearblank
6,832 B; fewlines 36,417 B; oneline 20,668 B. All pages Letter.

## Real-scan fixture (M11c, 2026-12-05)

| File | Pages | Content | Displayed rotation per page | md5 | sha256 |
|---|---|---|---|---|---|
| `scan-real-boss-6page.pdf` | 6 | The boss's real scanned warehouse table (Vietnamese, small text), Letter 612×792, one JPEG 1700×2200 @200 dpi per page, no text layer | all 6 pages 90° | `e8b41c68102bfa5cb112dcc50ab5e7ca` | `ec66657fa7ca067f4c545746beb9a7f2bc6106fe4fd0224386bc33cc12d711a2` |

Committed with the boss's explicit approval (2026-12-05 10:45): he knows
the file holds an internal warehouse table and the repo is public, and
still said yes — it is the real corpus the U16 threshold re-tune ran on
(CHANGELOG M11c) and the regression vector for the missing-Tesseract
silent failure (every page `Failed`, job still `Done`). OSD on the file
(tesseract 5.3.4 + osd.traineddata): all 6 pages 90°, confidence
4.15–14.53; after rotation the cross-check reads 0° on all 6 pages
(pages 5–6 at confidence 2.09 — the thinnest margin in the corpus).

## Verification variants (NOT fixtures — live in `spikes/spike-a-osd/verify/`)

Built by `spikes/spike-a-osd/run_osd.py` to check the mapping rules:

| File | Content | Stored `/Rotate` | Expected render |
|---|---|---|---|
| `text-corr-90.pdf` | text displaying 90° CW | 270 (spec rule 6: θ=270) | upright |
| `text-corr-270.pdf` | text displaying 270° CW | 90 (spec rule 6: θ=90) | upright |
| `text-wrong-90.pdf` | text displaying 90° CW | 90 (the (360−θ) mapping) | still 180° off |
| `scan-corr-180.pdf` | scan displaying 180° | 180 (spec rule 8: delta 180) | upright |

## Reproduce

```sh
cd ~/workspace/pdf-all-in-one-247/spikes/spike-a-osd
python3 gen_fixtures.py          # rebuild fixtures
python3 run_osd.py               # render 150 dpi gray + tesseract --psm 0, writes osd-results.json
```

---

# Fixture manifest — Spike B (lopdf 0.47.0 verification)

Generated 2026-12-04 by `spikes/spike-b-lopdf/gen_fixtures.py` (pure Python,
hand-written minimal PDFs with a small xref-table writer; no PDF library, no
copied files). Regenerate with: `python3 spikes/spike-b-lopdf/gen_fixtures.py`
(run from anywhere; paths are absolute). All base fixtures carry a fixed
`/ID` (needed because lopdf's R2–R4 key derivation mixes in the first `/ID`
element) and fixed `CreationDate`/`ModDate` (`D:20260101000000Z`) so merge
outputs are byte-deterministic. Passwords used in spike tests: user
`user-pass`, owner `owner-pass` (test-only constants).

| File | Pages | Content | md5 |
|---|---|---|---|
| `spike-b-base-3page.pdf` | 3 | Text pages "Spike B page one alpha / two bravo / three charlie", Title "Spike B Base Document", Author "Spike B Author" | `64c753002bf4c2a1c4209f3a5ad325ec` |
| `spike-b-base-2page.pdf` | 2 | Text pages "… page four delta / five echo", Title "Spike B Second Document" | `cc3e636cfb1926886546a893515c8a6f` |
| `spike-b-rotated-4page.pdf` | 4 | Text pages, stored `/Rotate` 90/180/270/0 | `999e84742ba2355d272b12d54101ac8d` |
| `spike-b-big-200page.pdf` | 200 | Text pages "Spike B big document page N of 200" | `c0a7d05d14ed575a50a1456c80d793e6` |
| `spike-b-zero-page.pdf` | 0 | Pages node `Count 0`, no kids | `80c861458f44da1d945fd7308966f5c3` |
| `spike-b-truncated.pdf` | 3* | First 55% of base-3page (no xref/trailer; *lopdf recovers 3 page shells, only p1 has content — see spike B report) | `02f82648bdf6bc5868e763399138c6b7` |
| `spike-b-broken-xref.pdf` | 3 | Base-3page with object-1 xref offset corrupted to 9999999999 (lopdf rebuilds the table; all content intact) | `2beada203c9702828c689444ba305e06` |
| `spike-b-no-id-3page.pdf` | 3 | Base-3page with `/ID` stripped (R2–R4 encryption must fail `MissingFileID`; V5/R6 must still work) | `2705a4179b3a93c298db60dd4ea658ad` |
| `spike-b-nested-2000.pdf` | 0* | Catalog carries a 2,000-deep nested array (`/SpikeDeep`); lopdf drops the unparsable catalog, loads Ok with 0 pages, no crash | `807f1a62b58dac91d59c54459d5fea50` |
| `spike-b-nested-20000.pdf` | 0* | Same at depth 20,000 | `ef5984dd196ed6a877af59e9559bd1d6` |
| `spike-b-nested-indirect-20000.pdf` | 0* | 20,000-deep nested array as standalone indirect object referenced by catalog | `b01f2f0522da038e13f66710069c4c3a` |
| `spike-b-nested-100000.pdf` | 0* | Same at depth 100,000 (parser fails fast, <1 s, no hang) | `964a508d7f5e980cc677501e26afe9a1` |

Sizes: base-3page 1,542 B; base-2page 1,234 B; rotated 1,896 B; big-200 65,115 B.

---

# Fixture manifest — Spike D (pdfium-render 0.9.6 verification)

Generated 2026-12-04 by `spikes/spike-d-pdfium/gen_form_fixture.py` (pure
Python, hand-written minimal PDF with a small xref-table writer; no PDF
library, no copied files). All prose is fresh for this spike.

| File | Pages | Content | md5 |
|---|---|---|---|
| `spike-d-form-1field.pdf` | 1 | Letter page, label "Name:" + one AcroForm text field `FullName`, rect [72 700 300 720], `/NeedAppearances true` | `02c7d6f89646715e5b4258de3769c4bf` |

Size: 863 B. Verified with pdfinfo (`Form: AcroForm`, 1 page) and pdftotext.

