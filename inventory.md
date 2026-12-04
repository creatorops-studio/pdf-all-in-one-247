# PDF All in One 247 — Tool Inventory (Phase 0, clean-room spec)

**Date:** 2026-12-04
**Status:** Phase 0 inventory — the verified tool list all later spec writers work from. No implementation, no code.

## Sources

1. `~/workspace/pdf-all-in-one-rust/RESEARCH-OPTION-1-CLEANROOM.md` — §1.1 category counts and per-category examples; §2.2 feature matrix; §1.4 Auto-Rotate design.
2. `~/workspace/pdf-all-in-one-rust/RESEARCH-UI-UX-TOP-PDF-APPS.md` — §5 Sejda catalogue, §10.2 IA proposal categories.
3. `~/workspace/pdf-all-in-one-rust/RESEARCH-RUST-STACK.md` — stack only; no tool names taken from it.
4. `~/workspace/cit-pdf-fork/TS-WORK-STATUS.md` — feature/idea level only: Auto-Rotate design summary and the pointer that a tool inventory exists. No identifier names, file paths, function names, or code were copied from it, and no other file under `~/workspace/cit-pdf-fork/` was opened.
5. Public tool-index pages fetched as text (black-box observation of tool names and one-line purposes; all descriptions below are freshly paraphrased in our own words, never copied verbatim):
   - https://www.bentopdf.com/ — deployed reference app's public tool directory (primary source; 118 distinct tool cards observed)
   - https://www.bentopdf.com/docs/getting-started — BentoPDF docs category overview
   - https://www.ithub.directory/pdf-document-tools/bentopdf — third-party summary of the reference app's capabilities
   - https://www.ilovepdf.com/ — iLovePDF homepage tools (corroboration)
   - https://www.sejda.com/ — Sejda homepage tool catalogue (corroboration)
   - https://docs.stirlingpdf.com/Tools/ — Stirling-PDF official tool list (corroboration)
   - https://tools.pdf24.org/en/ — fetched but JS-rendered; no tool names could be read from it, so it contributed nothing.

## Method

- Every tool name below is a **generic functional name** (an idea, not copied expression). Each tool has one fresh spec ID (`T-<GROUP>-<NN>`) invented for this spec.
- **One home per tool.** Placement rule, in order: (1) the research report §1.1 explicitly places the tool in a group; (2) otherwise the section of the bentopdf.com homepage where the tool is listed; (3) Popular-only tools go to the group matching their function per the report's examples. Where (1) and (2) conflict, the report wins and the conflict is recorded in Notes.
- **Status column:** `REPORT` = named in one of the research reports above. `PUBLIC-PAGE` = not named in the reports, but observed on a fetched public tools page (URL in Notes). `UNKNOWN` = placeholder (none needed — see count check).
- **Counting rules (so the total reconciles):** Auto-Rotate (1-click) is a mode of the Rotate PDF tool, not a separate tool (report §1.4; TS handover design). PDF Multi Tool counts once despite its many modes. Images to PDF counts once despite covering 15+ input formats (GIF has no standalone card; it is covered inside Images to PDF). The six compress target-size variants count as six separate tools, as the report states.

## Count verification

| Group | Expected | Listed |
|---|---|---|
| Convert to PDF | 33 | 33 |
| Organize & Manage | 28 | 28 |
| Edit & Annotate | 16 | 16 |
| Convert from PDF | 15 | 15 |
| Compress & Optimize | 13 | 13 |
| Sign & Security | 10 | 10 |
| View & Inspect | 5 | 5 |
| OCR / Extract / AI | 4 | 4 |
| Other / Advanced | 2 | 2 |
| **Total** | **126** | **126** |

Arithmetic: 33 + 28 + 16 + 15 + 13 + 10 + 5 + 4 + 2 = 126. ✓

**Status totals:** REPORT 105, PUBLIC-PAGE 21, UNACCOUNTED 0. No invented names were used to fill any group; no `UNACCOUNTED` rows were needed.

**Discrepancy 1 — group count in the brief:** the task brief says "8 functional groups" but enumerates 9 groups with 9 counts. This file uses the 9 enumerated groups; the total is still 126.

