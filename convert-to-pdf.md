PDF All in One 247 Functional Spec v1.0 — 2026-12-04 — Apache-2.0 (spec text)

# Convert to PDF — Functional Spec (T-C2P-01 … T-C2P-33)

**Group:** Convert to PDF (33 tools).
**Sources used:** `spec/inventory.md` (tool IDs and names T-C2P-01…33) and `RESEARCH-OPTION-1-CLEANROOM.md` §1.1, §2, §7, §8. No other source was consulted. No file under `~/workspace/cit-pdf-fork/` was opened. All wording below is freshly composed functional description; no UI strings, help text, error messages, or translations were copied from any existing app. No implementation or engine is decided here.

## 0. Shared conversion pattern (defined once; applies to all 33 tools)

Every tool in this group follows the same four-step flow, on top of the standard tool-page pattern (research report §3.2: header with tool name and one-line description, file-add area, options panel, sticky verb-labelled primary button, in-place result panel).

1. **Add files.** The user adds one or more input files (drop zone and/or file picker). The file list shows each file's name, size, and — where the format carries it — page or item count. Files can be removed from the list and, where order matters, reordered before running.
2. **Set options.** Only options that change the output PDF appear, each with a usable default, so a run with no changes is always valid. Advanced options sit behind a secondary disclosure. Options specific to a tool are listed under that tool; anything not listed is UNDETERMINED (see §6).
3. **Run.** The primary button is labelled with the conversion verb and stays disabled, with a stated reason, until the minimum input for that tool is met. Running shows progress per file and per page where the input is paginated. Processing is local on the user's machine; no file is uploaded anywhere.
4. **Output.** Each successful input produces one PDF file. The default output name is the input file's base name with a `.pdf` extension (for multi-file runs, see the per-class rules in §1). The result panel offers Open, Show in folder, and Save as, plus contextual next tools that can take the output without re-adding it.

**Shared behaviour rules (all 33 tools):**

- S-1. A run never silently drops a file: every input file ends in exactly one of three states — converted, skipped with a stated reason, or failed with a stated reason — and the result lists each file's state.
- S-2. A failed file does not stop the remaining files in the same run; the run completes the files it can convert and reports the failures.
- S-3. The output PDF must open in a standard PDF reader. If the produced file cannot be opened, that counts as a failed conversion, not a success.
- S-4. Conversion preserves the input's readable content (text, tables, images) as faithfully as the input format allows; "keeps layout" means the PDF presents the same reading order, page breaks, and relative placement of text, tables, and images as the source document presents them, within the limits of the source format. Exact pixel-identical rendering is NOT promised.
- S-5. No input file is modified in place. The original file is left untouched; only a new PDF is written.
- S-6. A password-protected (encrypted) input that the user has not unlocked cannot be converted; the tool reports that the file is protected and does not attempt to bypass the protection.
- S-7. An empty input (zero bytes, or a file with no content to render) produces no PDF and is reported as an empty-input failure, not as a blank PDF. (Whether a structurally valid but content-free document, e.g. a blank slide deck, yields a blank-page PDF or an empty-input failure is UNDETERMINED — see §6.)
- S-8. Where the input format has no page concept (plain text, data files, single images), the tool paginates the content into PDF pages; the pagination rule is stated per tool or per class, and where it is not determinable from the allowed inputs it is listed as UNDETERMINED.

**Input classes (drive the lazy-engine mapping in architecture-spec.md; no engine is chosen here):**

| Class | Code | Tools |
|---|---|---|
| Office documents | OFFICE | T-C2P-01, 02, 03, 17, 18, 19, 20, 29, 30 |
| Images | IMAGE | T-C2P-04, 05, 06, 07, 08, 09, 10, 11 |
| E-books | EBOOK | T-C2P-22, 23, 24, 25 |
| Data / text files | DATA | T-C2P-12, 13, 14, 15, 16 |
| Other documents | OTHER | T-C2P-21, 26, 27, 28, 31, 32, 33 |

**Class-level shared rules:**

- **OFFICE (§2):** One input file → one PDF. Page size and orientation follow the source document's own page setup. Tables, headings, lists, and embedded images are carried over in reading order. Multi-file runs convert each file to its own PDF; combining several office files into a single PDF is NOT part of these tools (that is a merge operation).
- **IMAGE (§3):** One or more image files → one PDF per run. Each image becomes one or more pages; images are placed in the order the user arranged them. The PDF page size follows the image (see per-tool rules); an image is never silently cropped to fit a page — if it does not fit, it is scaled down to fit, and whether any fit/scale option exists is UNDETERMINED (§6).
- **EBOOK (§4):** One e-book file → one PDF. Chapters and reading order follow the book's own structure. Embedded images are carried over. Reflowable text is paginated into PDF pages; the pagination rule is UNDETERMINED (§6).
- **DATA (§5):** One data/text file → one PDF. Content is rendered as readable pages (text lines, tables, or structured rendering as stated per tool). Long content flows across multiple pages; no content is silently truncated.
- **OTHER (§6 in tool order — see §1.6):** One input file → one PDF, following the source document's own page structure where the format has one; per-tool exceptions are stated.

**Phase labels (from research report §8):** MVP (Phase 1) = the Images → PDF family, T-C2P-04…T-C2P-11. Phase 3 = Word/Excel/PowerPoint → PDF, T-C2P-01…T-C2P-03 (Office-conversion decision pending — report §8.1/§8.2: bundle LibreOffice headless, defer, or cloud service; decision needed from the boss before Phase 2). All other tools = Later (unscheduled), unless §8 says otherwise — it does not name any of them for Phase 1 or 2.

**Phase counts:** MVP (Phase 1): 8 · Phase 3: 3 · Later: 22 · Total: 33.

---

## 1. Office documents (OFFICE)

### T-C2P-01 — Word to PDF · Class: OFFICE · Phase: 3

**Purpose.** Turns a Word document into a PDF that keeps the document's layout, so it can be read and shared on any machine without Word installed.

**Inputs.** Accepted: Word document files (`.doc`, `.docx`). Single file per run; multiple files are converted one at a time into separate PDFs. Practical size/page limits: not determinable from the allowed inputs — UNDETERMINED (§6).

**Outputs.** One PDF per input file. Page size and orientation follow the source document's page setup. "Keeps layout" means headings, paragraphs, lists, tables, footnotes, headers/footers, and embedded images appear in the same order and relative positions as in the source document.

**Options + defaults.** No output-changing option is determined from the allowed inputs. Candidate dimensions that the Phase 3 design must decide (page range selection, whether tracked changes/comments are included) are UNDETERMINED (§6). Default behaviour: convert the whole document as it would appear when printed.

**Behaviour rules.**
1. The whole document is converted, from the first page to the last, in reading order.
2. Text remains selectable text in the PDF where the source text is real text (not a scanned image).
3. Tables keep their rows, columns, and cell text; a table that spans pages continues onto the next PDF page rather than being cut off.
4. Embedded images are carried over at their position in the document.
5. If the document uses fonts that are not available on the machine, the output uses a fallback font; the text content and order are unchanged. (Whether the user is warned about substitution is UNDETERMINED.)

**Edge / error cases.** Unsupported file (e.g. a file renamed to `.docx` that is not a Word document): rejected with a stated reason, no PDF produced. Corrupt input: conversion fails, reported as corrupt, no partial PDF kept. Empty file (0 bytes or a document with no content): no PDF, reported per shared rule S-7. Password-protected input: reported per S-6. Huge file: no numeric limit is specified; behaviour on very large documents is UNDETERMINED (§6).

**Black-box test vectors.**
- Normal: a 3-page `.docx` with a heading, two paragraphs, a 2×3 table, and one embedded image → one PDF, 3 pages, heading and table text selectable, image present on the same page as in the source.
- Edge: a password-protected `.docx` supplied without a password → no PDF produced; the result reports the file as protected.

### T-C2P-02 — Excel to PDF · Class: OFFICE · Phase: 3

**Purpose.** Turns a spreadsheet into a PDF that keeps its tables and layout, so tabular data can be read and printed without a spreadsheet app.

**Inputs.** Accepted: spreadsheet files (`.xls`, `.xlsx`). Single file per run; multiple files convert to separate PDFs. Practical size/page limits: UNDETERMINED (§6).

**Outputs.** One PDF per input file. Page size and orientation follow the source workbook's page setup for each sheet. "Keeps layout" means each sheet's rows, columns, cell values, and cell formatting appear in the same grid arrangement as in the source.

**Options + defaults.** No output-changing option is determined from the allowed inputs. Candidate dimensions the Phase 3 design must decide (which sheets are included, how a sheet wider than the page is handled — scale to fit vs. split across pages) are UNDETERMINED (§6). Default behaviour: convert the sheets as the workbook would print them.

