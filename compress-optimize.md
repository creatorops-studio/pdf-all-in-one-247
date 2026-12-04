PDF All in One 247 Functional Spec v1.0 — 2026-12-04 — Apache-2.0 (spec text)

# Compress & Optimize — Functional Spec

**Group:** Compress & Optimize (13 tools, T-CMP-01 to T-CMP-13)
**Spec version:** v1.0, 2026-12-04
**Sources:** `inventory.md` (tool list and IDs); `RESEARCH-OPTION-1-CLEANROOM.md` §1.1 (category counts), §2 (top-app feature matrix), §7 (Rust stack and gaps), §8 (phases and effort).
**Clean-room note:** All descriptions below are fresh functional descriptions written for this spec. No UI strings, help text, error messages, or translations are copied from any existing app. No implementation code is included.

## 0. Shared implementation note — the target-size family

The six target-size variants (T-CMP-02 Compress to 100 KB, T-CMP-03 Compress to 200 KB, T-CMP-04 Compress to 500 KB, T-CMP-05 Compress to 1 MB, T-CMP-06 Compress to 2 MB, and T-CMP-07 Compress for Email) are **one implementation with a target-size parameter**, not six separate implementations. The shared compression behavior is specified once in §1 (T-CMP-01, Compress PDF) and in §2 below. Each variant tool is specified as: the shared behavior + one target-size value + the target-unreachable behavior.

**Target-unreachable behavior (applies to all of T-CMP-02..07):** the tool must attempt the target by applying progressively stronger size reductions (see §2, rule 4). If the smallest output the tool can produce is still larger than the target, the tool must still deliver that smallest output and clearly report that the target was not reached, stating the target size and the actual output size. The exact wording of that report is an implementation detail and is not specified here. The tool must never silently deliver an oversized file as if the target had been met, and must never fail without producing any output when a smaller-than-input output was achievable.

**Compress for Email (T-CMP-07) target:** the target size is not determined by the allowed inputs (see §15, item U-1). Until it is fixed, the tool uses the shared implementation with a configurable target; the default target value is undetermined.

## 1. Shared compression behavior (applies to T-CMP-01..07)

The compression engine takes a PDF and produces a new PDF that renders the same pages with the same page count, page order, and page dimensions, at a smaller file size.

**What may change inside the file (functional description only):**
- Embedded images may be re-encoded at lower quality and/or lower resolution, and duplicate images may be stored once instead of multiple times.
- Unused objects, unused font data, and unused embedded resources may be removed.
- Object streams may be re-packed so that repeated data is stored more compactly.
- Metadata, annotations, bookmarks, form fields, and attachments are preserved unless an option explicitly says otherwise (see T-CMP-01, Options).

**What must never change:** page count, page order, page size and orientation, the visible text content, and the visible appearance of each page beyond the quality loss the chosen settings imply. Text must remain selectable and searchable if it was selectable and searchable in the input (compression must not turn text into images).

**Shared behavior rules:**
1. The tool reads the input PDF fully before writing any output; a failure to read the input produces no output file.
2. The tool processes pages in document order and applies the same image-quality and resolution settings to every page unless a per-page setting is defined (none is defined in this spec).
3. Image re-encoding is applied only where it reduces size; an image that would grow larger when re-encoded is left as it is.
4. For a target-size run, the tool tries settings from mild to strong in order (lower image quality, then lower image resolution, then stronger stream packing) and stops at the first setting that reaches the target. It must not apply a stronger setting than needed to reach the target.
5. For a quality-level run (T-CMP-01), the tool applies the chosen quality level once; it does not iterate.
6. The output is a new file; the input file is never modified in place.
7. The tool reports the input size, the output size, and the size reduction achieved, in the result panel.
8. If the output would be larger than the input, the tool delivers the input unchanged (as a copy) and reports that no reduction was possible, rather than delivering a larger file.

---

## T-CMP-01 — Compress PDF

**Phase:** MVP (Phase 1)

**Purpose:** Make a PDF file smaller while keeping every page readable and visually the same, so it is easier to store, share, and upload.

**Inputs:** One PDF file. No password-protected input is accepted in Phase 1 unless the user supplies the password through the app's unlock flow first (see §15, item U-2).

**Outputs:** One PDF file with the same pages in the same order, smaller than (or, in the degenerate case, equal to) the input. The output keeps the input's text selectable and searchable.

