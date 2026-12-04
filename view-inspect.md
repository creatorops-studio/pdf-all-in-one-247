PDF All in One 247 Functional Spec v1.0 — 2026-12-04 — Apache-2.0 (spec text)

# View & Inspect — Functional Spec

Group: View & Inspect (5 tools). Source of record for tool IDs and names:
`spec/inventory.md` §7. Supporting detail: `RESEARCH-OPTION-1-CLEANROOM.md`
§1.1, §1.2, §2, §7, §8. All descriptions below are composed fresh for this
spec. No UI strings, help text, error messages, or translations are copied
from any existing app.

Page pattern: each tool page follows the standard per-tool page pattern
(header with back link, tool name, one-line description, favourite marker,
and search hint; a file-add step beside an options panel; a sticky
verb-labelled primary action at the bottom right; a result panel in place
after the run, with open/save options and contextual next-tool suggestions).
That pattern is defined in the UI spec and is not repeated here, except
where the viewer IS the tool (T-VEW-01), whose screen is the viewer itself.

File handling (shared): all five tools process files locally on the user's
machine. No file is uploaded anywhere. A tool that cannot open a file
reports the failure on that tool's page and does not open a half-loaded
document. Where a tool produces a new file, the user chooses where it is
saved; the original file is never overwritten without the user explicitly
choosing to save over it.

---

## T-VEW-01 — View PDF

Phase: 1/2. Status: REPORT (inventory §7). The app's viewer itself: the
screen on which a PDF is opened and read. Every other tool that needs to
show a document hands the file to this viewer, and the viewer hands a file
to any other tool.

### Purpose

Let the user open a PDF, read it page by page, find text inside it, and
inspect its pages closely, without changing the file in any way. Viewing is
strictly read-only: nothing the user does in the viewer alters the document
on disk unless the user explicitly sends it to a tool that does.

### Inputs

- One PDF file, supplied by opening a file from disk, by dropping it on the
  viewer, or by being handed over from another tool's result panel or from
  the app's recent-files list.
- Optional: a page number to jump to, when the viewer is opened from a
  context that knows one (for example, a search result or a page reference
  from another tool).

### Outputs

- A rendered view of the document on screen. No file is created, modified,
  or saved by viewing alone.

### Options and defaults

- Zoom: a percentage zoom control, defaulting to Fit Width on first open.
- Fit modes: Fit Page (whole page visible), Fit Width (page width fills the
  viewing area), and a free percentage zoom. Default: Fit Width.
- View rotation: rotate the displayed image of the current page (or of all
  pages) by 0, 90, 180, or 270 degrees. Default: 0 (no rotation). View
  rotation is a display setting only; it does not change the file.
- Thumbnail sidebar: shown or hidden. Default: shown.
- Continuous scrolling (pages flow one after another) versus single-page
  view. Default: continuous scrolling.
- Two-page spread view is an optional layout. Default: off.

### Behavior rules

1. Opening: when a file is opened, the viewer renders the first page (or the
   requested page) as soon as it is available, and renders remaining pages
   in the background rather than making the user wait for the whole file.
2. A document that is still loading shows a progress indication and the page
   count as soon as the document structure is known.
3. Page navigation: the user can move to the next or previous page, jump to
   a specific page by number, jump to the first or last page, and scroll
   continuously through the document. The current page number and the total
   page count are always visible.
4. The viewer remembers the last page viewed and the last zoom setting for a
   file opened again in the same session, but it does not persist reading
   position across app restarts (see UNDETERMINED).
5. Zoom: the user can zoom in and out in steps, type an exact percentage,
   or choose a fit mode. Fit Page scales the page so the whole page is
   visible; Fit Width scales so the page width fills the viewing area.
   Switching fit modes does not lose the current page.
6. Zoom is centred on the current view: zooming in keeps the part of the
   page that was in view centred where possible, rather than jumping to the
   top of the page.