**Behaviour rules.**
1. Each worksheet is converted in workbook order.
2. Cell values are rendered as text in the PDF; numbers keep the values shown in the source.
3. A sheet that is longer than one page continues onto following PDF pages rather than being cut off.
4. Charts and embedded images in a sheet are carried over at their position where the format supports them; if a chart cannot be carried over, the run reports that rather than silently omitting it. (Whether charts are supported at all is UNDETERMINED — §6.)
5. Empty sheets produce no pages and are not reported as failures; the run reports how many sheets were converted.

**Edge / error cases.** Unsupported file: rejected with a stated reason. Corrupt input: fails, reported as corrupt, no partial PDF kept. Empty file: no PDF, per S-7. Password-protected input: per S-6. Huge file (very many rows/columns): no numeric limit specified; behaviour UNDETERMINED (§6).

**Black-box test vectors.**
- Normal: a `.xlsx` with two sheets, the first holding a 5×4 table of values and the second a short list → one PDF containing both sheets' tables in order, values matching the source cells.
- Edge: a `.xlsx` whose first sheet holds a table 200 columns wide → the PDF must either scale the sheet to fit or split it across pages; it must not silently drop columns. (Which of the two happens is UNDETERMINED until the Phase 3 decision; the test asserts only that no column is lost.)

### T-C2P-03 — PowerPoint to PDF · Class: OFFICE · Phase: 3

**Purpose.** Turns a slide deck into a PDF with one slide per page, so the deck can be read, printed, and shared without presentation software.

**Inputs.** Accepted: presentation files (`.ppt`, `.pptx`). Single file per run; multiple files convert to separate PDFs. Practical size/page limits: UNDETERMINED (§6).

**Outputs.** One PDF per input file, one PDF page per slide, in slide order. Page size and orientation follow the slide size set in the source deck. "Keeps layout" means each slide's text, shapes, images, and their relative positions appear as on the slide.

**Options + defaults.** No output-changing option is determined from the allowed inputs. Candidate dimensions the Phase 3 design must decide (whether speaker notes are included, whether hidden slides are included) are UNDETERMINED (§6). Default behaviour: convert all visible slides, one per page, without notes.

**Behaviour rules.**
1. Slides are converted in deck order, one slide per PDF page, no slide omitted.
2. Text on a slide remains selectable text in the PDF where the source text is real text.
3. Images and shapes on a slide are carried over at their positions on the page.
4. Slide transitions and animations are not carried over; the PDF shows each slide's final static state.
5. A deck with no slides produces no PDF and is reported as an empty-input failure.

**Edge / error cases.** Unsupported file: rejected with a stated reason. Corrupt input: fails, reported as corrupt, no partial PDF kept. Empty file: no PDF, per S-7. Password-protected input: per S-6. Huge file (very many slides or very large embedded media): no numeric limit specified; behaviour UNDETERMINED (§6).

**Black-box test vectors.**
- Normal: a 4-slide `.pptx` (title slide, two content slides with text and one image, closing slide) → one PDF, 4 pages, one slide per page in order, image present on its slide's page.
- Edge: a `.pptx` containing one hidden slide among visible slides → the PDF contains only the visible slides unless the Phase 3 design decides otherwise; the result states how many slides were converted.

### T-C2P-17 — RTF to PDF · Class: OFFICE · Phase: Later

**Purpose.** Turns a rich-text document into a PDF that keeps its formatted text, for documents that use the portable rich-text format rather than a word-processor format.

**Inputs.** Accepted: `.rtf` files. Single file per run. Practical size/page limits: UNDETERMINED (§6).

**Outputs.** One PDF per input file. Page size follows the source document's page setup where the format states one; otherwise a standard page size is used (which standard size is UNDETERMINED — §6). "Keeps layout" means bold/italic/underline, font sizes, paragraphs, lists, and tables appear as in the source.

**Options + defaults.** No output-changing option is determined from the allowed inputs — UNDETERMINED (§6). Default behaviour: convert the whole document as it would appear when printed.

**Behaviour rules.**
1. The whole document is converted in reading order.
2. Text remains selectable text in the PDF.
3. Embedded images are carried over at their position where the format carries them.
4. Formatting that has no PDF equivalent is dropped without changing the text content, and the run reports nothing for this; (whether such formatting is reported is UNDETERMINED).

**Edge / error cases.** Unsupported file: rejected with a stated reason. Corrupt input: fails, reported as corrupt. Empty file: no PDF, per S-7. Password-protected input: RTF has no standard password protection; a file claiming protection is treated as unsupported. Huge file: UNDETERMINED (§6).

**Black-box test vectors.**
- Normal: a 2-page `.rtf` with bold headings, an italic paragraph, and a bulleted list → one PDF, 2 pages, formatting visibly applied, text selectable.
- Edge: a 0-byte `.rtf` file → no PDF produced; the result reports an empty input.

### T-C2P-18 — ODT to PDF · Class: OFFICE · Phase: Later

**Purpose.** Turns an OpenDocument text file into a PDF that keeps its layout, for documents made in open-source office suites.

**Inputs.** Accepted: `.odt` files. Single file per run. Practical size/page limits: UNDETERMINED (§6).

**Outputs.** One PDF per input file. Page size and orientation follow the source document's page setup. "Keeps layout" means headings, paragraphs, lists, tables, headers/footers, and embedded images appear in the same order and relative positions as in the source.

**Options + defaults.** No output-changing option is determined from the allowed inputs — UNDETERMINED (§6). Default behaviour: convert the whole document as it would appear when printed.

**Behaviour rules.**
1. The whole document is converted in reading order.
2. Text remains selectable text in the PDF.
3. Tables keep their rows, columns, and cell text, continuing across pages rather than being cut off.
4. Embedded images are carried over at their position.
5. Font substitution follows the same rule as T-C2P-01 rule 5.

**Edge / error cases.** Unsupported file: rejected with a stated reason. Corrupt input (including a ZIP container that is not a valid OpenDocument file): fails, reported as corrupt. Empty file: no PDF, per S-7. Password-protected input: per S-6. Huge file: UNDETERMINED (§6).

**Black-box test vectors.**
- Normal: a 2-page `.odt` with a heading, a table, and an embedded image → one PDF, 2 pages, table and image present, text selectable.
- Edge: a `.zip` file renamed to `.odt` → rejected as unsupported/corrupt, no PDF produced.

### T-C2P-19 — ODS to PDF · Class: OFFICE · Phase: Later

**Purpose.** Turns an OpenDocument spreadsheet into a PDF that keeps its tables and layout, for spreadsheets made in open-source office suites.

**Inputs.** Accepted: `.ods` files. Single file per run. Practical size/page limits: UNDETERMINED (§6).

**Outputs.** One PDF per input file. Page size and orientation follow each sheet's page setup in the source. "Keeps layout" means each sheet's grid of rows, columns, and cell values appears as in the source.

**Options + defaults.** No output-changing option is determined from the allowed inputs. Candidate dimensions the design must decide (which sheets are included, handling of sheets wider than the page) are UNDETERMINED (§6). Default behaviour: convert the sheets as the workbook would print them.

**Behaviour rules.**
1. Each sheet is converted in workbook order.
2. Cell values are rendered as text; numbers keep the values shown in the source.
3. A sheet longer than one page continues onto following PDF pages.
4. Charts and embedded images are carried over at their position where supported; if a chart cannot be carried over, the run reports that. (Whether charts are supported is UNDETERMINED — §6.)
5. Empty sheets produce no pages and are not failures; the run reports how many sheets were converted.

**Edge / error cases.** Unsupported file: rejected with a stated reason. Corrupt input: fails, reported as corrupt. Empty file: no PDF, per S-7. Password-protected input: per S-6. Huge file: UNDETERMINED (§6).

**Black-box test vectors.**
- Normal: an `.ods` with one sheet holding a 4×4 table → one PDF containing the table with matching values.
- Edge: an `.ods` with all sheets empty → no PDF produced; the result reports that no sheet had content.

### T-C2P-20 — ODP to PDF · Class: OFFICE · Phase: Later

**Purpose.** Turns an OpenDocument presentation into a PDF with one slide per page, for slide decks made in open-source office suites.

**Inputs.** Accepted: `.odp` files. Single file per run. Practical size/page limits: UNDETERMINED (§6).

**Outputs.** One PDF per input file, one PDF page per slide, in slide order. Page size and orientation follow the slide size in the source. "Keeps layout" means each slide's text, shapes, and images appear as on the slide.

**Options + defaults.** No output-changing option is determined from the allowed inputs. Candidate dimensions the design must decide (speaker notes, hidden slides) are UNDETERMINED (§6). Default behaviour: convert all visible slides, one per page, without notes.

