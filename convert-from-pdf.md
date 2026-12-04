PDF All in One 247 Functional Spec v1.0 — 2026-12-04 — Apache-2.0 (spec text)

# Convert from PDF — Functional Spec

**Group:** Convert from PDF (15 tools, T-CFP-01 to T-CFP-15)
**Sources:** `inventory.md` (tool list and IDs); `RESEARCH-OPTION-1-CLEANROOM.md` §1.1 (category, 15 tools), §2 (feature matrix and classification), §7 (Rust stack feasibility), §8 (phases and effort).
**Status:** Phase 0 clean-room functional spec. No implementation, no code. All wording below is freshly composed functional description. No UI strings, help text, error messages, or translations were copied from any existing application.

---

## 0. Shared export pattern (applies to every tool in this group)

This section is defined once here. Individual tool sections specify only tool-specific behavior and do not repeat it.

1. **Direction of travel.** Every tool in this group takes one or more PDF files as input and produces output in a different format. Nothing in this group modifies the input PDF; the input file is never overwritten.
2. **Tool page.** Each tool follows the standard per-tool page pattern (research §3.2): a header with a back link, the tool name, a one-line description, and a favourite control; a file-add step with a drop zone and a file list showing file names, sizes, and page counts; an options panel containing only options that change the output, all with working defaults; a primary action button, verb-labelled, disabled until the minimum input is met; and, after a run, a result panel in place offering the output for opening, saving, or locating in the file system, plus suggested next tools that reuse the output.
3. **Input acceptance.** Each tool accepts one PDF file by default. Tools that take several PDFs (T-CFP-14) say so in their own section. Files that are not PDFs are rejected before processing starts.
4. **Processing is local.** All conversion happens on the user's computer. No file is uploaded anywhere.
5. **Page selection.** Unless a tool section says otherwise, the whole document is processed, in page order, from the first page to the last.
6. **Output location.** By default the output is written next to the input file, or to the folder the user last chose for output. The user may choose a different destination before running.
7. **Output naming — multi-file outputs.** When one input PDF produces several output files, the outputs share a common base name taken from the input file name (without its extension) and are numbered by page: `<input-name>-<page-number>.<ext>`, where the page number is the 1-based page index, zero-padded to the width of the total page count (for example, a 12-page document produces `report-01.jpg` … `report-12.jpg`). If a file with the same name already exists in the destination, the application must not silently overwrite it; it must either ask the user or add a disambiguating suffix. Which of the two it does is UNDETERMINED (see §16).
8. **Output naming — single-file outputs.** When one input PDF produces a single output file, the output name is the input file name with its extension replaced by the output extension (for example `report.pdf` becomes `report.txt`).
9. **Failure handling.** If conversion of one page fails, the tool reports which page failed and why, and continues with the remaining pages where that is safe; it does not silently drop failed pages from the result without telling the user. If the whole input cannot be read at all, the tool fails with a plain-language explanation and produces no output file.
10. **Password-protected input.** If an input PDF requires a password to open, the tool asks the user for the password before processing. If the password is wrong, the tool reports that the password was not accepted and does not proceed. A PDF that opens but forbids content extraction is treated as an error case; see the per-tool edge cases.
11. **Progress and cancellation.** Long conversions show progress (pages done out of pages total) and offer a way to cancel. Cancelling stops further work; any output files already completed remain on disk and are listed.
12. **Empty or degenerate input.** A PDF with zero pages, or a page range selection that selects no pages, produces no output and is reported as an error, not as a successful empty result.

---

## 1. T-CFP-01 — PDF to JPG