7. Text search: the user can search for text inside the document. Matches
   are highlighted on the page, the user can move to the next or previous
   match, and the total number of matches is shown. Search is case-
   insensitive by default, with an option for case-sensitive matching.
8. Search covers the whole document, not only the page in view, and moves
   the view to the page containing the selected match.
9. Thumbnail sidebar: a scrollable column of small page previews, one per
   page, in document order. Clicking a thumbnail moves the main view to
   that page, and the thumbnail of the page currently in view is marked as
   current. The sidebar can be hidden to give the main view more room.
10. View rotation: rotating the view changes only how pages are drawn on
    screen. It does not change the stored page rotation, does not alter the
    file, and is reset when the file is closed. Rotating the view also
    rotates the thumbnails to match.
11. The viewer distinguishes view rotation from file rotation: a tool that
    permanently rotates pages (Rotate PDF, T-ORG-09) is a separate action;
    the viewer never performs it on its own.
12. Text selection and copying: the user can select text on a page and copy
    it to the clipboard, where the document contains a text layer. On
    pages with no text layer (scanned images), selection produces nothing.
13. Hand-off to other tools: from the viewer, the user can send the open
    file to any other tool. The receiving tool opens with the file already
    added, and the viewer stays open with the file unchanged. The viewer
    does not close or reload when a hand-off happens.
14. The viewer can open a file that another tool has just produced, so the
    user can check the result immediately.
15. When a file is opened that is already open in the viewer, the viewer
    switches to the existing view instead of opening a second copy.
16. The viewer never blocks on a single slow page: a page that fails to
    render shows a placeholder for that page, and the rest of the document
    remains readable.

### Edge and error cases

- A file that is not a PDF, or a PDF that is damaged beyond parsing: the
  viewer reports that the file could not be opened and returns to the
  previous screen; it does not show a blank viewer.
- A password-protected PDF: the viewer asks for the password before showing
  any page. A wrong password is reported and the user may try again; the
  file is not opened until the correct password is supplied.
- A PDF with no pages, or a page with no renderable content: the viewer
  shows the document with the empty page rendered as blank, and reports the
  page count as given by the document.
- A very large PDF (many pages or large pages): pages render on demand as
  the user reaches them; opening does not wait for the entire file.
- A file that is deleted or moved while open: the viewer reports that the
  source file is no longer available when the user next tries to reload or
  hand it off, but keeps showing the already-rendered pages until then.

### Black-box test vectors

1. Open a 3-page PDF and jump to page 2 by number; the page indicator
   reads page 2 of 3 and the main view shows the second page.
2. Open a PDF, set zoom to Fit Width, then zoom in twice; the current page
   stays in view and the zoom value increases each time.
3. Search for a word that appears on pages 1 and 3 of a test document;
   moving to the next match jumps from page 1 to page 3 and the match
   count is at least 2.
4. Rotate the view by 90 degrees, then close and reopen the same file;
   the file opens unrotated (view rotation did not persist to the file).
5. Open a password-protected PDF, enter a wrong password, then the correct
   one; the wrong attempt is rejected and the correct attempt opens the
   document.

---

## T-VEW-02 — Compare PDFs

Phase: 2/3. Status: REPORT (inventory §7; research §1.2 item 8, §2.2: present
in 5 of 9 top apps surveyed — a differentiator).

### Purpose

Show the user what changed between two versions of a document, so they can
see at a glance which pages and passages differ, without reading both files
side by side themselves.

### Inputs

- Two PDF files: an original (first version) and a revised version
  (second version). Either may have any page count; the two files need not
  have the same number of pages.
- Optional: which comparison to run — visual comparison, text comparison,
  or both. Default: both.

### Outputs

- A comparison report shown on screen: a page-by-page list of pages that
  differ, with the kind of difference for each, plus a detailed view of
  each differing page.
- For each differing page, a visual rendering that marks where the two
  versions differ, and a text-difference listing showing which passages
  were added, removed, or changed.