**Behaviour rules.**
1. Slides are converted in deck order, one slide per PDF page.
2. Text on a slide remains selectable text in the PDF.
3. Images and shapes are carried over at their positions.
4. Transitions and animations are not carried over; each slide shows its final static state.
5. A deck with no slides produces no PDF and is reported as an empty-input failure.

**Edge / error cases.** Unsupported file: rejected with a stated reason. Corrupt input: fails, reported as corrupt. Empty file: no PDF, per S-7. Password-protected input: per S-6. Huge file: UNDETERMINED (§6).

**Black-box test vectors.**
- Normal: a 3-slide `.odp` with text and one image → one PDF, 3 pages, one slide per page in order.
- Edge: a corrupt `.odp` (truncated file) → conversion fails, reported as corrupt, no partial PDF kept.

### T-C2P-29 — WPS to PDF · Class: OFFICE · Phase: Later

**Purpose.** Turns a WPS Office document into a PDF that keeps its layout, for documents made in WPS Office.

**Inputs.** Accepted: WPS Office document files (`.wps`). Single file per run. Practical size/page limits: UNDETERMINED (§6). (Whether newer WPS formats that share extensions with Word/Excel, e.g. documents saved by WPS as `.docx`, are accepted here or under T-C2P-01 is UNDETERMINED — §6.)

**Outputs.** One PDF per input file. Page size and orientation follow the source document's page setup. "Keeps layout" means headings, paragraphs, lists, tables, and embedded images appear in the same order and relative positions as in the source.

**Options + defaults.** No output-changing option is determined from the allowed inputs — UNDETERMINED (§6). Default behaviour: convert the whole document as it would appear when printed.

**Behaviour rules.**
1. The whole document is converted in reading order.
2. Text remains selectable text in the PDF.
3. Tables keep their rows, columns, and cell text, continuing across pages rather than being cut off.
4. Embedded images are carried over at their position.
5. Font substitution follows the same rule as T-C2P-01 rule 5.

**Edge / error cases.** Unsupported file: rejected with a stated reason. Corrupt input: fails, reported as corrupt. Empty file: no PDF, per S-7. Password-protected input: per S-6. Huge file: UNDETERMINED (§6).

**Black-box test vectors.**
- Normal: a 2-page `.wps` with a heading, a paragraph, and a table → one PDF, 2 pages, table text selectable.
- Edge: a `.wps` file that is actually a plain-text file renamed → rejected as unsupported, no PDF produced.

### T-C2P-30 — Pages to PDF · Class: OFFICE · Phase: Later

**Purpose.** Turns an Apple Pages document into a PDF that keeps its layout, for documents made in Apple Pages.

**Inputs.** Accepted: Apple Pages files (`.pages`). Single file per run. Practical size/page limits: UNDETERMINED (§6).

**Outputs.** One PDF per input file. Page size and orientation follow the source document's page setup. "Keeps layout" means text, images, tables, and their relative positions appear as in the source document.

**Options + defaults.** No output-changing option is determined from the allowed inputs — UNDETERMINED (§6). Default behaviour: convert the whole document as it would appear when printed.

**Behaviour rules.**
1. The whole document is converted in reading order.
2. Text remains selectable text in the PDF.
3. Tables keep their rows, columns, and cell text, continuing across pages rather than being cut off.
4. Embedded images are carried over at their position.
5. Font substitution follows the same rule as T-C2P-01 rule 5.

**Edge / error cases.** Unsupported file: rejected with a stated reason. Corrupt input: fails, reported as corrupt. Empty file: no PDF, per S-7. Password-protected input: per S-6. Huge file: UNDETERMINED (§6).

**Black-box test vectors.**
- Normal: a 2-page `.pages` document with a heading, body text, and one image → one PDF, 2 pages, image present, text selectable.
- Edge: an old-format `.pages` file that the converter cannot read → reported as unsupported (not silently converted with missing content), no PDF produced.

---

## 2. Images (IMAGE)

### T-C2P-04 — JPG to PDF · Class: IMAGE · Phase: 1 (MVP)

**Purpose.** Builds a PDF from one or more JPG photos, so photos can be viewed, printed, and shared as a single document.

**Inputs.** Accepted: `.jpg` / `.jpeg` files. Multiple files per run, combined into one PDF in the user's arranged order. Practical size/page limits: no numeric limit is specified; behaviour on very large images or very many images is UNDETERMINED (§6).

**Outputs.** One PDF per run. Each image becomes one PDF page by default (whether several images per page is offered is UNDETERMINED — §6). Page size follows the image: the page matches the image's aspect ratio so the image is not cropped; the image is scaled down only if it exceeds the page (see UNDETERMINED items on page-size choice, §6). Image quality is preserved as far as the PDF format allows; the image is not re-compressed to a lower quality by default.

**Options + defaults.** No output-changing option is determined from the allowed inputs. Candidate dimensions the Phase 1 design must decide (page size choice, orientation, margins, images per page, fit mode) are UNDETERMINED (§6). Default behaviour: one image per page, whole image visible, no cropping.

**Behaviour rules.**
1. Images appear in the PDF in the order shown in the file list.
2. An image is never cropped; if it does not fit the page it is scaled down to fit whole.
3. The photo's orientation as stored in the file is honoured, so a portrait photo does not come out sideways. (Whether orientation is read from metadata or from pixel dimensions is UNDETERMINED — §6.)
4. A single image produces a single-page PDF.
5. Colour images stay in colour.

**Edge / error cases.** Unsupported file (e.g. a PNG renamed to `.jpg`): the tool either converts it by detected content or rejects it with a stated reason — which behaviour applies is UNDETERMINED (§6); it must not silently produce a wrong or blank page. Corrupt input: that file fails and is reported; other files in the run still convert (S-2). Empty file (0 bytes): reported as empty, no page for it. Password-protected input: not applicable to JPG. Huge file: UNDETERMINED (§6).

**Black-box test vectors.**
- Normal: three JPG photos (one portrait, two landscape) added in a chosen order → one PDF, 3 pages, photos in the chosen order, each whole and correctly oriented.
- Edge: a run with one valid JPG and one corrupt JPG → one PDF containing only the valid photo's page, and the result reports the corrupt file as failed.

### T-C2P-05 — PNG to PDF · Class: IMAGE · Phase: 1 (MVP)

**Purpose.** Builds a PDF from one or more PNG images, so screenshots and graphics with sharp edges can be shared as a single document.

**Inputs.** Accepted: `.png` files. Multiple files per run, combined into one PDF in the user's arranged order. Practical size/page limits: UNDETERMINED (§6).

**Outputs.** One PDF per run, one page per image by default. Page size follows the image's aspect ratio; the image is never cropped and is scaled down only if it exceeds the page. Transparency in the source image is handled in a defined way (how — flattened onto a background, or preserved — is UNDETERMINED, §6); the image content must remain fully visible either way.

**Options + defaults.** No output-changing option is determined from the allowed inputs — UNDETERMINED (§6). Default behaviour: one image per page, whole image visible, no cropping, colour preserved.

**Behaviour rules.**
1. Images appear in the PDF in the order shown in the file list.
2. An image is never cropped; if it does not fit the page it is scaled down to fit whole.
3. A single image produces a single-page PDF.
4. Sharp edges and text in the image remain legible; the image is not downscaled below readability by default.

**Edge / error cases.** Unsupported file: rejected or converted by detected content per the same UNDETERMINED point as T-C2P-04; never a silent blank page. Corrupt input: that file fails and is reported; other files still convert. Empty file: reported as empty, no page for it. Huge file: UNDETERMINED (§6).

**Black-box test vectors.**
- Normal: two PNG screenshots added in order → one PDF, 2 pages, screenshots in order, text in the screenshots legible.
- Edge: a PNG with a transparent background → one PDF page on which the image content is fully visible (no content lost to transparency handling).

### T-C2P-06 — WebP to PDF · Class: IMAGE · Phase: 1 (MVP)

**Purpose.** Builds a PDF from one or more WebP images, so modern web-format images can be shared as a document.

**Inputs.** Accepted: `.webp` files. Multiple files per run, combined into one PDF in the user's arranged order. Practical size/page limits: UNDETERMINED (§6).

**Outputs.** One PDF per run, one page per image by default. Page size follows the image's aspect ratio; the image is never cropped and is scaled down only if it exceeds the page.

**Options + defaults.** No output-changing option is determined from the allowed inputs — UNDETERMINED (§6). Default behaviour: one image per page, whole image visible, no cropping, colour preserved. (Whether animated WebP files are accepted, and if so whether only the first frame is used, is UNDETERMINED — §6.)

