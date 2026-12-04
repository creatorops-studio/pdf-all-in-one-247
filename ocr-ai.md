PDF All in One 247 Functional Spec v1.0 — 2026-12-04 — Apache-2.0 (spec text)

# OCR / Extract / AI — Functional Spec

## Scope and sources

This file specifies the four tools in the OCR / Extract / AI group (T-OCR-01 to
T-OCR-04) from the Phase 0 tool inventory. All descriptions below are fresh
functional prose written for this spec. Sources used: `spec/inventory.md`
(group 8) and `RESEARCH-OPTION-1-CLEANROOM.md` (§1.1, §1.2, §2, §7, §8).
No other source was consulted, and no code is specified here.

Page chrome (headers, file pickers, progress display, result actions, and
next-tool suggestions) follows the standard per-tool page pattern defined in
`ui-spec.md` and is not re-specified in this file. Only each tool's own
behavior — inputs, outputs, options, rules, and failure handling — is
specified here.

## Shared engine note

The OCR capability in this group uses Tesseract, reached through the
`tesseract-rs` binding, as recommended by the research report. This file
specifies only user-visible behavior of that engine, not its integration.

Orientation detection (OSD) is shared with the Auto-Rotate mode of Rotate PDF
(T-ORG-09). **Required Phase 0 spike:** verify Tesseract OSD on real rotated
scanned pages before Phase 1 implementation. The research report records that
OSD was never runtime-verified in the earlier stopped work, and that an
independent test reported 40 out of 40 pages detected upright; neither of
those is a substitute for the spike. Until the spike passes, no OCR or
Auto-Rotate behavior in this spec may rely on OSD results.

Language data is obtained lazily: the first time OCR is used in a given
language, that language's data is downloaded once; after that, OCR in that
language works offline. The download mechanism itself is specified in
`architecture-spec.md`, not here.

---

## T-OCR-01 — OCR PDF

**Phase:** MVP (Phase 1).

### Purpose

Turn a PDF whose pages are pictures of text — typically produced by a scanner
— into a PDF whose text can be searched, selected, and copied, without
changing how the pages look.

### Inputs

- One PDF file.
- The user picks the document languages from the installed language data
  before the run. More than one language may be picked for a document that
  mixes languages.

### Outputs

- One PDF file with the same pages, in the same order, as the input.
- Every page that contained pictured text gains a hidden text layer: the
  recognized words are stored as text positioned underneath the page image,
  so the text can be found by search and selected with the cursor while the
  page still displays exactly as before.
- The original page images are untouched: no re-encoding, no re-rendering,
  no change to their pixels.
- Pages that already carry real text are not re-recognized (see rule 3).

### Options and defaults

- Document languages: chosen by the user at run time; there is no fixed
  default language in this spec — see UNDETERMINED item U-01.
- Page scope: all pages of the document, by default. Restricting the run to
  selected pages is UNDETERMINED (U-02).
- Orientation handling: whether pages are straightened or rotated from the
  detected orientation before recognition is UNDETERMINED (U-03); it depends
  on the Phase 0 OSD spike above.

### Behavior rules

1. The run processes pages in document order and reports progress as pages
   complete.
2. Recognition runs on a rendered image of each page that has no usable text
   layer; the recognized words are placed in the hidden text layer at the
   positions where they appear on the page.
3. A page that already has a real text layer is left as it is: its existing
   text is kept, and no recognition is run on that page. The output is a
   mixture of untouched text pages and newly recognized image pages.
4. If a page yields no recognizable words, the page is copied to the output
   unchanged and the run continues with the next page.
5. The output preserves the input's page count, page order, and page sizes.
   Whether bookmarks, annotations, form fields, and document properties are
   preserved is UNDETERMINED (U-04).
6. A failure on one page (for example, a page that cannot be rendered) does
   not abort the run: that page is copied unchanged, the failure is recorded
   against that page, and processing continues.
7. The first OCR use in a language downloads that language's data once and
   then proceeds; later runs in the same language need no download and work
   with no network connection. If the download cannot be completed, the run
   does not start for that language (see edge case E-05).

### Edge and error cases

- E-01 — Already-searchable PDF: a document in which every page already has
  real text produces an output identical in content to the input, and the
  user is informed that no page needed recognition.
- E-02 — Handwritten text: handwriting is not reliably recognized. Pages
  consisting mainly of handwriting may come back with little or no hidden
  text; they are still copied to the output unchanged, and the run is not
  treated as a failure.
