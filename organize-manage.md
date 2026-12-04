PDF All in One 247 Functional Spec v1.0 — 2026-12-04 — Apache-2.0 (spec text)

# Organize & Manage — Functional Spec (T-ORG-01 … T-ORG-28)

## 0. Scope and conventions

This document specifies the 28 tools of the Organize & Manage group, as listed in
`spec/inventory.md` §2. It is a functional spec only: it states what each tool does,
what it accepts, what it produces, which options it offers and with which defaults,
and how it behaves in normal and edge cases. It contains no implementation code,
no library names, and no copied wording from any existing application.

### 0.1 Sources

- Tool list, IDs, and one-line purposes: `spec/inventory.md` §2 (28 tools).
- Category placement and market context: `RESEARCH-OPTION-1-CLEANROOM.md` §1.1, §2.
- Auto-Rotate design (corrected mapping): `RESEARCH-OPTION-1-CLEANROOM.md` §1.4.
- Phasing: `RESEARCH-OPTION-1-CLEANROOM.md` §8.1 (MVP) and §8.2 (Phase 2).
- Per-tool page pattern: `RESEARCH-OPTION-1-CLEANROOM.md` §3.2.

### 0.2 Tool-page pattern (shared; not repeated per tool)

Every tool page follows the same layout, specified in full by the UI spec. In brief:
the page shows the tool name, a one-line description, a way to mark the tool as a
favourite, and a file step (drop zone plus a file list showing name, page count, and
size, with remove and reorder controls) beside an options panel that holds only
options which change the output, all with working defaults; further options sit
behind a "show more" control. The run action is a single verb-labelled button,
disabled with an explanatory reason until the minimum input is met. After a run,
a result panel appears in place with the outcome, actions to open the output, show
it in its folder, or save it elsewhere, and contextual suggestions for follow-on
tools that can reuse the output without re-uploading. Nothing in this document
re-specifies that shared chrome; each tool section below specifies only
tool-specific behaviour.

### 0.3 Shared rules (apply to every tool in this group unless a tool says otherwise)

1. Processing is local: input files are read from the user's computer and the
   output is written to the user's computer. No file is uploaded anywhere.
2. A tool accepts one or more PDF files unless its Inputs section says otherwise.
   A file that is not a PDF, or that cannot be parsed as a PDF, is rejected before
   any processing starts, with an error that names the file.
3. A password-protected PDF cannot be processed until the user supplies the
   password that opens it. The tool asks once per file; a wrong password is an
   error for that file only and does not discard the other files already added.
4. Page selection, wherever a tool accepts it, uses the same notation: individual
   page numbers and inclusive ranges separated by commas (for example, pages
   1–3 and 5). Page numbers are 1-based as shown to the user. A selection that
   names a page beyond the end of the document, or an empty selection, is an
   error and the run does not start.
5. The default output file name is the input file name with a short suffix that
   names the operation, in the same folder as the first input file, unless the
   user picks a different name or folder. The exact suffix wording is a UI
   decision, not a functional one; the requirement is only that the default name
   does not overwrite any input file.
6. If the output would overwrite an existing file, the tool asks the user whether
   to replace it or to pick another name; it never overwrites silently.
7. A run that fails part-way leaves no partial output file behind. A run that
   succeeds reports the output file name, its page count, and its size.
8. Page thumbnails, where shown, reflect the pages as they will appear after the
   operation, including any rotation the operation applies.
9. Operations that only rearrange, copy, or delete whole pages preserve the
   content of the pages they keep. Whether bookmarks, links, annotations, form
   fields, and embedded files survive a given operation is stated per tool;
   where it is not determinable from the allowed inputs it is listed in §29
   (Undetermined).
10. A tool that processes many pages reports progress as it goes (at least once
    per page for long jobs) and can be cancelled; cancelling stops the job and
    discards any partial output.

### 0.4 Phase labels used in this document

- **Phase 1 (MVP)** — the tools named in §8.1 of the research report: Merge, Split,
  Rotate (including Auto-Rotate), and Organize Pages (reorder, delete, extract,
  insert blank page).
- **Phase 2** — the tools named in §8.2: N-Up, Booklet, Page Numbers (among others
  outside this group).
- **Later** — every other tool in this group, unless §8 says otherwise. "Later"
  means specified here so the design is complete, but not scheduled for Phase 1
  or Phase 2.

### 0.5 How to read a tool section

Each tool section has the same shape: Phase; Purpose; Inputs; Outputs; Options
(with defaults); Behavior (numbered rules); Edge / error cases; Black-box test
vectors (at least two per tool). A test vector names an input, an action, and the
expected observable output; it is written so a tester with no knowledge of the
implementation can run it.

---

## T-ORG-01 — Merge PDF

**Phase:** Phase 1 (MVP — §8.1 tool #1).

**Purpose:** Join two or more PDF files into a single PDF, in an order the user
chooses, so that a set of separate documents becomes one document that reads
from the first page of the first file to the last page of the last file.

**Inputs:** Two or more PDF files. Each file may have any number of pages (at
least one). The same file may be added more than once; each occurrence is treated
as a separate copy.

**Outputs:** One PDF file containing all pages of all input files, in the order
the files appear in the file list. The output page count equals the sum of the
input page counts.

**Options (defaults):**

| Option | Values | Default |
|---|---|---|
| File order | The list order, changeable by drag or by move-up / move-down controls | Order in which files were added |
| Page range per file | All pages, or a page selection for that file | All pages |
| Output file name | User-chosen | Derived from the first input file name (see §0.3 rule 5) |

**Behavior:**

1. Pages are concatenated in file-list order; within a file, in the file's own
   page order, restricted to the file's chosen page range if one was set.
2. Each input page keeps its original page size, orientation, and rotation in
   the output. The tool does not resize or rotate pages.
3. The output document's page count is the sum of the selected page counts of
   the inputs.
4. If the same file is added twice, its pages appear twice, once per occurrence,
   in the positions of the two occurrences.
5. The tool does not require the input files to have the same page size,
   orientation, or producer; mixed sizes are merged as-is.
6. Document-level information (title, author) of the output is undetermined;
   see §29 item U-01.

**Edge / error cases:**

- Fewer than two files: the run action stays disabled with a reason.
- A file with zero pages (if such a file can be opened at all): treated as an
  error for that file; the run does not start until it is removed.
- A password-protected file without a supplied password: see §0.3 rule 3.
- A corrupt file: rejected before processing, naming the file.
- An output that would exceed available disk space: the run fails with an
  out-of-space error and no partial output is left behind.

**Black-box test vectors:**

1. Merge a 3-page PDF and a 2-page PDF (in that order). Expect a 5-page output;
   pages 1–3 match the first file's pages in order, pages 4–5 match the
   second file's pages in order.
2. Merge three files, then reorder the list so the third file is first, and run.
   Expect the output to begin with the pages of the file moved to the top.
3. Merge a portrait A4 file with a landscape letter file. Expect the output to
   keep each page's original size and orientation (first pages portrait A4,
   later pages landscape letter).
4. Add the same 1-page file twice and merge. Expect a 2-page output with the
   page appearing twice.

---

## T-ORG-02 — Split PDF