**Options and defaults:**
- Quality level: High / Medium / Low. Default: Medium.
  - High: keeps image quality close to the original; smallest size reduction.
  - Medium: a balance between size and visible quality.
  - Low: strongest size reduction; visible quality loss is acceptable.
- Maximum image resolution (dots per inch): 300 / 150 / 72. Default: 150. Images already below the chosen resolution are left unchanged.
- Remove unused objects: on/off. Default: on.
- Keep document metadata (title, author): on/off. Default: on.
- Keep attachments: on/off. Default: on. (If off, embedded files are dropped and the result panel states that attachments were removed.)

**Behavior rules:**
1. Apply the shared compression behavior (§1) with the chosen quality level and resolution limit.
2. Quality level maps to image re-encoding quality in a fixed order: High is milder than Medium, Medium is milder than Low. The exact numeric quality values are an implementation detail.
3. Images are downsampled only to the chosen maximum resolution, never below it.
4. If the input contains no images and no removable unused objects, the tool may return an output equal in size to the input and must report that no reduction was possible.
5. Form fields, annotations, and bookmarks are preserved in the output.
6. Processing is done locally; no part of the file leaves the computer.

**Edge / error cases:**
- Input already smaller than any achievable reduction (e.g. a text-only PDF with no images): output equals input size; report no reduction possible.
- Input is a single scanned image per page (image-only PDF): compression works by re-encoding the page images; text searchability is not added (that is the OCR tool's job).
- Input is password-protected: see §15, item U-2.
- Input is corrupt or not a PDF: the run fails with no output file and a plain statement that the file could not be read. (Exact wording is an implementation detail.)
- Input has zero pages: the run fails with no output file.

**Black-box test vectors:**
1. A 10-page PDF with photographs (input about 5 MB): run at Medium quality. Assert output is smaller than input, opens in a standard PDF reader, has 10 pages, and renders the same page count and dimensions.
2. A text-only 3-page PDF (input about 40 KB): run at Low quality. Assert output size is not larger than input and the text of all 3 pages is still selectable and identical.
3. A 1-page PDF containing a single embedded image used on two pages (duplicated image): run at High quality. Assert output is smaller than input.

---

## T-CMP-02 — Compress to 100 KB

**Phase:** Phase 1 (same implementation as T-CMP-01)

**Purpose:** Shrink a PDF to a file of about 100 KB, for places that impose a strict small size limit.

**Inputs:** One PDF file.

**Outputs:** One PDF file, target size 100 KB (102,400 bytes). Same pages, same order, same dimensions.

**Options and defaults:** No quality or resolution option is shown; the tool chooses settings itself to reach the target (see §1 and §2). Keep metadata: on by default. Keep attachments: on by default; if attachments alone make the target unreachable, the tool reports the target was not reached rather than silently dropping them.

**Behavior rules:**
1. Shared compression behavior (§1) with target size 100 KB.
2. Iterate settings from mild to strong (§1, rule 4) and stop at the first setting that reaches the target.
3. If the target cannot be reached, deliver the smallest achievable output and report the target and the actual size (see §0).
4. The output must still open and render; the tool must not damage the file to reach the target.

**Edge / error cases:**
- Input already at or below 100 KB: deliver a copy of the input and report the target is already met.
- Input is a single high-resolution scanned page whose smallest usable re-encode is still above 100 KB: deliver the smallest output and report the target was not reached.
- Corrupt or non-PDF input: no output file; report the file could not be read.

**Black-box test vectors:**
1. A 2 MB photo-heavy PDF: run. Assert output size is at most 100 KB, opens, and has the same page count as the input.
2. A 60 KB text-only PDF: run. Assert output size is at most 100 KB and the text is unchanged and selectable.
3. A 20 MB scanned document that cannot reach 100 KB without destroying legibility: run. Assert an output file is still produced, its size is smaller than the input, and the result reports the target was not reached.

---

## T-CMP-03 — Compress to 200 KB

**Phase:** Phase 1 (same implementation as T-CMP-01)

**Purpose:** Shrink a PDF to a file of about 200 KB.

**Inputs:** One PDF file.

**Outputs:** One PDF file, target size 200 KB (204,800 bytes). Same pages, same order, same dimensions.

**Options and defaults:** As T-CMP-02, with target 200 KB.

**Behavior rules:**
1. Shared compression behavior (§1) with target size 200 KB.
2. Iterate settings from mild to strong and stop at the first setting that reaches the target.
3. If the target cannot be reached, deliver the smallest achievable output and report the target and the actual size (see §0).

**Edge / error cases:**
- Input already at or below 200 KB: deliver a copy and report the target is already met.
- Target unreachable: as T-CMP-02.
- Corrupt or non-PDF input: no output file; report the file could not be read.

**Black-box test vectors:**
1. A 3 MB photo-heavy PDF: run. Assert output size is at most 200 KB, opens, and has the same page count.
2. A 150 KB text-and-image PDF: run. Assert output size is at most 200 KB and the text is unchanged and selectable.

---

## T-CMP-04 — Compress to 500 KB

**Phase:** Phase 1 (same implementation as T-CMP-01)

**Purpose:** Shrink a PDF to a file of about 500 KB.

**Inputs:** One PDF file.

**Outputs:** One PDF file, target size 500 KB (512,000 bytes). Same pages, same order, same dimensions.

**Options and defaults:** As T-CMP-02, with target 500 KB.

**Behavior rules:**
1. Shared compression behavior (§1) with target size 500 KB.
2. Iterate settings from mild to strong and stop at the first setting that reaches the target.
3. If the target cannot be reached, deliver the smallest achievable output and report the target and the actual size (see §0).

**Edge / error cases:**
- Input already at or below 500 KB: deliver a copy and report the target is already met.
- Target unreachable: as T-CMP-02.
- Corrupt or non-PDF input: no output file; report the file could not be read.

**Black-box test vectors:**
1. A 4 MB photo-heavy PDF: run. Assert output size is at most 500 KB, opens, and has the same page count.
2. A 400 KB mixed text-and-image PDF: run. Assert output size is at most 500 KB and renders identically.

---

## T-CMP-05 — Compress to 1 MB

**Phase:** Phase 1 (same implementation as T-CMP-01)

**Purpose:** Shrink a PDF to a file of about 1 MB.

**Inputs:** One PDF file.

**Outputs:** One PDF file, target size 1 MB (1,048,576 bytes). Same pages, same order, same dimensions.

**Options and defaults:** As T-CMP-02, with target 1 MB.

**Behavior rules:**
1. Shared compression behavior (§1) with target size 1 MB.
2. Iterate settings from mild to strong and stop at the first setting that reaches the target.
3. If the target cannot be reached, deliver the smallest achievable output and report the target and the actual size (see §0).

**Edge / error cases:**
- Input already at or below 1 MB: deliver a copy and report the target is already met.
- Target unreachable: as T-CMP-02.
- Corrupt or non-PDF input: no output file; report the file could not be read.

**Black-box test vectors:**
1. A 6 MB photo-heavy PDF: run. Assert output size is at most 1 MB, opens, and has the same page count.
2. An 800 KB text-heavy PDF: run. Assert output size is at most 1 MB and the text is unchanged and selectable.

---

## T-CMP-06 — Compress to 2 MB

**Phase:** Phase 1 (same implementation as T-CMP-01)

**Purpose:** Shrink a PDF to a file of about 2 MB.

**Inputs:** One PDF file.

**Outputs:** One PDF file, target size 2 MB (2,097,152 bytes). Same pages, same order, same dimensions.

**Options and defaults:** As T-CMP-02, with target 2 MB.

**Behavior rules:**
1. Shared compression behavior (§1) with target size 2 MB.
2. Iterate settings from mild to strong and stop at the first setting that reaches the target.
3. If the target cannot be reached, deliver the smallest achievable output and report the target and the actual size (see §0).

**Edge / error cases:**
- Input already at or below 2 MB: deliver a copy and report the target is already met.
- Target unreachable: as T-CMP-02.
- Corrupt or non-PDF input: no output file; report the file could not be read.

**Black-box test vectors:**
1. An 8 MB photo-heavy PDF: run. Assert output size is at most 2 MB, opens, and has the same page count.
2. A 1.5 MB mixed PDF: run. Assert output size is at most 2 MB and renders identically.

---

## T-CMP-07 — Compress for Email

**Phase:** Phase 1 (same implementation as T-CMP-01)

**Purpose:** Shrink a PDF to a size that is easy to send as an email attachment.

**Inputs:** One PDF file.

**Outputs:** One PDF file at the email target size (value undetermined — see §0 and §15, item U-1). Same pages, same order, same dimensions.

**Options and defaults:** As T-CMP-02, with the email target size in place of a fixed kilobyte value.

**Behavior rules:**
1. Shared compression behavior (§1) with the email target size.
2. Iterate settings from mild to strong and stop at the first setting that reaches the target.
3. If the target cannot be reached, deliver the smallest achievable output and report the target and the actual size (see §0).

**Edge / error cases:**
- Input already at or below the email target: deliver a copy and report the target is already met.
- Target unreachable: as T-CMP-02.
- Corrupt or non-PDF input: no output file; report the file could not be read.

**Black-box test vectors:**
1. A 5 MB photo-heavy PDF: run. Assert output size is at most the email target size, opens, and has the same page count.
2. A small text-only PDF already below the email target: run. Assert output size is at most the email target and the text is unchanged and selectable.

---

## T-CMP-08 — PDF to PDF/A

**Phase:** Phase 2 (via krilla where feasible, per research report §8.2)

**Purpose:** Convert a PDF into the PDF/A archival format, so the file remains readable in the long term without relying on outside resources.

**Inputs:** One PDF file.

**Outputs:** One PDF file that conforms to the PDF/A archival standard: all fonts embedded, no encryption, no audio/video content, and document metadata present in the archival form. The visible pages render the same as the input.

**Options and defaults:**
- PDF/A conformance level: the exact level (e.g. PDF/A-1, PDF/A-2, PDF/A-3 and their a/b/u sub-levels) is undetermined — see §15, item U-3. Default: the most widely compatible level the implementation supports.
- Embed all fonts: on, not switchable off (required by the standard).
- Remove encryption: on, not switchable off (an encrypted file cannot be PDF/A). If the input is encrypted, the user must supply the password first; without it the run fails with no output.

**Behavior rules:**
1. Every font used by the document must be embedded in the output; a font that cannot be embedded must be replaced by an embeddable equivalent, and the replacement must be reported.
2. Encryption, JavaScript actions, audio, and video must be removed from the output.
3. The output must carry the metadata the archival standard requires, including a statement of which PDF/A part and conformance level it claims.
4. Page count, page order, page size, and visible content must match the input.
5. The tool must verify the output against the claimed conformance level before delivering it; if verification fails, the run fails with no output file (a non-conforming file must never be delivered as PDF/A).
6. Processing is done locally.

**Edge / error cases:**
- Input uses a font that cannot be embedded and has no usable replacement: the run fails with no output; the report names the font.
- Input is encrypted and no password is supplied: the run fails with no output.
- Input contains audio/video: the media is removed and the removal is reported.
- Input is already PDF/A: the tool reports that it already conforms and delivers a copy.
- Corrupt or non-PDF input: no output file; report the file could not be read.

**Black-box test vectors:**
1. A normal 5-page PDF with two common fonts: run. Assert the output opens, has 5 pages, renders identically, and an independent PDF/A checker accepts it at the claimed level.
2. A 2-page PDF with one font that is not embedded in the input: run. Assert the output is accepted by an independent PDF/A checker and the report states the font was embedded or replaced.
3. A PDF containing a video annotation: run. Assert the output is accepted by an independent PDF/A checker and contains no video.

---

## T-CMP-09 — Linearize PDF

**Phase:** Phase 2/3 (research report §7 states there is no Rust qpdf binding; feasibility depends on a Phase 0/Phase 2 spike — see §15, item U-4)

**Purpose:** Rearrange a PDF so a reader can display the first page before the whole file has downloaded ("fast web view"), for files served over the web.

**Inputs:** One PDF file.

**Outputs:** One PDF file with the same pages and visible content, reorganized so the first page and the data it needs come first in the file, followed by the remaining pages in order.

**Options and defaults:**
- No user-facing options in this spec. (Whether a compression pass is combined with linearization is undetermined — see §15, item U-5.)

**Behavior rules:**
1. The output must be a valid linearized PDF: the first-page data appears at the start of the file and a reader can render page 1 without reading the rest.
2. Page count, page order, page size, and visible content must match the input.
3. Text selectability, annotations, bookmarks, and form fields are preserved.
4. The output file size must not grow by more than a small margin over the input; the exact margin is undetermined (see §15, item U-5).
5. The input file is never modified in place.

**Edge / error cases:**
- Input is already linearized: deliver a copy and report it is already linearized.
- Input is a single-page PDF: linearization changes nothing structural; deliver a copy and report that.
- Input is encrypted: the run fails with no output unless the password is supplied first.
- Corrupt or non-PDF input: no output file; report the file could not be read.

**Black-box test vectors:**
1. A 20-page PDF served over a simulated slow connection: run, then open the output in a reader that supports progressive loading. Assert page 1 renders before the full file has arrived, and the full document has 20 pages identical to the input.
2. A 3-page PDF: run. Assert the output opens, has 3 pages, and renders identically to the input.

---

## T-CMP-10 — Rasterize PDF

**Phase:** Phase 2/3

**Purpose:** Turn every page of a PDF into a flat image, so text can no longer be selected or copied and the pages render exactly the same on any reader.

**Inputs:** One PDF file.

**Outputs:** One PDF file with the same page count, page order, and page dimensions; each page is a single image and no selectable text remains.

**Options and defaults:**
- Render resolution (dots per inch): 150 / 200 / 300. Default: 200. (Whether the default is 150 or 300 is undetermined — see §15, item U-6.)
- Output image format inside the PDF: JPEG for photographic pages, lossless for pages with sharp lines — the selection rule is an implementation detail; the visible result must match the input at the chosen resolution.
- Keep document metadata: on by default.

**Behavior rules:**
1. Every page is rendered to an image at the chosen resolution and the image replaces the page content.
2. No text layer, annotation, form field, or embedded font survives in the output; only the page images and the document metadata remain.
3. Page count, page order, page size, and orientation must match the input.
4. Bookmarks are preserved if the implementation supports them; otherwise they are dropped and the drop is reported (undetermined — see §15, item U-6).
5. The output is a new file; the input is never modified in place.

**Edge / error cases:**
- Input is already image-only: the run still re-renders every page at the chosen resolution; the output remains image-only.
- Input has annotations or form fields: they are rendered into the page image if visible, and their interactive behavior is gone; the result panel states that annotations and form fields were flattened into images.
- Input is encrypted: the run fails with no output unless the password is supplied first.
- Corrupt or non-PDF input: no output file; report the file could not be read.

**Black-box test vectors:**
1. A 3-page text PDF: run at 200 DPI. Assert the output has 3 pages with the same dimensions, renders identically, and no text can be selected on any page.
2. A 2-page PDF with a form field and a highlight annotation: run. Assert the output has 2 pages, the field and highlight are visible in the rendered image, and the form field is no longer fillable.

---

## T-CMP-11 — Deskew PDF

**Phase:** Phase 2

**Purpose:** Straighten pages that were scanned at a slight tilt, so text lines run horizontally and the document reads normally.

**Inputs:** One PDF file, normally a scanned document whose pages are tilted.

**Outputs:** One PDF file with the same page count and order; each tilted page is rotated back to upright. Page dimensions may change slightly to fit the straightened content (the exact handling is undetermined — see §15, item U-7).

**Options and defaults:**
- Detection mode: Automatic (detect the tilt of each page independently). Default: Automatic.
- Maximum correction angle: the allowed tilt range is undetermined — see §15, item U-7. Default: correct tilts up to the implementation's supported limit; pages tilted beyond it are left unchanged and reported.
- Deskew only pages that need it: on by default; pages already upright are left untouched.

**Behavior rules:**
1. The tilt of each page is measured independently; a page that is already upright is not rotated.
2. Correction rotates the page content by the measured angle; it must not rotate a page by 90 or 180 degrees (that is rotation, not deskew — see the Rotate tool).
3. The correction must preserve all page content; no text or image area may be cropped away by the straightening.
4. Text that was selectable in the input must remain selectable in the output.
5. Progress is reported per page; one page that cannot be measured must not abort the whole run — that page is left unchanged and reported.
6. Processing is done locally.

**Edge / error cases:**
- Input pages are already upright: output equals input (as a copy) and the report states no page needed correction.
- Input is a digitally created PDF with no tilt: same as above.
- A page is tilted beyond the supported angle: leave that page unchanged and report it.
- A page has too little content to measure a tilt (e.g. a blank page): leave it unchanged and report it.
- Corrupt or non-PDF input: no output file; report the file could not be read.

**Black-box test vectors:**
1. A 5-page scanned PDF with pages tilted by about 2–3 degrees: run. Assert the output has 5 pages, text lines in the rendered output run horizontally, and no content is cut off at the page edges.
2. A 3-page PDF that is already upright: run. Assert the output renders identically to the input and the report states no correction was needed.

---

## T-CMP-12 — Font to Outline

**Phase:** Phase 2/3

**Purpose:** Convert all text in a PDF into vector outlines, so the document renders identically on any machine even if the fonts are not installed there.

**Inputs:** One PDF file.

**Outputs:** One PDF file with the same page count, page order, page dimensions, and visible appearance; no embedded or referenced fonts remain, because every glyph is now a vector shape.

**Options and defaults:**
- No user-facing options in this spec. (Whether subsetted or unusual fonts are handled, and whether the output keeps a text layer, is undetermined — see §15, item U-8.)

**Behavior rules:**
1. Every glyph on every page is converted to a vector outline that renders the same shape at the same position and size.
2. No font data (embedded or referenced) remains in the output.
3. Text is no longer selectable or searchable in the output; the result panel states this plainly.
4. Page count, page order, page size, and orientation must match the input.
5. Annotations, form fields, and images are preserved in appearance; interactive form fields lose their editability if their text is outlined (the result panel states this when it happens).
6. The input file is never modified in place.

**Edge / error cases:**
- Input contains no text (image-only PDF): output is a copy and the report states there was no text to convert.
- Input uses a font whose outlines cannot be obtained: the run fails with no output, and the report names the font.
- Input is encrypted: the run fails with no output unless the password is supplied first.
- Corrupt or non-PDF input: no output file; report the file could not be read.

**Black-box test vectors:**
1. A 2-page PDF using two common fonts: run. Assert the output has 2 pages, renders identically, contains no embedded fonts, and no text can be selected.
2. A 1-page image-only PDF: run. Assert the output renders identically and the report states there was no text to convert.

---

## T-CMP-13 — Repair PDF

**Phase:** Phase 3 / DEFERRED

**Purpose:** Recover as much readable content as possible from a damaged PDF file.

**Status (honest):** The research report §7 states there is no Rust qpdf binding and lists qpdf-style repair among the things Rust cannot yet do well. There is therefore no confirmed Rust implementation path for this tool in the current stack. This tool is specified here as a functional target for Phase 3, and is **deferred** until a feasibility spike finds a working approach. It must not be advertised as available before that spike succeeds.

**Inputs:** One damaged or partially readable PDF file.

**Outputs:** One PDF file containing the pages and content that could be recovered, in the original page order; or no output file if nothing could be recovered.

**Options and defaults:**
- Recovery mode: Recover what is possible (default; the only mode in this spec). No option to rebuild the file structure aggressively is specified.
- (Whether the tool offers a choice between "recover readable pages only" and "attempt full reconstruction" is undetermined — see §15, item U-9.)

**Behavior rules:**
1. The tool reads the input leniently, skipping damaged sections instead of failing on the first error.
2. Every page that can be read completely is copied into the output unchanged and in order.
3. A page that is only partly readable is included with whatever content could be recovered, if any; a page with no recoverable content is omitted.
4. The result panel reports how many pages were recovered out of how many the file claimed to have, and which pages (by number) were lost or partial.
5. The tool must never claim a successful repair when the output is still unreadable; the output is verified to open before it is delivered.
6. The input file is never modified in place.

**Edge / error cases:**
- Input is only slightly damaged (e.g. a broken cross-reference table): all pages are recovered and the report states the file was repaired.
- Input is truncated mid-file: pages before the truncation point are recovered; later pages are reported as lost.
- Input has no recoverable pages at all: no output file is produced, and the report states that nothing could be recovered.
- Input is not a PDF at all (e.g. a renamed image): no output file; report the file is not a PDF.
- Input is password-protected and damaged: the run fails with no output unless the password is supplied first.

**Black-box test vectors:**
1. A 10-page PDF with its cross-reference table deliberately damaged: run. Assert the output opens, has 10 pages, and renders identically to the undamaged original.
2. A 10-page PDF truncated after page 6: run. Assert the output opens, has 6 pages identical to the first 6 pages of the original, and the report states pages 7–10 were lost.
3. A file of random bytes with a `.pdf` extension: run. Assert no output file is produced and the report states nothing could be recovered.

---

## 14. Cross-cutting rules for this group

1. **Tool-page pattern:** each tool in this group follows the standard per-tool page pattern (header with tool name and one-line description, file input step, options panel with defaults, verb-labelled primary button, result panel with Open / Show in folder / Save as, and contextual "Continue with" suggestions). Page chrome itself is specified in `ui-spec.md` and is not re-specified here.
2. **Local processing:** all 13 tools process files locally on the user's computer; no file content leaves the machine.
3. **Never modify the input:** every tool writes a new output file and leaves the input file untouched.
4. **Result reporting:** every tool reports input size, output size, and page count in its result panel. Tools that drop, flatten, or alter content (rasterize, font-to-outline, PDF/A media removal, repair) must state what changed.
5. **Batch:** whether these tools accept multiple input files at once is undetermined (see §15, item U-10); the spec above describes single-file behavior.

## 15. UNDETERMINED

Behaviors that could not be determined from the allowed inputs (`inventory.md` and `RESEARCH-OPTION-1-CLEANROOM.md` §1.1, §2, §7, §8). None of these were invented; each needs a decision before implementation.

- **U-1 — Compress for Email target size (T-CMP-07):** the allowed inputs name the tool as an "email-size variant" but give no target size in kilobytes. Common email attachment limits (e.g. 10 MB, 20 MB, 25 MB) are not stated anywhere in the inputs. Needs a decision: fix a target (in KB) or make it user-configurable.
- **U-2 — Password-protected inputs:** the inputs do not say whether the compress tools accept encrypted PDFs, or whether the user must unlock the file first. This spec assumes unlock-first; the unlock flow itself belongs to the Sign & Security group and is not specified here.
- **U-3 — PDF/A conformance level (T-CMP-08):** the inputs name "PDF/A" and point to krilla "where feasible" (§8.2) but do not say which PDF/A part or conformance level (1/2/3, a/b/u) the tool must produce, nor what krilla can actually verify. Needs a feasibility check against krilla's capabilities.
- **U-4 — Linearize implementation path (T-CMP-09):** research §7 states there is no Rust qpdf binding and lists qpdf-style linearization/repair as a Rust gap; the reference implementation used qpdf.wasm plus a commercial library. No Rust path is confirmed. Needs a Phase 0/Phase 2 spike: pure-Rust linearization via lopdf, or another engine.
- **U-5 — Linearize options and size margin (T-CMP-09):** the inputs do not say whether linearization is combined with compression, nor how much the file may grow. Both need a decision.
- **U-6 — Rasterize defaults and bookmarks (T-CMP-10):** the inputs do not state a default render resolution, nor whether bookmarks survive rasterization. Both need a decision.
- **U-7 — Deskew limits and page-size handling (T-CMP-11):** the inputs do not state the maximum correctable tilt angle, the detection method, or whether straightened pages keep their original dimensions (with margins added) or change size. All three need decisions.
- **U-8 — Font-to-outline scope (T-CMP-12):** the inputs do not say how subsetted fonts, CID-keyed fonts, or fonts without extractable outlines are handled, nor whether any text layer is kept. Needs a feasibility spike.
- **U-9 — Repair scope and modes (T-CMP-13):** beyond "recover data from a damaged PDF", the inputs give no detail on what damage classes must be handled or whether multiple recovery modes exist. Needs a feasibility spike first (see the deferred status of T-CMP-13); modes can only be specified after a working approach exists.
- **U-10 — Batch input:** the inputs do not say whether any tool in this group accepts multiple files in one run. Single-file behavior is specified; batch behavior is not.
- **U-11 — Standard tool-page pattern (`ui-spec.md`):** the task refers to a standard tool-page pattern in `ui-spec.md`, but no such file exists in `~/workspace/pdf-all-in-one-rust/spec/` at the time of writing (only `inventory.md` is present). This spec therefore follows the per-tool structure named in the task (ID, purpose, inputs, outputs, options/defaults, behavior rules, edge/error cases, test vectors) and the per-tool page pattern described in the research report §3.2. The file should be re-checked against `ui-spec.md` once that file is written.
- **U-12 — Numeric quality/resolution values:** the inputs give no numeric image-quality values for the High/Medium/Low levels in T-CMP-01, and no evidence for which resolutions users expect. The levels are specified as an ordered scale only; exact numbers are left as implementation detail.