- E-03 — Low-quality scans: faint, skewed, or low-resolution pages may
  produce incomplete or incorrect hidden text. The tool does not claim a
  confidence level in the output; whether per-word confidence is exposed
  anywhere is UNDETERMINED (U-05).
- E-04 — Mixed-language page: a page whose text spans two picked languages
  is recognized with all picked languages applied; a page whose language was
  not picked may produce poor results, and the tool does not detect the
  mismatch by itself.
- E-05 — Language data unavailable: if the data for a picked language cannot
  be downloaded and is not already installed, the run does not proceed for
  that language. Whether the run proceeds for other picked languages in the
  same run is UNDETERMINED (U-06).
- E-06 — Encrypted or damaged input: a PDF that cannot be opened, or whose
  pages cannot be rendered, fails before any recognition, and no partial
  output file is produced.

### Black-box test vectors

- V-01 — Input: a 3-page PDF made from clean printed scans with no text
  layer. Expected: a 3-page output PDF; searching it for a word printed on
  page 2 finds that word on page 2; the page images are pixel-identical to
  the input's.
- V-02 — Input: a PDF whose first page already has real text and whose
  second page is a scan. Expected: page 1 is byte-identical in content to the
  input's page 1 (no recognition run on it); page 2 gains a hidden text
  layer; page count and order are unchanged.
- V-03 — Input: a 1-page scan of a printed paragraph in a picked language,
  run once with no network available after the language data was already
  downloaded. Expected: the run succeeds offline and the paragraph's words
  are searchable in the output.

---

## T-OCR-02 — Extract Images

**Phase:** Phase 2.

### Purpose

Save every picture embedded in a PDF as a separate image file, so the pictures
can be reused outside the document.

### Inputs

- One PDF file.

### Outputs

- One image file per embedded picture found in the document, in the picture's
  original format where that format is directly storable; pictures stored in
  a form that has no direct file equivalent are saved in a fallback image
  format — which fallback is used for which form is UNDETERMINED (U-07).
- A package containing all extracted images (the packaging form is
  UNDETERMINED, U-08), so a document with many pictures yields a single
  downloadable result.

### Options and defaults

- Page scope: all pages, by default. Restricting extraction to selected
  pages is UNDETERMINED (U-02, shared with T-OCR-01).
- Output image format handling: keep each picture's original format by
  default. Whether the user may request conversion of all pictures to one
  chosen format is UNDETERMINED (U-09).
- Duplicate pictures: whether a picture embedded more than once (for
  example a logo repeated on every page) is saved once or once per
  occurrence is UNDETERMINED (U-10).
- File naming: the naming scheme for the extracted files is UNDETERMINED
  (U-11).

### Behavior rules

1. The run scans pages in document order and collects every embedded
   picture, including pictures used as page backgrounds and pictures inside
   annotations where the PDF structure exposes them.
2. Pictures are saved as they are stored in the PDF; the tool does not
   re-render pages or take screenshots of pages.
3. A picture that is stored with a mask or transparency keeps its visible
   content; whether the transparency itself is preserved in the saved file
   is UNDETERMINED (U-12).
4. The run reports how many pictures were found. If none are found, the run
   completes with an empty result rather than an error (see edge case E-02).

### Edge and error cases

- E-01 — Vector-only pages: a document containing only vector drawings and
  no embedded pictures yields no image files; the run reports zero pictures
  found.
- E-02 — No pictures at all: same as E-01; an empty result, not a failure.
- E-03 — Very small pictures: tiny pictures (for example 1-pixel spacers)
  are extracted like any other picture unless a minimum-size filter is
  specified; whether such a filter exists is UNDETERMINED (U-13).
- E-04 — Damaged or unreadable picture data: a picture whose data cannot be
  decoded is skipped, recorded against its page, and the run continues with
  the remaining pictures.

### Black-box test vectors

- V-01 — Input: a 2-page PDF with one photograph on page 1 and two diagrams
  on page 2. Expected: three image files are produced, one per picture, and
  each file opens as a valid image showing the same picture as in the PDF.
- V-02 — Input: a PDF containing text only, with no embedded pictures.
  Expected: the run completes and reports zero pictures found; no image
  files are produced and no error is raised.