- Optional export of the comparison report as a file (see UNDETERMINED for
  the export format).

### Options and defaults

- Comparison mode: visual only, text only, or both. Default: both.
- Page pairing: pages are compared by position by default (page 1 with
  page 1, page 2 with page 2, and so on). No content-based re-pairing is
  offered in this phase.
- Sensitivity: a setting that controls how small a change must be before it
  is reported. Default: normal. Exact thresholds are an implementation
  detail to be tuned during development and are not fixed by this spec.

### Behavior rules

1. The tool first checks that both files can be opened. If either cannot
   be opened, the comparison does not start.
2. Pages are paired by position: the page at position N in the first file
   is compared with the page at position N in the second file.
3. Visual comparison: each pair of pages is rendered and the renderings are
   compared pixel by pixel. Regions where the renderings differ are marked
   on the result view. Regions that are identical are left unmarked.
4. Text comparison: the text content of each page pair is extracted and
   compared. Passages present in only one version are reported as added or
   removed; passages present in both but with different wording are
   reported as changed.
5. A difference counts as a difference only when it is visible in the
   rendered page or present in the extracted text. Differences in hidden
   document data (for example, document properties or internal identifiers)
   are not reported by this tool; metadata comparison belongs to
   T-VEW-03 / T-VEW-04.
6. The result summary lists, for each page pair, whether the pages are
   identical or different, and for differing pages which kinds of
   difference were found (visual, text, or both).
7. Pages that exist in only one file (because the files have different
   page counts) are reported as added or removed pages, not as changed
   pages.
8. Selecting a differing page in the summary shows the detailed view for
   that page: the two renderings side by side with differences marked, and
   the text-difference listing for that page.
9. The user can step through differing pages one at a time without
   returning to the summary.
10. The comparison report is read-only: running a comparison never changes
    either input file.
11. Small rendering noise (for example, a one-pixel shift from font
    rasterisation) should not be reported as a difference; the sensitivity
    setting governs how much change is ignored. The exact tolerance values
    are an implementation detail to be tuned (see Options).
12. Text comparison ignores differences in whitespace alone (extra spaces
    or line breaks) unless the user has chosen a strict mode; whether a
    strict mode is offered is an implementation decision (see
    UNDETERMINED).

### Edge and error cases

- The two files are identical: the report states that no differences were
  found, and the page list shows all pages as identical.
- The two files have different page counts: the extra pages are listed as
  added or removed, and comparison proceeds for the pages that exist in
  both.
- One or both files are password-protected: the tool asks for the password
  before comparing, as in T-VEW-01; a wrong password stops the comparison.
- A page has no text layer in one or both files: text comparison reports
  that page as not comparable by text, and visual comparison still runs.
- A page pair is visually identical but the text differs (or the reverse):
  the page is reported as different, with only the applicable difference
  kind marked.
- Either file is not a PDF or is unreadable: the tool reports which file
  failed and does not produce a partial report.

### Black-box test vectors

1. Compare two identical copies of the same 4-page PDF; the report states
   no differences were found.
2. Compare a 3-page PDF with a copy in which one word on page 2 was
   changed; the summary marks page 2 as different and pages 1 and 3 as
   identical, and the detail view shows the changed passage.
3. Compare a 2-page PDF with a 3-page version that adds a page at the end;
   the report lists the third page as added and compares pages 1 and 2
   normally.
4. Compare a PDF with a copy in which a paragraph was moved from page 1
   to page 2; the report marks both pages as different (page pairing is
   by position).

---

## T-VEW-03 — View Metadata

Phase: 1/2. Status: REPORT (inventory §7; research §2.2: present in 3 of 9
top apps surveyed).

### Purpose

Show the user the hidden descriptive properties stored inside a PDF — who
made it, when, with what, and how it is described — so they can check what
a file says about itself before sharing it or filing it.

### Inputs

- One PDF file.

### Outputs