**Behaviour rules.**
1. Images appear in the PDF in the order shown in the file list.
2. An image is never cropped; if it does not fit the page it is scaled down to fit whole.
3. A single image produces a single-page PDF.
4. Colour images stay in colour.

**Edge / error cases.** Unsupported file: rejected or converted by detected content per the same UNDETERMINED point as T-C2P-04; never a silent blank page. Corrupt input: that file fails and is reported; other files still convert. Empty file: reported as empty, no page for it. Huge file: UNDETERMINED (§6).

**Black-box test vectors.**
- Normal: two WebP images added in order → one PDF, 2 pages, images in order, each whole.
- Edge: an animated WebP file → the run either converts its first frame and states that, or rejects it with a stated reason; it must not silently produce a multi-page PDF of every frame unless that is the decided behaviour (UNDETERMINED).

### T-C2P-07 — SVG to PDF · Class: IMAGE · Phase: 1 (MVP)

**Purpose.** Builds a PDF from one or more SVG vector graphics, so logos and diagrams stay sharp at any size in the document.

**Inputs.** Accepted: `.svg` files. Multiple files per run, combined into one PDF in the user's arranged order. Practical size/page limits: UNDETERMINED (§6).

**Outputs.** One PDF per run, one page per graphic by default. Because the source is vector, the graphic is rendered as vector content in the PDF where possible (whether vector is preserved or rasterised is UNDETERMINED — §6); either way the graphic stays sharp when zoomed, within the limits of the chosen rendering. Page size follows the graphic's declared size/aspect ratio where the file states one.

**Options + defaults.** No output-changing option is determined from the allowed inputs — UNDETERMINED (§6). Default behaviour: one graphic per page, whole graphic visible, no cropping.

**Behaviour rules.**
1. Graphics appear in the PDF in the order shown in the file list.
2. A graphic is never cropped; if it does not fit the page it is scaled down to fit whole.
3. A single graphic produces a single-page PDF.
4. Text inside the graphic remains text where the graphic's text is real text and the rendering path preserves it; (whether this holds is UNDETERMINED — §6).

**Edge / error cases.** Unsupported file (e.g. an SVG that references external images or fonts that are missing): the run either renders with the missing parts omitted and reports that, or fails with a stated reason — which applies is UNDETERMINED (§6); it must not silently produce a blank page. Corrupt input: that file fails and is reported; other files still convert. Empty file: reported as empty, no page for it. Huge file: UNDETERMINED (§6).

**Black-box test vectors.**
- Normal: a simple SVG logo (shapes + text) → one PDF, 1 page, logo whole and sharp when zoomed.
- Edge: an SVG that references an external image file that is not present → the run reports the missing reference or fails with a stated reason; it does not produce a silently blank page.

### T-C2P-08 — BMP to PDF · Class: IMAGE · Phase: 1 (MVP)

**Purpose.** Builds a PDF from one or more BMP images, so uncompressed bitmap images can be shared as a document.

**Inputs.** Accepted: `.bmp` files. Multiple files per run, combined into one PDF in the user's arranged order. Practical size/page limits: UNDETERMINED (§6).

**Outputs.** One PDF per run, one page per image by default. Page size follows the image's aspect ratio; the image is never cropped and is scaled down only if it exceeds the page. Colour images stay in colour.

**Options + defaults.** No output-changing option is determined from the allowed inputs — UNDETERMINED (§6). Default behaviour: one image per page, whole image visible, no cropping.

**Behaviour rules.**
1. Images appear in the PDF in the order shown in the file list.
2. An image is never cropped; if it does not fit the page it is scaled down to fit whole.
3. A single image produces a single-page PDF.

**Edge / error cases.** Unsupported file: rejected or converted by detected content per the same UNDETERMINED point as T-C2P-04; never a silent blank page. Corrupt input: that file fails and is reported; other files still convert. Empty file: reported as empty, no page for it. Huge file: BMP files are uncompressed and can be very large; no numeric limit is specified — behaviour UNDETERMINED (§6).

**Black-box test vectors.**
- Normal: two BMP images added in order → one PDF, 2 pages, images in order, each whole.
- Edge: a run with one valid BMP and one 0-byte BMP → one PDF with only the valid image's page, and the result reports the empty file.

### T-C2P-09 — HEIC to PDF · Class: IMAGE · Phase: 1 (MVP)

**Purpose.** Builds a PDF from one or more HEIC photos, so photos taken on modern phones can be shared as a document without first converting them by hand.

**Inputs.** Accepted: `.heic` / `.heif` files. Multiple files per run, combined into one PDF in the user's arranged order. Practical size/page limits: UNDETERMINED (§6).

**Outputs.** One PDF per run, one page per image by default. Page size follows the image's aspect ratio; the image is never cropped and is scaled down only if it exceeds the page. Colour images stay in colour.

**Options + defaults.** No output-changing option is determined from the allowed inputs — UNDETERMINED (§6). Default behaviour: one image per page, whole image visible, no cropping. (Whether a multi-image HEIC container contributes one page or one page per contained image is UNDETERMINED — §6.)

**Behaviour rules.**
1. Images appear in the PDF in the order shown in the file list.
2. An image is never cropped; if it does not fit the page it is scaled down to fit whole.
3. The photo's stored orientation is honoured, so a portrait photo does not come out sideways.
4. A single image produces a single-page PDF.

**Edge / error cases.** Unsupported file: rejected or converted by detected content per the same UNDETERMINED point as T-C2P-04; never a silent blank page. Corrupt input: that file fails and is reported; other files still convert. Empty file: reported as empty, no page for it. Huge file: UNDETERMINED (§6).

**Black-box test vectors.**
- Normal: two HEIC phone photos (one portrait, one landscape) added in order → one PDF, 2 pages, photos in order, each whole and correctly oriented.
- Edge: a HEIC file containing a burst sequence (multiple images in one container) → the run states how many pages it produced from that one file (UNDETERMINED which count is correct until decided; the test asserts only that the count is stated and no image is silently dropped without a report).

### T-C2P-10 — TIFF to PDF · Class: IMAGE · Phase: 1 (MVP)

**Purpose.** Builds a PDF from one or more TIFF images, so scanned and archival images can be shared as a document.

**Inputs.** Accepted: `.tif` / `.tiff` files. Multiple files per run, combined into one PDF in the user's arranged order. Practical size/page limits: UNDETERMINED (§6).

**Outputs.** One PDF per run. A multi-page TIFF contributes one PDF page per TIFF page, in TIFF page order; a single-page TIFF contributes one page. Page size follows each image's aspect ratio; an image is never cropped and is scaled down only if it exceeds the page.

**Options + defaults.** No output-changing option is determined from the allowed inputs — UNDETERMINED (§6). Default behaviour: one image page per TIFF page, whole image visible, no cropping, colour preserved.

**Behaviour rules.**
1. Images and TIFF pages appear in the PDF in the order shown in the file list, and within a file in TIFF page order.
2. An image is never cropped; if it does not fit the page it is scaled down to fit whole.
3. Colour images stay in colour; greyscale images stay greyscale.
4. A single-page TIFF produces a single-page PDF.

**Edge / error cases.** Unsupported file: rejected or converted by detected content per the same UNDETERMINED point as T-C2P-04; never a silent blank page. Corrupt input: that file fails and is reported; other files still convert. Empty file: reported as empty, no page for it. Huge file (multi-page TIFFs can be very large): UNDETERMINED (§6).

**Black-box test vectors.**
- Normal: one 3-page TIFF (a 3-page scan) → one PDF, 3 pages, in scan order, each page whole.
- Edge: a TIFF using a compression scheme the converter cannot read → the file fails with a stated reason (not a blank page), and the result names the file.

### T-C2P-11 — Images to PDF · Class: IMAGE · Phase: 1 (MVP)

**Purpose.** Builds one PDF from many images in mixed formats, so a set of photos, screenshots, and graphics of different types can be combined into a single document in one run.

**Inputs.** Accepted: image files in mixed formats — JPG, PNG, WebP, SVG, BMP, HEIC, TIFF, and GIF (GIF has no standalone tool; it is covered here). Multiple files per run, combined into one PDF in the user's arranged order. Practical size/page limits: UNDETERMINED (§6).

**Outputs.** One PDF per run. Each image contributes pages exactly as its own single-format tool would (one page per image; one page per TIFF page; see T-C2P-04…T-C2P-10). Page size follows each image's aspect ratio; an image is never cropped and is scaled down only if it exceeds the page.

**Options + defaults.** No output-changing option is determined from the allowed inputs — UNDETERMINED (§6). Default behaviour: one image per page (except multi-page TIFF), whole image visible, no cropping, in the user's arranged order.