- V-03 — Input: a PDF in which the same logo picture is embedded on three
  pages. Expected: the logo is extracted; the number of logo files produced
  follows the duplicate rule once U-10 is determined (this vector is
  recorded now so the rule can be tested against it later).

---

## T-OCR-03 — Extract Tables

**Phase:** Phase 2.

### Purpose

Pull the tables out of a PDF into data files that a spreadsheet or a program
can read, instead of leaving the table contents locked inside the document's
layout.

### Inputs

- One PDF file.

### Outputs

- The detected tables as data files in CSV, JSON, or Markdown form (the
  inventory lists all three as output forms; which forms are offered, and
  which one is the default, is UNDETERMINED — U-14).
- Each table is a separate result unit: one table produces one data file (or
  one section within a combined file, if a combined output is offered —
  UNDETERMINED, U-15).
- Tables are reported in document order, each identified by the page it came
  from.

### Options and defaults

- Output format: CSV, JSON, or Markdown, chosen by the user; the default
  among them is UNDETERMINED (U-14).
- Page scope: all pages, by default. Restricting extraction to selected
  pages is UNDETERMINED (U-02, shared).
- Whether the user can set the header row, or whether the first row is
  always treated as a header, is UNDETERMINED (U-16).

### Behavior rules

1. The run examines pages in document order and detects tables from the
   arrangement of text and ruling lines on each page.
2. Each detected table is converted to rows and columns preserving the
   cell text and the row/column order as printed.
3. A table that spans more than one page is handled as one logical table or
   as separate per-page tables according to a rule that is UNDETERMINED
   (U-17).
4. If no table is detected in the document, the run completes with an empty
   result rather than an error (see edge case E-01).
5. Cells that span several columns or rows are represented in the output
   according to a rule that is UNDETERMINED (U-18).

### Edge and error cases

- E-01 — No tables found: a document with no detectable tables (for example
  plain paragraphs) yields no data files; the run reports that no tables
  were found.
- E-02 — Text arranged to look like a table: plain text laid out in columns
  without real table structure may be detected as a table or missed
  entirely; the tool does not guarantee detection for layout-only tables.
- E-03 — Scanned tables: tables on image-only pages have no text to extract
  and are not detected; such pages would first need OCR (T-OCR-01), and
  whether this tool offers that as a combined step is UNDETERMINED (U-19).
- E-04 — Tables with merged or split cells, nested tables, or tables inside
  tables: the output may not preserve the original layout exactly; the
  exact representation rule is UNDETERMINED (U-18).

### Black-box test vectors

- V-01 — Input: a PDF page containing one simple table (a header row plus
  three data rows, plain text cells). Expected: one table is produced with
  four rows and the same number of columns as printed, and every cell's
  text matches the printed text.
- V-02 — Input: a PDF containing two tables on different pages. Expected:
  two tables are produced, reported in page order, each attributed to the
  page it came from.
- V-03 — Input: a PDF of plain paragraphs with no tables. Expected: the run
  completes, reports that no tables were found, and produces no data files.

---

## T-OCR-04 — Prepare PDF for AI

**Phase:** Phase 2/3.

### Purpose

Export a PDF's contents as structured JSON that a retrieval pipeline can
ingest, so the document can be searched and quoted by an AI system instead of
being read only as pages.

### Inputs

- One PDF file.

### Outputs

- One JSON file holding the document's extracted content in structured form,
  organized into retrievable units (chunks) that carry the text plus the
  information needed to trace each unit back to its place in the document.
- The JSON carries, for each unit, at least the unit's text and its page
  number. What else a unit carries (headings, table data, image references)
  is UNDETERMINED (U-20).

### Options and defaults

- The exact JSON structure (field names, nesting, and which content types
  are included) is UNDETERMINED (U-21); it must be fixed before Phase 2
  implementation, since downstream pipelines depend on it.
- Chunking: how the text is divided into units (by page, by heading, by a
  size limit, or a combination) and the unit size limit, if any, are
  UNDETERMINED (U-22).
- Whether tables are exported as structured data, as plain text, or both is
  UNDETERMINED (U-23).
- Whether embedded images are described, captioned, or omitted is
  UNDETERMINED (U-24).

### Behavior rules

1. The run extracts the document's text in reading order, page by page.
2. The output is a single JSON file that a program can parse without
   further processing of the PDF.
3. Text that is already present in the PDF as real text is used as it is;
   image-only pages contribute nothing unless OCR has been applied first.
   Whether this tool offers an OCR step for image-only pages is
   UNDETERMINED (U-19, shared with T-OCR-03).