- A read-only listing of the document's metadata properties on screen.
  No file is created or changed.

### Options and defaults

- None. The tool has no options; it displays everything the file contains.

### Behavior rules

1. The tool reads and displays the standard document information fields
   when present: title, author, subject, keywords, creator (the
   application that created the document), producer (the application or
   library that produced the PDF), creation date, and modification date.
2. Fields that are absent from the file are shown as absent, not as blank
   values that could be mistaken for empty ones.
3. Dates are shown in the user's local date and time format, with the
   original stored value available on request (see UNDETERMINED for the
   exact presentation).
4. The tool also shows basic file facts alongside the metadata: file size,
   number of pages, PDF version, and whether the file is encrypted.
5. Additional custom metadata fields stored in the file are listed as
   name-and-value pairs, so nothing the file carries is hidden from the
   user.
6. Values are shown exactly as stored; the tool does not interpret,
   translate, or reformat field contents beyond the date display in rule 3.
7. The tool is read-only: viewing metadata never writes anything back to
   the file, and the file's modification date does not change.
8. A "send to Edit Metadata" action opens T-VEW-04 with the same file
   already loaded, so the user can change what they have just inspected.

### Edge and error cases

- A file with no metadata at all: the tool reports that no metadata is
  stored, and still shows the basic file facts from rule 4.
- A file that is password-protected: the tool asks for the password before
  reading, as in T-VEW-01.
- A file that is not a PDF or is unreadable: the tool reports that the
  file could not be opened.
- A metadata value containing characters that cannot be displayed: the
  value is shown in a readable escaped form rather than breaking the
  display or being dropped silently.
- A very long metadata value: the value is shown in full in a scrollable
  area, not truncated without indication.

### Black-box test vectors

1. Open a PDF whose title, author, and creation date are known; all three
   values shown match the known values.
2. Open a PDF with no title or author set; both fields are shown as
   absent, and the page count and file size are still shown.
3. Open a PDF, view its metadata, then check the file's modification date
   on disk; the date is unchanged (viewing did not modify the file).

---

## T-VEW-04 — Edit Metadata

Phase: 1/2. Status: REPORT (inventory §7; research §2.2: present in 3 of 9
top apps surveyed).

### Purpose

Let the user change the descriptive properties stored inside a PDF — for
example, correcting a title or author before sharing the file — and save
the result as a new or updated file, without touching the document's pages.

### Inputs

- One PDF file.
- New values for any of the editable metadata fields, supplied by the
  user on the tool page.

### Outputs

- A PDF file with the same pages and content as the input, but with the
  edited metadata stored in it. By default the output is a new file; the
  user may instead choose to save over the original (see rule 7).

### Options and defaults

- Editable fields: title, author, subject, keywords, creator, and
  producer. All fields start pre-filled with the file's current values
  (or empty where the file has none).
- Save destination: new file by default, with a suggested file name based
  on the original. Saving over the original requires an explicit user
  choice.
- Whether to update the modification date to the time of saving. Default:
  yes — the saved file records the new modification date.

### Behavior rules

1. When the file is loaded, every editable field shows the value currently
   stored in the file, so the user edits what is actually there rather
   than starting from blank.
2. The user may change any field, clear a field entirely (which removes
   that property from the saved file), or leave a field untouched.
3. Changing metadata never changes any page content, page order, page
   size, or any other part of the document; only the metadata fields are
   written.
4. Keywords are entered as a single text value; the tool stores them in
   the file's keyword field as supplied (see UNDETERMINED for separator
   handling).
5. The tool validates input before saving: a value that cannot be stored
   in the file's metadata encoding is reported and the save is blocked
   until the user fixes it, rather than silently dropping the value.
6. Saving produces a complete, valid PDF that opens in the viewer
   (T-VEW-01) and in other PDF readers, with the new metadata visible.
7. If the user chooses to save over the original file, the tool confirms
   the overwrite before writing, because the original metadata cannot be
   recovered afterwards.