**Phase:** Phase 1 (MVP; research §8.1 lists PDF → Images (JPG/PNG) as MVP tool #7).

### Purpose
Save each page of a PDF as a separate JPG image, so pages can be shared, viewed, or used as ordinary pictures.

### Inputs
- One PDF file.

### Outputs
- One JPG file per page, named per the shared pattern in §0.7 (for example `report-01.jpg` … `report-12.jpg`).

### Options + defaults
- **Resolution (DPI):** numeric choice; default 150. Higher values produce larger, sharper images; lower values produce smaller files. The allowed range and the exact list of offered values are UNDETERMINED (see §16).
- **Image quality:** a quality setting controlling JPG compression; default equivalent to a mid-to-high quality level. The exact scale and default value are UNDETERMINED.
- **Page range:** all pages by default; the user may select a subset of pages.
- **Background:** pages with transparent regions render onto a white background by default. Whether the user can choose another background colour is UNDETERMINED.

### Behavior rules
1. Pages are rendered in document order, one output file per page.
2. The output image dimensions in pixels follow from the page size and the chosen resolution.
3. Page content that is vector graphics or text is rasterised at the chosen resolution; the tool does not copy embedded images at their native resolution.
4. A page with no visible content still produces an image file (a blank image at the page size), unless the user selected no pages at all.
5. Metadata of the input PDF (title, author) is not carried into the JPG files.

### Edge / error cases
- **Scanned / image-only PDF:** works normally, because the tool renders pages rather than reading text.
- **Password-protected input:** handled per §0.10.
- **Empty pages:** produce blank images (rule 4 above).
- **Pages of different sizes in one document:** each output image matches its own page's size at the chosen resolution; images are not forced to a common size.

### Black-box test vectors
1. Input: a 3-page text PDF, page size A4, default options. Expected: 3 JPG files, named `…-1.jpg` … `…-3.jpg` (zero-padded per §0.7), each readable as a JPG, each with pixel dimensions consistent with A4 at 150 DPI, and the text visible in each image.
2. Input: a 1-page PDF containing a colour photograph, run at a higher resolution than default. Expected: 1 JPG file, larger in pixel dimensions and file size than the same page converted at the default resolution.
3. Input: a scanned (image-only) 2-page PDF. Expected: 2 JPG files; the scanned content is visible in both.

---

## 2. T-CFP-02 — PDF to PNG

**Phase:** Phase 1 (MVP; research §8.1, MVP tool #7).

### Purpose
Save each page of a PDF as a separate PNG image, preserving sharp edges and transparency where the page has it, for uses where lossless image quality matters.

### Inputs
- One PDF file.

### Outputs
- One PNG file per page, named per the shared pattern in §0.7 (for example `report-01.png` … `report-12.png`).

### Options + defaults
- **Resolution (DPI):** numeric choice; default 150. The allowed range and the exact list of offered values are UNDETERMINED.
- **Page range:** all pages by default; the user may select a subset.
- **Transparency:** transparent page regions stay transparent in the PNG by default. Whether the user can choose a background colour instead is UNDETERMINED.

### Behavior rules
1. Pages are rendered in document order, one output file per page.
2. The output image dimensions in pixels follow from the page size and the chosen resolution.
3. PNG output is lossless: re-encoding does not introduce compression artefacts the way JPG does.
4. A page with no visible content still produces an image file (a blank or fully transparent image at the page size).
5. Metadata of the input PDF is not carried into the PNG files.

### Edge / error cases
- **Scanned / image-only PDF:** works normally (rendering, not text reading).
- **Password-protected input:** handled per §0.10.
- **Empty pages:** produce blank images (rule 4 above).
- **Pages of different sizes:** each output image matches its own page's size.

### Black-box test vectors
1. Input: a 3-page text PDF, default options. Expected: 3 PNG files with the correct naming pattern, each readable as a PNG, text sharp and legible.
2. Input: a 1-page PDF with a transparent region (for example a page whose background is transparent). Expected: 1 PNG file whose transparent region is preserved as transparency rather than filled white. (If the reference behaviour cannot be confirmed, this vector is UNDETERMINED — see §16.)
3. Input: a 1-page PDF converted at a higher resolution than default. Expected: 1 PNG file with proportionally larger pixel dimensions than the default-resolution conversion of the same page.

---

## 3. T-CFP-03 — PDF to WebP

**Phase:** Later (research §2.3 does not list WebP export among table-stakes or differentiators; §8 assigns no phase to it).

### Purpose
Save each page of a PDF as a separate WebP image, for uses where a small modern image format is preferred.

### Inputs
- One PDF file.

### Outputs
- One WebP file per page, named per the shared pattern in §0.7 (for example `report-01.webp` … `report-12.webp`).

### Options + defaults
- **Resolution (DPI):** numeric choice; default 150. The allowed range is UNDETERMINED.
- **Lossy / lossless mode:** the user may choose lossy (smaller files) or lossless (exact pixels); default lossy. Whether this choice is offered at all, and the default quality level for lossy mode, are UNDETERMINED.
- **Page range:** all pages by default; the user may select a subset.

### Behavior rules
1. Pages are rendered in document order, one output file per page.
2. The output image dimensions in pixels follow from the page size and the chosen resolution.
3. A page with no visible content still produces an image file (a blank image at the page size).
4. Metadata of the input PDF is not carried into the WebP files.

### Edge / error cases
- **Scanned / image-only PDF:** works normally.
- **Password-protected input:** handled per §0.10.
- **Empty pages:** produce blank images.
- **Transparency:** whether transparent page regions are preserved in WebP output is UNDETERMINED.

### Black-box test vectors
1. Input: a 2-page text PDF, default options. Expected: 2 WebP files with the correct naming pattern, each readable as a WebP image, text legible.
2. Input: a 1-page PDF with a colour photograph, default options. Expected: 1 WebP file, smaller in file size than a PNG conversion of the same page at the same resolution (if lossy mode is the default).

---

## 4. T-CFP-04 — PDF to BMP

**Phase:** Later (not listed in research §2.2/§2.3 as table-stakes or a differentiator; §8 assigns no phase to it).

### Purpose
Save each page of a PDF as a separate BMP image, for uses that require an uncompressed bitmap format.

### Inputs
- One PDF file.

### Outputs
- One BMP file per page, named per the shared pattern in §0.7 (for example `report-01.bmp` … `report-12.bmp`).

### Options + defaults
- **Resolution (DPI):** numeric choice; default 150. The allowed range is UNDETERMINED.
- **Page range:** all pages by default; the user may select a subset.
- **Colour depth:** BMP output is uncompressed; whether the user can choose the colour depth is UNDETERMINED.

### Behavior rules
1. Pages are rendered in document order, one output file per page.
2. The output image dimensions in pixels follow from the page size and the chosen resolution.
3. A page with no visible content still produces an image file (a blank image at the page size).
4. Metadata of the input PDF is not carried into the BMP files.

### Edge / error cases
- **Scanned / image-only PDF:** works normally.
- **Password-protected input:** handled per §0.10.
- **Empty pages:** produce blank images.
- **Large pages at high resolution:** BMP files are uncompressed and can become very large; the tool must warn the user or refuse when the estimated output size is unreasonably large. The exact threshold and behaviour are UNDETERMINED.

### Black-box test vectors
1. Input: a 2-page text PDF, default options. Expected: 2 BMP files with the correct naming pattern, each readable as a BMP image, text legible.
2. Input: a 1-page PDF with a solid colour block. Expected: 1 BMP file whose pixel values in the block region match the source colour (within rendering tolerance), demonstrating that BMP output is uncompressed.

---

## 5. T-CFP-05 — PDF to TIFF

**Phase:** Later (not listed in research §2.2/§2.3 as table-stakes or a differentiator; §8 assigns no phase to it).

### Purpose
Save the pages of a PDF as TIFF images, for archival and print workflows that expect the TIFF format.

### Inputs
- One PDF file.

### Outputs
- One TIFF file per page by default, named per the shared pattern in §0.7 (for example `report-01.tiff` … `report-12.tiff`). Whether a single multi-page TIFF file is offered as an alternative is UNDETERMINED.

### Options + defaults
- **Resolution (DPI):** numeric choice; default 150. The allowed range is UNDETERMINED.
- **Compression:** whether TIFF compression options are offered, and which compression is the default, are UNDETERMINED.
- **Page range:** all pages by default; the user may select a subset.
- **Colour mode:** whether the user can choose colour, greyscale, or black-and-white output is UNDETERMINED.

### Behavior rules
1. Pages are rendered in document order.
2. The output image dimensions in pixels follow from the page size and the chosen resolution.
3. A page with no visible content still produces an image (a blank image at the page size).
4. Metadata of the input PDF is not carried into the TIFF files.

### Edge / error cases
- **Scanned / image-only PDF:** works normally.
- **Password-protected input:** handled per §0.10.
- **Empty pages:** produce blank images.
- **Multi-page TIFF:** behaviour is UNDETERMINED (see Outputs above).

### Black-box test vectors
1. Input: a 3-page text PDF, default options. Expected: 3 TIFF files with the correct naming pattern, each readable as a TIFF image, text legible.
2. Input: a 1-page PDF converted at a higher resolution than default. Expected: 1 TIFF file with proportionally larger pixel dimensions than the default-resolution conversion of the same page.

---

## 6. T-CFP-06 — PDF to SVG

**Phase:** Later (not listed in research §2.2/§2.3 as table-stakes or a differentiator; §8 assigns no phase to it).

### Purpose
Save each page of a PDF as a scalable vector graphic, so page artwork can be scaled without loss and reused in vector workflows.

### Inputs
- One PDF file.

### Outputs
- One SVG file per page, named per the shared pattern in §0.7 (for example `report-01.svg` … `report-12.svg`).

### Options + defaults
- **Page range:** all pages by default; the user may select a subset.
- **Resolution (DPI):** not applicable to vector output; no DPI option is offered. Raster content embedded in a page (photographs, scanned images) is carried over as embedded raster data; the resolution at which such embedded images are carried over is UNDETERMINED.
- **Text handling:** whether text is kept as editable text elements or converted to vector outlines is UNDETERMINED.

### Behavior rules
1. Pages are converted in document order, one output file per page.
2. Vector shapes and lines from the page are preserved as vector elements in the SVG, so the output scales without pixelation.
3. A page with no visible content still produces an SVG file (an empty document at the page size).
4. Metadata of the input PDF is not carried into the SVG files.

### Edge / error cases
- **Scanned / image-only PDF:** the output is an SVG wrapping the scanned image data; no text is recovered. Whether the tool warns the user about this is UNDETERMINED.
- **Password-protected input:** handled per §0.10.
- **Empty pages:** produce empty SVG documents (rule 3 above).
- **Complex pages:** pages using advanced PDF features (transparency groups, shadings, embedded fonts) may not convert faithfully. The exact fidelity limits are UNDETERMINED and must be established by a feasibility spike before this tool is scheduled.

### Black-box test vectors
1. Input: a 1-page PDF containing only simple vector shapes (rectangles, lines) and text. Expected: 1 SVG file that opens in a vector viewer, with the shapes present and correctly positioned, and that scales cleanly when enlarged.
2. Input: a 2-page PDF where page 1 is vector content and page 2 is a scanned image. Expected: 2 SVG files; page 1's output contains vector elements; page 2's output contains the scanned image as embedded raster data and no invented text.
3. Input: a 1-page PDF with a photograph. Expected: 1 SVG file containing the photograph as embedded raster data.

---

## 7. T-CFP-07 — PDF to Word

**Phase:** Phase 3 (known gap — see below).

### Purpose
Turn a PDF into an editable Word document, so the text and layout of a PDF can be revised in a word processor instead of being retyped.

### Inputs
- One PDF file.

### Outputs
- One Word document (`.docx`) per input PDF, named per the shared single-file pattern in §0.8 (for example `report.pdf` becomes `report.docx`).

### Options + defaults
- **Page range:** all pages by default; the user may select a subset.
- **Layout fidelity vs editability:** whether the tool offers a choice between preserving the original layout closely and producing a freely flowing editable document is UNDETERMINED.
- **Image handling:** whether embedded images are carried into the Word document, and at what resolution, is UNDETERMINED.

### Behavior rules
1. Text is extracted in reading order and placed into the Word document as editable text, not as images of text.
2. Tables in the PDF are converted into Word tables where the table structure can be recognised; where it cannot, the table content falls back to plain text. The exact recognition behaviour is UNDETERMINED.
3. Headings, lists, and bold/italic styling are preserved where they can be inferred from the PDF; where they cannot, the text is carried over without that styling rather than dropped.
4. Page breaks in the output correspond approximately to page breaks in the input; exact correspondence is not guaranteed.
5. No text from the input is silently dropped. If a portion of the input cannot be converted, the tool reports it.

### Edge / error cases
- **Scanned / image-only PDF:** the tool cannot recover editable text from pages that contain no text layer. The tool must tell the user that no text was found on those pages, rather than producing an empty document silently. Whether the tool offers to run OCR first is UNDETERMINED (OCR is a separate tool, T-OCR-01).
- **Password-protected input:** handled per §0.10.
- **Empty pages:** produce no content in the output; they do not create empty pages in the Word document unless needed to preserve page correspondence (UNDETERMINED).
- **Complex layouts (multi-column, forms, dense tables):** conversion fidelity is expected to be imperfect; the limits are UNDETERMINED pending a feasibility spike.

### Known gap (honest)
Research §7.2 and §8.1 state that there is **no good pure-Rust path** for high-fidelity PDF-to-Word conversion, and §8.1 lists the decision (bundle a headless office suite / defer / use a cloud service) as still needing a decision from the product owner before Phase 2. This spec therefore does **not** promise a mechanism. No implementation approach is specified here. Phase 3 scheduling is conditional on that decision and on a feasibility spike.

### Black-box test vectors
1. Input: a 2-page PDF with headings, paragraphs, and a simple table, all with a real text layer. Expected: 1 `.docx` file that opens in a word processor; the text is present and editable (not images); the table content is present.
2. Input: a 1-page scanned (image-only) PDF. Expected: the tool reports that no text could be found on the page and does not claim success with an empty document.
3. Input: a 1-page PDF with bold and italic text. Expected: 1 `.docx` file in which the bold and italic styling is preserved where it can be inferred, and the text itself is present in all cases.

---

## 8. T-CFP-08 — PDF to Excel

**Phase:** Phase 3 (known gap — see below).

### Purpose
Pull tables out of a PDF into a spreadsheet, so tabular data in a PDF can be sorted, filtered, and calculated on.

### Inputs
- One PDF file.

### Outputs
- One spreadsheet file (`.xlsx`) per input PDF, named per the shared single-file pattern in §0.8 (for example `report.pdf` becomes `report.xlsx`).

### Options + defaults
- **Page range:** all pages by default; the user may select a subset.
- **Sheet layout:** whether each detected table becomes its own worksheet, or all tables go onto one worksheet, is UNDETERMINED.
- **Header detection:** whether the tool offers an option to treat the first row of each table as a header row is UNDETERMINED.
- **Number handling:** whether numbers are written as numeric cell values or as text is UNDETERMINED.

### Behavior rules
1. Detected tables are written as spreadsheet cells, preserving rows and columns as far as they can be recognised.
2. Text that is not part of any table is carried over as well (for example onto a separate sheet or above/below the tables); it is not silently dropped. The exact placement is UNDETERMINED.
3. A PDF with no detectable tables produces a spreadsheet containing the extracted text, and the tool reports that no tables were found.
4. Cell values are preserved exactly as written in the PDF; the tool does not reformat numbers or dates unless the user asks for it (no such option is specified here).

### Edge / error cases
- **Scanned / image-only PDF:** no tables or text can be recovered; the tool must report that no content was found rather than producing an empty spreadsheet silently.
- **Password-protected input:** handled per §0.10.
- **Empty pages:** contribute nothing to the output.
- **Tables without visible borders or with merged cells:** recognition is expected to be imperfect; the limits are UNDETERMINED pending a feasibility spike.
- **Multiple tables per page / tables spanning pages:** behaviour is UNDETERMINED.

### Known gap (honest)
As with T-CFP-07, research §7.2 and §8.1 state that there is **no good pure-Rust path** for PDF-to-Office conversion, and the decision (bundle a headless office suite / defer / cloud service) is still open. This spec does **not** promise a mechanism. Phase 3 scheduling is conditional on that decision and on a feasibility spike.

### Black-box test vectors
1. Input: a 1-page PDF containing a single bordered table (3 columns × 4 rows) with a text layer. Expected: 1 `.xlsx` file that opens in a spreadsheet application; the table values appear in the correct rows and columns.
2. Input: a 1-page PDF containing paragraphs of text and no tables. Expected: 1 `.xlsx` file containing the text, plus a report that no tables were found.
3. Input: a 1-page scanned (image-only) PDF. Expected: the tool reports that no content could be found and does not claim success with an empty spreadsheet.

---

## 9. T-CFP-09 — PDF to CSV

**Phase:** Phase 2 (research §8.2 does not name CSV export explicitly; the task brief assigns it to Phase 2, and §2.2 lists table extraction as a differentiator-level capability).

### Purpose
Pull tables out of a PDF into CSV data, so tabular data can be opened in spreadsheets, databases, or scripts.

### Inputs
- One PDF file.

### Outputs
- One CSV file per input PDF by default, named per the shared single-file pattern in §0.8 (for example `report.pdf` becomes `report.csv`). Whether one CSV file is produced per table instead is UNDETERMINED.

### Options + defaults
- **Delimiter:** comma by default; the user may choose another delimiter. The exact list of offered delimiters is UNDETERMINED.
- **Page range:** all pages by default; the user may select a subset.
- **Header row:** whether the first row of each table is treated as a header is UNDETERMINED (CSV has no header concept of its own; the question is only whether the tool labels or skips it).
- **Text encoding:** UTF-8 by default. Whether other encodings are offered is UNDETERMINED.

### Behavior rules
1. Detected tables are written as CSV rows and columns, preserving the cell order of the source table.
2. Cell values containing the delimiter, quotes, or line breaks are quoted following standard CSV quoting practice, so the output parses back to the same values.
3. Text that is not part of any table is not silently dropped; how it is handled (omitted with a report, or appended as extra rows) is UNDETERMINED.
4. A PDF with no detectable tables produces no CSV data and the tool reports that no tables were found, rather than writing an empty file and claiming success.

### Edge / error cases
- **Scanned / image-only PDF:** no tables can be recovered; the tool reports that no content was found.
- **Password-protected input:** handled per §0.10.
- **Empty pages:** contribute nothing.
- **Tables without visible borders or with merged cells:** recognition is expected to be imperfect; limits UNDETERMINED.
- **Numbers and dates:** written as they appear in the PDF; the tool does not reformat them.

### Black-box test vectors
1. Input: a 1-page PDF containing a single bordered table (3 columns × 4 rows) with a text layer. Expected: 1 CSV file; parsing it yields the same 4 rows and 3 columns with the same values.
2. Input: a 1-page PDF containing a table whose cells include commas and quoted text. Expected: 1 CSV file that parses back to the original cell values exactly.
3. Input: a 1-page PDF with text and no tables. Expected: the tool reports that no tables were found.

---

## 10. T-CFP-10 — PDF to JSON

**Phase:** Phase 2 (research §1.1 lists the tool; §8 assigns no phase to it; the task brief assigns it to Phase 2).

### Purpose
Turn a PDF into structured JSON data, so the document's text and structure can be consumed by programs and data pipelines.

### Inputs
- One PDF file.

### Outputs
- One JSON file per input PDF, named per the shared single-file pattern in §0.8 (for example `report.pdf` becomes `report.json`).

### Options + defaults
- **Page range:** all pages by default; the user may select a subset.
- **Detail level:** whether the tool offers a choice between plain text per page and richer structure (blocks, positions, font information) is UNDETERMINED.
- **Formatting:** whether the JSON is pretty-printed or compact by default is UNDETERMINED.

### Behavior rules
1. The output is valid JSON that parses without error.
2. The output preserves page order and, within each page, the reading order of the text as far as it can be determined.
3. Tables are represented as structured data (rows and columns) rather than flattened into a single string, where the table structure can be recognised.
4. No text from the input is silently dropped; content that cannot be structured is carried over as plain text.
5. The JSON structure (field names and nesting) is part of this spec's implementation contract and must be fixed before implementation; it is UNDETERMINED in this version (see §16).

### Edge / error cases
- **Scanned / image-only PDF:** pages with no text layer contribute no text; the tool reports which pages had no extractable text rather than producing an empty structure silently.
- **Password-protected input:** handled per §0.10.
- **Empty pages:** represented as empty page entries (or omitted — UNDETERMINED, tied to the JSON structure in rule 5).
- **Unusual characters:** text is encoded so the JSON remains valid (Unicode preserved, not mangled).

### Black-box test vectors
1. Input: a 2-page PDF with headings and paragraphs and a text layer. Expected: 1 JSON file that parses; it contains the text of both pages in order.
2. Input: a 1-page PDF containing a simple table. Expected: 1 JSON file in which the table's rows and columns are represented as structured data (per rule 3), not as one flat string.
3. Input: a 1-page scanned (image-only) PDF. Expected: 1 JSON file (or a report, per rule 5's structure decision) that makes clear no text was found on the page, rather than an empty result presented as success.

---

## 11. T-CFP-11 — PDF to Markdown

**Phase:** Phase 2 (research §2.2/§2.3 list PDF→Markdown as a niche capability present in 1/9 top apps; the task brief assigns it to Phase 2).

### Purpose
Turn PDF text and tables into Markdown, so document content can be edited as plain text with lightweight formatting and used in documentation and note-taking workflows.

### Inputs
- One PDF file.

### Outputs
- One Markdown file (`.md`) per input PDF, named per the shared single-file pattern in §0.8 (for example `report.pdf` becomes `report.md`).

### Options + defaults
- **Page range:** all pages by default; the user may select a subset.
- **Heading detection:** whether inferred headings become Markdown headings is UNDETERMINED (the behaviour is expected, but the exact mapping from PDF text sizes to heading levels is not determined here).
- **Image handling:** whether embedded images are referenced or embedded in the Markdown output is UNDETERMINED.

### Behavior rules
1. Text is extracted in reading order and written as Markdown.
2. Headings, bold, italic, and lists are converted to their Markdown equivalents where they can be inferred; where they cannot, the text is carried over as plain text rather than dropped.
3. Tables are converted to Markdown tables where the table structure can be recognised; where it cannot, the table content falls back to plain text.
4. Page breaks in the input do not create content in the output; pages flow together in order.
5. No text from the input is silently dropped.

### Edge / error cases
- **Scanned / image-only PDF:** no text can be recovered; the tool reports that no text was found on those pages.
- **Password-protected input:** handled per §0.10.
- **Empty pages:** contribute nothing.
- **Complex layouts (multi-column, dense tables):** conversion fidelity is expected to be imperfect; limits UNDETERMINED.

### Black-box test vectors
1. Input: a 2-page PDF with a heading, paragraphs, a bullet list, and bold text, all with a text layer. Expected: 1 `.md` file containing the text in order, with the heading, list, and bold styling expressed in Markdown.
2. Input: a 1-page PDF containing a simple bordered table. Expected: 1 `.md` file in which the table appears as a Markdown table with the correct rows and columns.
3. Input: a 1-page scanned (image-only) PDF. Expected: the tool reports that no text could be found on the page.

---

## 12. T-CFP-12 — PDF to Text

**Phase:** Phase 1 (MVP; research §8.1 lists PDF → Text as MVP tool #8, and §2.2 counts PDF→Text in 6/9 top apps).

### Purpose
Pull all text out of a PDF into a plain-text file, so the words in a document can be searched, copied, or processed by other programs.

### Inputs
- One PDF file.

### Outputs
- One plain-text file (`.txt`) per input PDF, named per the shared single-file pattern in §0.8 (for example `report.pdf` becomes `report.txt`).

### Options + defaults
- **Page range:** all pages by default; the user may select a subset.
- **Layout preservation:** whether the tool offers a choice between plain flowing text and layout-preserving text (extra spacing to mirror columns and tables) is UNDETERMINED.
- **Page separators:** whether a marker is inserted between pages in the output is UNDETERMINED.
- **Text encoding:** UTF-8 by default.

### Behavior rules
1. Text is extracted in reading order, page by page, in document order.
2. The output contains the text and nothing else — no formatting, no images, no binary data.
3. Text that appears in the PDF as a text layer is extracted exactly; the tool does not re-type, summarise, or alter the words.
4. Ligatures and special characters are carried over as the characters they represent, not dropped.
5. The tool does not invent text for pages that have none.

### Edge / error cases
- **Scanned / image-only PDF:** pages with no text layer contribute no text. The tool reports which pages had no extractable text. It does not run OCR itself; OCR is a separate tool (T-OCR-01). Whether the tool offers to run OCR as a follow-up step is UNDETERMINED.
- **Password-protected input:** handled per §0.10.
- **Empty pages:** contribute nothing; a document with no text on any page produces an empty text file plus a report that no text was found, not a silent success.
- **Text in unusual order (multi-column layouts, footnotes, headers/footers):** reading order may not match visual order; the tool extracts in the order the text is stored or as best it can determine. The exact ordering rule is UNDETERMINED.

### Black-box test vectors
1. Input: a 3-page PDF with ordinary paragraphs and a text layer. Expected: 1 `.txt` file containing the full text of all three pages in order, with no words missing and no words added.
2. Input: a 2-page PDF where page 1 has text and page 2 is a scanned image with no text layer. Expected: 1 `.txt` file containing page 1's text, plus a report that page 2 had no extractable text.
3. Input: a 1-page PDF whose text includes accented characters and punctuation. Expected: 1 `.txt` file (UTF-8) in which those characters appear correctly.

---

## 13. T-CFP-13 — PDF to CBZ

**Phase:** Later (research §1.1 pairs it with ZIP under "→CBZ/ZIP"; §8 assigns no phase to it).

### Purpose
Pack a PDF as a comic-book archive, so page images can be read in comic-book reader applications.

### Inputs
- One PDF file.

### Outputs
- One CBZ file (a ZIP archive with a `.cbz` extension) per input PDF, named per the shared single-file pattern in §0.8 (for example `report.pdf` becomes `report.cbz`).

### Options + defaults
- **Image format inside the archive:** JPG by default. Whether the user can choose PNG or another format is UNDETERMINED.
- **Resolution (DPI):** numeric choice; default 150. The allowed range is UNDETERMINED.
- **Page range:** all pages by default; the user may select a subset.

### Behavior rules
1. Each page is rendered to an image and stored in the archive in page order.
2. Image file names inside the archive sort in page order (zero-padded page numbers, per the §0.7 pattern).
3. The archive contains only the page images (and, if specified later, a metadata file — none is specified in this version).
4. A page with no visible content still produces a blank image inside the archive.

### Edge / error cases
- **Scanned / image-only PDF:** works normally (rendering, not text reading).
- **Password-protected input:** handled per §0.10.
- **Empty pages:** produce blank images inside the archive.
- **Very long documents:** the archive can become large; the tool must show the estimated size or progress. Exact behaviour UNDETERMINED.

### Black-box test vectors
1. Input: a 3-page PDF, default options. Expected: 1 `.cbz` file that opens as a ZIP archive containing 3 image files in page order, each readable as an image.
2. Input: a 1-page PDF. Expected: 1 `.cbz` file containing exactly 1 image file.
3. Input: a 5-page PDF run with a subset of pages selected (pages 2–3). Expected: 1 `.cbz` file containing exactly the 2 selected pages' images, in order.

---

## 14. T-CFP-14 — PDFs to ZIP

**Phase:** Later (research §1.1 pairs it with CBZ under "→CBZ/ZIP"; §8 assigns no phase to it. Note: the inventory records that the reference app's public directory lists this tool under Organize & Manage; it is placed here per research §1.1, see inventory Discrepancy 3.)

### Purpose
Pack several PDF files into one ZIP archive, so a set of documents can be shared or stored as a single file.

### Inputs
- Two or more PDF files. (This is the only tool in this group that takes several PDFs; see §0.3.)

### Outputs
- One ZIP file (`.zip`) containing the input PDFs.

### Options + defaults
- **Archive name:** by default derived from the first input file's name, or from a name the user types. Which default applies is UNDETERMINED.
- **Compression level:** whether the user can choose a compression level is UNDETERMINED.
- **Order:** the PDFs are stored in the order the user arranged them in the file list.

### Behavior rules
1. The input PDFs are stored unchanged inside the archive; they are not converted, merged, or re-encoded.
2. The original file names are preserved inside the archive.
3. If two input files have the same file name (from different folders), the tool must not store one over the other silently; it must rename one or warn the user. Which it does is UNDETERMINED.
4. The archive is a standard ZIP file readable by ordinary archive tools.

### Edge / error cases
- **A single PDF:** the tool requires at least two files; with one file it reports that more files are needed (or, if the tool allows it, produces a ZIP with one entry — UNDETERMINED).
- **Non-PDF files:** rejected before processing starts (see §0.3).
- **Password-protected input:** the PDFs are stored as-is; the password protection travels with them. The tool does not ask for passwords, because it does not open the PDF contents. (If this is wrong, it is UNDETERMINED — see §16.)
- **Duplicate file names:** see rule 3 above.
- **Empty selection:** no archive is produced.

### Black-box test vectors
1. Input: three PDFs named `a.pdf`, `b.pdf`, `c.pdf`. Expected: 1 ZIP file containing exactly those three files, unchanged (byte-identical to the inputs), in the order given.
2. Input: two PDFs with the same file name from different folders. Expected: the ZIP contains both files without one overwriting the other, or the tool warns the user before proceeding.
3. Input: a single PDF. Expected: the tool reports that at least two files are needed (or produces a one-entry ZIP, per the UNDETERMINED point above — the test must be re-run once the behaviour is decided).

---

## 15. T-CFP-15 — PDF to Greyscale

**Phase:** Later (research §2.3 lists Grayscale as a niche capability, 1–2/9 apps; §3.2 places Grayscale under Optimize & Repair in the proposed IA, but the inventory places this tool in Convert from PDF per research §1.1; §8 assigns no phase to it).

### Purpose
Drop all colour from a PDF so its pages render in black and white, for printing on monochrome printers and for reducing file size where colour is not needed.

### Inputs
- One PDF file.

### Outputs
- One PDF file per input PDF, named per the shared single-file pattern in §0.8 with a suffix distinguishing it from the input (for example `report.pdf` becomes `report-greyscale.pdf`). The exact suffix is UNDETERMINED.

### Options + defaults
- **Page range:** all pages by default; the user may select a subset. Pages outside the range are carried over unchanged.
- **Conversion method:** whether colour is converted by a luminance mapping or by simple desaturation, and whether the user can choose, is UNDETERMINED.

### Behavior rules
1. The output is a PDF with the same page count, page sizes, and page order as the input.
2. All colour content (text, vector graphics, images) renders in shades of grey; no colour remains in the output.
3. The text layer is preserved: text remains selectable and searchable in the output.
4. The output does not change the document's text, bookmarks, or page structure; only colour is removed.
5. The input file is never overwritten (see §0.1).

### Edge / error cases
- **Scanned / image-only PDF:** colour images are converted to greyscale images; no text recovery is involved.
- **Password-protected input:** handled per §0.10.
- **Empty pages:** carried over unchanged.
- **Already-greyscale input:** the output is equivalent to the input; the tool reports that no colour was found (or succeeds silently — UNDETERMINED).
- **Pages using transparency or blending:** greyscale conversion of blended colours may shift appearance; limits UNDETERMINED.

### Black-box test vectors
1. Input: a 2-page PDF with coloured text, coloured shapes, and a colour photograph. Expected: 1 PDF file with 2 pages; rendering any page shows only shades of grey (no colour pixels beyond a small tolerance); the text is still selectable.
2. Input: a 1-page PDF that is already entirely greyscale. Expected: 1 PDF file with 1 page, equivalent in appearance to the input.
3. Input: a 2-page PDF converted with only page 1 selected. Expected: 1 PDF file with 2 pages; page 1 is greyscale and page 2 retains its original colour.

---

## 16. UNDETERMINED

Behaviours that could not be determined from the allowed inputs (`inventory.md` and `RESEARCH-OPTION-1-CLEANROOM.md` §1.1, §2, §7, §8). None of these were invented; each needs a decision or a black-box/feasibility check before implementation.

1. **Output name collision (§0.7):** whether the app asks the user or auto-renames with a suffix when an output file name already exists.
2. **DPI ranges and offered values (§0, T-CFP-01–05, T-CFP-13):** the allowed resolution range and the exact list of values offered for JPG, PNG, WebP, BMP, TIFF, and CBZ conversion.
3. **JPG quality scale (T-CFP-01):** the exact quality scale and its default value.
4. **Image background choices (T-CFP-01, T-CFP-02):** whether the user can choose a background colour for transparent regions (JPG) or instead of transparency (PNG).
5. **WebP mode (T-CFP-03):** whether a lossy/lossless choice is offered, the default lossy quality, and whether transparent page regions are preserved.
6. **BMP colour depth (T-CFP-04):** whether the user can choose colour depth, and the size warning/refusal threshold for large uncompressed output.
7. **TIFF packaging (T-CFP-05):** whether a single multi-page TIFF is offered as an alternative to one file per page; TIFF compression options and defaults; colour-mode choices.
8. **SVG text handling and raster resolution (T-CFP-06):** whether text stays editable text or becomes outlines; the resolution of embedded raster content; fidelity limits for complex pages (transparency, shadings, embedded fonts); whether scanned pages trigger a warning.
9. **PNG transparency test (T-CFP-02):** whether transparent page regions are preserved could not be confirmed from the allowed inputs; test vector 2 is conditional on that confirmation.
10. **Word conversion (T-CFP-07):** the conversion mechanism (no good pure-Rust path per research §7.2/§8.1; owner decision open); layout-fidelity vs editability option; image handling; table-recognition limits; empty-page behaviour; complex-layout fidelity limits.
11. **Excel conversion (T-CFP-08):** the conversion mechanism (same open decision as T-CFP-07); sheet layout (one sheet per table vs one sheet total); header-row option; number-as-text vs number-as-value; placement of non-table text; multi-table and spanning-table behaviour.
12. **CSV output shape (T-CFP-09):** one file per document vs one file per table; offered delimiters; header handling; handling of non-table text.
13. **JSON structure (T-CFP-10):** field names, nesting, detail-level options, pretty-print default, and representation of empty pages.
14. **Markdown details (T-CFP-11):** heading-level mapping; image handling.
15. **Text extraction details (T-CFP-12):** layout-preserving mode; page-separator markers; exact reading-order rule for multi-column layouts; whether an OCR follow-up is offered for textless pages.
16. **CBZ details (T-CFP-13):** whether the user can choose the image format inside the archive; behaviour for very long documents.
17. **ZIP details (T-CFP-14):** default archive name; compression-level option; single-file behaviour (reject vs one-entry ZIP); duplicate-name handling; whether password-protected inputs need a password (they are stored as-is, but this was not confirmed).
18. **Greyscale details (T-CFP-15):** exact output file-name suffix; conversion method (luminance vs desaturation) and whether the user can choose; behaviour for already-greyscale input; limits for transparency/blending.
19. **Standard tool-page pattern:** `ui-spec.md` did not exist at the time of writing, so the page pattern is taken from research §3.2 ("Per-tool page pattern"). If `ui-spec.md` later defines the pattern differently, this spec's §0.2 must be updated to match it.
20. **Phase assignment basis:** research §8 names phases only for the MVP tools (PDF→Images, PDF→Text) and for the Phase 3 hard tools (Word/Excel); CSV/JSON/Markdown are assigned to Phase 2 by the task brief, and all other tools to Later, because the research report assigns them no phase.