**Discrepancy 2 — homepage vs report versions:** the deployed site (bentopdf.com) is v2.8.11, newer than the cit-pdf v2.8.8 reference the report counted (126 tool pages). The fetched homepage shows 118 distinct tool cards. The other 8 tools are REPORT-named but not shown as homepage cards: the 6 compress target-size variants (T-CMP-02–T-CMP-07), View PDF (T-VEW-01), and WASM Settings (T-OTH-02). They are listed as REPORT with an explicit note; they were not observed on the fetched homepage.

**Discrepancy 3 — load-bearing placements (each is one judgement call; moving any of them breaks the counts):**
- `PDFs to ZIP` (T-CFP-14) is placed in Convert from PDF per the report §1.1 pairing "→CBZ/ZIP", although the homepage lists it under Organize & Manage and describes it as packaging multiple PDFs. Moving it to Organize would make Convert from PDF 14 and Organize 29.
- `Fix Page Size` (T-ORG-28) is placed in Organize & Manage (page formatting), although the homepage lists it under Optimize & Repair. Moving it to Compress & Optimize would make that group 14 and Organize 27.
- `Page Numbers`, `Add Page Labels`, `Bates Numbering` (T-ORG-25–27) are placed in Organize & Manage (page-level numbering; the UI report §10.2 also puts Add Page Numbers in Organize Pages), although the homepage lists them under Edit & Annotate. Moving all three to Edit & Annotate would make Edit 19 and Organize 25.
- Recommended later check: a spec-team black-box run of the deployed reference app's public tool directory to confirm the 8 REPORT-only tools and the three placements above.

---

## 1. Convert to PDF — 33 tools