**Phase:** Phase 1 (MVP — §8.1 tool #2).

**Purpose:** Cut pages out of one PDF into new, smaller PDF files, so the user can
keep only a part of a document or break a long document into pieces.

**Inputs:** One PDF file. A split definition, chosen by the user (see Options).

**Outputs:** One or more PDF files, as determined by the split definition. The
union of the output pages is the selected pages of the input, each output page
appearing exactly once across the outputs, in input order.

**Options (defaults):**

| Option | Values | Default |
|---|---|---|
| Split mode | By page ranges; every N pages; every page separately; by a fixed page count per file | By page ranges |
| Page ranges (range mode) | One or more page selections; each selection becomes one output file | A single range covering all pages |
| Pages per file (fixed-count mode) | A positive whole number N | 1 |
| Output naming | A base name; each output file gets a part number appended | Derived from the input file name with part numbers |

**Behavior:**

1. In range mode, each range produces exactly one output file containing exactly
   the pages of that range, in input order.
2. In fixed-count mode, the input is cut into consecutive chunks of N pages; the
   last chunk holds the remainder (fewer than N pages if the total is not a
   multiple of N).
3. In every-page mode, each page becomes its own one-page output file.
4. Ranges may not overlap; overlapping ranges are an error before the run starts.
5. Ranges are processed in the order the user listed them, and output files are
   named in that same order, so the part numbers follow the user's listing, not
   the page order.
6. A page that appears in no range appears in no output file. The tool does not
   warn about unselected pages; the selection is the definition of the result.
7. Each output page keeps its original size, orientation, and rotation.

**Edge / error cases:**

- No ranges defined, or a range that selects no pages: the run action stays
  disabled with a reason.
- A range naming a page beyond the end of the document: an error; the run does
  not start.
- Overlapping ranges: an error naming the two overlapping ranges.
- N ≤ 0 in fixed-count mode: not accepted; the field only accepts positive whole
  numbers.
- A password-protected or corrupt input: see §0.3 rules 2–3.

**Black-box test vectors:**

1. Split a 10-page PDF by ranges 1–3 and 7–10. Expect two output files: one with
   3 pages, one with 4 pages; pages 4–6 appear in neither output.
2. Split a 10-page PDF into chunks of 4 pages. Expect three files with 4, 4, and
   2 pages.
3. Split a 5-page PDF into one file per page. Expect five one-page files.
4. Enter overlapping ranges 1–5 and 4–8 for a 10-page PDF. Expect an error
   before any output is written.

---

## T-ORG-03 — PDF Multi Tool

**Phase:** Phase 1 (MVP — the combined Organize Pages screen of §8.1 tool #5;
this tool is the single-screen form of the reorder / delete / extract / rotate /
duplicate operations).

**Purpose:** Let the user do several page operations — merge, split, reorder,
rotate, delete, duplicate, and extract — on one screen, over one or more PDFs,
without opening a separate tool for each operation, and then produce the result
in a single run.

**Inputs:** One or more PDF files. A sequence of page operations applied to the
working page list (see Behavior). The working page list initially holds every
page of every input file, in file order.

**Outputs:** One PDF file built from the final working page list, in its final
order. Alternatively, if the user chooses extract mode for part of the work, the
extracted pages go to separate output files as in T-ORG-05; the main output is
still the final working list.

**Options (defaults):**

| Option | Values | Default |
|---|---|---|
| Working-list operations | Reorder (drag / move), delete, duplicate, rotate 90° steps, extract, insert blank page, add more files | None applied |
| Page selection | Any subset of the working list, for the operation being applied | No selection |
| Output file name | User-chosen | Derived from the first input file name |

**Behavior:**

1. All operations act on the working page list, and the user sees the list (as
   thumbnails) after every operation, so the result of each step is visible
   before the next step.
2. Reorder moves the selected pages to a new position in the list; unselected
   pages keep their relative order.
3. Delete removes the selected pages from the working list. The operation can be
   undone until the run is started (see rule 8).
4. Duplicate inserts a copy of each selected page immediately after the original
   page (copies keep the original's order among themselves).
5. Rotate turns the selected pages by 90° clockwise, 90° counter-clockwise, or
   180°, as a previewed change to the working list; the rotation is applied to
   the output at run time. Repeated rotation accumulates in quarter-turn steps.
6. Extract marks selected pages for a separate output file; extracted pages are
   removed from the main working list unless the user chooses to keep a copy.
   The default is to remove them from the main list.
7. Adding more files appends their pages to the end of the working list.
8. Every operation can be undone, step by step, in reverse order, until the run
   starts. After the run starts, undo is no longer available.
9. The run produces exactly the pages of the final working list, in final order,
   each with its final rotation. No operation is applied twice.
10. If the user removes every page from the working list, the run action is
    disabled with a reason.

**Edge / error cases:**

- Starting with zero files: the working list is empty and the run action is
  disabled.
- Deleting all pages, then trying to run: disabled (rule 10).
- A corrupt or password-protected file added mid-session: rejected as in §0.3;
  the working list is unchanged.
- Cancelling the run: no output file is left behind.

**Black-box test vectors:**

1. Load a 4-page PDF, delete page 2, move page 4 to position 2, rotate page 1
   by 90° clockwise, and run. Expect a 3-page output: original pages 1
   (rotated), 4, 3 in that order.
2. Load two 2-page PDFs, duplicate page 1 of the first file, and run. Expect a
   5-page output with the duplicated page appearing twice in a row.
3. Load a 3-page PDF, extract page 2, and run. Expect a 2-page main output
   (original pages 1 and 3) plus a separate 1-page extracted file.
4. Load a 3-page PDF, delete page 1, undo, and run. Expect a 3-page output
   identical in page order to the input.

---

## T-ORG-04 — Duplicate & Organize

**Phase:** Phase 1 (MVP — the reorder / duplicate / delete part of §8.1 tool #5).

**Purpose:** Let the user copy, reorder, and delete pages of a single PDF in one
view, so the page sequence can be rearranged and repeated pages added without
using several separate tools.

**Inputs:** One PDF file.

**Outputs:** One PDF file with the pages in the final order, including any
duplicated pages and excluding any deleted pages.

**Options (defaults):**

| Option | Values | Default |
|---|---|---|
| Reorder | Drag pages, or move selected pages up / down / to start / to end | Original order |
| Duplicate | Duplicate the selected pages (copy placed immediately after each original) | None |
| Delete | Delete the selected pages | None |
| Output file name | User-chosen | Derived from the input file name |

**Behavior:**

1. The page list shows one entry per page, in current order, with a thumbnail.
2. Reordering changes only the sequence; it does not change any page's content,
   size, or rotation.
3. Duplicating a page inserts an exact copy immediately after the original. If
   several pages are duplicated at once, the copies appear in the same order as
   the originals, each directly after its original.
4. Deleting a page removes it from the output. Deleting is reversible until the
   run starts (undo, step by step).
5. The user may combine the operations in any order (for example, duplicate a
   page and then move the copy elsewhere); the final list is what is produced.
6. If every page is deleted, the run action is disabled with a reason.
7. The output page count equals the input page count, plus duplicated pages,
   minus deleted pages.

**Edge / error cases:**

- Deleting all pages: run disabled (rule 6).
- Duplicating a page and then deleting the original: the copy remains; the
  output contains one copy of that page.
- A password-protected or corrupt input: see §0.3 rules 2–3.

**Black-box test vectors:**

1. Load a 5-page PDF, move page 5 to the front, delete page 2, and run. Expect
   a 4-page output in the order: original 5, 1, 3, 4.
2. Load a 2-page PDF and duplicate both pages. Expect a 4-page output:
   original 1, copy of 1, original 2, copy of 2.
3. Load a 3-page PDF, duplicate page 2, then delete the original page 2. Expect
   a 3-page output: original 1, copy of 2, original 3.

---

## T-ORG-05 — Extract Pages

**Phase:** Phase 1 (MVP — the extract part of §8.1 tool #5).

**Purpose:** Save selected pages of a PDF as new, separate files, so the user can
pull out the pages they need without keeping the rest.

**Inputs:** One PDF file and a page selection (one or more pages).

**Outputs:** Either one PDF per selected page, or one PDF containing all selected
pages together (see Options). The source file is not modified.

**Options (defaults):**

| Option | Values | Default |
|---|---|---|
| Output mode | One file per page; or one file with all selected pages | One file with all selected pages |
| Page selection | Any pages, in any combination of individual pages and ranges | No selection (run disabled until pages are chosen) |
| Output naming | Base name plus part numbers when one file per page | Derived from the input file name |

**Behavior:**

1. In "one file with all selected pages" mode, the output holds exactly the
   selected pages, in input-document order (not in the order the user clicked
   them).
2. In "one file per page" mode, each selected page becomes its own one-page
   file, named in input-document order.
3. Extracted pages keep their original size, orientation, and rotation.
4. The source file is never modified by this tool.
5. Selecting a page more than once (for example, by overlapping ranges) selects
   it once; the output never contains the same source page twice from a single
   selection.

**Edge / error cases:**

- No pages selected: the run action stays disabled with a reason.
- A selection naming a page beyond the end of the document: an error; the run
  does not start.
- A password-protected or corrupt input: see §0.3 rules 2–3.

**Black-box test vectors:**

1. Extract pages 2 and 4 from a 5-page PDF in "one file" mode. Expect one
   2-page output containing original pages 2 and 4, in that order.
2. Extract pages 1–3 from a 5-page PDF in "one file per page" mode. Expect
   three one-page files.
3. Select pages 3, 1, 3 (overlapping entries) from a 4-page PDF. Expect the
   output to contain pages 1 and 3 once each, with no duplicate.

---

## T-ORG-06 — Delete Pages

**Phase:** Phase 1 (MVP — the delete part of §8.1 tool #5).

**Purpose:** Remove chosen pages from a PDF and save the rest as a new file, so
the user can drop unwanted pages (blank pages, drafts, duplicates) without
rebuilding the document.

**Inputs:** One PDF file and a page selection of the pages to remove.

**Outputs:** One PDF file containing all input pages except the selected ones,
in their original order. The source file is not modified.

**Options (defaults):**

| Option | Values | Default |
|---|---|---|
| Pages to delete | Any pages, individually or as ranges | No selection (run disabled until pages are chosen) |
| Output file name | User-chosen | Derived from the input file name |

**Behavior:**

1. The output holds every page that was not selected, in original order.
2. Page numbers shown in the selection refer to the input document, not to the
   output.
3. Deleting pages does not renumber or otherwise change the remaining pages'
   content, size, or rotation.
4. Whether bookmarks that pointed at deleted pages are removed, retargeted, or
   kept is undetermined; see §29 item U-02.

**Edge / error cases:**

- No pages selected: the run action stays disabled with a reason.
- Selecting all pages: the run action stays disabled, because the result would
  be a document with no pages.
- A selection naming a page beyond the end of the document: an error.
- A password-protected or corrupt input: see §0.3 rules 2–3.

**Black-box test vectors:**

1. Delete pages 2–3 from a 5-page PDF. Expect a 3-page output: original pages
   1, 4, 5 in that order.
2. Delete page 1 from a 1-page PDF. Expect the run action to stay disabled.
3. Delete pages 1 and 5 from a 5-page PDF. Expect a 3-page output: original
   pages 2, 3, 4.

---

## T-ORG-07 — Add Blank Page

**Phase:** Phase 1 (MVP — the insert-blank part of §8.1 tool #5).

**Purpose:** Insert one or more empty pages at chosen positions in a PDF, so the
user can add separators, note pages, or placeholders for content to be added
later.

**Inputs:** One PDF file, one or more insertion positions, and a page size for
each inserted page (or one size for all).

**Outputs:** One PDF file: the input pages in original order, with blank pages
inserted at the chosen positions.

**Options (defaults):**

| Option | Values | Default |
|---|---|---|
| Insertion position | Before a chosen page; after a chosen page; at the start; at the end | After the last page |
| Number of blank pages per insertion | A positive whole number | 1 |
| Blank page size | Same size as the neighbouring page; or a named standard size (A4, Letter, and others offered by the app) | Same size as the neighbouring page (for start/end insertions: same size as the first / last page) |
| Output file name | User-chosen | Derived from the input file name |

**Behavior:**

1. An inserted page is entirely empty: no text, no image, no annotation, and no
   background colour.
2. Insertion positions refer to the input document's pages. If several
   insertions are defined, they are applied in input order so that each
   insertion lands at the position the user intended relative to the original
   pages.
3. "Same size as the neighbouring page" means the inserted page has the same
   width, height, and orientation as the page it sits next to (the page before
   it, or the first page when inserting at the start).
4. The output page count equals the input page count plus the number of blank
   pages inserted.

**Edge / error cases:**

- An insertion position beyond the end of the document (other than "at the
  end"): an error.
- A count of zero or a non-whole number: not accepted.
- A password-protected or corrupt input: see §0.3 rules 2–3.

**Black-box test vectors:**

1. Insert 1 blank page after page 2 of a 3-page PDF. Expect a 4-page output:
   original 1, 2, blank, 3; the blank page has the same size as page 2.
2. Insert 2 blank pages at the start of a 2-page PDF. Expect a 4-page output
   whose first two pages are blank.
3. Insert 1 blank page at the end of a 1-page A4 PDF with size set to Letter.
   Expect a 2-page output whose second page is Letter-sized and blank.

---

## T-ORG-08 — Reverse Pages

**Phase:** Later.

**Purpose:** Flip the order of all pages in a PDF, so the last page becomes the
first and the first becomes the last — for example to correct a document that
was assembled backwards.

**Inputs:** One PDF file.

**Outputs:** One PDF file with the same pages in exactly reversed order. The page
count is unchanged.

**Options (defaults):**

| Option | Values | Default |
|---|---|---|
| Output file name | User-chosen | Derived from the input file name |

**Behavior:**

1. The output page at position i holds the input page at position (N − i + 1),
   where N is the total page count.
2. Reversing changes only the order; it does not change any page's content,
   size, orientation, or rotation.
3. Reversing twice returns the original order (the operation is its own inverse).

**Edge / error cases:**

- A 1-page PDF: the operation is allowed and produces a 1-page output identical
  in content to the input.
- A password-protected or corrupt input: see §0.3 rules 2–3.

**Black-box test vectors:**

1. Reverse a 4-page PDF. Expect a 4-page output in the order: original 4, 3,
   2, 1.
2. Reverse the output of vector 1. Expect the page order to match the original
   document.
3. Reverse a 1-page PDF. Expect a 1-page output with the same content.

---

## T-ORG-09 — Rotate PDF (including 1-Click Auto-Rotate)

**Phase:** Phase 1 (MVP — §8.1 tool #4; Auto-Rotate is the product's rarest
feature: only 1 of 9 top apps surveyed in §2.2 offers orientation detection).

**Purpose:** Turn pages of a PDF in quarter-turn steps, either by an amount the
user chooses or automatically, by detecting each page's correct upright
orientation. The automatic mode exists for scanned or mis-rotated documents
whose pages are sideways or upside down.

**Inputs:** One or more PDF files. For manual mode: a rotation amount and a page
selection. For Auto-Rotate mode: the files only (detection is per page).

**Outputs:** One PDF file per input file (or one merged output if the user runs
the tool over several files as a batch — see rule 9), in which each processed
page carries the rotation the user chose or the rotation detection found. Page
content is not re-encoded: rotation is applied losslessly by setting the page's
`/Rotate` entry.

**Options (defaults):**

| Option | Values | Default |
|---|---|---|
| Mode | Manual; Auto-Rotate (1-click) | Manual |
| Manual rotation | 90° clockwise; 90° counter-clockwise; 180° | 90° clockwise |
| Page selection (manual mode) | All pages; a page selection; odd pages only; even pages only | All pages |
| Auto-Rotate scope | All pages of the file | All pages |

**Behavior — manual mode:**

1. The chosen rotation is applied to every selected page.
2. Rotation is stored as the page's `/Rotate` value (0, 90, 180, or 270). A
   manual rotation adds to the page's existing stored `/Rotate` value, modulo
   360. For example, rotating a page that already stores 90° by a further 90°
   clockwise stores 180°.
3. The page's content stream is not rewritten and no page is re-rendered; only
   the `/Rotate` entry changes.
4. Unselected pages are copied unchanged.

**Behavior — Auto-Rotate mode (first-class feature; corrected rules):**

5. Detection runs independently for each page, in this order; the first method
   that yields an answer wins for that page:
   a. **Text-angle vote.** The baseline angles of the page's text items are
      collected, each weighted by the length of its text, and snapped to the
      nearest cardinal angle (0, 90, 180, or 270). The angle with the greatest
      total weight is the dominant text angle θ.
   b. **Tesseract OSD** (orientation and script detection) on a rendered image
      of the page — used only for pages with no usable text (textless or scanned
      pages). It is not run on pages where the text-angle vote already answered.
   c. **Dimension heuristic.** A page's width-versus-height may be used as
      supporting evidence, but it never rotates a page on its own.
   d. **No answer.** If no method yields an orientation, the page is left
      unchanged.
6. **Corrected rotation rule (text-angle vote).** The needed final `/Rotate`
   value EQUALS the dominant text angle θ: θ = 0 → final 0; θ = 90 → final 90;
   θ = 180 → final 180; θ = 270 → final 270. (The earlier, wrong mapping of
   (360 − θ) must not be used.)
7. **Incremental application.** When a page already stores a `/Rotate` value,
   the change applied is delta = (θ − stored `/Rotate`) mod 360, so the final
   stored value equals θ.
8. **OSD rule.** Tesseract OSD measures the DISPLAYED orientation O (clockwise
   degrees from upright). The needed change is therefore
   delta = (360 − O) mod 360. The final stored `/Rotate` value is the old
   stored value plus this delta, modulo 360.
9. **The UI sets the rotation value; it does not add to manual tweaks.** In
   Auto-Rotate mode the tool computes the target final `/Rotate` value for each
   page and sets it. It does not accumulate on top of any manual rotation the
   user applied earlier in the same session unless that manual rotation is part
   of the page's stored value (rule 7 covers that case).
10. **Progress.** Progress is reported after every page is processed, showing
    how many pages are done out of the total.
11. **One bad page never aborts the job.** If detection or application fails for
    a page (for example, the page cannot be rendered for OSD), that page is left
    unchanged, the failure is recorded against that page, and processing
    continues with the next page.
12. **Per-page result.** After the run, the result lists one entry per page:
    `{ page, rotation, confidence, method }`, where `page` is the 1-based page
    number, `rotation` is the final `/Rotate` value (0, 90, 180, or 270),
    `confidence` is the detection confidence for that page, and `method` names
    which detection method produced the answer (`text-vote`, `osd`,
    `unchanged`, or `failed`). Pages left unchanged are listed with method
    `unchanged`.
13. **Lossless application.** Rotation is applied by setting the `/Rotate` entry
    on each page dictionary. Page content is not re-encoded and the document is
    not re-rendered.
14. **Required Phase 0 spike.** Tesseract OSD was never runtime-verified on real
    rotated scans in prior work. Verifying OSD end-to-end on real rotated
    scanned pages is a required Phase 0 spike before Auto-Rotate ships; the
    spec does not assume OSD works until that spike passes.

**Edge / error cases:**

- A page with no text and no renderable image for OSD: left unchanged, method
  `unchanged`.
- A page whose text vote is tied between two angles: the tie is broken by the
  method in §29 item U-03 (undetermined); the page is never rotated on a tie
  without a defined rule.
- A file with a stored `/Rotate` value that is not a multiple of 90: the tool
  reports it as an unsupported page and leaves that page unchanged in
  Auto-Rotate mode; manual mode adds the chosen quarter-turn to it modulo 360
  only if the implementation can represent the result — otherwise it is also
  left unchanged with a per-page note. See §29 item U-04.
- A password-protected or corrupt input: see §0.3 rules 2–3.

**Black-box test vectors:**

1. Manual: rotate all pages of a 3-page upright PDF by 90° clockwise. Expect
   every page to store `/Rotate` 90 and to display sideways; the file size and
   page count are unchanged.
2. Manual: take a page that already stores `/Rotate` 90 and rotate it a further
   90° clockwise. Expect the stored value to become 180.
3. Auto-Rotate: a 4-page PDF whose pages contain text rotated at 0°, 90°, 180°,
   and 270° (one page each). Expect final `/Rotate` values of 0, 90, 180, and
   270 respectively, with method `text-vote` for each page, and every page
   displaying upright afterwards.
4. Auto-Rotate: a scanned (textless) page that is displayed upside down.
   Expect the page to be corrected to upright with method `osd`, and the
   per-page result to list that page with its final rotation and method.
5. Auto-Rotate: a PDF in which one middle page is damaged so it cannot be
   rendered, while the other pages are rotated. Expect the job to complete, the
   good pages to be corrected, and the damaged page to be listed as `failed`
   and left unchanged.
6. Auto-Rotate: an already-upright text PDF. Expect every page to report
   rotation 0 with method `text-vote` and the output to display identically to
   the input.

---

## T-ORG-10 — Rotate by Custom Degrees

**Phase:** Later.

**Purpose:** Turn pages by any angle the user chooses, not just quarter turns —
for example to straighten a page that was scanned slightly crooked.

**Inputs:** One PDF file, a rotation angle in degrees, and a page selection.

**Outputs:** One PDF file in which each selected page is rotated by the chosen
angle. Unselected pages are unchanged.

**Options (defaults):**

| Option | Values | Default |
|---|---|---|
| Angle | Any angle from −180° to +180°, in whole degrees (positive = clockwise) | 0° (no change; the run action stays disabled at 0°) |
| Page selection | All pages; a page selection | All pages |
| Output file name | User-chosen | Derived from the input file name |

**Behavior:**

1. The chosen angle is applied to every selected page.
2. Unlike quarter-turn rotation, an arbitrary angle cannot be expressed by the
   page's `/Rotate` entry alone; the page is therefore transformed (its content
   is placed on a rotated coordinate system). The exact mechanism is an
   implementation decision; the observable requirement is that the page displays
   rotated by the chosen angle and that no content is clipped by the page
   boundary unless the page is enlarged to contain it — see §29 item U-05.
3. Rotating by a multiple of 90° through this tool gives the same visible result
   as the same rotation in T-ORG-09.
4. Repeated custom rotations accumulate: applying +10° and then +10° displays
   the page rotated by 20° from its original orientation.

**Edge / error cases:**

- Angle 0°: the run action stays disabled with a reason (there is nothing to do).
- A page that already has a non-zero `/Rotate` value: the custom rotation adds
  to the page's displayed orientation; the stored result is the combination.
- A password-protected or corrupt input: see §0.3 rules 2–3.

**Black-box test vectors:**

1. Rotate all pages of a 2-page PDF by +90°. Expect both pages to display
   rotated 90° clockwise, matching the result of T-ORG-09 with 90° clockwise.
2. Rotate page 1 of a 3-page PDF by +15°. Expect only page 1 to display tilted;
   pages 2 and 3 are unchanged.
3. Rotate a page by +10° twice in two runs. Expect the page to display rotated
   by 20° from the original.

---

## T-ORG-11 — Alternate & Mix

**Phase:** Later.

**Purpose:** Weave the pages of two or more PDFs together in turn, so that pages
from each source alternate in the output — for example to combine a set of
odd-page scans with a set of even-page scans, or to interleave two documents.

**Inputs:** Two or more PDF files, in a user-chosen order.

**Outputs:** One PDF file whose pages alternate between the source files in
round-robin order until every source is exhausted.

**Options (defaults):**

| Option | Values | Default |
|---|---|---|
| Source order | The file-list order | Order in which files were added |
| Interleave step | Take N pages from each source in turn (N = 1, 2, …) | 1 |
| What happens when a source runs out | Continue with the remaining sources; or stop | Continue with the remaining sources |
| Output file name | User-chosen | Derived from the first input file name |

**Behavior:**

1. The tool takes N pages from the first source, then N pages from the second,
   and so on, cycling back to the first source, until all sources are exhausted.
2. Within each source, pages are taken in the source's own order.
3. When a source is exhausted, the cycle continues over the sources that still
   have pages (default), so the tail of the output is the remaining pages of
   the longest source(s) in order.
4. The output page count equals the sum of the input page counts.
5. Each page keeps its original size, orientation, and rotation.

**Edge / error cases:**

- Fewer than two files: the run action stays disabled with a reason.
- N larger than a source's page count: that source contributes all its pages in
  its first turn and then drops out of the cycle.
- A password-protected or corrupt input: see §0.3 rules 2–3.

**Black-box test vectors:**

1. Mix a 3-page file A and a 3-page file B with step 1. Expect the output order
   A1, B1, A2, B2, A3, B3.
2. Mix a 4-page file A and a 2-page file B with step 1. Expect A1, B1, A2, B2,
   A3, A4.
3. Mix a 4-page file A and a 4-page file B with step 2. Expect A1, A2, B1, B2,
   A3, A4, B3, B4.

---

## T-ORG-12 — Duplex Collate

**Phase:** Later.

**Purpose:** Reorder the pages of a duplex (double-sided) scan back into reading
order. When a stack of double-sided sheets is scanned in two passes — all fronts
first, then all backs (often in reverse) — the resulting file has its pages out
of order; this tool restores the reading sequence.

**Inputs:** One PDF file containing the two scan passes, and the scan pattern the
user selects (see Options).

**Outputs:** One PDF file with the pages in reading order. The page count is
unchanged.

**Options (defaults):**

| Option | Values | Default |
|---|---|---|
| Scan pattern | Fronts then backs, backs in reverse; fronts then backs, backs in order; backs then fronts, fronts in reverse; backs then fronts, fronts in order | Fronts then backs, backs in reverse |
| Output file name | User-chosen | Derived from the input file name |

**Behavior:**

1. The tool splits the input pages into two halves: the first half is one pass,
   the second half is the other pass. (For an odd page count, which half holds
   the extra page is defined by the chosen pattern — see §29 item U-06.)
2. It then interleaves the two halves according to the chosen pattern, so that
   each front page is followed by its back page.
3. Pages keep their original content, size, orientation, and rotation; only
   their order changes.
4. The tool does not detect the pattern automatically; the user selects it.
   Whether automatic pattern detection is offered is undetermined (§29 U-06).

**Edge / error cases:**

- A 1-page PDF: the output is identical in order to the input.
- An odd page count: handled per the pattern definition (§29 U-06).
- A password-protected or corrupt input: see §0.3 rules 2–3.

**Black-box test vectors:**

1. Build a 6-page file whose pages are fronts 1, 3, 5 followed by backs 6, 4, 2
   (fronts-then-backs, backs reversed). Run with the default pattern. Expect
   the output order 1, 2, 3, 4, 5, 6.
2. Build a 4-page file whose pages are fronts 1, 3 followed by backs 2, 4
   (backs in order). Run with pattern "fronts then backs, backs in order".
   Expect the output order 1, 2, 3, 4.
3. Run vector 1's file with the wrong pattern (backs in order). Expect the
   output order 1, 6, 3, 4, 5, 2 — that is, the tool follows the chosen pattern
   exactly and does not second-guess it.

---

## T-ORG-13 — Divide Pages

**Phase:** Later.

**Purpose:** Cut each page of a PDF into two smaller pages, so that a page that
holds two logical pages side by side (for example a scanned book spread, or two
slides on one sheet) becomes two separate pages that read in order.

**Inputs:** One PDF file and a cut direction.

**Outputs:** One PDF file with twice as many pages as the input (one output page
per half of each input page), in reading order.

**Options (defaults):**

| Option | Values | Default |
|---|---|---|
| Cut direction | Vertical (left / right halves); horizontal (top / bottom halves) | Vertical |
| Output file name | User-chosen | Derived from the input file name |

**Behavior:**

1. Each input page is split into two halves along its middle (vertical cut: at
   half the page width; horizontal cut: at half the page height).
2. For a vertical cut, the left half becomes the earlier output page and the
   right half the later one. For a horizontal cut, the top half comes first and
   the bottom half second.
3. Each output page has half the width (vertical cut) or half the height
   (horizontal cut) of the input page; the other dimension is unchanged.
4. The content of each half is preserved as it appeared on the input page; the
   tool does not reflow text or rescale content.
5. The output page count is exactly twice the input page count.

**Edge / error cases:**

- A page whose content straddles the cut line (for example a word split across
  the middle) is cut as-is; the tool does not attempt to detect or avoid
  straddling content. Whether a warning is shown for such pages is undetermined
  (§29 U-07).
- A password-protected or corrupt input: see §0.3 rules 2–3.

**Black-box test vectors:**

1. Divide a 2-page PDF vertically. Expect a 4-page output; output pages 1–2
   are the left and right halves of input page 1, pages 3–4 the halves of input
   page 2.
2. Divide a 1-page PDF horizontally. Expect a 2-page output: the top half first,
   the bottom half second, each half the height of the original.
3. Divide a PDF whose pages are portrait A4 vertically. Expect each output page
   to be half the width of A4 and the same height.

---

## T-ORG-14 — N-Up PDF

**Phase:** Phase 2 (§8.2).

**Purpose:** Place several input pages onto each output page, in a grid, so the
document prints on fewer sheets — for example 2 or 4 pages per printed sheet.

**Inputs:** One PDF file and a grid layout (see Options).

**Outputs:** One PDF file with fewer pages than the input: each output page holds
up to N input pages arranged in a grid, in reading order.

**Options (defaults):**

| Option | Values | Default |
|---|---|---|
| Pages per sheet (N) | 2, 4, 6, 8, 9, 16 (grid chosen as rows × columns, e.g. 2×2 = 4) | 2 (1 row × 2 columns) |
| Page order on the sheet | Left-to-right, top-to-bottom; top-to-bottom, left-to-right | Left-to-right, top-to-bottom |
| Output page size | Same as input pages; or a named standard size | Same as input pages |
| Margins / spacing between pages on the sheet | None; or a spacing chosen by the user | None |
| Output file name | User-chosen | Derived from the input file name |

**Behavior:**

1. Input pages are placed onto output pages in input order, filling each grid
   in the chosen order, then moving to the next output page.
2. Each input page is scaled down (never up) to fit its grid cell, keeping its
   aspect ratio; empty space inside a cell is left blank.
3. If the last output page is not full, the remaining cells stay blank; no
   filler pages are added.
4. The output page count is the input page count divided by N, rounded up.
5. Input pages keep their relative order and their rotation; the grid does not
   rotate pages to fit.
6. Whether a page border is drawn around each cell is undetermined (§29 U-08).

**Edge / error cases:**

- An input with fewer pages than N: a single output page holding all of them.
- Mixed input page sizes: each page is scaled independently to its cell; the
  cells are equal-sized.
- A password-protected or corrupt input: see §0.3 rules 2–3.

**Black-box test vectors:**

1. Apply 4-up (2×2) to an 8-page PDF. Expect a 2-page output; output page 1
   holds input pages 1–4 in grid order, page 2 holds 5–8.
2. Apply 2-up to a 5-page PDF. Expect a 3-page output; the third page holds
   input page 5 in the first cell and a blank second cell.
3. Apply 4-up with order top-to-bottom, left-to-right to a 4-page PDF. Expect
   input page 2 to sit below page 1 (first column), not beside it.

---

## T-ORG-15 — PDF Booklet

**Phase:** Phase 2 (§8.2).

**Purpose:** Arrange the pages of a PDF so that, when printed double-sided and
folded in half, they form a booklet that reads in the correct order.

**Inputs:** One PDF file.

**Outputs:** One PDF file arranged in booklet imposition: each output page holds
two input pages side by side, ordered so that folding the printed stack gives
the input reading order.

**Options (defaults):**

| Option | Values | Default |
|---|---|---|
| Booklet size | The folded size follows from the input page size (two input pages per sheet side) | Derived from input pages |
| Output file name | User-chosen | Derived from the input file name |

**Behavior:**

1. The input pages are reordered into booklet order: for a document of N pages,
   the first output sheet side holds the last input page and the first input
   page; the next holds the second input page and the second-to-last; and so
   on, following the standard booklet imposition sequence.
2. Each output page holds exactly two input pages, side by side, each scaled to
   half the output page width.
3. If the input page count is not a multiple of 4, blank pages are appended to
   the input (at the end) until it is, before imposition, so the booklet folds
   correctly.
4. The output page count is the padded input page count divided by 2.
5. Input pages keep their content and rotation; only their position and order
   change.

**Edge / error cases:**

- An input of 1–3 pages: blank pages are added to reach 4, and the output is a
  2-page booklet.
- An input whose page count is already a multiple of 4: no blank pages are added.
- A password-protected or corrupt input: see §0.3 rules 2–3.

**Black-box test vectors:**

1. Make a booklet from an 8-page PDF. Expect a 4-page output; output page 1
   holds input pages 8 and 1; output page 2 holds 2 and 7; page 3 holds 6 and
   3; page 4 holds 4 and 5.
2. Make a booklet from a 6-page PDF. Expect 2 blank pages to be added (total 8)
   and a 4-page output; the last input pages in the imposition are blank.
3. Make a booklet from a 4-page PDF. Expect a 2-page output with no blank pages
   added.

---

## T-ORG-16 — Posterize PDF

**Phase:** Later.

**Purpose:** Split each large page of a PDF across several smaller pages, so a
poster or large diagram can be printed on ordinary paper and assembled from the
pieces.

**Inputs:** One PDF file, a target output page size, and a grid (rows × columns)
or, equivalently, the number of pieces per input page.

**Outputs:** One PDF file in which each input page becomes a grid of output pages
(one per tile), in reading order.

**Options (defaults):**

| Option | Values | Default |
|---|---|---|
| Tiles per input page | Rows × columns (e.g. 2×2 = 4 tiles) | 2×2 |
| Output page size | A named standard size (A4, Letter, and others offered by the app) | A4 |
| Overlap between tiles | An overlap distance, so neighbouring tiles share a strip for easier assembly | None |
| Output file name | User-chosen | Derived from the input file name |

**Behavior:**

1. Each input page is divided into a grid of equal tiles; each tile becomes one
   output page of the chosen size, showing the corresponding region of the
   input page at the scale implied by the tile size.
2. Tiles are emitted in reading order (left-to-right, top-to-bottom) for each
   input page, and input pages are processed in order.
3. The output page count is the input page count multiplied by the number of
   tiles per page.
4. Content is not reflowed or rescaled beyond the tiling itself; each tile shows
   its region at the same scale as the others.
5. If an overlap is set, neighbouring tiles share a strip of the input page of
   that width, so the same content appears on the edge of both tiles.

**Edge / error cases:**

- A 1×1 grid: the output is a copy of the input at the chosen output size
  (each input page becomes exactly one output page).
- An input page smaller than the chosen output page size: the tile still
  becomes one output page; the tool does not enlarge the content to fill it.
- A password-protected or corrupt input: see §0.3 rules 2–3.

**Black-box test vectors:**

1. Posterize a 1-page PDF into 2×2 tiles. Expect a 4-page output; the four
   pages together cover the whole input page, top-left, top-right, bottom-left,
   bottom-right in that order.
2. Posterize a 2-page PDF into 1×3 tiles. Expect a 6-page output.
3. Posterize a 1-page PDF with a 2×2 grid and an overlap set. Expect 4 pages in
   which the shared edge strip appears on both neighbouring tiles.

---

## T-ORG-17 — Combine to Single Page

**Phase:** Later.

**Purpose:** Stitch all pages of a PDF into one single long page, so the whole
document can be scrolled continuously or viewed as one continuous strip.

**Inputs:** One PDF file.

**Outputs:** One PDF file with exactly one page, holding all input pages stacked
vertically in input order.

**Options (defaults):**

| Option | Values | Default |
|---|---|---|
| Stack direction | Vertical (pages one below the other) | Vertical |
| Gap between pages | No gap; or a gap chosen by the user | No gap |
| Output file name | User-chosen | Derived from the input file name |

**Behavior:**

1. The output page's width equals the widest input page's width; its height
   equals the sum of the input pages' heights plus any gaps.
2. Input pages are placed in input order from the top of the output page down.
3. Each input page keeps its own width; narrower pages are placed against the
   left edge of the output page (whether centring is offered is undetermined —
   §29 U-09).
4. Content is not rescaled; each page appears at its original size.
5. The output has exactly one page regardless of the input page count.

**Edge / error cases:**

- A 1-page input: the output is a one-page file with the same content (and the
  same size, if no gap is set).
- Very long inputs: the output page may become extremely tall. Whether a maximum
  height is enforced, and what happens if it is exceeded, is undetermined
  (§29 U-10).
- A password-protected or corrupt input: see §0.3 rules 2–3.

**Black-box test vectors:**

1. Combine a 3-page A4 PDF. Expect a 1-page output whose height is three times
   the A4 height and whose width is the A4 width.
2. Combine a 2-page PDF with a gap set. Expect a 1-page output whose height is
   the sum of the two page heights plus the gap.
3. Combine a 1-page PDF. Expect a 1-page output with the same page size and
   content.

---

## T-ORG-18 — PDF Overlay

**Phase:** Later.

**Purpose:** Lay the pages of one PDF over the pages of another, so that a
background document (for example letterhead) and a foreground document (for
example the letter text) become a single combined document.

**Inputs:** Two PDF files: a base document and an overlay document. A pairing
rule (see Options).

**Outputs:** One PDF file with one page per base page (or per the pairing rule),
each holding the base page's content with the overlay page's content drawn on
top of it.

**Options (defaults):**

| Option | Values | Default |
|---|---|---|
| Pairing | One overlay page repeated on every base page; overlay pages in order, one per base page; a single overlay page on a chosen base page | One overlay page repeated on every base page |
| Overlay position | Centred on the base page; or at an offset chosen by the user | Centred |
| Output file name | User-chosen | Derived from the base file name |

**Behavior:**

1. In "repeat" pairing, the single overlay page is drawn on top of every base
   page.
2. In "in order" pairing, overlay page i is drawn on base page i. If the overlay
   has fewer pages than the base, the remaining base pages are copied without
   an overlay. If the overlay has more pages than the base, the extra overlay
   pages are ignored.
3. The overlay page is drawn on top of the base page's content; where both have
   content in the same place, the overlay content is what is visible.
4. The output page size is the base page's size. The overlay page is scaled to
   fit the base page if their sizes differ (keeping its aspect ratio); whether
   scaling or clipping is used is undetermined (§29 U-11).
5. The output page count equals the base document's page count.

**Edge / error cases:**

- A base document with zero pages: an error (there is nothing to overlay onto).
- An overlay document with zero pages: an error.
- Either input password-protected or corrupt: see §0.3 rules 2–3.

**Black-box test vectors:**

1. Overlay a 1-page letterhead onto a 3-page letter with "repeat" pairing.
   Expect a 3-page output, each page showing the letter text with the
   letterhead on top.
2. Overlay a 2-page document onto a 3-page base with "in order" pairing.
   Expect a 3-page output; the third page has no overlay.
3. Overlay a 1-page document onto a 1-page base of a different size. Expect a
   1-page output sized as the base page.

---

## T-ORG-19 — Add Attachments

**Phase:** Later.

**Purpose:** Embed one or more files inside a PDF as attachments, so that
supporting files travel with the document and can be opened later by a reader
that supports embedded files.

**Inputs:** One PDF file and one or more files of any type to attach.

**Outputs:** One PDF file: the input document unchanged in its pages, plus the
attached files embedded in it.

**Options (defaults):**

| Option | Values | Default |
|---|---|---|
| Files to attach | Any files, added from the file picker | None (run disabled until at least one file is added) |
| Attachment name shown in the PDF | The file's own name, or a name the user types | The file's own name |
| Output file name | User-chosen | Derived from the input file name |

**Behavior:**

1. Each attached file is embedded whole; its bytes are not altered.
2. The document's pages are not changed by adding attachments.
3. Attaching a file with the same name as an attachment already in the document
   is allowed; the document then holds two attachments with that name. Whether
   the tool warns about the duplicate name is undetermined (§29 U-12).
4. The attached files are listed in the result panel after the run, with their
   names and sizes.

**Edge / error cases:**

- No files to attach: the run action stays disabled with a reason.
- Attaching the input PDF to itself: rejected with an error (a file cannot be
  embedded inside itself).
- An attachment larger than available memory or disk: the run fails with an
  error and no partial output is left behind.
- A password-protected or corrupt input PDF: see §0.3 rules 2–3.

**Black-box test vectors:**

1. Attach a small text file to a 2-page PDF. Expect a 2-page output whose
   embedded-file list contains the text file with its original name and size.
2. Attach two files (a text file and an image) to a PDF. Expect the output to
   list both attachments.
3. Try to attach a PDF to itself. Expect an error and no output file.

---

## T-ORG-20 — Extract Attachments

**Phase:** Later.

**Purpose:** Save the files embedded inside a PDF out of it, so the user can get
the attached files back as ordinary files.

**Inputs:** One PDF file that contains one or more embedded files, and a choice
of which attachments to extract (all, or a selection).

**Outputs:** The extracted files, saved as individual files; and, by default, a
ZIP archive holding all of them (see Options).

**Options (defaults):**

| Option | Values | Default |
|---|---|---|
| Which attachments | All; or a selection from the list shown | All |
| Output form | Individual files in a folder; or a single ZIP archive | A single ZIP archive |
| Output location | User-chosen folder | The same folder as the input file |

**Behavior:**

1. Each extracted file's bytes are identical to the bytes that were embedded.
2. Each extracted file keeps the name it was stored with in the PDF.
3. If two attachments share a name, the second one is saved with a number added
   to its name so that no file is overwritten.
4. The ZIP archive, when chosen, holds exactly the selected attachments, with
   their stored names.
5. The input PDF is not modified.

**Edge / error cases:**

- A PDF with no embedded files: the tool reports that there is nothing to
  extract and the run action stays disabled.
- An attachment whose stored name is empty or unusable as a file name: the tool
  assigns a generated name and reports it.
- A password-protected or corrupt input: see §0.3 rules 2–3.

**Black-box test vectors:**

1. Extract attachments from a PDF that holds two attached files. Expect a ZIP
   containing both files with their original names and byte-identical contents.
2. Extract a single chosen attachment from a PDF holding three. Expect only
   that one file to be produced.
3. Run the tool on a PDF with no attachments. Expect a "nothing to extract"
   report and no output.

---

## T-ORG-21 — Edit Attachments

**Phase:** Later.

**Purpose:** Show the files embedded in a PDF and let the user remove the ones
they no longer want, so the document can be cleaned up without rebuilding it.

**Inputs:** One PDF file that contains embedded files, and a selection of
attachments to remove (possibly none — viewing only).

**Outputs:** One PDF file: the input document with the selected attachments
removed. The pages are unchanged.

**Options (defaults):**

| Option | Values | Default |
|---|---|---|
| Attachments to remove | Any of the listed attachments | None selected |
| Output file name | User-chosen | Derived from the input file name |

**Behavior:**

1. The tool lists every embedded file with its name and size before any change
   is made.
2. Removing an attachment deletes only that embedded file; the document's pages
   and all other attachments are unchanged.
3. If the user removes nothing and runs, the output is a copy of the input with
   the same attachments (the run is allowed but pointless; whether the tool
   warns is undetermined — §29 U-13).
4. Whether this tool can add or replace attachments, or only remove them, is
   undetermined (§29 U-14); adding is specified in T-ORG-19.

**Edge / error cases:**

- A PDF with no embedded files: the list is empty and the run action stays
  disabled.
- Removing all attachments: allowed; the output is a PDF with no embedded
  files.
- A password-protected or corrupt input: see §0.3 rules 2–3.

**Black-box test vectors:**

1. Remove one of two attachments from a PDF. Expect an output whose embedded
   list holds only the other attachment, with pages unchanged.
2. Remove all attachments from a PDF holding three. Expect an output with no
   embedded files and the same page count as the input.
3. Open a PDF with no attachments. Expect an empty list and a disabled run
   action.

---

## T-ORG-22 — PDF OCG (Layers)

**Phase:** Later.

**Purpose:** Show, hide, add, or delete the optional-content layers (layers) of
a PDF, so the user can control which layers are visible when the document is
viewed or printed.

**Inputs:** One PDF file that may contain layers, and a set of layer changes
(show, hide, add, delete) chosen by the user.

**Outputs:** One PDF file with the layer changes applied. The page count is
unchanged.

**Options (defaults):**

| Option | Values | Default |
|---|---|---|
| Layer visibility | Visible; hidden — per layer | Each layer keeps its current visibility |
| Add layer | Add a new empty layer with a name the user types | No layer added |
| Delete layer | Delete a chosen layer | No layer deleted |
| Output file name | User-chosen | Derived from the input file name |

**Behavior:**

1. The tool lists the document's layers by name, with each layer's current
   visibility, before any change is made.
2. Hiding a layer marks it as not visible by default; showing a layer marks it
   as visible by default. The layer's content stays in the file either way.
3. Deleting a layer removes that layer and the content that belongs only to it.
   Content shared with other layers is kept.
4. Adding a layer creates an empty layer with the name the user typed; it
   contains no content until content is assigned to it, which this tool does
   not do (assigning existing content to a layer is out of scope for this tool).
5. The tool does not change the order of layers.

**Edge / error cases:**

- A PDF with no layers: the list is empty; adding a layer is still allowed, and
  the run produces a PDF with one empty layer.
- Deleting a layer that does not exist (for example, after the file changed):
  an error; the run does not start.
- Adding a layer with a name that already exists: an error naming the duplicate.
- A password-protected or corrupt input: see §0.3 rules 2–3.

**Black-box test vectors:**

1. Hide one of two layers in a layered PDF and save. Expect the output to list
   that layer as hidden and the other as visible, with the same page count.
2. Delete one layer from a two-layer PDF. Expect the output to hold only the
   remaining layer.
3. Add a layer named with a fresh name to a PDF with no layers. Expect the
   output to list exactly one (empty) layer.

---

## T-ORG-23 — Edit Bookmarks

**Phase:** Later.

**Purpose:** Add, change, import, delete, or pull out the bookmarks (outline
entries) of a PDF, so the document's navigation matches its contents.

**Inputs:** One PDF file, and bookmark changes chosen by the user. For import: a
file holding bookmarks (format undetermined — §29 U-15). For export ("pull out"):
no extra input.

**Outputs:** Either one PDF file with the edited bookmarks, or a file holding the
document's bookmarks (for the export operation), as the user chose.

**Options (defaults):**

| Option | Values | Default |
|---|---|---|
| Add bookmark | A title and a destination page | — |
| Change bookmark | A new title and/or a new destination page, for a chosen bookmark | — |
| Delete bookmark | A chosen bookmark (and, by choice, its children) | — |
| Import bookmarks | From a file | — |
| Export bookmarks | Save the document's bookmarks to a file | — |
| Output file name | User-chosen | Derived from the input file name |

**Behavior:**

1. The tool shows the document's bookmark tree (titles nested as in the
   document) before any change is made.
2. Adding a bookmark creates a top-level entry pointing at the chosen page,
   unless the user places it under an existing bookmark as a child.
3. Changing a bookmark's title changes only the title; changing its destination
   changes only the page it points to.
4. Deleting a bookmark that has children asks whether to delete the children
   with it or to move the children up one level; the user must choose before
   the deletion is applied.
5. Exporting bookmarks writes the document's bookmark tree (titles and
   destination pages) to a file; the document itself is not changed.
6. Importing bookmarks replaces the document's bookmark tree with the imported
   one, unless the user chooses to append instead. The exact import file format
   is undetermined (§29 U-15).

**Edge / error cases:**

- A PDF with no bookmarks: the tree is empty; adding a bookmark is still
  allowed, and exporting reports that there is nothing to export.
- A bookmark whose destination page no longer exists (for example, after pages
  were deleted elsewhere): the tool shows it as broken and allows the user to
  retarget or delete it.
- Importing a malformed bookmarks file: an error naming the file; the document
  is unchanged.
- A password-protected or corrupt input: see §0.3 rules 2–3.

**Black-box test vectors:**

1. Add a bookmark titled with a fresh title pointing at page 3 of a 5-page PDF
   that has no bookmarks. Expect the output's bookmark tree to hold exactly
   that one entry pointing at page 3.
2. Delete a parent bookmark that has two children, choosing to move the
   children up. Expect the output to hold the two children as top-level
   entries.
3. Export the bookmarks of a PDF that has a three-level bookmark tree. Expect
   the exported file to hold all entries with their nesting and destination
   pages.

---

## T-ORG-24 — Table of Contents

**Phase:** Later.

**Purpose:** Build a contents page from a PDF's bookmarks, so the document gains
a page that lists its sections with the page each section starts on.

**Inputs:** One PDF file that contains bookmarks, and a choice of where the
contents page goes (see Options).

**Outputs:** One PDF file: the input document plus a new contents page listing
each bookmark title with its page number.

**Options (defaults):**

| Option | Values | Default |
|---|---|---|
| Contents page position | At the start of the document; after a chosen page | At the start |
| Levels included | All bookmark levels; or top N levels | All levels |
| Output file name | User-chosen | Derived from the input file name |

**Behavior:**

1. The contents page lists the bookmarks in document order, indented by their
   nesting level, each with the page number of the page its bookmark points to.
2. The page numbers shown are the numbers of the pages in the output document.
   Because inserting the contents page at the start shifts every later page by
   one, the numbers shown are computed after insertion, not before.
3. If the contents page is inserted after a chosen page, only pages after the
   insertion point shift; the numbers shown reflect the final document.
4. Whether each contents entry is a clickable link to its page is undetermined
   (§29 U-16).
5. If the bookmark list is longer than one page, the contents continue onto
   further contents pages, in order.

**Edge / error cases:**

- A PDF with no bookmarks: the run action stays disabled with a reason (there
  is nothing to build a contents page from).
- A bookmark pointing at a page that does not exist: that entry is left out of
  the contents page and the omission is reported.
- A password-protected or corrupt input: see §0.3 rules 2–3.

**Black-box test vectors:**

1. Build a contents page for a 10-page PDF with bookmarks on pages 1, 4, and 7,
   inserted at the start. Expect an 11-page output; the contents page lists
   three entries with page numbers 2, 5, and 8 (shifted by the inserted page).
2. Build a contents page for a PDF whose bookmarks nest two levels deep.
   Expect the second-level entries to appear indented under their parents.
3. Run the tool on a PDF with no bookmarks. Expect the run action to stay
   disabled.

---

## T-ORG-25 — Page Numbers

**Phase:** Phase 2 (§8.2; also a differentiator in §2.2, present in 6 of 9 top
apps surveyed).

**Purpose:** Stamp page numbers onto the pages of a PDF, so the pages can be
referred to by number in print or on screen.

**Inputs:** One PDF file, a page selection (which pages get numbers), and the
numbering settings (see Options).

**Outputs:** One PDF file in which the selected pages carry a stamped page number.
The page count is unchanged.

**Options (defaults):**

| Option | Values | Default |
|---|---|---|
| Numbering style | Plain digits (1, 2, 3…); digits with a prefix/suffix the user types | Plain digits |
| Starting number | The number the first numbered page shows | 1 |
| Position on the page | Bottom centre; bottom left; bottom right; top centre; top left; top right | Bottom centre |
| Pages numbered | All pages; a page selection; all pages except the first | All pages |
| Font size | Small; medium; large (exact point sizes are a UI decision) | Medium |
| Output file name | User-chosen | Derived from the input file name |

**Behavior:**

1. Pages are numbered in document order, starting from the starting number, and
   increasing by one per numbered page. Pages that are not numbered do not
   consume a number.
2. The stamped number is placed at the chosen position on each numbered page,
   inside the page area.
3. The stamp is added as page content (it becomes part of the page); it is not
   an annotation that can be toggled off. Whether it can be removed later by
   another tool is out of scope for this tool.
4. If a page already carries a stamped number from an earlier run, running the
   tool again stamps a second number; the tool does not detect or remove old
   stamps.
5. The number shown is the running number, not the page's position in the file
   when the starting number differs from 1 or when some pages are skipped.

**Edge / error cases:**

- No pages selected for numbering: the run action stays disabled with a reason.
- A starting number that is not a whole number: not accepted.
- A password-protected or corrupt input: see §0.3 rules 2–3.

**Black-box test vectors:**

1. Number all pages of a 5-page PDF starting at 1, bottom centre. Expect each
   page to show its own number (1–5) at the bottom centre.
2. Number pages 2–4 of a 5-page PDF starting at 10. Expect pages 2, 3, 4 to
   show 10, 11, 12; pages 1 and 5 show no number.
3. Number all pages of a 3-page PDF starting at 1, then run the tool again on
   the output starting at 1. Expect each page to show two numbers (the tool
   does not remove the earlier stamp).

---

## T-ORG-26 — Add Page Labels

**Phase:** Later.

**Purpose:** Give the pages of a PDF custom labels with a chosen numbering style
— for example front-matter pages labelled with lowercase Roman numerals and body
pages with plain digits — so the page labels shown by a reader match the
document's own numbering (cover, preface, chapters).

**Inputs:** One PDF file and one or more label ranges (see Options).

**Outputs:** One PDF file whose pages carry the labels defined by the ranges.
The page count and page contents are unchanged; only the labels change.

**Options (defaults):**

| Option | Values | Default |
|---|---|---|
| Label ranges | One or more page ranges, each with a style and a starting value | A single range covering all pages |
| Numbering style per range | Plain digits (1, 2, 3…); lowercase Roman (i, ii, iii…); uppercase Roman (I, II, III…); lowercase letters (a, b, c…); uppercase letters (A, B, C…) | Plain digits |
| Starting value per range | The value the first page of the range shows | 1 (or "i" / "a" for Roman / letter styles) |
| Prefix per range | Text shown before the label (for example a chapter mark) | None |
| Output file name | User-chosen | Derived from the input file name |

**Behavior:**

1. Each page belongs to exactly one label range; ranges may not overlap and may
   not leave gaps unless the user accepts the tool's default for uncovered pages
   (see rule 2).
2. Pages not covered by any range keep whatever label they had before (or no
   label, if they had none).
3. Within a range, labels increase by one per page from the range's starting
   value, in the range's style.
4. A label is document metadata shown by readers (the page label), not text
   stamped onto the page. This tool does not draw anything on the pages.
5. The same page cannot carry two labels; if ranges overlap, the run is refused
   with an error naming the overlap.

**Edge / error cases:**

- Overlapping ranges: an error before the run starts.
- A range naming a page beyond the end of the document: an error.
- A starting value that is not valid for its style (for example "0" for Roman
  numerals): not accepted.
- A password-protected or corrupt input: see §0.3 rules 2–3.

**Black-box test vectors:**

1. Label pages 1–2 of a 5-page PDF with lowercase Roman starting at i, and
   pages 3–5 with plain digits starting at 1. Expect the page labels to read i,
   ii, 1, 2, 3.
2. Label all pages of a 3-page PDF with uppercase letters starting at A. Expect
   labels A, B, C.
3. Enter overlapping ranges 1–3 and 3–5. Expect an error before any output is
   written.

---

## T-ORG-27 — Bates Numbering

**Phase:** Later.

**Purpose:** Stamp a running Bates number across the pages of one or more PDFs,
so that every page in a set of documents carries a unique identifier (a prefix
plus a running number) for legal or archival tracking.

**Inputs:** One or more PDF files, in a user-chosen order, and the Bates settings
(see Options).

**Outputs:** One PDF file per input file (or one merged output if the user runs
the tool over several files as a single Bates series — see rule 5), in which
every page carries its Bates number stamped on the page.

**Options (defaults):**

| Option | Values | Default |
|---|---|---|
| Prefix | Text placed before the number (for example a matter code) | None |
| Suffix | Text placed after the number | None |
| Starting number | The number the first page shows | 1 |
| Number of digits | How many digits the number is padded to (for example 6 → 000001) | 6 |
| Position on the page | Bottom centre; bottom left; bottom right; top centre; top left; top right | Bottom right |
| Series scope | Per file (each file restarts at the starting number); or across all files (one running series) | Across all files |
| Output file name | User-chosen | Derived from the input file name |

**Behavior:**

1. Numbers run in file order and, within a file, in page order, increasing by
   one per page.
2. Each stamped number is the prefix, followed by the running number padded with
   leading zeros to the chosen digit count, followed by the suffix.
3. When the running number grows beyond the chosen digit count, the number is
   shown in full without truncation (for example, with 6 digits, page 1000000
   shows 1000000, not a truncated value).
4. The stamp is placed at the chosen position on each page, inside the page
   area, as page content.
5. In "across all files" scope, the series continues from one file to the next,
   so no two pages in the whole set share a Bates number. In "per file" scope,
   each file restarts at the starting number.
6. Running the tool twice over the same file stamps a second Bates number; the
   tool does not detect or remove an earlier Bates stamp.

**Edge / error cases:**

- A digit count of zero or a non-whole number: not accepted.
- A starting number that is not a whole number: not accepted.
- A prefix or suffix containing characters that cannot be stamped: rejected
  with an error naming the problem.
- A password-protected or corrupt input: see §0.3 rules 2–3.

**Black-box test vectors:**

1. Bates-stamp a 3-page PDF with prefix "ABC", starting number 1, 6 digits,
   bottom right. Expect the pages to show ABC000001, ABC000002, ABC000003.
2. Bates-stamp two files (2 pages and 1 page) with scope "across all files",
   starting at 100, 4 digits, no prefix. Expect the numbers 0100, 0101, 0102
   across the three pages in file order.
3. Bates-stamp the same 2-page file with scope "per file" twice in a row (two
   runs). Expect the second run to add a second stamp to each page.

---

## T-ORG-28 — Fix Page Size

**Phase:** Later.

**Purpose:** Make every page of a PDF the same size, so a document assembled from
mixed-size pages prints and reads uniformly.

**Inputs:** One PDF file and a target page size (see Options).

**Outputs:** One PDF file in which every page has the target size. The page count
is unchanged.

**Options (defaults):**

| Option | Values | Default |
|---|---|---|
| Target size | The size of a chosen page in the document; or a named standard size (A4, Letter, and others offered by the app) | The size of the first page |
| How content fits | Scale content to fit the target size (keeping aspect ratio); or keep content at its original size and centre it on the target page, cropping what does not fit | Scale to fit |
| Output file name | User-chosen | Derived from the input file name |

**Behavior:**

1. Every output page has exactly the target width and height.
2. In "scale to fit" mode, each page's content is scaled (up or down) to fit
   inside the target size while keeping its aspect ratio; any leftover space is
   left blank, centred.
3. In "keep size and centre" mode, content keeps its original size and is
   centred on the target page; content larger than the target page is cropped
   at the edges.
4. Page rotation is preserved: a page that was rotated stays rotated after
   resizing.
5. The page count and page order are unchanged.

**Edge / error cases:**

- All pages already the target size: the run is allowed and produces a copy
  with the same sizes (the tool does not refuse a no-op input).
- A target size of zero or negative dimensions: not accepted.
- A password-protected or corrupt input: see §0.3 rules 2–3.

**Black-box test vectors:**

1. Fix a PDF with A4 and Letter pages to A4 with "scale to fit". Expect every
   output page to be A4-sized, with the Letter pages' content scaled to fit.
2. Fix a PDF with A4 and Letter pages to A4 with "keep size and centre".
   Expect every output page to be A4-sized and the Letter content to appear at
   its original size, centred.
3. Fix a PDF whose pages are already all A4 to A4. Expect an output with all
   pages still A4 and the same page count.

---

## 29. Undetermined

The following behaviours could not be determined from the allowed inputs
(`spec/inventory.md` and `RESEARCH-OPTION-1-CLEANROOM.md` §1.1, §1.4, §2, §7,
§8). They are recorded here rather than invented. Each needs a decision (by the
spec team lead, the boss, or a black-box observation run) before implementation.

- **U-01 — Merge: document-level information.** What title, author, and other
  document properties does the merged output carry (first file's? blank?
  combined?). Not stated in the allowed inputs.
- **U-02 — Delete Pages: bookmarks pointing at deleted pages.** Whether
  bookmarks that pointed at deleted pages are removed, retargeted to the nearest
  surviving page, or kept as broken links. Not stated in the allowed inputs.
  (Same question applies, in general, to Split, Extract, and any tool that
  removes pages.)
- **U-03 — Auto-Rotate: tie-breaking in the text-angle vote.** What the tool does
  when two cardinal angles tie for the greatest total text-length weight (for
  example a page with equal amounts of upright and sideways text). Not stated in
  the allowed inputs.
- **U-04 — Rotate: pages with a non-multiple-of-90 stored `/Rotate` value.**
  How such pages are handled in manual and Auto-Rotate mode (refused, rounded,
  or combined). Not stated in the allowed inputs.
- **U-05 — Rotate by Custom Degrees: fitting.** Whether a custom-rotated page is
  enlarged so no content is clipped, or kept at its original size with clipping
  at the corners, and how the page size changes (if at all). Not stated in the
  allowed inputs.
- **U-06 — Duplex Collate: odd page counts and auto-detection.** Which half holds
  the extra page when the page count is odd, and whether the tool offers
  automatic pattern detection or only the user-chosen pattern. Not stated in the
  allowed inputs.
- **U-07 — Divide Pages: content straddling the cut.** Whether the tool warns
  when content (text, images) crosses the cut line. Not stated in the allowed
  inputs.
- **U-08 — N-Up: cell borders.** Whether a border is drawn around each cell on
  the output page. Not stated in the allowed inputs.
- **U-09 — Combine to Single Page: horizontal alignment.** Whether narrower pages
  are left-aligned or centred on the single long page. Not stated in the allowed
  inputs.
- **U-10 — Combine to Single Page: maximum height.** Whether a maximum output
  page height is enforced and what happens if the combined height exceeds it.
  Not stated in the allowed inputs.
- **U-11 — Overlay: size mismatch.** Whether an overlay page of a different size
  from the base page is scaled to fit or clipped. Not stated in the allowed
  inputs.
- **U-12 — Add Attachments: duplicate names.** Whether the tool warns when
  attaching a file whose name matches an attachment already in the document.
  Not stated in the allowed inputs.
- **U-13 — Edit Attachments: removing nothing.** Whether the tool warns when the
  user runs it without selecting any attachment to remove. Not stated in the
  allowed inputs.
- **U-14 — Edit Attachments: scope.** Whether this tool can add or replace
  attachments as well as remove them, or whether adding belongs only to
  T-ORG-19. Not stated in the allowed inputs.
- **U-15 — Edit Bookmarks: import/export format.** The file format used to
  import bookmarks into, and export bookmarks out of, a document. Not stated in
  the allowed inputs.
- **U-16 — Table of Contents: clickable entries.** Whether each contents entry is
  a clickable link to its page. Not stated in the allowed inputs.
- **U-17 — Cross-tool: survival of bookmarks, links, annotations, form fields,
  and embedded files.** For each tool in this group, which of these
  document features survive the operation and which are dropped or adjusted is
  not stated in the allowed inputs (except where a tool section above says
  otherwise). This needs a per-tool decision before implementation.
- **U-18 — Cross-tool: output naming suffixes.** The exact default output file
  names (suffix wording) for each tool. A UI decision; only the no-overwrite
  rule (§0.3 rule 5) is fixed by this spec.
- **U-19 — Multi Tool: extract destination.** Whether pages extracted inside
  T-ORG-03 go to one file or one file per page by default, and how the extracted
  files are named. Not stated in the allowed inputs.
- **U-20 — Auto-Rotate: confidence values.** How the `confidence` value in the
  per-page result is computed and on what scale (for example 0–1 or 0–100), for
  both the text-angle vote and OSD. Not stated in the allowed inputs; the
  Tesseract OSD Phase 0 spike (T-ORG-09 rule 14) should define it.

---

## 30. Coverage check

| Item | Count |
|---|---|
| Tools specified (T-ORG-01 … T-ORG-28) | 28 / 28 |
| Phase 1 (MVP) | 8 (T-ORG-01, 02, 03, 04, 05, 06, 07, 09) |
| Phase 2 | 3 (T-ORG-14, 15, 25) |
| Later | 17 (T-ORG-08, 10, 11, 12, 13, 16, 17, 18, 19, 20, 21, 22, 23, 24, 26, 27, 28) |
| Black-box test vectors (minimum 2 per tool) | 90 total (verified by count) |
| Undetermined items | 20 (U-01 … U-20) |

Phase 1 note: T-ORG-03 (PDF Multi Tool) is counted in Phase 1 as the combined
single-screen form of the §8.1 MVP item #5 "Organize Pages (reorder / delete /
extract / insert blank)"; its constituent operations are the same operations
specified individually in T-ORG-04 … T-ORG-07. If the MVP scope is read strictly
as only the five named items in §8.1, T-ORG-03 may be moved to Later without
changing any other tool's phase, since its operations are already covered by
T-ORG-04 … T-ORG-07.
