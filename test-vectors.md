PDF All in One 247 Functional Spec v1.0 — 2026-12-04 — Apache-2.0 (spec text)

# Consolidated Black-Box Test Vectors

This file consolidates every black-box test vector from the nine group spec files. No new vectors were written and no vector's meaning was changed. All wording below is copied from the group specs (which are themselves fresh spec text under Apache-2.0). The only added prose is the section headings, the summary counts, and the gaps list.

## §0 Summary

| Group | Source file | Tools | Vectors |
|---|---|---|---|
| Convert to PDF | convert-to-pdf.md | 33 | 66 |
| Organize & Manage | organize-manage.md | 28 | 90 |
| Edit & Annotate | edit-annotate.md | 16 | 37 |
| Convert from PDF | convert-from-pdf.md | 15 | 42 |
| Compress & Optimize | compress-optimize.md | 13 | 30 |
| Sign & Security | security.md | 10 | 45 |
| View & Inspect | view-inspect.md | 5 | 19 |
| OCR / Extract / AI | ocr-ai.md | 4 | 12 |
| Other / Advanced | other-advanced.md | 2 | 8 |
| **Total** | | **126** | **349** |

**Tools with fewer than 2 vectors: none.** Every tool in every group file has at least 2 vectors (minimum observed: 2).