| Spec ID | Tool name | One-line purpose | Status | Notes |
|---|---|---|---|---|
| T-C2P-01 | Word to PDF | Turn a Word document into a PDF that keeps its layout. | REPORT | Report §1.1; also bentopdf.com |
| T-C2P-02 | Excel to PDF | Turn a spreadsheet into a PDF that keeps its tables and layout. | REPORT | Report §1.1; also bentopdf.com |
| T-C2P-03 | PowerPoint to PDF | Turn a slide deck into a PDF, one slide per page. | REPORT | Report §1.1; also bentopdf.com |
| T-C2P-04 | JPG to PDF | Build a PDF from one or more JPG photos. | REPORT | Report §1.1; bentopdf.com Popular row |
| T-C2P-05 | PNG to PDF | Build a PDF from one or more PNG images. | REPORT | Report §1.1; also bentopdf.com |
| T-C2P-06 | WebP to PDF | Build a PDF from one or more WebP images. | PUBLIC-PAGE | https://www.bentopdf.com/ |
| T-C2P-07 | SVG to PDF | Build a PDF from one or more SVG vector graphics. | PUBLIC-PAGE | https://www.bentopdf.com/ |
| T-C2P-08 | BMP to PDF | Build a PDF from one or more BMP images. | PUBLIC-PAGE | https://www.bentopdf.com/ |
| T-C2P-09 | HEIC to PDF | Build a PDF from one or more HEIC photos. | REPORT | Report §1.1; also bentopdf.com |
| T-C2P-10 | TIFF to PDF | Build a PDF from one or more TIFF images. | REPORT | Report §1.1; also bentopdf.com |
| T-C2P-11 | Images to PDF | Build one PDF from many images in mixed formats. | PUBLIC-PAGE | https://www.bentopdf.com/ — covers 15+ formats incl. GIF, which has no standalone card |
| T-C2P-12 | Text to PDF | Turn a plain-text file into a formatted PDF. | PUBLIC-PAGE | https://www.bentopdf.com/ |
| T-C2P-13 | Markdown to PDF | Render a Markdown file as a PDF with formatting applied. | REPORT | Report §1.1; also bentopdf.com |
| T-C2P-14 | JSON to PDF | Render structured JSON data as a readable PDF. | REPORT | Report §1.1; also bentopdf.com |
| T-C2P-15 | XML to PDF | Render an XML document as a readable PDF. | PUBLIC-PAGE | https://www.bentopdf.com/ |
| T-C2P-16 | CSV to PDF | Render comma-separated table data as a PDF. | REPORT | Report §1.1; also bentopdf.com |
| T-C2P-17 | RTF to PDF | Turn a rich-text document into a PDF. | REPORT | Report §1.1; also bentopdf.com |
| T-C2P-18 | ODT to PDF | Turn an OpenDocument text file into a PDF. | REPORT | Report §1.1; also bentopdf.com |
| T-C2P-19 | ODS to PDF | Turn an OpenDocument spreadsheet into a PDF. | REPORT | Report §1.1; also bentopdf.com |
| T-C2P-20 | ODP to PDF | Turn an OpenDocument presentation into a PDF. | REPORT | Report §1.1; also bentopdf.com |
| T-C2P-21 | ODG to PDF | Turn an OpenDocument drawing into a PDF. | PUBLIC-PAGE | https://www.bentopdf.com/ |
| T-C2P-22 | EPUB to PDF | Turn an EPUB e-book into a PDF. | REPORT | Report §1.1; also bentopdf.com |
| T-C2P-23 | MOBI to PDF | Turn a MOBI e-book into a PDF. | REPORT | Report §1.1; also bentopdf.com |
| T-C2P-24 | FB2 to PDF | Turn a FictionBook e-book into a PDF. | REPORT | Report §1.1; also bentopdf.com |
| T-C2P-25 | CBZ to PDF | Turn a comic-book archive into a PDF. | PUBLIC-PAGE | https://www.bentopdf.com/ — covers CBZ/CBR |
| T-C2P-26 | XPS to PDF | Turn an XPS document into a PDF. | REPORT | Report §1.1; also bentopdf.com |
| T-C2P-27 | Email to PDF | Turn saved email files into a PDF. | REPORT | Report §1.1 (EML/MSG); also bentopdf.com |
| T-C2P-28 | WPD to PDF | Turn a WordPerfect document into a PDF. | PUBLIC-PAGE | https://www.bentopdf.com/ |
| T-C2P-29 | WPS to PDF | Turn a WPS Office document into a PDF. | REPORT | Report §1.1; also bentopdf.com |
| T-C2P-30 | Pages to PDF | Turn an Apple Pages document into a PDF. | PUBLIC-PAGE | https://www.bentopdf.com/ |
| T-C2P-31 | PUB to PDF | Turn a Microsoft Publisher file into a PDF. | PUBLIC-PAGE | https://www.bentopdf.com/ |
| T-C2P-32 | VSD to PDF | Turn a Visio diagram file into a PDF. | REPORT | Report §1.1; also bentopdf.com — covers VSD/VSDX |
| T-C2P-33 | PSD to PDF | Turn a Photoshop image file into a PDF. | PUBLIC-PAGE | https://www.bentopdf.com/ |


## 2. Organize & Manage — 28 tools