8. If the user cancels before saving, the original file is left completely
   unchanged.
9. After a successful save, the result panel offers to open the saved file
   in the viewer or in View Metadata (T-VEW-03) to confirm the new values.

### Edge and error cases

- A file with no metadata: all fields start empty and the user fills in
  whatever they want.
- A password-protected PDF: the tool asks for the password before loading,
  as in T-VEW-01; a file that only permits reading cannot be edited until
  the user supplies a password that permits modification, if one exists.
- The user clears every field: the saved file carries no metadata fields
  (equivalent to removing them), and the save still succeeds.
- A value containing characters the metadata encoding cannot store: the
  tool reports the problem and blocks the save (rule 5), rather than
  writing a corrupted value.
- The save destination is not writable: the tool reports the failure and
  the original file remains unchanged.
- The input file is not a PDF or is unreadable: the tool reports that the
  file could not be opened and does not show the editing form.

### Black-box test vectors

1. Open a PDF with title "Old Title", change it to "New Title", save as a
   new file, then open the new file in View Metadata; the title reads
   "New Title" and the page count matches the original.
2. Open a PDF, clear the author field, save, then verify in View Metadata
   that the author is shown as absent.
3. Open a PDF, change only the author, save, then compare the saved file's
   pages with the original's (for example, by opening both in the viewer);
   the pages are identical and only the metadata differs.
4. Attempt to save over the original file; a confirmation is shown before
   anything is written, and cancelling leaves the original unchanged.

---

## T-VEW-05 — Page Dimensions

Phase: 2. Status: REPORT (inventory §7; the reference app's homepage
lists it under Optimize & Repair, while the inventory places it in View &
Inspect).

### Purpose

Tell the user the exact size, orientation, and measurement units of the
pages in a PDF, so they can check whether a document will print at the
expected size or matches a required page format.

### Inputs

- One PDF file.

### Outputs

- A per-page listing of page dimensions on screen, plus a summary of the
  sizes found in the document. No file is created or changed.

### Options and defaults

- Measurement unit: points, millimetres, centimetres, or inches. Default:
  millimetres.
- Show all pages individually, or group pages that share the same size.
  Default: grouped, with the page numbers in each group listed.

### Behavior rules

1. For every page, the tool reports the page width and height in the
   chosen unit, the orientation (portrait or landscape), and the size
   name when the dimensions match a recognised standard size (for
   example, A4 or Letter). The recognised size names are an implementation
   detail (see UNDETERMINED for the exact list).
2. Dimensions are read from the page's stored page box, not measured from
   the rendered image.
3. Orientation is derived from the dimensions: a page wider than it is
   tall is landscape; taller than wide is portrait; exactly square pages
   are reported as square.
4. Pages are grouped by identical dimensions: each group lists the size
   once, together with all page numbers that have that size.
5. A document in which every page has the same size shows a single group
   and a summary stating that all pages share one size.
6. The summary also reports the smallest and largest page sizes found, and
   the number of distinct sizes in the document.
7. Switching the measurement unit re-displays all values in the new unit
   without re-reading the file.
8. Values are shown with enough precision to distinguish sizes that differ
   by a fraction of a unit (see UNDETERMINED for the exact number of
   decimal places).
9. The tool is read-only: inspecting dimensions never changes the file.
10. The tool offers a hand-off to the page-size fixing tool (Fix Page Size,
    T-ORG-28) when the document has more than one distinct page size, so
    the user can make all pages the same size if they want to.

### Edge and error cases

- A document with a single page: the listing shows that one page and the
  summary states that the document has one page.
- A document in which every page has a different size: each page appears
  in its own group and the summary reports as many distinct sizes as
  pages.
- A page whose stored dimensions are missing or invalid: the tool reports
  that page's size as unknown rather than inventing a value, and continues
  with the remaining pages.
- A password-protected PDF: the tool asks for the password before reading,
  as in T-VEW-01.