**Behaviour rules.**
1. Images appear in the PDF in the order shown in the file list, regardless of format.
2. The per-format rules of T-C2P-04…T-C2P-10 apply to each file according to its detected format.
3. A file whose extension does not match its actual format is handled by detected content or rejected with a stated reason (same UNDETERMINED point as T-C2P-04); it must not silently produce a blank page.
4. A GIF contributes its first frame by default (whether animated GIFs contribute more is UNDETERMINED — §6).

**Edge / error cases.** Unsupported file (e.g. a RAW camera file): rejected with a stated reason; other files still convert. Corrupt input: that file fails and is reported; other files still convert. Empty file: reported as empty, no page for it. Huge file / very many images: UNDETERMINED (§6).

**Black-box test vectors.**
- Normal: one JPG, one PNG, and one GIF added in that order → one PDF, 3 pages, in that order, each image whole.
- Edge: a run mixing one valid JPG, one corrupt PNG, and one unsupported RAW file → one PDF with only the JPG's page, and the result reports both the corrupt file and the unsupported file by name.

---

## 3. E-books (EBOOK)

### T-C2P-22 — EPUB to PDF · Class: EBOOK · Phase: Later

**Purpose.** Turns an EPUB e-book into a PDF, so a reflowable e-book can be read and printed as fixed pages.

**Inputs.** Accepted: `.epub` files. Single file per run. Practical size/page limits: UNDETERMINED (§6).

**Outputs.** One PDF per input file. Chapters follow the book's own order. Reflowable text is paginated into PDF pages; the pagination rule (page size, font size, margins) is UNDETERMINED (§6). Embedded images are carried over at their position in the text. "Keeps layout" here means chapter order, headings, and image placement are preserved; exact line breaks of the e-book reader are not promised, because reflowable text has no fixed pages in the source.

**Options + defaults.** No output-changing option is determined from the allowed inputs — UNDETERMINED (§6). Default behaviour: convert the whole book, chapters in order.

**Behaviour rules.**
1. The whole book is converted, chapters in book order.
2. Text remains selectable text in the PDF.
3. The table of contents, where the book carries one, is reflected in the PDF's reading order (whether it also becomes PDF bookmarks is UNDETERMINED — §6).
4. Embedded images are carried over at their position.
5. No chapter is silently omitted; if a chapter cannot be rendered, the run reports it.

**Edge / error cases.** Unsupported file: rejected with a stated reason. Corrupt input (including an EPUB whose container is damaged): fails, reported as corrupt. Empty file: no PDF, per S-7. Password-protected (DRM-protected) input: per S-6 — the tool reports the file as protected and does not attempt to bypass the protection. Huge file (very long book): UNDETERMINED (§6).

**Black-box test vectors.**
- Normal: a 3-chapter EPUB with two embedded images → one PDF, chapters in order, images present, text selectable.
- Edge: a DRM-protected EPUB → no PDF produced; the result reports the file as protected.

### T-C2P-23 — MOBI to PDF · Class: EBOOK · Phase: Later

**Purpose.** Turns a MOBI e-book into a PDF, so a book in the older Kindle format can be read and printed as fixed pages.

**Inputs.** Accepted: `.mobi` files (including the AZW3 variant only if the design decides so — UNDETERMINED, §6). Single file per run. Practical size/page limits: UNDETERMINED (§6).

**Outputs.** One PDF per input file. Chapters follow the book's own order. Reflowable text is paginated into PDF pages; the pagination rule is UNDETERMINED (§6). Embedded images are carried over at their position. "Keeps layout" means chapter order, headings, and image placement are preserved; exact line breaks are not promised.

**Options + defaults.** No output-changing option is determined from the allowed inputs — UNDETERMINED (§6). Default behaviour: convert the whole book, chapters in order.

**Behaviour rules.**
1. The whole book is converted, chapters in book order.
2. Text remains selectable text in the PDF.
3. Embedded images are carried over at their position.
4. No chapter is silently omitted; if a chapter cannot be rendered, the run reports it.

**Edge / error cases.** Unsupported file: rejected with a stated reason. Corrupt input: fails, reported as corrupt. Empty file: no PDF, per S-7. Password-protected (DRM-protected) input: per S-6. Huge file: UNDETERMINED (§6).

**Black-box test vectors.**
- Normal: a 2-chapter MOBI with one embedded image → one PDF, chapters in order, image present, text selectable.
- Edge: a DRM-protected MOBI → no PDF produced; the result reports the file as protected.

### T-C2P-24 — FB2 to PDF · Class: EBOOK · Phase: Later

**Purpose.** Turns a FictionBook e-book into a PDF, so a book in the open FictionBook format can be read and printed as fixed pages.

**Inputs.** Accepted: `.fb2` files (including `.fb2.zip` only if the design decides so — UNDETERMINED, §6). Single file per run. Practical size/page limits: UNDETERMINED (§6).

**Outputs.** One PDF per input file. Sections follow the book's own order. Text is paginated into PDF pages; the pagination rule is UNDETERMINED (§6). Embedded images are carried over at their position. "Keeps layout" means section order, headings, and image placement are preserved; exact line breaks are not promised.

**Options + defaults.** No output-changing option is determined from the allowed inputs — UNDETERMINED (§6). Default behaviour: convert the whole book, sections in order.

**Behaviour rules.**
1. The whole book is converted, sections in book order.
2. Text remains selectable text in the PDF.
3. Embedded images are carried over at their position.
4. No section is silently omitted; if a section cannot be rendered, the run reports it.

**Edge / error cases.** Unsupported file (including malformed XML inside the FB2): rejected or reported as corrupt with a stated reason. Corrupt input: fails, reported as corrupt. Empty file: no PDF, per S-7. Password-protected input: FB2 has no standard protection; a file claiming protection is treated as unsupported. Huge file: UNDETERMINED (§6).

**Black-box test vectors.**
- Normal: a 2-section FB2 with one embedded image → one PDF, sections in order, image present, text selectable.
- Edge: an FB2 file with malformed XML → conversion fails, reported as corrupt, no partial PDF kept.

### T-C2P-25 — CBZ to PDF · Class: EBOOK · Phase: Later

**Purpose.** Turns a comic-book archive into a PDF, so a comic stored as a zipped set of page images can be read as a single document.

**Inputs.** Accepted: comic-book archive files (`.cbz`; `.cbr` is covered by this tool per inventory — whether CBR is accepted is UNDETERMINED, §6). Single file per run. Practical size/page limits: UNDETERMINED (§6).