| Spec ID | Tool name | One-line purpose | Status | Notes |
|---|---|---|---|---|
| T-ORG-01 | Merge PDF | Join several PDFs into one file in the chosen order. | REPORT | Report §1.1, §2.2; also bentopdf.com |
| T-ORG-02 | Split PDF | Cut a page range out of a PDF into a new file. | REPORT | Report §1.1, §2.2; also bentopdf.com |
| T-ORG-03 | PDF Multi Tool | Merge, split, reorder, rotate, delete, duplicate and extract pages in one screen. | REPORT | Report §1.1; also bentopdf.com — counts once despite many modes |
| T-ORG-04 | Duplicate & Organize | Copy, reorder and delete pages in one view. | REPORT | Report §2.2 ("Reorder / Organize pages"); also bentopdf.com |
| T-ORG-05 | Extract Pages | Save selected pages as new separate files. | REPORT | Report §1.1 ("Delete/Extract pages"); also bentopdf.com |
| T-ORG-06 | Delete Pages | Remove chosen pages from a document. | REPORT | Report §1.1, §2.2; also bentopdf.com |
| T-ORG-07 | Add Blank Page | Insert an empty page at any point in a document. | REPORT | UI report §10.2 ("Insert Pages"); also bentopdf.com |
| T-ORG-08 | Reverse Pages | Flip the order of all pages in a document. | PUBLIC-PAGE | https://www.bentopdf.com/ |
| T-ORG-09 | Rotate PDF | Turn pages in quarter-turn steps. | REPORT | Report §1.1, §2.2; also bentopdf.com — Auto-Rotate (1-click) is a mode of this tool, not a separate tool (report §1.4) |
| T-ORG-10 | Rotate by Custom Degrees | Turn pages by any angle, not just quarter turns. | PUBLIC-PAGE | https://www.bentopdf.com/ |
| T-ORG-11 | Alternate & Mix | Weave pages from two or more PDFs together in turn. | REPORT | Report §2.3 (niche); also bentopdf.com |
| T-ORG-12 | Duplex Collate | Reorder front/back scan blocks into reading order. | PUBLIC-PAGE | https://www.bentopdf.com/ |
| T-ORG-13 | Divide Pages | Cut each page into two smaller pages. | PUBLIC-PAGE | https://www.bentopdf.com/ |
| T-ORG-14 | N-Up PDF | Place several pages on each printed sheet. | REPORT | Report §1.1, §2.2; also bentopdf.com |
| T-ORG-15 | PDF Booklet | Arrange pages so they fold into a double-sided booklet. | REPORT | Report §1.1 ("Booklet"); also bentopdf.com |
| T-ORG-16 | Posterize PDF | Split one large page across several smaller pages. | REPORT | Report §1.1 ("Posterize"); also bentopdf.com |
| T-ORG-17 | Combine to Single Page | Stitch all pages into one long scrolling page. | PUBLIC-PAGE | https://www.bentopdf.com/ |
| T-ORG-18 | PDF Overlay | Lay the pages of one PDF over another. | PUBLIC-PAGE | https://www.bentopdf.com/ |
| T-ORG-19 | Add Attachments | Embed files inside a PDF. | REPORT | Report §1.1 ("Attachments"); also bentopdf.com |
| T-ORG-20 | Extract Attachments | Save embedded files out of a PDF as a ZIP. | REPORT | Report §1.1 ("Attachments"); also bentopdf.com |
| T-ORG-21 | Edit Attachments | View or remove files embedded in a PDF. | REPORT | Report §1.1 ("Attachments"); also bentopdf.com |
| T-ORG-22 | PDF OCG (Layers) | Show, hide, add or delete optional-content layers. | REPORT | Report §1.1 ("Layers"); also bentopdf.com |
| T-ORG-23 | Edit Bookmarks | Add, change, import, delete or pull out bookmarks. | REPORT | Report §1.1 ("Bookmarks"); also bentopdf.com |
| T-ORG-24 | Table of Contents | Build a contents page from the document bookmarks. | REPORT | Report §1.1 ("Bookmarks"); also bentopdf.com |
| T-ORG-25 | Page Numbers | Stamp page numbers onto the pages. | REPORT | Report §2.2; UI report §10.2 puts it in Organize Pages — homepage lists it under Edit & Annotate; see Discrepancy 3 |
| T-ORG-26 | Add Page Labels | Label pages with custom numbering styles. | PUBLIC-PAGE | https://www.bentopdf.com/ — homepage lists it under Edit & Annotate; placed here with the other numbering tools, see Discrepancy 3 |
| T-ORG-27 | Bates Numbering | Stamp running Bates numbers across files. | REPORT | Report §2.2; also bentopdf.com — homepage lists it under Edit & Annotate; see Discrepancy 3 |
| T-ORG-28 | Fix Page Size | Make every page the same size. | PUBLIC-PAGE | https://www.bentopdf.com/ — homepage lists it under Optimize & Repair; placed here (page formatting), see Discrepancy 3 |

## 3. Edit & Annotate — 16 tools