**Verification method:** each group file was read in full and its "Black-box test vectors" blocks were counted per tool. Counts were then cross-checked with a script that splits each file on its test-vector headings and counts the numbered/bulleted vector entries per block: Convert to PDF 33 "Normal" + 33 "Edge" = 66; Organize & Manage 90 (also stated in that file's §30 coverage check); Edit & Annotate 37; Convert from PDF 42; Compress & Optimize 30; Sign & Security 45; View & Inspect 19; OCR / Extract / AI 12 "V-" entries; Other / Advanced 8. Total 349. No exact-duplicate vectors were found within any single tool, so no deduplication was needed.

---

## §1 Convert to PDF (T-C2P-01 … T-C2P-33) — 66 vectors

### T-C2P-01 — Word to PDF

Source: convert-to-pdf.md §T-C2P-01

- Normal: a 3-page `.docx` with a heading, two paragraphs, a 2×3 table, and one embedded image → one PDF, 3 pages, heading and table text selectable, image present on the same page as in the source.
- Edge: a password-protected `.docx` supplied without a password → no PDF produced; the result reports the file as protected.

### T-C2P-02 — Excel to PDF

Source: convert-to-pdf.md §T-C2P-02

- Normal: a `.xlsx` with two sheets, the first holding a 5×4 table of values and the second a short list → one PDF containing both sheets' tables in order, values matching the source cells.
- Edge: a `.xlsx` whose first sheet holds a table 200 columns wide → the PDF must either scale the sheet to fit or split it across pages; it must not silently drop columns. (Which of the two happens is UNDETERMINED until the Phase 3 decision; the test asserts only that no column is lost.)

### T-C2P-03 — PowerPoint to PDF

Source: convert-to-pdf.md §T-C2P-03

- Normal: a 4-slide `.pptx` (title slide, two content slides with text and one image, closing slide) → one PDF, 4 pages, one slide per page in order, image present on its slide's page.
- Edge: a `.pptx` containing one hidden slide among visible slides → the PDF contains only the visible slides unless the Phase 3 design decides otherwise; the result states how many slides were converted.

### T-C2P-04 — JPG to PDF

Source: convert-to-pdf.md §T-C2P-04

- Normal: three JPG photos (one portrait, two landscape) added in a chosen order → one PDF, 3 pages, photos in the chosen order, each whole and correctly oriented.
- Edge: a run with one valid JPG and one corrupt JPG → one PDF containing only the valid photo's page, and the result reports the corrupt file as failed.

### T-C2P-05 — PNG to PDF

Source: convert-to-pdf.md §T-C2P-05

- Normal: two PNG screenshots added in order → one PDF, 2 pages, screenshots in order, text in the screenshots legible.
- Edge: a PNG with a transparent background → one PDF page on which the image content is fully visible (no content lost to transparency handling).

### T-C2P-06 — WebP to PDF

Source: convert-to-pdf.md §T-C2P-06

- Normal: two WebP images added in order → one PDF, 2 pages, images in order, each whole.
- Edge: an animated WebP file → the run either converts its first frame and states that, or rejects it with a stated reason; it must not silently produce a multi-page PDF of every frame unless that is the decided behaviour (UNDETERMINED).

### T-C2P-07 — SVG to PDF

Source: convert-to-pdf.md §T-C2P-07

- Normal: a simple SVG logo (shapes + text) → one PDF, 1 page, logo whole and sharp when zoomed.
- Edge: an SVG that references an external image file that is not present → the run reports the missing reference or fails with a stated reason; it does not produce a silently blank page.

### T-C2P-08 — BMP to PDF

Source: convert-to-pdf.md §T-C2P-08

- Normal: two BMP images added in order → one PDF, 2 pages, images in order, each whole.
- Edge: a run with one valid BMP and one 0-byte BMP → one PDF with only the valid image's page, and the result reports the empty file.

### T-C2P-09 — HEIC to PDF

Source: convert-to-pdf.md §T-C2P-09

- Normal: two HEIC phone photos (one portrait, one landscape) added in order → one PDF, 2 pages, photos in order, each whole and correctly oriented.
- Edge: a HEIC file containing a burst sequence (multiple images in one container) → the run states how many pages it produced from that one file (UNDETERMINED which count is correct until decided; the test asserts only that the count is stated and no image is silently dropped without a report).

### T-C2P-10 — TIFF to PDF

Source: convert-to-pdf.md §T-C2P-10

- Normal: one 3-page TIFF (a 3-page scan) → one PDF, 3 pages, in scan order, each page whole.
- Edge: a TIFF using a compression scheme the converter cannot read → the file fails with a stated reason (not a blank page), and the result names the file.

### T-C2P-11 — Images to PDF

Source: convert-to-pdf.md §T-C2P-11

- Normal: one JPG, one PNG, and one GIF added in that order → one PDF, 3 pages, in that order, each image whole.
- Edge: a run mixing one valid JPG, one corrupt PNG, and one unsupported RAW file → one PDF with only the JPG's page, and the result reports both the corrupt file and the unsupported file by name.

### T-C2P-12 — Text to PDF

Source: convert-to-pdf.md §T-C2P-12

- Normal: a `.txt` file of 60 lines including blank lines and a very long line → one PDF, all 60 lines present in order, long line wrapped and fully readable, no text cut off at the page edge.
- Edge: a 0-byte `.txt` file → no PDF produced; the result reports an empty input.

### T-C2P-13 — Markdown to PDF

Source: convert-to-pdf.md §T-C2P-13

- Normal: a `.md` file with a level-1 heading, a paragraph with bold text, a bulleted list, and a fenced code block → one PDF with the heading distinct, bold applied, list items in order, code block lines intact.
- Edge: a `.md` file referencing an image file that does not exist → the PDF still contains all text content, and the result reports the missing image.

### T-C2P-14 — JSON to PDF

Source: convert-to-pdf.md §T-C2P-14

- Normal: a `.json` file with a nested object (3 keys, one holding an array of 3 items) → one PDF in which all keys, values, and array items are visible and the nesting is apparent.
- Edge: a `.json` file with a missing closing brace → no PDF produced; the result reports invalid JSON.

### T-C2P-15 — XML to PDF

Source: convert-to-pdf.md §T-C2P-15

- Normal: a well-formed `.xml` file with a root element, two child elements with attributes, and text content → one PDF in which elements, attributes, and text are all visible with nesting apparent.
- Edge: an `.xml` file with a mismatched closing tag → no PDF produced; the result reports invalid XML.

### T-C2P-16 — CSV to PDF

Source: convert-to-pdf.md §T-C2P-16

- Normal: a `.csv` file with a header row and 10 data rows of 4 columns → one PDF showing a table with the header and all 10 rows, values matching the source.
- Edge: a `.csv` file with rows of inconsistent column counts → the PDF still shows every row, and the result states how the ragged rows were handled (UNDETERMINED which handling is correct until decided).

### T-C2P-17 — RTF to PDF

Source: convert-to-pdf.md §T-C2P-17

- Normal: a 2-page `.rtf` with bold headings, an italic paragraph, and a bulleted list → one PDF, 2 pages, formatting visibly applied, text selectable.
- Edge: a 0-byte `.rtf` file → no PDF produced; the result reports an empty input.

### T-C2P-18 — ODT to PDF

Source: convert-to-pdf.md §T-C2P-18

- Normal: a 2-page `.odt` with a heading, a table, and an embedded image → one PDF, 2 pages, table and image present, text selectable.
- Edge: a `.zip` file renamed to `.odt` → rejected as unsupported/corrupt, no PDF produced.

### T-C2P-19 — ODS to PDF

Source: convert-to-pdf.md §T-C2P-19

- Normal: an `.ods` with one sheet holding a 4×4 table → one PDF containing the table with matching values.
- Edge: an `.ods` with all sheets empty → no PDF produced; the result reports that no sheet had content.

### T-C2P-20 — ODP to PDF

Source: convert-to-pdf.md §T-C2P-20

- Normal: a 3-slide `.odp` with text and one image → one PDF, 3 pages, one slide per page in order.
- Edge: a corrupt `.odp` (truncated file) → conversion fails, reported as corrupt, no partial PDF kept.

### T-C2P-21 — ODG to PDF

Source: convert-to-pdf.md §T-C2P-21

- Normal: a one-page `.odg` with two shapes, a line, and a text label → one PDF, 1 page, shapes and label present in position.
- Edge: a corrupt `.odg` (truncated file) → conversion fails, reported as corrupt, no partial PDF kept.

### T-C2P-22 — EPUB to PDF

Source: convert-to-pdf.md §T-C2P-22

- Normal: a 3-chapter EPUB with two embedded images → one PDF, chapters in order, images present, text selectable.
- Edge: a DRM-protected EPUB → no PDF produced; the result reports the file as protected.

### T-C2P-23 — MOBI to PDF

Source: convert-to-pdf.md §T-C2P-23

- Normal: a 2-chapter MOBI with one embedded image → one PDF, chapters in order, image present, text selectable.
- Edge: a DRM-protected MOBI → no PDF produced; the result reports the file as protected.

### T-C2P-24 — FB2 to PDF

Source: convert-to-pdf.md §T-C2P-24

- Normal: a 2-section FB2 with one embedded image → one PDF, sections in order, image present, text selectable.
- Edge: an FB2 file with malformed XML → conversion fails, reported as corrupt, no partial PDF kept.

### T-C2P-25 — CBZ to PDF

Source: convert-to-pdf.md §T-C2P-25

- Normal: a CBZ holding 5 page images in order → one PDF, 5 pages, in archive order, each page whole.
- Edge: a CBZ holding 3 valid images and 1 corrupt image → one PDF with 3 pages, and the result reports the corrupt entry by name.

### T-C2P-26 — XPS to PDF

Source: convert-to-pdf.md §T-C2P-26

- Normal: a 3-page `.xps` with text and one image → one PDF, 3 pages, text selectable, image present.
- Edge: an `.xps` file that is actually a ZIP of unrelated files → rejected as unsupported/corrupt, no PDF produced.

### T-C2P-27 — Email to PDF

Source: convert-to-pdf.md §T-C2P-27

- Normal: an `.eml` file with headers, a two-paragraph plain-text body, and a subject line → one PDF showing sender, subject, and date plus both paragraphs in order, text selectable.
- Edge: an `.eml` file with an HTML body and no plain-text part → one PDF containing the body's readable text (no raw HTML markup shown as text).

### T-C2P-28 — WPD to PDF

Source: convert-to-pdf.md §T-C2P-28

- Normal: a 2-page `.wpd` with a heading, body text, and a table → one PDF, 2 pages, table text selectable.
- Edge: a `.wpd` file in a very old WordPerfect version the converter cannot read → reported as unsupported (not silently converted with missing content), no PDF produced.

### T-C2P-29 — WPS to PDF

Source: convert-to-pdf.md §T-C2P-29

- Normal: a 2-page `.wps` with a heading, a paragraph, and a table → one PDF, 2 pages, table text selectable.
- Edge: a `.wps` file that is actually a plain-text file renamed → rejected as unsupported, no PDF produced.

### T-C2P-30 — Pages to PDF

Source: convert-to-pdf.md §T-C2P-30

- Normal: a 2-page `.pages` document with a heading, body text, and one image → one PDF, 2 pages, image present, text selectable.
- Edge: an old-format `.pages` file that the converter cannot read → reported as unsupported (not silently converted with missing content), no PDF produced.

### T-C2P-31 — PUB to PDF

Source: convert-to-pdf.md §T-C2P-31

- Normal: a 2-page `.pub` newsletter with a headline, two text frames, and one image → one PDF, 2 pages, headline and image present in position.
- Edge: a `.pub` file in a version the converter cannot read → reported as unsupported, no PDF produced.

### T-C2P-32 — VSD to PDF

Source: convert-to-pdf.md §T-C2P-32

- Normal: a 2-page `.vsdx` flowchart (shapes + connectors + labels) → one PDF, 2 pages, shapes and connectors present, labels readable.
- Edge: a `.vsd` file in a very old Visio version the converter cannot read → reported as unsupported, no PDF produced.

### T-C2P-33 — PSD to PDF

Source: convert-to-pdf.md §T-C2P-33

- Normal: a `.psd` with two visible layers (background + text layer) → one PDF, 1 page, showing the combined image with both layers visible.
- Edge: a `.psd` with one visible layer and one hidden layer → one PDF page showing only the visible layer's content; the hidden layer's content does not appear.

---

## §2 Organize & Manage (T-ORG-01 … T-ORG-28) — 90 vectors

### T-ORG-01 — Merge PDF

Source: organize-manage.md §T-ORG-01

1. Merge a 3-page PDF and a 2-page PDF (in that order). Expect a 5-page output; pages 1–3 match the first file's pages in order, pages 4–5 match the second file's pages in order.
2. Merge three files, then reorder the list so the third file is first, and run. Expect the output to begin with the pages of the file moved to the top.
3. Merge a portrait A4 file with a landscape letter file. Expect the output to keep each page's original size and orientation (first pages portrait A4, later pages landscape letter).
4. Add the same 1-page file twice and merge. Expect a 2-page output with the page appearing twice.

### T-ORG-02 — Split PDF

Source: organize-manage.md §T-ORG-02

1. Split a 10-page PDF by ranges 1–3 and 7–10. Expect two output files: one with 3 pages, one with 4 pages; pages 4–6 appear in neither output.
2. Split a 10-page PDF into chunks of 4 pages. Expect three files with 4, 4, and 2 pages.
3. Split a 5-page PDF into one file per page. Expect five one-page files.
4. Enter overlapping ranges 1–5 and 4–8 for a 10-page PDF. Expect an error before any output is written.

### T-ORG-03 — PDF Multi Tool

Source: organize-manage.md §T-ORG-03

1. Load a 4-page PDF, delete page 2, move page 4 to position 2, rotate page 1 by 90° clockwise, and run. Expect a 3-page output: original pages 1 (rotated), 4, 3 in that order.
2. Load two 2-page PDFs, duplicate page 1 of the first file, and run. Expect a 5-page output with the duplicated page appearing twice in a row.
3. Load a 3-page PDF, extract page 2, and run. Expect a 2-page main output (original pages 1 and 3) plus a separate 1-page extracted file.
4. Load a 3-page PDF, delete page 1, undo, and run. Expect a 3-page output identical in page order to the input.

### T-ORG-04 — Duplicate & Organize

Source: organize-manage.md §T-ORG-04

1. Load a 5-page PDF, move page 5 to the front, delete page 2, and run. Expect a 4-page output in the order: original 5, 1, 3, 4.
2. Load a 2-page PDF and duplicate both pages. Expect a 4-page output: original 1, copy of 1, original 2, copy of 2.
3. Load a 3-page PDF, duplicate page 2, then delete the original page 2. Expect a 3-page output: original 1, copy of 2, original 3.

### T-ORG-05 — Extract Pages

Source: organize-manage.md §T-ORG-05

1. Extract pages 2 and 4 from a 5-page PDF in "one file" mode. Expect one 2-page output containing original pages 2 and 4, in that order.
2. Extract pages 1–3 from a 5-page PDF in "one file per page" mode. Expect three one-page files.
3. Select pages 3, 1, 3 (overlapping entries) from a 4-page PDF. Expect the output to contain pages 1 and 3 once each, with no duplicate.

### T-ORG-06 — Delete Pages

Source: organize-manage.md §T-ORG-06

1. Delete pages 2–3 from a 5-page PDF. Expect a 3-page output: original pages 1, 4, 5 in that order.
2. Delete page 1 from a 1-page PDF. Expect the run action to stay disabled.
3. Delete pages 1 and 5 from a 5-page PDF. Expect a 3-page output: original pages 2, 3, 4.

### T-ORG-07 — Add Blank Page

Source: organize-manage.md §T-ORG-07

1. Insert 1 blank page after page 2 of a 3-page PDF. Expect a 4-page output: original 1, 2, blank, 3; the blank page has the same size as page 2.
2. Insert 2 blank pages at the start of a 2-page PDF. Expect a 4-page output whose first two pages are blank.
3. Insert 1 blank page at the end of a 1-page A4 PDF with size set to Letter. Expect a 2-page output whose second page is Letter-sized and blank.

### T-ORG-08 — Reverse Pages

Source: organize-manage.md §T-ORG-08

1. Reverse a 4-page PDF. Expect a 4-page output in the order: original 4, 3, 2, 1.
2. Reverse the output of vector 1. Expect the page order to match the original document.
3. Reverse a 1-page PDF. Expect a 1-page output with the same content.

### T-ORG-09 — Rotate PDF (including 1-Click Auto-Rotate)

Source: organize-manage.md §T-ORG-09

**Auto-Rotate end-to-end verification vector (PRESENT in the group file — vector 3 below):**

1. Manual: rotate all pages of a 3-page upright PDF by 90° clockwise. Expect every page to store `/Rotate` 90 and to display sideways; the file size and page count are unchanged.
2. Manual: take a page that already stores `/Rotate` 90 and rotate it a further 90° clockwise. Expect the stored value to become 180.
3. Auto-Rotate: a 4-page PDF whose pages contain text rotated at 0°, 90°, 180°, and 270° (one page each). Expect final `/Rotate` values of 0, 90, 180, and 270 respectively, with method `text-vote` for each page, and every page displaying upright afterwards.
4. Auto-Rotate: a scanned (textless) page that is displayed upside down. Expect the page to be corrected to upright with method `osd`, and the per-page result to list that page with its final rotation and method.
5. Auto-Rotate: a PDF in which one middle page is damaged so it cannot be rendered, while the other pages are rotated. Expect the job to complete, the good pages to be corrected, and the damaged page to be listed as `failed` and left unchanged.
6. Auto-Rotate: an already-upright text PDF. Expect every page to report rotation 0 with method `text-vote` and the output to display identically to the input.

### T-ORG-10 — Rotate by Custom Degrees

Source: organize-manage.md §T-ORG-10

1. Rotate all pages of a 2-page PDF by +90°. Expect both pages to display rotated 90° clockwise, matching the result of T-ORG-09 with 90° clockwise.
2. Rotate page 1 of a 3-page PDF by +15°. Expect only page 1 to display tilted; pages 2 and 3 are unchanged.
3. Rotate a page by +10° twice in two runs. Expect the page to display rotated by 20° from the original.

### T-ORG-11 — Alternate & Mix

Source: organize-manage.md §T-ORG-11

1. Mix a 3-page file A and a 3-page file B with step 1. Expect the output order A1, B1, A2, B2, A3, B3.
2. Mix a 4-page file A and a 2-page file B with step 1. Expect A1, B1, A2, B2, A3, A4.
3. Mix a 4-page file A and a 4-page file B with step 2. Expect A1, A2, B1, B2, A3, A4, B3, B4.

### T-ORG-12 — Duplex Collate

Source: organize-manage.md §T-ORG-12

1. Build a 6-page file whose pages are fronts 1, 3, 5 followed by backs 6, 4, 2 (fronts-then-backs, backs reversed). Run with the default pattern. Expect the output order 1, 2, 3, 4, 5, 6.
2. Build a 4-page file whose pages are fronts 1, 3 followed by backs 2, 4 (backs in order). Run with pattern "fronts then backs, backs in order". Expect the output order 1, 2, 3, 4.
3. Run vector 1's file with the wrong pattern (backs in order). Expect the output order 1, 6, 3, 4, 5, 2 — that is, the tool follows the chosen pattern exactly and does not second-guess it.

### T-ORG-13 — Divide Pages

Source: organize-manage.md §T-ORG-13

1. Divide a 2-page PDF vertically. Expect a 4-page output; output pages 1–2 are the left and right halves of input page 1, pages 3–4 the halves of input page 2.
2. Divide a 1-page PDF horizontally. Expect a 2-page output: the top half first, the bottom half second, each half the height of the original.
3. Divide a PDF whose pages are portrait A4 vertically. Expect each output page to be half the width of A4 and the same height.

### T-ORG-14 — N-Up PDF

Source: organize-manage.md §T-ORG-14

1. Apply 4-up (2×2) to an 8-page PDF. Expect a 2-page output; output page 1 holds input pages 1–4 in grid order, page 2 holds 5–8.
2. Apply 2-up to a 5-page PDF. Expect a 3-page output; the third page holds input page 5 in the first cell and a blank second cell.
3. Apply 4-up with order top-to-bottom, left-to-right to a 4-page PDF. Expect input page 2 to sit below page 1 (first column), not beside it.

### T-ORG-15 — PDF Booklet

Source: organize-manage.md §T-ORG-15

1. Make a booklet from an 8-page PDF. Expect a 4-page output; output page 1 holds input pages 8 and 1; output page 2 holds 2 and 7; page 3 holds 6 and 3; page 4 holds 4 and 5.
2. Make a booklet from a 6-page PDF. Expect 2 blank pages to be added (total 8) and a 4-page output; the last input pages in the imposition are blank.
3. Make a booklet from a 4-page PDF. Expect a 2-page output with no blank pages added.

### T-ORG-16 — Posterize PDF

Source: organize-manage.md §T-ORG-16

1. Posterize a 1-page PDF into 2×2 tiles. Expect a 4-page output; the four pages together cover the whole input page, top-left, top-right, bottom-left, bottom-right in that order.
2. Posterize a 2-page PDF into 1×3 tiles. Expect a 6-page output.
3. Posterize a 1-page PDF with a 2×2 grid and an overlap set. Expect 4 pages in which the shared edge strip appears on both neighbouring tiles.

### T-ORG-17 — Combine to Single Page

Source: organize-manage.md §T-ORG-17

1. Combine a 3-page A4 PDF. Expect a 1-page output whose height is three times the A4 height and whose width is the A4 width.
2. Combine a 2-page PDF with a gap set. Expect a 1-page output whose height is the sum of the two page heights plus the gap.
3. Combine a 1-page PDF. Expect a 1-page output with the same page size and content.

### T-ORG-18 — PDF Overlay

Source: organize-manage.md §T-ORG-18

1. Overlay a 1-page letterhead onto a 3-page letter with "repeat" pairing. Expect a 3-page output, each page showing the letter text with the letterhead on top.
2. Overlay a 2-page document onto a 3-page base with "in order" pairing. Expect a 3-page output; the third page has no overlay.
3. Overlay a 1-page document onto a 1-page base of a different size. Expect a 1-page output sized as the base page.

### T-ORG-19 — Add Attachments

Source: organize-manage.md §T-ORG-19

1. Attach a small text file to a 2-page PDF. Expect a 2-page output whose embedded-file list contains the text file with its original name and size.
2. Attach two files (a text file and an image) to a PDF. Expect the output to list both attachments.
3. Try to attach a PDF to itself. Expect an error and no output file.

### T-ORG-20 — Extract Attachments

Source: organize-manage.md §T-ORG-20

1. Extract attachments from a PDF that holds two attached files. Expect a ZIP containing both files with their original names and byte-identical contents.
2. Extract a single chosen attachment from a PDF holding three. Expect only that one file to be produced.
3. Run the tool on a PDF with no attachments. Expect a "nothing to extract" report and no output.

### T-ORG-21 — Edit Attachments

Source: organize-manage.md §T-ORG-21

1. Remove one of two attachments from a PDF. Expect an output whose embedded list holds only the other attachment, with pages unchanged.
2. Remove all attachments from a PDF holding three. Expect an output with no embedded files and the same page count as the input.
3. Open a PDF with no attachments. Expect an empty list and a disabled run action.

### T-ORG-22 — PDF OCG (Layers)

Source: organize-manage.md §T-ORG-22

1. Hide one of two layers in a layered PDF and save. Expect the output to list that layer as hidden and the other as visible, with the same page count.
2. Delete one layer from a two-layer PDF. Expect the output to hold only the remaining layer.
3. Add a layer named with a fresh name to a PDF with no layers. Expect the output to list exactly one (empty) layer.

### T-ORG-23 — Edit Bookmarks

Source: organize-manage.md §T-ORG-23

1. Add a bookmark titled with a fresh title pointing at page 3 of a 5-page PDF that has no bookmarks. Expect the output's bookmark tree to hold exactly that one entry pointing at page 3.
2. Delete a parent bookmark that has two children, choosing to move the children up. Expect the output to hold the two children as top-level entries.
3. Export the bookmarks of a PDF that has a three-level bookmark tree. Expect the exported file to hold all entries with their nesting and destination pages.

### T-ORG-24 — Table of Contents

Source: organize-manage.md §T-ORG-24

1. Build a contents page for a 10-page PDF with bookmarks on pages 1, 4, and 7, inserted at the start. Expect an 11-page output; the contents page lists three entries with page numbers 2, 5, and 8 (shifted by the inserted page).
2. Build a contents page for a PDF whose bookmarks nest two levels deep. Expect the second-level entries to appear indented under their parents.
3. Run the tool on a PDF with no bookmarks. Expect the run action to stay disabled.

### T-ORG-25 — Page Numbers

Source: organize-manage.md §T-ORG-25

1. Number all pages of a 5-page PDF starting at 1, bottom centre. Expect each page to show its own number (1–5) at the bottom centre.
2. Number pages 2–4 of a 5-page PDF starting at 10. Expect pages 2, 3, 4 to show 10, 11, 12; pages 1 and 5 show no number.
3. Number all pages of a 3-page PDF starting at 1, then run the tool again on the output starting at 1. Expect each page to show two numbers (the tool does not remove the earlier stamp).

### T-ORG-26 — Add Page Labels

Source: organize-manage.md §T-ORG-26

1. Label pages 1–2 of a 5-page PDF with lowercase Roman starting at i, and pages 3–5 with plain digits starting at 1. Expect the page labels to read i, ii, 1, 2, 3.
2. Label all pages of a 3-page PDF with uppercase letters starting at A. Expect labels A, B, C.
3. Enter overlapping ranges 1–3 and 3–5. Expect an error before any output is written.

### T-ORG-27 — Bates Numbering

Source: organize-manage.md §T-ORG-27

1. Bates-stamp a 3-page PDF with prefix "ABC", starting number 1, 6 digits, bottom right. Expect the pages to show ABC000001, ABC000002, ABC000003.
2. Bates-stamp two files (2 pages and 1 page) with scope "across all files", starting at 100, 4 digits, no prefix. Expect the numbers 0100, 0101, 0102 across the three pages in file order.
3. Bates-stamp the same 2-page file with scope "per file" twice in a row (two runs). Expect the second run to add a second stamp to each page.

### T-ORG-28 — Fix Page Size

Source: organize-manage.md §T-ORG-28

1. Fix a PDF with A4 and Letter pages to A4 with "scale to fit". Expect every output page to be A4-sized, with the Letter pages' content scaled to fit.
2. Fix a PDF with A4 and Letter pages to A4 with "keep size and centre". Expect every output page to be A4-sized and the Letter content to appear at its original size, centred.
3. Fix a PDF whose pages are already all A4 to A4. Expect an output with all pages still A4 and the same page count.

---

## §3 Edit & Annotate (T-EDT-01 … T-EDT-16) — 37 vectors

### T-EDT-01 — PDF Editor

Source: edit-annotate.md §T-EDT-01

1. Input: a 3-page PDF with plain text. Action: highlight two words on page 1, add a sticky-note comment on page 2, save. Expected: output PDF has 3 pages; page 1 contains one highlight annotation covering exactly those words; page 2 contains one text annotation with the comment text; page 3 is unchanged.
2. Input: a 1-page PDF. Action: draw one freehand stroke, undo it, save. Expected: output PDF is identical in page count and contains no annotation added by the session (the undone stroke is gone).
3. Input: a PDF that already contains one highlight annotation. Action: open, select the existing highlight, delete it, save. Expected: output PDF contains no highlight annotation on that page.

### T-EDT-02 — Edit PDF Text

Source: edit-annotate.md §T-EDT-02

1. Input: a 1-page PDF containing the sentence "The cat sat on the mat." Action: change "cat" to "dog", save. Expected: output page text reads "The dog sat on the mat."; the text remains selectable document text; page count is unchanged.
2. Input: a 1-page PDF containing a short paragraph. Action: replace the whole paragraph with a much longer paragraph, save. Expected: the output contains the new wording as document text; the behaviour for overflow is as specified once §17 item for rule 5 is resolved (this vector is currently expected to expose the undetermined overflow rule).
3. Input: a scanned-image PDF with no text layer. Action: click on the image text. Expected: the editor reports that there is no editable text and does not enter text-editing mode.

### T-EDT-03 — Crop PDF

Source: edit-annotate.md §T-EDT-03

1. Input: a 2-page PDF, each page A4 with a 25 mm white margin and text inside. Action: crop 20 mm from all sides on all pages. Expected: output has 2 pages; each page's size is smaller by 40 mm in each dimension; the text is fully visible.
2. Input: a 1-page PDF. Action: attempt a zero-size crop. Expected: the tool refuses to run and explains that the crop area must have a size; no output file is produced.

### T-EDT-04 — Add Watermark

Source: edit-annotate.md §T-EDT-04

1. Input: a 2-page PDF. Action: text watermark "DRAFT", centred, 45°, 30% opacity, all pages. Expected: output has 2 pages; both pages show the watermark text; the original page text is still present and selectable.
2. Input: a 1-page PDF. Action: choose Image watermark but pick no image, then run. Expected: the tool refuses to run and explains that an image must be chosen; no output file is produced.

### T-EDT-05 — Add Stamps

Source: edit-annotate.md §T-EDT-05

1. Input: a 1-page PDF. Action: place one built-in stamp in the middle of the page, save. Expected: output has 1 page containing one stamp annotation; the page's original content is unchanged.
2. Input: a 1-page PDF. Action: place a stamp, then delete it, then save. Expected: output contains no stamp annotation added by the session.

### T-EDT-06 — Header & Footer

Source: edit-annotate.md §T-EDT-06

1. Input: a 3-page PDF. Action: footer text with a page-number placeholder, bottom-centre, all pages. Expected: output has 3 pages; each page shows a footer with its own page number (1, 2, 3 in order); the original page content is unchanged.
2. Input: a 1-page PDF. Action: leave both header and footer empty, then run. Expected: the tool refuses to run and explains that header or footer text is needed; no output file is produced.

### T-EDT-07 — Sign PDF

Source: edit-annotate.md §T-EDT-07

1. Input: a 1-page PDF. Action: draw a signature (any strokes), place it at the bottom of the page, save. Expected: output has 1 page; the page shows the signature image at the placed position; the original content is unchanged.
2. Input: a 1-page PDF. Action: choose Typed signature but leave the text empty, then try to place it. Expected: the tool refuses and explains that signature text is needed; no signature is placed.

### T-EDT-08 — Create PDF Form

Source: edit-annotate.md §T-EDT-08

1. Input: a 1-page blank PDF. Action: place a text field named for a person's name and a checkbox, save. Expected: output has 1 page; it contains two AcroForm fields of the expected types at the placed positions; a PDF reader can type into the text field and tick the checkbox.
2. Input: a 1-page blank PDF. Action: place two text fields with the same name. Expected: the second field is rejected with an explanation naming the duplicate; only one field with that name exists.
3. Input: a 1-page blank PDF. Action: place a dropdown field with no choices, then save. Expected: the tool refuses to save the field and explains that choices are needed.

### T-EDT-09 — PDF Form Filler

Source: edit-annotate.md §T-EDT-09

1. Input: a 1-page PDF form with one text field, one checkbox, and one dropdown with two choices. Action: type a value, tick the checkbox, pick the second choice, save. Expected: output form holds all three entered values; the fields remain fillable.
2. Input: a 1-page PDF with no form fields. Action: open in the form filler. Expected: the tool reports that the file has no fields to fill and produces no output file.
3. Input: a 1-page PDF form with one required text field. Action: leave the required field empty and save. Expected: the tool warns that a required field is empty and asks whether to save anyway or go back.

### T-EDT-10 — Invert Colors

Source: edit-annotate.md §T-EDT-10

1. Input: a 1-page PDF with black text on a white background. Action: invert all pages. Expected: output has 1 page; the text is still selectable; the page background is dark and the text is light.
2. Input: a 2-page PDF. Action: invert page 2 only. Expected: output has 2 pages; page 1 is unchanged; page 2 is inverted.

### T-EDT-11 — Adjust Colors

Source: edit-annotate.md §T-EDT-11

1. Input: a 1-page PDF with a colour image. Action: set saturation to −100 (greyscale), all pages. Expected: output has 1 page; the page renders in greyscale; the text is still selectable.
2. Input: a 1-page PDF. Action: leave all adjustments at zero and run. Expected: the tool reports that nothing would change (see §11.6).

### T-EDT-12 — Background Color

Source: edit-annotate.md §T-EDT-12

1. Input: a 1-page PDF with black text on white. Action: set the background to light blue, all pages. Expected: output has 1 page; the page background is light blue; the text is unchanged and selectable.
2. Input: a 2-page PDF. Action: set a background colour on page 1 only. Expected: output has 2 pages; page 1 has the new background; page 2 is unchanged.

### T-EDT-13 — Change Text Color

Source: edit-annotate.md §T-EDT-13

1. Input: a 1-page PDF with black body text. Action: change all text to red. Expected: output has 1 page; the text reads the same and is selectable; its colour is red.
2. Input: a 1-page PDF with black text and one blue heading. Action: recolour only blue text to green. Expected: output has 1 page; the heading is green; the black body text is unchanged.

### T-EDT-14 — Scanner Effect

Source: edit-annotate.md §T-EDT-14

1. Input: a 1-page clean digital PDF (black text on white). Action: apply the scanner effect at Medium strength. Expected: output has 1 page; the page visibly differs from the input (scanned appearance); page size is unchanged.
2. Input: a 2-page PDF. Action: apply the effect to page 2 only. Expected: output has 2 pages; page 1 is unchanged; page 2 shows the scanned appearance.

### T-EDT-15 — Remove Annotations

Source: edit-annotate.md §T-EDT-15

1. Input: a 1-page PDF containing one highlight annotation and one sticky-note comment. Action: remove all annotations. Expected: output has 1 page; it contains no annotations; the page text is unchanged and selectable.
2. Input: a 1-page PDF containing one highlight and one link annotation. Action: remove only highlights. Expected: output has 1 page; the highlight is gone; the link annotation is still present.

### T-EDT-16 — Remove Blank Pages

Source: edit-annotate.md §T-EDT-16

1. Input: a 5-page PDF where pages 2 and 4 are completely empty. Action: remove blank pages, confirm. Expected: output has 3 pages, containing the original pages 1, 3 and 5 in order, with content unchanged.
2. Input: a 3-page PDF with no blank pages. Action: remove blank pages. Expected: the tool reports that no blank pages were found and produces no output file.
3. Input: a 2-page PDF where both pages are empty. Action: remove blank pages. Expected: the tool refuses to delete all pages and explains why; no output file is produced.

---

## §4 Convert from PDF (T-CFP-01 … T-CFP-15) — 42 vectors

### T-CFP-01 — PDF to JPG

Source: convert-from-pdf.md §T-CFP-01

1. Input: a 3-page text PDF, page size A4, default options. Expected: 3 JPG files, named `…-1.jpg` … `…-3.jpg` (zero-padded per §0.7), each readable as a JPG, each with pixel dimensions consistent with A4 at 150 DPI, and the text visible in each image.
2. Input: a 1-page PDF containing a colour photograph, run at a higher resolution than default. Expected: 1 JPG file, larger in pixel dimensions and file size than the same page converted at the default resolution.
3. Input: a scanned (image-only) 2-page PDF. Expected: 2 JPG files; the scanned content is visible in both.

### T-CFP-02 — PDF to PNG

Source: convert-from-pdf.md §T-CFP-02

1. Input: a 3-page text PDF, default options. Expected: 3 PNG files with the correct naming pattern, each readable as a PNG, text sharp and legible.
2. Input: a 1-page PDF with a transparent region (for example a page whose background is transparent). Expected: 1 PNG file whose transparent region is preserved as transparency rather than filled white. (If the reference behaviour cannot be confirmed, this vector is UNDETERMINED — see §16.)
3. Input: a 1-page PDF converted at a higher resolution than default. Expected: 1 PNG file with proportionally larger pixel dimensions than the default-resolution conversion of the same page.

### T-CFP-03 — PDF to WebP

Source: convert-from-pdf.md §T-CFP-03

1. Input: a 2-page text PDF, default options. Expected: 2 WebP files with the correct naming pattern, each readable as a WebP image, text legible.
2. Input: a 1-page PDF with a colour photograph, default options. Expected: 1 WebP file, smaller in file size than a PNG conversion of the same page at the same resolution (if lossy mode is the default).

### T-CFP-04 — PDF to BMP

Source: convert-from-pdf.md §T-CFP-04

1. Input: a 2-page text PDF, default options. Expected: 2 BMP files with the correct naming pattern, each readable as a BMP image, text legible.
2. Input: a 1-page PDF with a solid colour block. Expected: 1 BMP file whose pixel values in the block region match the source colour (within rendering tolerance), demonstrating that BMP output is uncompressed.

### T-CFP-05 — PDF to TIFF

Source: convert-from-pdf.md §T-CFP-05

1. Input: a 3-page text PDF, default options. Expected: 3 TIFF files with the correct naming pattern, each readable as a TIFF image, text legible.
2. Input: a 1-page PDF converted at a higher resolution than default. Expected: 1 TIFF file with proportionally larger pixel dimensions than the default-resolution conversion of the same page.

### T-CFP-06 — PDF to SVG

Source: convert-from-pdf.md §T-CFP-06

1. Input: a 1-page PDF containing only simple vector shapes (rectangles, lines) and text. Expected: 1 SVG file that opens in a vector viewer, with the shapes present and correctly positioned, and that scales cleanly when enlarged.
2. Input: a 2-page PDF where page 1 is vector content and page 2 is a scanned image. Expected: 2 SVG files; page 1's output contains vector elements; page 2's output contains the scanned image as embedded raster data and no invented text.
3. Input: a 1-page PDF with a photograph. Expected: 1 SVG file containing the photograph as embedded raster data.

### T-CFP-07 — PDF to Word

Source: convert-from-pdf.md §T-CFP-07

1. Input: a 2-page PDF with headings, paragraphs, and a simple table, all with a real text layer. Expected: 1 `.docx` file that opens in a word processor; the text is present and editable (not images); the table content is present.
2. Input: a 1-page scanned (image-only) PDF. Expected: the tool reports that no text could be found on the page and does not claim success with an empty document.
3. Input: a 1-page PDF with bold and italic text. Expected: 1 `.docx` file in which the bold and italic styling is preserved where it can be inferred, and the text itself is present in all cases.

### T-CFP-08 — PDF to Excel

Source: convert-from-pdf.md §T-CFP-08

1. Input: a 1-page PDF containing a single bordered table (3 columns × 4 rows) with a text layer. Expected: 1 `.xlsx` file that opens in a spreadsheet application; the table values appear in the correct rows and columns.
2. Input: a 1-page PDF containing paragraphs of text and no tables. Expected: 1 `.xlsx` file containing the text, plus a report that no tables were found.
3. Input: a 1-page scanned (image-only) PDF. Expected: the tool reports that no content could be found and does not claim success with an empty spreadsheet.

### T-CFP-09 — PDF to CSV

Source: convert-from-pdf.md §T-CFP-09

1. Input: a 1-page PDF containing a single bordered table (3 columns × 4 rows) with a text layer. Expected: 1 CSV file; parsing it yields the same 4 rows and 3 columns with the same values.
2. Input: a 1-page PDF containing a table whose cells include commas and quoted text. Expected: 1 CSV file that parses back to the original cell values exactly.
3. Input: a 1-page PDF with text and no tables. Expected: the tool reports that no tables were found.

### T-CFP-10 — PDF to JSON

Source: convert-from-pdf.md §T-CFP-10

1. Input: a 2-page PDF with headings and paragraphs and a text layer. Expected: 1 JSON file that parses; it contains the text of both pages in order.
2. Input: a 1-page PDF containing a simple table. Expected: 1 JSON file in which the table's rows and columns are represented as structured data (per rule 3), not as one flat string.
3. Input: a 1-page scanned (image-only) PDF. Expected: 1 JSON file (or a report, per rule 5's structure decision) that makes clear no text was found on the page, rather than an empty result presented as success.

### T-CFP-11 — PDF to Markdown

Source: convert-from-pdf.md §T-CFP-11

1. Input: a 2-page PDF with a heading, paragraphs, a bullet list, and bold text, all with a text layer. Expected: 1 `.md` file containing the text in order, with the heading, list, and bold styling expressed in Markdown.
2. Input: a 1-page PDF containing a simple bordered table. Expected: 1 `.md` file in which the table appears as a Markdown table with the correct rows and columns.
3. Input: a 1-page scanned (image-only) PDF. Expected: the tool reports that no text could be found on the page.

### T-CFP-12 — PDF to Text

Source: convert-from-pdf.md §T-CFP-12

1. Input: a 3-page PDF with ordinary paragraphs and a text layer. Expected: 1 `.txt` file containing the full text of all three pages in order, with no words missing and no words added.
2. Input: a 2-page PDF where page 1 has text and page 2 is a scanned image with no text layer. Expected: 1 `.txt` file containing page 1's text, plus a report that page 2 had no extractable text.
3. Input: a 1-page PDF whose text includes accented characters and punctuation. Expected: 1 `.txt` file (UTF-8) in which those characters appear correctly.

### T-CFP-13 — PDF to CBZ

Source: convert-from-pdf.md §T-CFP-13

1. Input: a 3-page PDF, default options. Expected: 1 `.cbz` file that opens as a ZIP archive containing 3 image files in page order, each readable as an image.
2. Input: a 1-page PDF. Expected: 1 `.cbz` file containing exactly 1 image file.
3. Input: a 5-page PDF run with a subset of pages selected (pages 2–3). Expected: 1 `.cbz` file containing exactly the 2 selected pages' images, in order.

### T-CFP-14 — PDFs to ZIP

Source: convert-from-pdf.md §T-CFP-14

1. Input: three PDFs named `a.pdf`, `b.pdf`, `c.pdf`. Expected: 1 ZIP file containing exactly those three files, unchanged (byte-identical to the inputs), in the order given.
2. Input: two PDFs with the same file name from different folders. Expected: the ZIP contains both files without one overwriting the other, or the tool warns the user before proceeding.
3. Input: a single PDF. Expected: the tool reports that at least two files are needed (or produces a one-entry ZIP, per the UNDETERMINED point above — the test must be re-run once the behaviour is decided).

### T-CFP-15 — PDF to Greyscale

Source: convert-from-pdf.md §T-CFP-15

1. Input: a 2-page PDF with coloured text, coloured shapes, and a colour photograph. Expected: 1 PDF file with 2 pages; rendering any page shows only shades of grey (no colour pixels beyond a small tolerance); the text is still selectable.
2. Input: a 1-page PDF that is already entirely greyscale. Expected: 1 PDF file with 1 page, equivalent in appearance to the input.
3. Input: a 2-page PDF converted with only page 1 selected. Expected: 1 PDF file with 2 pages; page 1 is greyscale and page 2 retains its original colour.

---

## §5 Compress & Optimize (T-CMP-01 … T-CMP-13) — 30 vectors

### T-CMP-01 — Compress PDF

Source: compress-optimize.md §T-CMP-01

1. A 10-page PDF with photographs (input about 5 MB): run at Medium quality. Assert output is smaller than input, opens in a standard PDF reader, has 10 pages, and renders the same page count and dimensions.
2. A text-only 3-page PDF (input about 40 KB): run at Low quality. Assert output size is not larger than input and the text of all 3 pages is still selectable and identical.
3. A 1-page PDF containing a single embedded image used on two pages (duplicated image): run at High quality. Assert output is smaller than input.

### T-CMP-02 — Compress to 100 KB

Source: compress-optimize.md §T-CMP-02

1. A 2 MB photo-heavy PDF: run. Assert output size is at most 100 KB, opens, and has the same page count as the input.
2. A 60 KB text-only PDF: run. Assert output size is at most 100 KB and the text is unchanged and selectable.
3. A 20 MB scanned document that cannot reach 100 KB without destroying legibility: run. Assert an output file is still produced, its size is smaller than the input, and the result reports the target was not reached.

### T-CMP-03 — Compress to 200 KB

Source: compress-optimize.md §T-CMP-03

1. A 3 MB photo-heavy PDF: run. Assert output size is at most 200 KB, opens, and has the same page count.
2. A 150 KB text-and-image PDF: run. Assert output size is at most 200 KB and the text is unchanged and selectable.

### T-CMP-04 — Compress to 500 KB

Source: compress-optimize.md §T-CMP-04

1. A 4 MB photo-heavy PDF: run. Assert output size is at most 500 KB, opens, and has the same page count.
2. A 400 KB mixed text-and-image PDF: run. Assert output size is at most 500 KB and renders identically.

### T-CMP-05 — Compress to 1 MB

Source: compress-optimize.md §T-CMP-05

1. A 6 MB photo-heavy PDF: run. Assert output size is at most 1 MB, opens, and has the same page count.
2. An 800 KB text-heavy PDF: run. Assert output size is at most 1 MB and the text is unchanged and selectable.

### T-CMP-06 — Compress to 2 MB

Source: compress-optimize.md §T-CMP-06

1. An 8 MB photo-heavy PDF: run. Assert output size is at most 2 MB, opens, and has the same page count.
2. A 1.5 MB mixed PDF: run. Assert output size is at most 2 MB and renders identically.

### T-CMP-07 — Compress for Email

Source: compress-optimize.md §T-CMP-07

1. A 5 MB photo-heavy PDF: run. Assert output size is at most the email target size, opens, and has the same page count.
2. A small text-only PDF already below the email target: run. Assert output size is at most the email target and the text is unchanged and selectable.

### T-CMP-08 — PDF to PDF/A

Source: compress-optimize.md §T-CMP-08

1. A normal 5-page PDF with two common fonts: run. Assert the output opens, has 5 pages, renders identically, and an independent PDF/A checker accepts it at the claimed level.
2. A 2-page PDF with one font that is not embedded in the input: run. Assert the output is accepted by an independent PDF/A checker and the report states the font was embedded or replaced.
3. A PDF containing a video annotation: run. Assert the output is accepted by an independent PDF/A checker and contains no video.

### T-CMP-09 — Linearize PDF

Source: compress-optimize.md §T-CMP-09

1. A 20-page PDF served over a simulated slow connection: run, then open the output in a reader that supports progressive loading. Assert page 1 renders before the full file has arrived, and the full document has 20 pages identical to the input.
2. A 3-page PDF: run. Assert the output opens, has 3 pages, and renders identically to the input.

### T-CMP-10 — Rasterize PDF

Source: compress-optimize.md §T-CMP-10

1. A 3-page text PDF: run at 200 DPI. Assert the output has 3 pages with the same dimensions, renders identically, and no text can be selected on any page.
2. A 2-page PDF with a form field and a highlight annotation: run. Assert the output has 2 pages, the field and highlight are visible in the rendered image, and the form field is no longer fillable.

### T-CMP-11 — Deskew PDF

Source: compress-optimize.md §T-CMP-11

1. A 5-page scanned PDF with pages tilted by about 2–3 degrees: run. Assert the output has 5 pages, text lines in the rendered output run horizontally, and no content is cut off at the page edges.
2. A 3-page PDF that is already upright: run. Assert the output renders identically to the input and the report states no correction was needed.

### T-CMP-12 — Font to Outline

Source: compress-optimize.md §T-CMP-12

1. A 2-page PDF using two common fonts: run. Assert the output has 2 pages, renders identically, contains no embedded fonts, and no text can be selected.
2. A 1-page image-only PDF: run. Assert the output renders identically and the report states there was no text to convert.

### T-CMP-13 — Repair PDF

Source: compress-optimize.md §T-CMP-13

1. A 10-page PDF with its cross-reference table deliberately damaged: run. Assert the output opens, has 10 pages, and renders identically to the undamaged original.
2. A 10-page PDF truncated after page 6: run. Assert the output opens, has 6 pages identical to the first 6 pages of the original, and the report states pages 7–10 were lost.
3. A file of random bytes with a `.pdf` extension: run. Assert no output file is produced and the report states nothing could be recovered.

---

## §6 Sign & Security (T-SEC-01 … T-SEC-10) — 45 vectors

### T-SEC-01 — Protect PDF

Source: security.md §T-SEC-01

1. **Protect an unprotected 3-page PDF with a password.** Open the output in a fresh reader session: it must ask for the password, refuse a wrong password, and open normally with the correct password.
2. **Wrong-password refusal.** Protect a file, then attempt to open the output with an incorrect password: access must be refused and no page content shown.
3. **Mismatched confirmation.** Enter one password and a different confirmation: the run must be blocked and no output file created.
4. **Already-protected input, correct current password.** Protect a file that is already protected (supplying its current password), using a new password: the output must open with the new password and refuse the old one.
5. **Already-protected input, wrong current password.** Supply a wrong current password: the run must be refused and no output file created.

### T-SEC-02 — Unlock PDF

Source: security.md §T-SEC-02

1. **Unlock with the correct password.** Protect a file, then unlock it with the correct password: the output must open in a fresh reader session with no password prompt.
2. **Unlock with a wrong password.** Attempt to unlock with an incorrect password: the run must be refused, no output file created, and the input file unchanged.
3. **Unlock an already-unprotected file.** Run the tool on a PDF that has no password: the tool must refuse with a clear explanation rather than produce a pointless copy.
4. **Round trip.** Protect a file and then unlock it: the unlocked output must contain the same number of pages and the same readable text as the original unprotected file.

### T-SEC-03 — Change Permissions

Source: security.md §T-SEC-03

1. **Forbid printing and copying.** Set printing and copying to not allowed on a test file: the output file's permission settings, inspected in a reader, must show printing and copying disallowed while the file still opens freely.
2. **Wrong permissions password.** Protect a file's permissions with a password, then attempt to change permissions with a wrong password: the run must be refused and no output created.
3. **Allow everything.** Set every permission to allowed: the output must open freely and permit printing and copying.
4. **Open password is not added.** Run the tool on an unprotected file without setting any password: the output must open with no password prompt.

### T-SEC-04 — Flatten PDF

Source: security.md §T-SEC-04

1. **Flatten a form with filled values.** Take a PDF with a filled text field: the output must show the filled value on the page, and opening the output in a form-capable reader must show no editable field there.
2. **Flatten a highlighted page.** Take a PDF with a highlight annotation: the output must still show the highlight visually, and the annotation must no longer be listed as an annotation.
3. **Nothing to flatten.** Run the tool on a plain PDF with no fields or annotations: it must report that there was nothing to flatten and still produce an output file.
4. **Flattening does not change page count.** Flatten a 5-page form: the output must still have exactly 5 pages in the same order.

### T-SEC-05 — Sanitize PDF

Source: security.md §T-SEC-05

1. **Strip an embedded script.** Take a PDF containing an embedded script: the output must contain no script, while its pages render identically.
2. **Strip an embedded file.** Take a PDF with an attached file: the output must contain no embedded file, and the attachment must no longer be listed.
3. **Already-clean file.** Run the tool on a plain PDF with no scripts, attachments, or annotations: it must report that nothing was found to remove and still produce an output file.
4. **Visible content survives.** Sanitize a multi-page document and compare the rendered pages before and after: text and images must be unchanged.

### T-SEC-06 — Remove Metadata

Source: security.md §T-SEC-06

1. **Strip known properties.** Take a PDF whose properties list an author and a title: the output's properties must show those fields empty or absent, while the pages render identically.
2. **No metadata present.** Run the tool on a PDF with no document properties: it must report that there was nothing to remove and still produce an output file.
3. **Visible content survives.** Remove metadata from a multi-page document and compare the rendered pages before and after: text, images, and layout must be unchanged.
4. **Properties are gone, not just hidden.** Inspect the output file's raw document properties (not only this app's display): the author and title fields must not be present with their old values.

### T-SEC-07 — Remove Restrictions

Source: security.md §T-SEC-07

1. **Remove an open password.** Protect a file, then remove restrictions with the correct password: the output must open with no password prompt.
2. **Wrong password refusal.** Attempt to remove restrictions with an incorrect password: the run must be refused and no output file created.
3. **Remove permission limits only.** Take a file that opens freely but forbids printing, and remove restrictions: the output must permit printing.
4. **Already-unrestricted file.** Run the tool on a plain PDF with no password and no permission limits: the tool must refuse with a clear explanation rather than produce a pointless copy.
5. **Signed file warning.** Run the tool on a signed, restricted file: a warning about the signature must be shown before the run proceeds.

### T-SEC-08 — Digital Signature

Source: security.md §T-SEC-08

1. **Sign with a valid certificate, then validate.** Sign a test file with a valid test certificate, then check it with T-SEC-09: validation must report the signature as valid and name the signer.
2. **Expired certificate refusal.** Attempt to sign with an expired test certificate: the run must be refused and no output file created.
3. **Wrong certificate password.** Attempt to sign with a password-protected certificate file and a wrong password: the run must be refused and no output file created.
4. **Tamper detection.** Sign a file, then change one character of its text in the output copy by other means, and validate: validation must report that the signature no longer matches the document.
5. **Negative — no certificate supplied.** Attempt to run with a file but no certificate: the run must be blocked before any signing is attempted.

### T-SEC-09 — Validate Signature

Source: security.md §T-SEC-09

1. **Valid signature.** Validate a file signed with a valid test certificate (produced by T-SEC-08 or by another trusted tool): the report must say the signature is valid and name the signer.
2. **Tampered document.** Validate a signed file whose text was changed after signing: the report must say the signature is invalid and give the reason that the document changed.
3. **No signature.** Validate a plain unsigned PDF: the report must state clearly that the file carries no digital signature.
4. **Expired certificate.** Validate a file signed with a certificate that was already expired when it signed: the report must say the signature is invalid and give the certificate reason.
5. **Multiple signatures.** Validate a file carrying two signatures, one valid and one invalid: the report must list both separately with their own results.

### T-SEC-10 — Timestamp PDF

Source: security.md §T-SEC-10

1. **Timestamp a file with a reachable test authority.** With a working timestamp authority configured, timestamp a test PDF: the output must carry a timestamp token whose time matches the authority's response, and the result panel must name the authority and the time.
2. **Offline refusal.** With the network disabled, attempt to timestamp a file: the tool must be unavailable with a clear explanation that timestamping needs an internet connection to the configured authority, and no output file must be created. No local-clock timestamp may appear in any output.
3. **No authority configured.** Attempt to run with no timestamp authority configured: the run must be blocked with a clear explanation, before any network attempt.
4. **Unreachable authority.** Configure an authority address that does not respond, and attempt to timestamp: the run must fail with a clear explanation and no output file.
5. **Timestamp does not change the pages.** Timestamp a multi-page document and compare the rendered pages before and after: text, images, and layout must be unchanged, and the page count must be the same.

---

## §7 View & Inspect (T-VEW-01 … T-VEW-05) — 19 vectors

### T-VEW-01 — View PDF

Source: view-inspect.md §T-VEW-01

1. Open a 3-page PDF and jump to page 2 by number; the page indicator reads page 2 of 3 and the main view shows the second page.
2. Open a PDF, set zoom to Fit Width, then zoom in twice; the current page stays in view and the zoom value increases each time.
3. Search for a word that appears on pages 1 and 3 of a test document; moving to the next match jumps from page 1 to page 3 and the match count is at least 2.
4. Rotate the view by 90 degrees, then close and reopen the same file; the file opens unrotated (view rotation did not persist to the file).
5. Open a password-protected PDF, enter a wrong password, then the correct one; the wrong attempt is rejected and the correct attempt opens the document.

### T-VEW-02 — Compare PDFs

Source: view-inspect.md §T-VEW-02

1. Compare two identical copies of the same 4-page PDF; the report states no differences were found.
2. Compare a 3-page PDF with a copy in which one word on page 2 was changed; the summary marks page 2 as different and pages 1 and 3 as identical, and the detail view shows the changed passage.
3. Compare a 2-page PDF with a 3-page version that adds a page at the end; the report lists the third page as added and compares pages 1 and 2 normally.
4. Compare a PDF with a copy in which a paragraph was moved from page 1 to page 2; the report marks both pages as different (page pairing is by position).

### T-VEW-03 — View Metadata

Source: view-inspect.md §T-VEW-03

1. Open a PDF whose title, author, and creation date are known; all three values shown match the known values.
2. Open a PDF with no title or author set; both fields are shown as absent, and the page count and file size are still shown.
3. Open a PDF, view its metadata, then check the file's modification date on disk; the date is unchanged (viewing did not modify the file).

### T-VEW-04 — Edit Metadata

Source: view-inspect.md §T-VEW-04

1. Open a PDF with title "Old Title", change it to "New Title", save as a new file, then open the new file in View Metadata; the title reads "New Title" and the page count matches the original.
2. Open a PDF, clear the author field, save, then verify in View Metadata that the author is shown as absent.
3. Open a PDF, change only the author, save, then compare the saved file's pages with the original's (for example, by opening both in the viewer); the pages are identical and only the metadata differs.
4. Attempt to save over the original file; a confirmation is shown before anything is written, and cancelling leaves the original unchanged.

### T-VEW-05 — Page Dimensions

Source: view-inspect.md §T-VEW-05

1. Open a 3-page PDF in which all pages are A4 portrait; the listing shows one group (A4, portrait) containing pages 1–3, and the summary reports one distinct size.
2. Open a PDF with one A4 portrait page and one A4 landscape page; the listing shows two groups, one portrait and one landscape.
3. Switch the unit from millimetres to inches on the same file; the displayed numbers change to the equivalent inch values and the group structure stays the same.

---

## §8 OCR / Extract / AI (T-OCR-01 … T-OCR-04) — 12 vectors

### T-OCR-01 — OCR PDF

Source: ocr-ai.md §T-OCR-01

- V-01 — Input: a 3-page PDF made from clean printed scans with no text layer. Expected: a 3-page output PDF; searching it for a word printed on page 2 finds that word on page 2; the page images are pixel-identical to the input's.
- V-02 — Input: a PDF whose first page already has real text and whose second page is a scan. Expected: page 1 is byte-identical in content to the input's page 1 (no recognition run on it); page 2 gains a hidden text layer; page count and order are unchanged.
- V-03 — Input: a 1-page scan of a printed paragraph in a picked language, run once with no network available after the language data was already downloaded. Expected: the run succeeds offline and the paragraph's words are searchable in the output.

### T-OCR-02 — Extract Images

Source: ocr-ai.md §T-OCR-02

- V-01 — Input: a 2-page PDF with one photograph on page 1 and two diagrams on page 2. Expected: three image files are produced, one per picture, and each file opens as a valid image showing the same picture as in the PDF.
- V-02 — Input: a PDF containing text only, with no embedded pictures. Expected: the run completes and reports zero pictures found; no image files are produced and no error is raised.
- V-03 — Input: a PDF in which the same logo picture is embedded on three pages. Expected: the logo is extracted; the number of logo files produced follows the duplicate rule once U-10 is determined (this vector is recorded now so the rule can be tested against it later).

### T-OCR-03 — Extract Tables

Source: ocr-ai.md §T-OCR-03

- V-01 — Input: a PDF page containing one simple table (a header row plus three data rows, plain text cells). Expected: one table is produced with four rows and the same number of columns as printed, and every cell's text matches the printed text.
- V-02 — Input: a PDF containing two tables on different pages. Expected: two tables are produced, reported in page order, each attributed to the page it came from.
- V-03 — Input: a PDF of plain paragraphs with no tables. Expected: the run completes, reports that no tables were found, and produces no data files.

### T-OCR-04 — Prepare PDF for AI

Source: ocr-ai.md §T-OCR-04

- V-01 — Input: a 2-page PDF with a heading and two paragraphs of real text on each page. Expected: a valid JSON file is produced; it contains the full text of both pages; every unit states the page it came from; and the units appear in page order.
- V-02 — Input: a 1-page scanned PDF with no text layer. Expected: a valid JSON file is produced recording no text units, and the run reports that no text was found.
- V-03 — Input: a PDF whose first page has a table and whose second page has a paragraph. Expected: the paragraph's text appears in the JSON; how the table appears follows the table rule once U-23 is determined (this vector is recorded now so the rule can be tested against it later).

---

## §9 Other / Advanced (T-OTH-01 … T-OTH-02) — 8 vectors

### T-OTH-01 — PDF Workflow Builder

Source: other-advanced.md §T-OTH-01

1. **Two-step chain, one file.** Input: a 4-page PDF. Pipeline: step 1 rotate all pages 90 degrees; step 2 compress with the standard compression setting. Expected: one output PDF with 4 pages, each page rotated 90 degrees relative to the input, and a file size smaller than the input (or equal if the input was already minimal). Run report shows both steps succeeded.
2. **Reorder changes the result.** Input: a 6-page PDF. Pipeline A: step 1 delete page 1, step 2 extract pages 1–2. Pipeline B: the same two steps in reverse order. Expected: pipeline A produces a 2-page output taken from the original pages 2–3; pipeline B produces a different 2-page output (taken from the original pages 1–2, then page 1 deleted). The two outputs differ, proving order is honoured.
3. **Step failure does not kill the whole run.** Input: two PDFs, the second one damaged so it cannot be opened. Pipeline: a single rotate step. Expected: the first file produces a rotated output; the second file is reported as failed at the rotate step; the run finishes with a report showing one success and one failure, and the app does not crash.
4. **Save, reload, re-run.** Input: a 3-page PDF. Build a pipeline (rotate 180 degrees, then add page numbers), save it under a name, close the builder, reload the saved pipeline, run it on a different 3-page PDF. Expected: the output of the second run matches what the same two steps applied manually would produce (pages rotated 180 degrees, page numbers present).

### T-OTH-02 — Engine Settings

Source: other-advanced.md §T-OTH-02

1. **Lazy OCR language data, first use.** Fresh install (OCR engine present, language data for the test language `not downloaded`). Open Engine Settings: the OCR language pack shows status `not downloaded` with zero storage used. Download it. Expected: status becomes `downloaded`, storage used is greater than zero, version info is shown, and the total storage figure increases by the same amount. Running the OCR tool afterwards on a scanned page in that language now proceeds without asking to download again.
2. **Remove frees space and re-asks.** With an Office engine downloaded, note the total storage figure. Remove the Office engine from Engine Settings. Expected: its status returns to `not downloaded`, its storage used returns to zero, and the total storage figure drops by the amount it previously occupied. Running a Word-to-PDF conversion afterwards asks the user whether to download the engine again instead of failing silently.
3. **Failed download leaves state unchanged.** With networking disabled, attempt to download a `not downloaded` engine. Expected: the download fails with a plain-language message, a retry action is offered, and the engine still shows `not downloaded` with zero storage used; no partial engine file is left behind.
4. **Bundled engine cannot be removed.** Open Engine Settings and inspect a bundled engine's row. Expected: no Remove action is offered for it, while its version and storage used are still displayed.

---

## §GAPS

### (a) Tools with fewer than 2 vectors

None. Every tool in every group file has at least 2 black-box test vectors.

### (b) Vectors that depend on an UNDETERMINED item in their group file

These vectors are copied above exactly as written in their group files, but their expected outcome cannot be fully asserted until the cited UNDETERMINED item is decided.

**convert-to-pdf.md (§6, U-1 … U-28):**
- T-C2P-02 Edge (200-column sheet) — U-9 (Office-conversion decision) and U-10 (chart support is unrelated; wide-sheet handling is U-9).
- T-C2P-03 Edge (hidden slide) — U-9.
- T-C2P-05 Edge (PNG transparency) — U-6.
- T-C2P-06 Edge (animated WebP) — U-7.
- T-C2P-07 Edge (SVG external reference) — U-8.
- T-C2P-09 Edge (HEIC burst container) — U-7.
- T-C2P-16 Edge (ragged CSV rows) — U-16.

**organize-manage.md (§29, U-01 … U-20):**
- No T-ORG vector's expected outcome is explicitly marked as depending on an UNDETERMINED item in the group file. (The T-ORG-09 tie-breaking case, U-03, has no vector written for it; the non-multiple-of-90 `/Rotate` case, U-04, likewise has no vector.)

**edit-annotate.md (§17, items 1–34):**
- T-EDT-02 vector 2 (longer-paragraph overflow) — item 7 (overflow behaviour).
- T-EDT-05 vector 1 (built-in stamp) — item 12 (built-in stamp set contents).
- T-EDT-06 vector 1 (page-number placeholder) — item 15 (placeholder syntax).
- T-EDT-11 vector 2 (all adjustments at zero) — item 26 (all-zero run behaviour).
- T-EDT-14 vector 1 (scanner effect at Medium) — items 29 (effect recipe) and 30 (text selectability).
- T-EDT-15 vector 1/2 (remove annotations) — item 31 (whether form fields count as annotations) is a partial dependency for the general case; item 32 (no-op run) has no vector written for it.

**convert-from-pdf.md (§16, items 1–20):**
- T-CFP-02 vector 2 (PNG transparency preserved) — item 9 (conditional in the file itself).
- T-CFP-10 vector 3 (scanned PDF → JSON or report) — item 13 (JSON structure).
- T-CFP-14 vector 3 (single PDF → ZIP) — item 17 (single-file behaviour).

**compress-optimize.md (§15, U-1 … U-12):**
- T-CMP-07 vectors 1–2 (Compress for Email) — U-1 (email target size not fixed).
- T-CMP-09 vector 1 (progressive loading over a slow connection) — U-4 (linearization implementation path) and U-5 (size margin).
- T-CMP-10 vector 2 (bookmarks after rasterize) — U-6 (bookmark survival; the vector itself does not assert bookmarks, but the tool's behaviour rule 4 depends on U-6).

**security.md (UNDETERMINED, items 1–12):**
- No T-SEC vector's expected outcome is explicitly marked as depending on an UNDETERMINED item in the group file.

**view-inspect.md (UNDETERMINED, items 1–14):**
- No T-VEW vector's expected outcome is explicitly marked as depending on an UNDETERMINED item in the group file.

**ocr-ai.md (UNDETERMINED, U-01 … U-25):**
- T-OCR-02 V-03 (same logo on three pages) — U-10 (duplicate-picture rule).
- T-OCR-04 V-03 (table on page 1) — U-23 (table export form).

**other-advanced.md (UNDETERMINED, items 1–18):**
- T-OTH-01 vectors 1–4 — items 1 (pipeline limits), 7 (step-failure modes), and 8 (output naming) are partial dependencies for the general pipeline behaviour; no vector is blocked outright.
- T-OTH-02 vectors 1–4 — items 12 (final engine catalogue) and 13 (OCR language-pack set) are partial dependencies for which engines/packs exist to test against.

### (c) Auto-Rotate end-to-end verification vector

**PRESENT.** organize-manage.md contains it as T-ORG-09 vector 3 (see §2, T-ORG-09 above): a 4-page PDF whose pages contain text rotated at 0°, 90°, 180°, and 270° (one page each); expected final `/Rotate` values of 0, 90, 180, and 270 respectively, with method `text-vote` for each page, and every page displaying upright afterwards.

Note on wording: the group file's vector asserts final `/Rotate` values equal to the dominant text angle θ (per its corrected rule 6) and that every page displays upright afterwards. It does not phrase the assertion as "every output page's display angle is 0"; under the file's own corrected rule, a page with text at 90° stores final `/Rotate` 90 and displays upright. The vector is included prominently under T-ORG-09 exactly as written in the group file.

---

*End of consolidated test vectors — 349 vectors across 126 tools, copied verbatim from the nine group spec files. No file under `~/workspace/cit-pdf-fork/` was opened.*