**Outputs.** One PDF per input file. Each image inside the archive becomes one PDF page, in archive order (the archive's own file ordering). Page size follows each image's aspect ratio; an image is never cropped and is scaled down only if it exceeds the page.

**Options + defaults.** No output-changing option is determined from the allowed inputs — UNDETERMINED (§6). Default behaviour: one archive image per PDF page, in archive order, whole image visible.

**Behaviour rules.**
1. Archive entries are converted in the archive's stored order.
2. Non-image entries inside the archive (e.g. a metadata file) are ignored and do not produce pages; the run does not report them as failures.
3. An image entry that is corrupt fails that page and is reported; the remaining pages still convert.
4. An archive containing no images produces no PDF and is reported as an empty-input failure.

**Edge / error cases.** Unsupported file (e.g. a `.cbr` if CBR is not accepted, or a ZIP that is not a comic archive): rejected with a stated reason. Corrupt archive (cannot be opened at all): fails, reported as corrupt. Empty file: no PDF, per S-7. Password-protected archive: per S-6. Huge archive (very many pages): UNDETERMINED (§6).

**Black-box test vectors.**
- Normal: a CBZ holding 5 page images in order → one PDF, 5 pages, in archive order, each page whole.
- Edge: a CBZ holding 3 valid images and 1 corrupt image → one PDF with 3 pages, and the result reports the corrupt entry by name.

---

## 4. Data / text files (DATA)

### T-C2P-12 — Text to PDF · Class: DATA · Phase: Later

**Purpose.** Turns a plain-text file into a formatted PDF, so notes, logs, and plain text can be read and printed as a document.

**Inputs.** Accepted: `.txt` files. Single file per run. Practical size/page limits: UNDETERMINED (§6). (Which text encodings are accepted and what happens with an undecodable file is UNDETERMINED — §6.)

**Outputs.** One PDF per input file. Text is laid out as readable lines and paragraphs on standard pages; long content flows across multiple pages with no truncation. The font, font size, line spacing, and margins used are UNDETERMINED (§6). Text remains selectable text in the PDF.

**Options + defaults.** No output-changing option is determined from the allowed inputs — UNDETERMINED (§6). Default behaviour: convert the whole file, lines in file order.

**Behaviour rules.**
1. Every line of the file appears in the PDF in file order; no line is silently dropped.
2. Long lines wrap onto the next line rather than running off the page (whether wrapping is by word or by character is UNDETERMINED — §6).
3. Blank lines in the source produce blank space in the PDF, preserving the file's visible structure.
4. A file containing only blank lines is treated as empty (S-7).

**Edge / error cases.** Unsupported file (e.g. a binary file renamed to `.txt`): rejected or reported as undecodable with a stated reason; never converted into a PDF of garbled characters without a report. Corrupt input: not generally applicable to plain text; an undecodable file is reported as such. Empty file: no PDF, per S-7. Password-protected input: not applicable. Huge file (very many lines): no numeric limit specified; behaviour UNDETERMINED (§6).

**Black-box test vectors.**
- Normal: a `.txt` file of 60 lines including blank lines and a very long line → one PDF, all 60 lines present in order, long line wrapped and fully readable, no text cut off at the page edge.
- Edge: a 0-byte `.txt` file → no PDF produced; the result reports an empty input.

### T-C2P-13 — Markdown to PDF · Class: DATA · Phase: Later

**Purpose.** Renders a Markdown file as a PDF with its formatting applied, so a Markdown document can be read and printed as a finished document.

**Inputs.** Accepted: `.md` / `.markdown` files. Single file per run. Practical size/page limits: UNDETERMINED (§6).

**Outputs.** One PDF per input file. Headings, bold/italic, lists, links, code blocks, tables, and images are rendered with formatting applied. Text remains selectable text in the PDF. Page size, font choices, and margins are UNDETERMINED (§6).

**Options + defaults.** No output-changing option is determined from the allowed inputs — UNDETERMINED (§6). Default behaviour: render the whole file, blocks in file order.

**Behaviour rules.**
1. Every block of the file appears in the PDF in file order; no block is silently dropped.
2. Headings are rendered as headings (larger, distinct from body text); heading levels keep their relative order.
3. Code blocks are rendered as distinct blocks preserving their line breaks and spacing.
4. Tables keep their rows, columns, and cell text.
5. A link is rendered as its link text; whether it also becomes a clickable link in the PDF is UNDETERMINED (§6).
6. An image reference that cannot be resolved is reported, and the run continues with the remaining content (whether the missing image leaves a placeholder is UNDETERMINED).

**Edge / error cases.** Unsupported file: rejected with a stated reason. Corrupt input: a Markdown file is plain text, so "corrupt" means undecodable text — reported as such. Empty file: no PDF, per S-7. Password-protected input: not applicable. Huge file: UNDETERMINED (§6).

**Black-box test vectors.**
- Normal: a `.md` file with a level-1 heading, a paragraph with bold text, a bulleted list, and a fenced code block → one PDF with the heading distinct, bold applied, list items in order, code block lines intact.
- Edge: a `.md` file referencing an image file that does not exist → the PDF still contains all text content, and the result reports the missing image.

### T-C2P-14 — JSON to PDF · Class: DATA · Phase: Later

**Purpose.** Renders structured JSON data as a readable PDF, so data that is stored as JSON can be read and printed without a code editor.

**Inputs.** Accepted: `.json` files. Single file per run. Practical size/page limits: UNDETERMINED (§6).

**Outputs.** One PDF per input file. The JSON structure (objects, arrays, keys, values) is rendered as readable pages; the exact rendering (indented text, tables, or a tree layout) is UNDETERMINED (§6). All keys and values in the source appear in the output; no data is silently dropped. Text remains selectable text in the PDF.

**Options + defaults.** No output-changing option is determined from the allowed inputs — UNDETERMINED (§6). Default behaviour: render the whole document, preserving the JSON structure visibly.

**Behaviour rules.**
1. The entire JSON document is rendered; nested objects and arrays keep their nesting visible (indentation or an equivalent visual cue).
2. Long content flows across multiple pages with no truncation.
3. String, number, boolean, and null values are all shown as their literal values.
4. Duplicate keys, if present in the source, are rendered as they appear rather than silently merged (whether duplicates are flagged is UNDETERMINED).

**Edge / error cases.** Unsupported file: rejected with a stated reason. Invalid JSON (malformed syntax): conversion fails, reported as invalid JSON with a stated reason, no PDF produced. Empty file: no PDF, per S-7. A JSON file containing only `null` or `{}`: whether this yields a one-page PDF stating the value or an empty-input failure is UNDETERMINED (§6). Password-protected input: not applicable. Huge file (very deeply nested or very large): UNDETERMINED (§6).

**Black-box test vectors.**
- Normal: a `.json` file with a nested object (3 keys, one holding an array of 3 items) → one PDF in which all keys, values, and array items are visible and the nesting is apparent.
- Edge: a `.json` file with a missing closing brace → no PDF produced; the result reports invalid JSON.

### T-C2P-15 — XML to PDF · Class: DATA · Phase: Later

**Purpose.** Renders an XML document as a readable PDF, so structured XML data can be read and printed without a code editor.

**Inputs.** Accepted: `.xml` files. Single file per run. Practical size/page limits: UNDETERMINED (§6).

**Outputs.** One PDF per input file. The XML structure (elements, attributes, text content) is rendered as readable pages; the exact rendering (indented text or a tree layout) is UNDETERMINED (§6). All elements, attributes, and text in the source appear in the output; no data is silently dropped. Text remains selectable text in the PDF.

**Options + defaults.** No output-changing option is determined from the allowed inputs — UNDETERMINED (§6). Default behaviour: render the whole document, preserving the XML structure visibly.

**Behaviour rules.**
1. The entire XML document is rendered; nested elements keep their nesting visible.
2. Element attributes are shown alongside their element (how — inline or otherwise — is UNDETERMINED).
3. Long content flows across multiple pages with no truncation.
4. Whether an associated stylesheet in the XML is applied or ignored is UNDETERMINED (§6).

**Edge / error cases.** Unsupported file: rejected with a stated reason. Malformed XML (not well-formed): conversion fails, reported as invalid XML, no PDF produced. Empty file: no PDF, per S-7. Password-protected input: not applicable. Huge file: UNDETERMINED (§6).

**Black-box test vectors.**
- Normal: a well-formed `.xml` file with a root element, two child elements with attributes, and text content → one PDF in which elements, attributes, and text are all visible with nesting apparent.
- Edge: an `.xml` file with a mismatched closing tag → no PDF produced; the result reports invalid XML.

### T-C2P-16 — CSV to PDF · Class: DATA · Phase: Later

**Purpose.** Renders comma-separated table data as a PDF, so spreadsheet-style data stored as CSV can be read and printed as a table.

**Inputs.** Accepted: `.csv` files. Single file per run. Practical size/page limits: UNDETERMINED (§6). (Which delimiter is assumed when the file does not use commas, and how quoted fields are handled, is UNDETERMINED — §6.)

**Outputs.** One PDF per input file. Rows and columns are rendered as a table; the header row, where the file has one, is shown as the table header (whether the first row is treated as a header automatically or by an option is UNDETERMINED — §6). A table wider than the page is handled without silently dropping columns (scale to fit vs. split across pages is UNDETERMINED — §6). Long tables flow across multiple pages.

**Options + defaults.** No output-changing option is determined from the allowed inputs — UNDETERMINED (§6). Default behaviour: render the whole file as one table, rows in file order.

**Behaviour rules.**
1. Every row and every field of the file appears in the PDF; no row or column is silently dropped.
2. Fields keep their values as written in the source.
3. Rows appear in file order.
4. A table longer than one page continues onto following PDF pages rather than being cut off.

**Edge / error cases.** Unsupported file: rejected with a stated reason. Malformed CSV (e.g. an unclosed quote): the run either fails with a stated reason or renders the rows it can parse and reports the problem — which applies is UNDETERMINED (§6); it must not silently drop rows. Empty file: no PDF, per S-7. Password-protected input: not applicable. Huge file (very many rows/columns): UNDETERMINED (§6).

**Black-box test vectors.**
- Normal: a `.csv` file with a header row and 10 data rows of 4 columns → one PDF showing a table with the header and all 10 rows, values matching the source.
- Edge: a `.csv` file with rows of inconsistent column counts → the PDF still shows every row, and the result states how the ragged rows were handled (UNDETERMINED which handling is correct until decided).

---

## 5. Other documents (OTHER)

### T-C2P-21 — ODG to PDF · Class: OTHER · Phase: Later

**Purpose.** Turns an OpenDocument drawing into a PDF, so a vector drawing made in an open-source office suite can be viewed and printed as a document.

**Inputs.** Accepted: `.odg` files. Single file per run. Practical size/page limits: UNDETERMINED (§6).

**Outputs.** One PDF per input file. Page size and orientation follow the drawing's page setup in the source. "Keeps layout" means shapes, lines, text, and images appear in the same relative positions as in the drawing. Whether vector shapes stay vector in the PDF or are rasterised is UNDETERMINED (§6).

**Options + defaults.** No output-changing option is determined from the allowed inputs — UNDETERMINED (§6). Default behaviour: convert the whole drawing as it would appear when printed.

**Behaviour rules.**
1. The whole drawing is converted; no shape is silently omitted.
2. Text in the drawing remains selectable text in the PDF where the rendering path preserves it (whether this holds is UNDETERMINED — §6).
3. A drawing with several pages produces one PDF page per drawing page, in order.
4. A drawing with no pages produces no PDF and is reported as an empty-input failure.

**Edge / error cases.** Unsupported file: rejected with a stated reason. Corrupt input: fails, reported as corrupt. Empty file: no PDF, per S-7. Password-protected input: per S-6. Huge file: UNDETERMINED (§6).

**Black-box test vectors.**
- Normal: a one-page `.odg` with two shapes, a line, and a text label → one PDF, 1 page, shapes and label present in position.
- Edge: a corrupt `.odg` (truncated file) → conversion fails, reported as corrupt, no partial PDF kept.

### T-C2P-26 — XPS to PDF · Class: OTHER · Phase: Later

**Purpose.** Turns an XPS document into a PDF, so a document in Microsoft's fixed-page format can be read on any machine without XPS support.

**Inputs.** Accepted: `.xps` files (whether `.oxps` is also accepted is UNDETERMINED — §6). Single file per run. Practical size/page limits: UNDETERMINED (§6).

**Outputs.** One PDF per input file, one PDF page per XPS page, in order. Page size and orientation follow each XPS page. "Keeps layout" means text, images, and vector content appear in the same positions as on the XPS page.

**Options + defaults.** No output-changing option is determined from the allowed inputs — UNDETERMINED (§6). Default behaviour: convert every page, in order.

**Behaviour rules.**
1. Every page of the XPS document becomes a PDF page, in order; no page is omitted.
2. Text remains selectable text in the PDF where the source text is real text.
3. Images are carried over at their position.
4. A document with no pages produces no PDF and is reported as an empty-input failure.

**Edge / error cases.** Unsupported file: rejected with a stated reason. Corrupt input: fails, reported as corrupt. Empty file: no PDF, per S-7. Password-protected input: XPS has no standard password protection; a file claiming protection is treated as unsupported. Huge file: UNDETERMINED (§6).

**Black-box test vectors.**
- Normal: a 3-page `.xps` with text and one image → one PDF, 3 pages, text selectable, image present.
- Edge: an `.xps` file that is actually a ZIP of unrelated files → rejected as unsupported/corrupt, no PDF produced.

### T-C2P-27 — Email to PDF · Class: OTHER · Phase: Later

**Purpose.** Turns saved email files into a PDF, so a message with its headers, body, and attachments can be read, printed, and archived as a document.

**Inputs.** Accepted: saved email files (`.eml`, `.msg`). Single file per run; whether several emails can be combined into one PDF in a single run is UNDETERMINED (§6). Practical size/page limits: UNDETERMINED (§6).

**Outputs.** One PDF per input file. The PDF shows the message headers (sender, recipients, subject, date) and the message body in reading order. Whether attachments are embedded in the PDF, listed, or rendered as pages is UNDETERMINED (§6). The body text remains selectable text in the PDF.

**Options + defaults.** No output-changing option is determined from the allowed inputs — UNDETERMINED (§6). Default behaviour: convert the whole message — headers plus body — in reading order.

**Behaviour rules.**
1. Headers appear before the body, in a fixed order (sender, recipients, subject, date — the exact order is a UI detail for the implementation spec, not decided here).
2. The body is rendered in full; long bodies flow across multiple pages with no truncation.
3. An HTML body is rendered as formatted text; a plain-text body is rendered as text. (Which form is used when a message carries both is UNDETERMINED — §6.)
4. An email with no body produces a PDF containing only its headers, and the run reports that the body was empty (whether this counts as success or as an empty-input failure is UNDETERMINED — §6).

**Edge / error cases.** Unsupported file: rejected with a stated reason. Corrupt input (unparseable message file): fails, reported as corrupt. Empty file: no PDF, per S-7. Password-protected input: not applicable to EML/MSG as saved files. Huge file (very large body or attachments): UNDETERMINED (§6).

**Black-box test vectors.**
- Normal: an `.eml` file with headers, a two-paragraph plain-text body, and a subject line → one PDF showing sender, subject, and date plus both paragraphs in order, text selectable.
- Edge: an `.eml` file with an HTML body and no plain-text part → one PDF containing the body's readable text (no raw HTML markup shown as text).

### T-C2P-28 — WPD to PDF · Class: OTHER · Phase: Later

**Purpose.** Turns a WordPerfect document into a PDF that keeps its layout, for documents made in WordPerfect.

**Inputs.** Accepted: `.wpd` files. Single file per run. Practical size/page limits: UNDETERMINED (§6).

**Outputs.** One PDF per input file. Page size and orientation follow the source document's page setup. "Keeps layout" means text, paragraphs, tables, and images appear in the same order and relative positions as in the source.

**Options + defaults.** No output-changing option is determined from the allowed inputs — UNDETERMINED (§6). Default behaviour: convert the whole document as it would appear when printed.

**Behaviour rules.**
1. The whole document is converted in reading order.
2. Text remains selectable text in the PDF.
3. Tables keep their rows, columns, and cell text, continuing across pages rather than being cut off.
4. Embedded images are carried over at their position.
5. Font substitution follows the same rule as T-C2P-01 rule 5.

**Edge / error cases.** Unsupported file: rejected with a stated reason. Corrupt input: fails, reported as corrupt. Empty file: no PDF, per S-7. Password-protected input: per S-6. Huge file: UNDETERMINED (§6).

**Black-box test vectors.**
- Normal: a 2-page `.wpd` with a heading, body text, and a table → one PDF, 2 pages, table text selectable.
- Edge: a `.wpd` file in a very old WordPerfect version the converter cannot read → reported as unsupported (not silently converted with missing content), no PDF produced.

### T-C2P-31 — PUB to PDF · Class: OTHER · Phase: Later

**Purpose.** Turns a Microsoft Publisher file into a PDF that keeps its layout, for desktop-published documents made in Publisher.

**Inputs.** Accepted: `.pub` files. Single file per run. Practical size/page limits: UNDETERMINED (§6).

**Outputs.** One PDF per input file, one PDF page per publication page, in order. Page size and orientation follow the publication's page setup. "Keeps layout" means text frames, images, and shapes appear in the same relative positions as on the publication page.

**Options + defaults.** No output-changing option is determined from the allowed inputs — UNDETERMINED (§6). Default behaviour: convert every page, in order.

**Behaviour rules.**
1. Every page of the publication becomes a PDF page, in order; no page is omitted.
2. Text remains selectable text in the PDF where the source text is real text.
3. Images and shapes are carried over at their positions.
4. A publication with no pages produces no PDF and is reported as an empty-input failure.

**Edge / error cases.** Unsupported file: rejected with a stated reason. Corrupt input: fails, reported as corrupt. Empty file: no PDF, per S-7. Password-protected input: per S-6. Huge file: UNDETERMINED (§6).

**Black-box test vectors.**
- Normal: a 2-page `.pub` newsletter with a headline, two text frames, and one image → one PDF, 2 pages, headline and image present in position.
- Edge: a `.pub` file in a version the converter cannot read → reported as unsupported, no PDF produced.

### T-C2P-32 — VSD to PDF · Class: OTHER · Phase: Later

**Purpose.** Turns a Visio diagram file into a PDF, so a diagram can be viewed and printed without Visio installed.

**Inputs.** Accepted: Visio files (`.vsd`, `.vsdx`). Single file per run. Practical size/page limits: UNDETERMINED (§6).

**Outputs.** One PDF per input file, one PDF page per diagram page, in order. Page size and orientation follow each diagram page's setup. "Keeps layout" means shapes, connectors, labels, and images appear in the same relative positions as on the diagram page.

**Options + defaults.** No output-changing option is determined from the allowed inputs — UNDETERMINED (§6). Default behaviour: convert every diagram page, in order.

**Behaviour rules.**
1. Every diagram page becomes a PDF page, in order; no page is omitted.
2. Shape labels remain selectable text in the PDF where the rendering path preserves them (whether this holds is UNDETERMINED — §6).
3. Connectors between shapes are carried over, so the diagram's structure stays readable.
4. A file with no diagram pages produces no PDF and is reported as an empty-input failure.

**Edge / error cases.** Unsupported file: rejected with a stated reason. Corrupt input: fails, reported as corrupt. Empty file: no PDF, per S-7. Password-protected input: per S-6. Huge file (very large or complex diagram): UNDETERMINED (§6).

**Black-box test vectors.**
- Normal: a 2-page `.vsdx` flowchart (shapes + connectors + labels) → one PDF, 2 pages, shapes and connectors present, labels readable.
- Edge: a `.vsd` file in a very old Visio version the converter cannot read → reported as unsupported, no PDF produced.

### T-C2P-33 — PSD to PDF · Class: OTHER · Phase: Later

**Purpose.** Turns a Photoshop image file into a PDF, so a layered design file can be viewed and shared as a flat document.

**Inputs.** Accepted: `.psd` files. Single file per run. Practical size/page limits: UNDETERMINED (§6).

**Outputs.** One PDF per input file. The PDF shows the file's flattened composite image (all visible layers combined), one page by default. Page size follows the image's aspect ratio; the image is never cropped and is scaled down only if it exceeds the page. Whether individual layers, hidden layers, or layer effects are handled in any other way is UNDETERMINED (§6).

**Options + defaults.** No output-changing option is determined from the allowed inputs — UNDETERMINED (§6). Default behaviour: one page showing the flattened composite of the visible layers, whole image visible, no cropping, colour preserved.

**Behaviour rules.**
1. The flattened composite of the visible layers is rendered; hidden layers do not appear.
2. The image is never cropped; if it does not fit the page it is scaled down to fit whole.
3. A single PSD produces a single-page PDF by default (whether multi-page output is ever offered is UNDETERMINED).
4. Colour is preserved.

**Edge / error cases.** Unsupported file: rejected with a stated reason. Corrupt input: fails, reported as corrupt. Empty file: no PDF, per S-7. Password-protected input: not applicable to PSD. Huge file (very large canvas or many layers): UNDETERMINED (§6).

**Black-box test vectors.**
- Normal: a `.psd` with two visible layers (background + text layer) → one PDF, 1 page, showing the combined image with both layers visible.
- Edge: a `.psd` with one visible layer and one hidden layer → one PDF page showing only the visible layer's content; the hidden layer's content does not appear.

---

## 6. UNDETERMINED

Behaviours that could not be determined from the allowed inputs (`spec/inventory.md` and `RESEARCH-OPTION-1-CLEANROOM.md` §1.1, §2, §7, §8). Nothing here was invented; each item needs a decision or a black-box observation before implementation.

**U-1. Numeric limits.** No maximum file size, page count, image count per run, or image dimension is specified for any of the 33 tools. The allowed inputs state no numbers. A limit (or an explicit "no limit, best effort") must be decided per tool or per class.

**U-2. Output options for every tool.** No output-changing option (page size, orientation, margins, images per page, fit/scale mode, page-range selection, sheet selection, notes inclusion, hidden-slide handling, attachment handling) is determined from the allowed inputs. Each tool's Options section above therefore lists none as decided. The Phase 1 / Phase 3 design must decide the option set per tool, with defaults, before implementation.

**U-3. Output file naming on collision.** The default output name (input base name + `.pdf`) is specified, but what happens when a file of that name already exists in the output folder (overwrite, auto-numbered suffix, or ask the user) is undetermined.

**U-4. Image page-size rule.** Whether image tools use a fixed page size (e.g. the image scaled to a standard page) or a page sized to each image is undetermined; §0 states only that the image is never cropped and the page follows the image's aspect ratio.

**U-5. Extension vs. detected format.** Whether a file whose extension does not match its actual content is converted by detected content or rejected is undetermined (affects T-C2P-04…T-C2P-11 and T-C2P-18).

**U-6. Transparency handling (PNG).** Whether transparent areas are flattened onto a background (and which colour) or preserved is undetermined (T-C2P-05).

**U-7. Animated and multi-image containers.** Whether animated WebP/GIF contribute only the first frame, and whether a multi-image HEIC container contributes one page or one page per contained image, is undetermined (T-C2P-06, T-C2P-09, T-C2P-11 rule 4).

**U-8. SVG rendering path.** Whether SVG graphics are preserved as vector content in the PDF or rasterised, whether text inside SVG stays selectable, and how missing external references (images, fonts) are handled, is undetermined (T-C2P-07).

**U-9. Office-conversion decision (Phase 3).** Per research §8.1/§8.2 and §8.4 question 4, the Word/Excel/PowerPoint conversion approach is undecided: bundle LibreOffice headless, defer, or use a cloud service. Until the boss decides, T-C2P-01…T-C2P-03 behaviour that depends on the engine (font substitution warning, chart support in Excel/ODS, wide-sheet handling, tracked-changes/comments handling, speaker notes, hidden slides) is undetermined.

**U-10. Chart support in spreadsheets.** Whether charts in XLSX/ODS files are carried over into the PDF is undetermined (T-C2P-02 rule 4, T-C2P-19 rule 4).

**U-11. E-book pagination.** Page size, font size, and margins for paginating reflowable EPUB/MOBI/FB2 text are undetermined, as is whether the book's table of contents becomes PDF bookmarks (T-C2P-22…T-C2P-24).

**U-12. E-book format variants.** Whether MOBI covers AZW3, whether FB2 covers `.fb2.zip`, and whether CBZ covers CBR are undetermined (T-C2P-23, T-C2P-24, T-C2P-25).

**U-13. Email attachments and body form.** Whether attachments are embedded, listed, or rendered as pages; which body form is used when a message carries both HTML and plain text; and whether a header-only email counts as success or as an empty-input failure are undetermined (T-C2P-27).

**U-14. Text encoding and wrapping.** Which text encodings Text to PDF accepts, what happens with an undecodable file, and whether long lines wrap by word or by character are undetermined (T-C2P-12).

**U-15. Structured-data rendering.** The exact rendering of JSON (indented text vs. tables vs. tree) and XML (including whether attributes are shown inline and whether an associated stylesheet is applied) is undetermined (T-C2P-14, T-C2P-15).

**U-16. CSV dialect.** The delimiter assumed for non-comma files, quoted-field handling, whether the first row is treated as a header, and how ragged rows and malformed CSV are handled are undetermined (T-C2P-16).

**U-17. Markdown links and images.** Whether links become clickable links in the PDF and whether a missing image leaves a placeholder are undetermined (T-C2P-13).

**U-18. JSON empty values.** Whether a JSON file containing only `null` or `{}` yields a one-page PDF or an empty-input failure is undetermined (T-C2P-14).

**U-19. RTF default page size.** The page size used when an RTF file states no page setup is undetermined (T-C2P-17).

**U-20. XPS variant.** Whether `.oxps` files are accepted alongside `.xps` is undetermined (T-C2P-26).

**U-21. WPS format scope.** Whether WPS Office documents saved with Word/Excel extensions belong to T-C2P-29 or to T-C2P-01/T-C2P-02 is undetermined (T-C2P-29).

**U-22. Old-format support.** For Pages, WPD, VSD, and PUB, which legacy file versions are readable and which are reported as unsupported is undetermined (T-C2P-28, T-C2P-30, T-C2P-31, T-C2P-32).

**U-23. Vector preservation in drawings/diagrams.** Whether ODG shapes and VSD/ODG text stay vector/selectable in the PDF or are rasterised is undetermined (T-C2P-21, T-C2P-32).

**U-24. PSD layer handling.** Beyond the flattened composite of visible layers, whether any layer-level behaviour (individual layers, layer effects, multi-page output) is offered is undetermined (T-C2P-33).

**U-25. Empty-but-structured inputs.** Whether a structurally valid but content-free document (blank slide deck, workbook with only empty sheets — cf. T-C2P-19 rule 5 — e-book with no chapters) yields a blank-page PDF or an empty-input failure is undetermined in general; shared rule S-7 covers only the zero-byte / no-content case.

**U-26. Multi-file office runs.** Whether adding several office documents to one run produces separate PDFs (specified here) or is blocked at the file-add step is a UI detail for ui-spec.md; the batch behaviour beyond "one PDF per file" is undetermined.

**U-27. Multi-email runs.** Whether several email files can be combined into one PDF in a single run is undetermined (T-C2P-27).

**U-28. "Keeps layout" fidelity measure.** No measurable fidelity threshold (e.g. what counts as acceptable font substitution or reflow) is stated in the allowed inputs; the black-box tests above assert content/order/presence only, not pixel fidelity.

---

*End of Convert to PDF spec — 33 tools (T-C2P-01…T-C2P-33). Phase counts: MVP (Phase 1) 8 · Phase 3: 3 · Later: 22.*