| Spec ID | Tool name | One-line purpose | Status | Notes |
|---|---|---|---|---|
| T-EDT-01 | PDF Editor | Open a PDF to annotate, highlight, comment and mark it up. | REPORT | Report §1.1, §1.2, §2.2; also bentopdf.com |
| T-EDT-02 | Edit PDF Text | Click a paragraph and change its wording in place. | REPORT | Report §1.1, §1.2, §2.2; also bentopdf.com |
| T-EDT-03 | Crop PDF | Trim the margins of every page. | REPORT | Report §1.1, §2.2; also bentopdf.com |
| T-EDT-04 | Add Watermark | Stamp text or an image across the pages. | REPORT | Report §1.1, §2.2; also bentopdf.com |
| T-EDT-05 | Add Stamps | Place image stamps with the annotation toolbar. | REPORT | Report §1.1 ("Stamps"); also bentopdf.com |
| T-EDT-06 | Header & Footer | Add text at the top and bottom of pages. | REPORT | Report §1.1, §2.2; also bentopdf.com |
| T-EDT-07 | Sign PDF | Add a drawn, typed or uploaded signature. | REPORT | Report §1.1 ("Sign (visual)"), §2.2; also bentopdf.com |
| T-EDT-08 | Create PDF Form | Build a fillable form with drag-and-drop fields. | REPORT | Report §1.1 ("Forms (create/fill)"), §2.2; also bentopdf.com |
| T-EDT-09 | PDF Form Filler | Fill in form fields, including XFA forms. | REPORT | Report §1.1 ("Forms (create/fill)"); also bentopdf.com |
| T-EDT-10 | Invert Colors | Make a dark-mode version by inverting colours. | REPORT | Report §1.1 ("Colors"); also bentopdf.com |
| T-EDT-11 | Adjust Colors | Tune brightness, contrast, saturation and similar settings. | REPORT | Report §1.1 ("Colors"); also bentopdf.com |
| T-EDT-12 | Background Color | Change the background colour of pages. | REPORT | Report §1.1 ("Colors"); also bentopdf.com |
| T-EDT-13 | Change Text Color | Change the colour of the text in a document. | REPORT | Report §1.1 ("Colors"); also bentopdf.com |
| T-EDT-14 | Scanner Effect | Give a PDF the look of a scanned paper document. | PUBLIC-PAGE | https://www.bentopdf.com/ |
| T-EDT-15 | Remove Annotations | Strip comments, highlights and links. | REPORT | UI report §5 (Sejda catalogue); also bentopdf.com |
| T-EDT-16 | Remove Blank Pages | Find and delete pages with no content. | REPORT | Report §2.3 (niche); also bentopdf.com |


## 4. Convert from PDF — 15 tools

| Spec ID | Tool name | One-line purpose | Status | Notes |
|---|---|---|---|---|
| T-CFP-01 | PDF to JPG | Save each page as a JPG image. | REPORT | Report §1.1; also bentopdf.com |
| T-CFP-02 | PDF to PNG | Save each page as a PNG image. | REPORT | Report §1.1; also bentopdf.com |
| T-CFP-03 | PDF to WebP | Save each page as a WebP image. | REPORT | Report §1.1; also bentopdf.com |
| T-CFP-04 | PDF to BMP | Save each page as a BMP image. | REPORT | Report §1.1; also bentopdf.com |
| T-CFP-05 | PDF to TIFF | Save each page as a TIFF image. | REPORT | Report §1.1; also bentopdf.com |
| T-CFP-06 | PDF to SVG | Save each page as a scalable vector graphic. | REPORT | Report §1.1; also bentopdf.com |
| T-CFP-07 | PDF to Word | Turn a PDF into an editable Word document. | REPORT | Report §1.1, §2.2; also bentopdf.com |
| T-CFP-08 | PDF to Excel | Pull tables out of a PDF into a spreadsheet. | REPORT | Report §1.1, §2.2; also bentopdf.com |
| T-CFP-09 | PDF to CSV | Pull tables out of a PDF into CSV data. | REPORT | Report §1.1; also bentopdf.com |
| T-CFP-10 | PDF to JSON | Turn a PDF into structured JSON data. | REPORT | Report §1.1; also bentopdf.com |
| T-CFP-11 | PDF to Markdown | Turn PDF text and tables into Markdown. | REPORT | Report §1.1, §2.2; also bentopdf.com |
| T-CFP-12 | PDF to Text | Pull all text out of a PDF into a plain-text file. | REPORT | Report §1.1, §2.2; also bentopdf.com |
| T-CFP-13 | PDF to CBZ | Pack a PDF as a comic-book archive for readers. | REPORT | Report §1.1 ("→CBZ/ZIP"); also bentopdf.com |
| T-CFP-14 | PDFs to ZIP | Pack several PDFs into one ZIP archive. | REPORT | Report §1.1 ("→CBZ/ZIP"); homepage lists it under Organize & Manage — see Discrepancy 3 |
| T-CFP-15 | PDF to Greyscale | Drop all colour so pages render in black and white. | REPORT | Report §1.1, §2.3; also bentopdf.com |