- A file that is not a PDF or is unreadable: the tool reports that the
  file could not be opened.

### Black-box test vectors

1. Open a 3-page PDF in which all pages are A4 portrait; the listing shows
   one group (A4, portrait) containing pages 1–3, and the summary reports
   one distinct size.
2. Open a PDF with one A4 portrait page and one A4 landscape page; the
   listing shows two groups, one portrait and one landscape.
3. Switch the unit from millimetres to inches on the same file; the
   displayed numbers change to the equivalent inch values and the group
   structure stays the same.

---

## Phase summary

| Tool | Phase |
|---|---|
| T-VEW-01 View PDF | 1/2 |
| T-VEW-02 Compare PDFs | 2/3 |
| T-VEW-03 View Metadata | 1/2 |
| T-VEW-04 Edit Metadata | 1/2 |
| T-VEW-05 Page Dimensions | 2 |

Counts: Phase 1/2 — 3 tools (T-VEW-01, T-VEW-03, T-VEW-04); Phase 2 — 1
tool (T-VEW-05); Phase 2/3 — 1 tool (T-VEW-02).

## UNDETERMINED

The following behaviors could not be determined from the allowed inputs
(`spec/inventory.md` and `RESEARCH-OPTION-1-CLEANROOM.md` §1.1, §1.2, §2,
§7, §8). They are listed here rather than invented.

1. **Tool-page pattern source:** the task brief refers to a standard
   tool-page pattern in `ui-spec.md`. No `ui-spec.md` file exists in
   `spec/` at the time of writing (the directory contains only
   `inventory.md`). The page pattern used here is the one described in
   the research report §3.2 ("Per-tool page pattern"). If a separate
   ui-spec is written later, this file's page-pattern references must be
   reconciled with it.
2. **T-VEW-01 — reading-position persistence:** whether the viewer
   remembers the last page and zoom for a file across app restarts (as
   opposed to within one session) is not determined.
3. **T-VEW-01 — exact zoom steps and limits:** the zoom step size, the
   minimum and maximum zoom percentages, and whether a zoom slider,
   buttons, or both are provided are not determined.
4. **T-VEW-01 — search options:** whether search offers whole-word
   matching or regular-expression matching, in addition to the
   case-sensitive option specified here, is not determined.
5. **T-VEW-02 — comparison report export:** whether the comparison report
   can be exported as a file, and in what format, is not determined.
6. **T-VEW-02 — strict text mode:** whether a strict text-comparison mode
   (where whitespace differences count as differences) is offered is not
   determined.
7. **T-VEW-02 — sensitivity thresholds:** the exact tolerance values for
   visual comparison (how much pixel change counts as a difference) and
   the sensitivity setting's levels are implementation details to be tuned;
   no numbers are fixed by this spec.
8. **T-VEW-03 — date presentation:** the exact format used to display
   stored creation/modification dates, and whether the raw stored value
   is shown alongside the localised one, is not determined.
9. **T-VEW-04 — keyword separators:** how multiple keywords are separated
   when entered and stored (for example, commas versus another separator)
   is not determined.
10. **T-VEW-04 — editable field set:** whether fields beyond title,
    author, subject, keywords, creator, and producer (for example,
    custom metadata fields) are editable is not determined.
11. **T-VEW-05 — recognised size names:** the exact list of standard page
    sizes the tool names (A4, Letter, and which others) is not
    determined.
12. **T-VEW-05 — display precision:** the number of decimal places shown
    for dimensions is not determined.
13. **T-VEW-05 — which page box is measured:** the allowed inputs do not
    say which stored page box defines a page's dimensions for this tool;
    the choice is left to implementation (it must be recorded when
    decided, because different boxes can give different sizes).
14. **Cross-tool hand-off mechanics:** the exact mechanism by which the
    viewer hands a file to another tool (and vice versa) is a UI-spec
    matter, not determined by the allowed inputs.