4. If the document contains no extractable text at all, the run completes
   with a JSON file that records an empty content set rather than an error
   (see edge case E-01).

### Edge and error cases

- E-01 — Image-only document: a scanned PDF with no text layer yields a
  JSON file with no text units; the run reports that no text was found.
- E-02 — Documents with complex layout (multi-column text, footnotes,
  sidebars): reading order may not match the printed order, and the tool
  does not guarantee correct ordering for such layouts.
- E-03 — Very large documents: the run must still produce one JSON file;
  whether there is a size or page limit, and what happens past it, is
  UNDETERMINED (U-25).
- E-04 — Encrypted or damaged input: as in T-OCR-01 E-06, the run fails
  before extraction and produces no JSON file.

### Black-box test vectors

- V-01 — Input: a 2-page PDF with a heading and two paragraphs of real
  text on each page. Expected: a valid JSON file is produced; it contains
  the full text of both pages; every unit states the page it came from; and
  the units appear in page order.
- V-02 — Input: a 1-page scanned PDF with no text layer. Expected: a valid
  JSON file is produced recording no text units, and the run reports that
  no text was found.
- V-03 — Input: a PDF whose first page has a table and whose second page
  has a paragraph. Expected: the paragraph's text appears in the JSON; how
  the table appears follows the table rule once U-23 is determined (this
  vector is recorded now so the rule can be tested against it later).

---

## UNDETERMINED

Behaviors that could not be determined from the allowed inputs. None of
these were invented in the sections above; each is recorded here for the
spec team to resolve before implementation.

- U-01 — T-OCR-01: the default document language(s) for OCR when the user
  picks none.
- U-02 — T-OCR-01, T-OCR-02, T-OCR-03 (shared): whether the user can
  restrict a run to selected pages, and how that selection is made.
- U-03 — T-OCR-01: whether orientation detection / straightening is applied
  before recognition, and what happens to the output page orientation when
  it is. Depends on the Phase 0 OSD spike.
- U-04 — T-OCR-01: whether bookmarks, annotations, form fields, and
  document properties survive the OCR run.
- U-05 — T-OCR-01: whether per-word or per-page recognition confidence is
  exposed to the user anywhere.
- U-06 — T-OCR-01: when several languages are picked and one language's
  data cannot be downloaded, whether the run proceeds for the other
  languages or stops entirely.
- U-07 — T-OCR-02: which fallback image format is used for pictures whose
  stored form has no direct file equivalent.
- U-08 — T-OCR-02: the packaging form for the extracted images (single
  archive, folder, or something else).
- U-09 — T-OCR-02: whether the user may request conversion of all extracted
  pictures to one chosen format.
- U-10 — T-OCR-02: whether a picture embedded more than once is saved once
  or once per occurrence.
- U-11 — T-OCR-02: the file-naming scheme for extracted images.
- U-12 — T-OCR-02: whether transparency/masks on extracted pictures are
  preserved in the saved files.
- U-13 — T-OCR-02: whether a minimum-size filter exists for tiny pictures
  such as 1-pixel spacers.
- U-14 — T-OCR-03: which of CSV, JSON, Markdown are offered as output
  formats, and which is the default.
- U-15 — T-OCR-03: whether tables can be combined into a single output file
  or are always separate files.
- U-16 — T-OCR-03: how header rows are treated (first row always a header,
  or user-set).
- U-17 — T-OCR-03: how a table spanning more than one page is handled (one
  logical table or separate per-page tables).
- U-18 — T-OCR-03: how merged/split cells and nested tables are represented
  in the output.
- U-19 — T-OCR-03, T-OCR-04 (shared): whether either tool offers an OCR step
  for image-only pages, or whether the user must run T-OCR-01 first.
- U-20 — T-OCR-04: what a JSON unit carries beyond its text and page number
  (headings, table data, image references).
- U-21 — T-OCR-04: the exact JSON structure (field names, nesting, included
  content types).
- U-22 — T-OCR-04: the chunking rule and unit size limit for the JSON
  output.
- U-23 — T-OCR-04: whether tables are exported as structured data, plain
  text, or both.
- U-24 — T-OCR-04: whether embedded images are described, captioned, or
  omitted from the JSON.
- U-25 — T-OCR-04: whether there is a document size or page limit for the
  AI export, and what happens past it.