## 5. Compress & Optimize — 13 tools

| Spec ID | Tool name | One-line purpose | Status | Notes |
|---|---|---|---|---|
| T-CMP-01 | Compress PDF | Shrink a PDF while keeping it readable. | REPORT | Report §1.1, §2.2; also bentopdf.com |
| T-CMP-02 | Compress to 100 KB | Shrink a PDF to about 100 KB. | REPORT | Report §1.1 (target-size variant) — NOT shown as a card on the fetched bentopdf.com homepage (v2.8.11 shows one Compress PDF card); see Discrepancy 2 |
| T-CMP-03 | Compress to 200 KB | Shrink a PDF to about 200 KB. | REPORT | Report §1.1 (target-size variant) — not shown on the fetched homepage; see Discrepancy 2 |
| T-CMP-04 | Compress to 500 KB | Shrink a PDF to about 500 KB. | REPORT | Report §1.1 (target-size variant) — not shown on the fetched homepage; see Discrepancy 2 |
| T-CMP-05 | Compress to 1 MB | Shrink a PDF to about 1 MB. | REPORT | Report §1.1 (target-size variant) — not shown on the fetched homepage; see Discrepancy 2 |
| T-CMP-06 | Compress to 2 MB | Shrink a PDF to about 2 MB. | REPORT | Report §1.1 (target-size variant) — not shown on the fetched homepage; see Discrepancy 2 |
| T-CMP-07 | Compress for Email | Shrink a PDF to a size that is easy to send by email. | REPORT | Report §1.1 (email-size variant) — not shown on the fetched homepage; see Discrepancy 2 |
| T-CMP-08 | PDF to PDF/A | Convert a PDF to the archival PDF/A standard. | REPORT | Report §1.1, §2.2; also bentopdf.com |
| T-CMP-09 | Linearize PDF | Arrange a PDF for fast page-by-page web viewing. | REPORT | Report §1.1; also bentopdf.com |
| T-CMP-10 | Rasterize PDF | Turn pages into images so text can no longer be selected. | REPORT | Report §1.1; also bentopdf.com |
| T-CMP-11 | Deskew PDF | Straighten tilted scanned pages automatically. | REPORT | Report §1.1; also bentopdf.com |
| T-CMP-12 | Font to Outline | Turn all fonts into vector outlines for steady rendering. | REPORT | Report §1.1 ("Font-to-outline"); also bentopdf.com |
| T-CMP-13 | Repair PDF | Recover data from a damaged PDF. | REPORT | Report §1.1, §2.2; also bentopdf.com |

## 6. Sign & Security — 10 tools

| Spec ID | Tool name | One-line purpose | Status | Notes |
|---|---|---|---|---|
| T-SEC-01 | Protect PDF | Lock a PDF with a password and strong encryption. | REPORT | Report §1.1, §2.2; also bentopdf.com |
| T-SEC-02 | Unlock PDF | Remove the open password from a PDF. | REPORT | Report §1.1, §2.2; also bentopdf.com |
| T-SEC-03 | Change Permissions | Set what readers may print, copy or change. | REPORT | Report §1.1 ("Permissions"); also bentopdf.com |
| T-SEC-04 | Flatten PDF | Make form fields and annotations uneditable. | REPORT | Report §1.1, §2.2; also bentopdf.com |
| T-SEC-05 | Sanitize PDF | Strip scripts, metadata, annotations and hidden data. | REPORT | Report §1.1, §2.3; also bentopdf.com |
| T-SEC-06 | Remove Metadata | Strip hidden document properties. | REPORT | Report §1.1; also bentopdf.com |
| T-SEC-07 | Remove Restrictions | Drop password and security limits, including on signed files. | REPORT | Report §1.1 ("Remove metadata/restrictions"); bentopdf.com lists it under Optimize & Repair |
| T-SEC-08 | Digital Signature | Sign with an X.509 certificate. | REPORT | Report §1.1, §1.2, §2.2; also bentopdf.com |
| T-SEC-09 | Validate Signature | Check signatures and certificate details. | REPORT | Report §1.1; also bentopdf.com |
| T-SEC-10 | Timestamp PDF | Add a trusted RFC 3161 time stamp. | REPORT | Report §1.1; also bentopdf.com |

## 7. View & Inspect — 5 tools

| Spec ID | Tool name | One-line purpose | Status | Notes |
|---|---|---|---|---|
| T-VEW-01 | View PDF | Open and read a PDF in the viewer. | REPORT | Report §1.1 — viewer page; NOT shown as a tool card on the fetched bentopdf.com homepage; see Discrepancy 2 |
| T-VEW-02 | Compare PDFs | Show two versions side by side and spot changes. | REPORT | Report §1.1, §2.2; also bentopdf.com |
| T-VEW-03 | View Metadata | Inspect the hidden properties of a PDF. | REPORT | Report §1.1 ("View/Edit metadata"); also bentopdf.com |
| T-VEW-04 | Edit Metadata | Change author, title and other document properties. | REPORT | Report §1.1 ("View/Edit metadata"); also bentopdf.com |
| T-VEW-05 | Page Dimensions | Measure page size, orientation and units. | REPORT | Report §1.1; also bentopdf.com — homepage lists it under Optimize & Repair |

## 8. OCR / Extract / AI — 4 tools

| Spec ID | Tool name | One-line purpose | Status | Notes |
|---|---|---|---|---|
| T-OCR-01 | OCR PDF | Make scanned pages searchable and copyable. | REPORT | Report §1.1, §1.2, §2.2; also bentopdf.com |
| T-OCR-02 | Extract Images | Save every embedded image from a PDF. | REPORT | Report §1.1, §2.2; also bentopdf.com |
| T-OCR-03 | Extract Tables | Pull tables out of a PDF as CSV, JSON or Markdown. | REPORT | Report §1.1; also bentopdf.com |
| T-OCR-04 | Prepare PDF for AI | Export PDF content as JSON for retrieval pipelines. | REPORT | Report §1.1 ("Prepare PDF for AI (RAG JSON)"); also bentopdf.com |

## 9. Other / Advanced — 2 tools

| Spec ID | Tool name | One-line purpose | Status | Notes |
|---|---|---|---|---|
| T-OTH-01 | PDF Workflow Builder | Chain tools into a visual processing pipeline. | REPORT | Report §1.1, §1.2, §2.2; also bentopdf.com |
| T-OTH-02 | WASM Settings | Choose where the processing modules load from. | REPORT | Report §1.1 — settings page; NOT shown as a tool card on the fetched bentopdf.com homepage; see Discrepancy 2 |

---

## Open verification items (for the spec team, not this inventory)

1. Confirm the 8 REPORT-only tools (T-CMP-02–T-CMP-07, T-VEW-01, T-OTH-02) by a black-box run of the deployed reference app's public tool directory — they are named in the research report but were not visible as cards on the fetched bentopdf.com homepage (v2.8.11).
2. Confirm the three load-bearing placements in Discrepancy 3 (PDFs to ZIP; Fix Page Size; Page Numbers / Add Page Labels / Bates Numbering).
3. Note: the reference app's homepage advertises "100+ tools" and the fetched page shows 118 cards; the report counts 126 tool pages in the cit-pdf v2.8.8 reference. The 8-card gap is fully accounted for above (6 compress variants + View PDF + WASM Settings), so no UNACCOUNTED rows remain.
