PDF All in One 247 Functional Spec v1.0 — 2026-12-04 — Apache-2.0 (spec text)

# Edit & Annotate — Functional Spec (T-EDT-01 to T-EDT-16)

## 0. Scope and conventions

This document specifies the 16 tools of the Edit & Annotate group, as listed in
`spec/inventory.md` §3. It is a clean-room functional spec: every description
below is freshly composed functional prose. It contains no implementation code,
no copied interface text, help text, or error messages from any existing app,
and no material taken from any source-code or locale file.

Allowed inputs for this document: `spec/inventory.md` and
`RESEARCH-OPTION-1-CLEANROOM.md` (§1.1, §1.2, §2, §7, §8). Where those inputs
do not determine a behaviour, the behaviour is not invented here; it is listed
in §17 (UNDETERMINED).

### 0.1 Tool-page pattern (shared, not repeated per tool)

Each tool follows the standard per-tool page pattern described in the research
report §3.2: a header with a way back to Home, the tool name, a one-line
description, a favourite marker and a search hint; then a file-add step (drop
zone plus a file list with remove/reorder, showing size and page count)
beside an Options panel holding only output-changing options, all with usable
defaults, with advanced options behind a "show more" control; a primary
action button, placed bottom-right and sticky, labelled with a verb naming
the action, disabled with a stated reason until the minimum input is met;
and after a run, a result panel in place showing completion, open / show-in-
folder / save-as actions, and contextual "continue with" next tools that
reuse the output without re-upload. Tool-specific behaviour only is specified
in the sections below; page chrome is not re-specified per tool.

Note: at the time of writing, `spec/ui-spec.md` does not yet exist in the spec
directory, so the pattern above is taken from the research report §3.2. If
`ui-spec.md` later states something different, it governs and this section
should be reconciled with it (see §17).

### 0.2 Cross-cutting rules applying to every tool in this group

1. Processing is local: input files are read from the user's computer and the
   output is written to the user's computer. No file is uploaded anywhere.
2. An input file that is not a PDF, or that cannot be parsed as a PDF, is
   rejected before any processing, with a plain-language explanation naming
   the file.
3. A password-protected (encrypted) input file cannot be processed until it
   is unlocked; the tool reports that the file is locked and does not attempt
   to guess or bypass the password. (Unlocking itself is a separate tool,
   T-SEC-02.)
4. The original input file is never overwritten in place unless the user
   explicitly chooses to save over it. The default output is a new file.
5. The default output file name is the input file name with a short suffix
   naming the operation (for example, an operation-specific suffix appended
   before the extension). The exact suffix per tool is a UI-text decision
   and is listed as undetermined in §17.
6. Where a tool changes page content, the output preserves all pages of the
   input in their original order unless the tool's own definition says
   otherwise, and preserves document metadata (title, author) unless the
   tool's purpose is to change it.
7. Every tool reports progress while it runs and reports completion or
   failure when it finishes. A failure leaves no partial output file behind
   (or, if a partial file was created, it is removed).
8. "Phase" labels use the phased plan in the research report §8. "Later"
   means the tool is not in Phase 1, 2, or 3 as described there; its phase
   is to be decided when the roadmap is extended.

---

## T-EDT-01 — PDF Editor

**Phase: 1/2** (annotation subset; see §1.8). Annotation is table-stakes:
"Edit PDF (add text/image/annotate)" appears in 9 of 9 top apps and
"Annotate (highlight/comment/stamps)" in 8 of 9 (research §2.2, §2.3).

### 1.1 Purpose

Open a PDF in an on-screen viewer and change it by adding annotations on top
of the existing pages — highlights, comments and other mark-up — without
reflowing or rewriting the document's original text. The result is a PDF
that any ordinary PDF reader can open, with the annotations visible and
editable as standard PDF annotations.

### 1.2 Inputs

- One PDF file (required).
- The user's annotation actions inside the viewer (see §1.5).

### 1.3 Outputs

- One PDF file: the input document with all annotations added by the user,
  saved as standard PDF annotations on the pages where they were placed.
- The viewer session itself is not an output: closing the editor without
  saving discards unsaved annotations (see §1.6, rule 9).

### 1.4 Options and defaults

| Option | Values | Default |
|---|---|---|
| Highlight colour | A small fixed palette of colours | Yellow (a light, readable highlight colour) |
| Comment/note colour | Same palette | Yellow |
| Freehand pen colour | Same palette plus black | Black |
| Freehand pen thickness | Thin / Medium / Thick | Medium |
| Text annotation font size | Small / Medium / Large | Medium |
| Annotation author name | Free text, remembered from the last session | Empty on first use (see §17) |

### 1.5 Behaviour rules

1. **Viewer.** The editor shows one page at a time (or a continuous scroll
   of pages — see §17) rendered faithfully from the PDF. The user can move
   between pages (previous/next page, jump to a page number, scroll), zoom
   in and out, and fit the page to the window width or to the whole window.
   Zooming changes only the display; it never changes the document.
2. **Annotation tools palette.** The editor offers a palette of annotation
   tools. The user selects one tool at a time; the selected tool stays
   active until another tool or the selection tool is chosen. The palette
   contains at least: Select, Highlight, Underline, Strikethrough,
   Free-text annotation, Sticky-note comment, Freehand drawing, and a
   shape tool (rectangle, ellipse, straight line, arrow).
3. **Highlight.** With the Highlight tool active, the user drags across
   text. The editor highlights the text covered by the drag. Highlighting
   follows the underlying text (word by word), not arbitrary pixels, so a
   highlight always covers whole words.
4. **Underline / Strikethrough.** As rule 3, but the mark is a line under
   or through the covered text instead of a coloured background.
5. **Free-text annotation.** With the free-text tool active, the user clicks
   a point on the page and types text. The text appears at that point in
   the chosen size and colour. The text box grows with the typed text; it
   does not reflow the document's own text.
6. **Sticky-note comment.** With the comment tool active, the user clicks a
   point on the page to attach a note there. The note shows as a small
   marker on the page; its text is shown when the marker is opened. The
   note's text can be edited while the editor is open.
7. **Freehand drawing.** With the drawing tool active, the user draws a
   stroke with the pointer. The stroke is stored as a freehand (ink)
   annotation in the chosen colour and thickness.
8. **Shapes.** With a shape tool active, the user drags to define the
   shape's bounds. The shape is stored as a shape annotation with the
   chosen outline colour and thickness. Whether shapes are filled or
   outline-only is undetermined (see §17).
9. **Selection.** With the Select tool active, the user can click an
   existing annotation to select it. A selected annotation can be moved
   (drag), resized where the annotation type supports it (free-text boxes,
   shapes, freehand bounding boxes), recoloured, or deleted. Clicking
   empty page area deselects.
10. **Undo / Redo.** Every annotation action (add, move, resize, recolour,
    delete) can be undone, in reverse order, and redone. Undo history
    covers the current editing session only; it is cleared when the file
    is saved and closed, or when a different file is opened.
11. **Unsaved-changes tracking.** The editor tracks whether the document
    has annotations not yet saved. Closing the editor, opening a different
    file, or quitting the app with unsaved changes asks the user whether
    to save, discard, or stay.
12. **Save behaviour.** Saving writes a new PDF (default) or overwrites the
    input when the user explicitly chooses so. Saving preserves the
    document's original pages, text, images and existing annotations, and
    adds the new annotations. Saving does not flatten annotations into
    the page image: saved annotations remain editable annotations in the
    output file. (Flattening is a separate tool, T-SEC-04.)
13. **Existing annotations.** A file that already contains annotations
    opens with those annotations shown and selectable, editable and
    deletable in the same way as new ones.
14. **Text selection and copying.** Text on the page can be selected and
    copied while the Select tool is active, independently of annotation.
15. **Read-only inputs.** If the input PDF forbids modification (document
    permissions), the editor opens it for viewing but disables all
    annotation tools and explains why.

### 1.6 Edge / error cases

- Empty (zero-page) or corrupt PDF: rejected at open with an explanation;
  the editor does not open an empty canvas.
- Password-protected PDF: handled per §0.2 rule 3.
- Very large documents (hundreds of pages): pages render on demand as the
  user navigates; the editor does not need to render every page before
  the first page is usable. (Exact limits are undetermined, see §17.)
- An annotation placed partly off the page edge is clipped to the page.
- Saving fails (for example, the destination folder is not writable):
  the error is reported, the editor stays open, and no annotation work
  is lost.

### 1.7 Black-box test vectors

1. Input: a 3-page PDF with plain text. Action: highlight two words on
   page 1, add a sticky-note comment on page 2, save. Expected: output
   PDF has 3 pages; page 1 contains one highlight annotation covering
   exactly those words; page 2 contains one text annotation with the
   comment text; page 3 is unchanged.
2. Input: a 1-page PDF. Action: draw one freehand stroke, undo it, save.
   Expected: output PDF is identical in page count and contains no
   annotation added by the session (the undone stroke is gone).
3. Input: a PDF that already contains one highlight annotation. Action:
   open, select the existing highlight, delete it, save. Expected:
   output PDF contains no highlight annotation on that page.

### 1.8 Phase note

The annotation subset (highlight, underline, strikethrough, free-text,
sticky-note comment, freehand, shapes, selection, undo/redo, save) is the
Phase 1/2 scope: annotation is table-stakes (§2.3), but the editor is the
heaviest subsystem in the reference app (research §1.2, item 1), so its
full scope lands across Phases 1 and 2 rather than entirely in the MVP.
Anything beyond annotation — in particular true in-place text editing —
belongs to T-EDT-02, not to this tool.

---

## T-EDT-02 — Edit PDF Text

**Phase: 3 / DEFERRED.** This tool is **not** part of the MVP and is not
promised for Phase 1 or 2. The research report §7 states that Rust has no
good path for true text editing/reflow, and §8.2 places true text editing
in Phase 3 ("Hard tools"), "or deferred, pending feasibility spikes".
This section therefore specifies the intended behaviour honestly as a
deferred target, not as a committed MVP feature.

### 2.1 Purpose

Click on a paragraph of existing text in a PDF and change its wording in
place, with the surrounding text reflowing to fit the change, so the edited
page still reads naturally. This is the behaviour that separates a
desktop-class editor from a web toolkit (research §2.3: "Edit existing
text in place" appears in 5 of 9 top apps, full support in fewer).

### 2.2 Inputs

- One PDF file (required).
- The user's text edits: replacement text, insertions, deletions.

### 2.3 Outputs

- One PDF file: the input document with the edited text changed in place;
  all other pages unchanged.

### 2.4 Options and defaults

| Option | Values | Default |
|---|---|---|
| Editing font | The font of the clicked paragraph (matched automatically) | Matched font of the paragraph |
| Font size | Matched from the paragraph | Matched size |
| Text colour | Matched from the paragraph, or a chosen colour | Matched colour |

### 2.5 Behaviour rules

1. The user clicks a paragraph of existing text; the editor enters
   text-editing mode for that paragraph and shows a text cursor.
2. Typing, deleting and pasting plain text inside the paragraph changes
   the paragraph's wording. The paragraph reflows within its own area:
   words wrap to the next line as needed.
3. The edited text keeps the paragraph's original font, size and colour
   unless the user changes them.
4. Reflow is confined to the paragraph being edited: editing one paragraph
   does not move, resize or reflow other paragraphs, images, or other
   content on the page, and does not move content to another page.
5. If the edited text no longer fits in the paragraph's area, the overflow
   behaviour is undetermined (see §17) — the spec does not decide here
   whether text is clipped, the box grows over neighbouring content, or
   the edit is refused.
6. Undo/redo applies to text edits in the same way as in T-EDT-01.
7. Saving writes the edited document as a new PDF (default). The edited
   text is real, selectable document text in the output, not an image and
   not an annotation pasted over the old text.
8. Text that is part of a scanned image (no text layer) cannot be edited
   in place; the editor reports that the page has no editable text.

### 2.6 Edge / error cases

- Text stored as vector outlines or as an image: not editable; reported
  as in rule 8.
- Text in a font that is not embedded and not available on the system:
  the edit cannot be rendered faithfully; behaviour undetermined (§17).
- A paragraph spanning a page break, or text inside a form field: behaviour
  undetermined (§17).
- Password-protected or modification-forbidden input: handled per §0.2.

### 2.7 Black-box test vectors

1. Input: a 1-page PDF containing the sentence "The cat sat on the mat."
   Action: change "cat" to "dog", save. Expected: output page text reads
   "The dog sat on the mat."; the text remains selectable document text;
   page count is unchanged.
2. Input: a 1-page PDF containing a short paragraph. Action: replace the
   whole paragraph with a much longer paragraph, save. Expected: the
   output contains the new wording as document text; the behaviour for
   overflow is as specified once §17 item for rule 5 is resolved (this
   vector is currently expected to expose the undetermined overflow rule).
3. Input: a scanned-image PDF with no text layer. Action: click on the
   image text. Expected: the editor reports that there is no editable
   text and does not enter text-editing mode.

### 2.8 Honest feasibility note

Per research §7.2, there is no pure-Rust coverage for true text editing /
reflow. This tool must wait for a feasibility spike in Phase 0/3 (or a
decision to use a non-pure-Rust engine for it) before any schedule is
committed. It must not be sold or advertised as part of v1.

---

## T-EDT-03 — Crop PDF

**Phase: 2** (research §8.2 Phase 2 list includes Crop; §2.2: Crop appears
in 7 of 9 top apps).

### 3.1 Purpose

Trim the margins of pages — remove unwanted white space or edge content —
so the remaining content fills the page.

### 3.2 Inputs

- One PDF file (required).

### 3.3 Outputs

- One PDF file with the same page count, each cropped page showing only
  the kept region. Cropping changes the visible page area; it does not
  delete the underlying content data (see rule 5).

### 3.4 Options and defaults

| Option | Values | Default |
|---|---|---|
| Pages to crop | All pages / a page range / selected pages | All pages |
| Crop area | Dragged rectangle on a preview page; or numeric margins (top, bottom, left, right) | No crop until the user defines an area |
| Apply the same crop to every page | On / Off | On |
| Units for numeric margins | Points / millimetres / inches | Millimetres |

### 3.5 Behaviour rules

1. The user defines the crop rectangle by dragging on a preview of a
   page, or by entering margin values. The preview shows the kept region
   and the region that will be hidden.
2. With "same crop for every page" on, the same rectangle (in page
   coordinates) is applied to every selected page.
3. With it off, each page can have its own crop rectangle; the user picks
   a page and defines its rectangle.
4. A crop rectangle must lie inside the page; a rectangle dragged outside
   the page is clipped to the page edge.
5. Cropping sets the page's visible crop area. Content outside the kept
   region is hidden, not deleted from the file. (Permanent removal of
   hidden content is not part of this tool.)
6. Page size metadata changes to match the cropped area; page content is
   not scaled or stretched.
7. Annotations and form fields lying entirely outside the kept region are
   hidden along with the page area; those partly inside remain, clipped
   to the kept region. (Whether this matches every reader's behaviour is
   undetermined, see §17.)

### 3.6 Edge / error cases

- A crop rectangle covering the whole page: allowed; output equals input
  in visible content.
- A crop rectangle with zero width or height: rejected; the user is told
  the crop area must have a size.
- Pages of different sizes in one document: the same rectangle is applied
  in each page's own coordinates and clipped per page.
- A page range naming pages that do not exist: rejected before running.

### 3.7 Black-box test vectors

1. Input: a 2-page PDF, each page A4 with a 25 mm white margin and text
   inside. Action: crop 20 mm from all sides on all pages. Expected:
   output has 2 pages; each page's size is smaller by 40 mm in each
   dimension; the text is fully visible.
2. Input: a 1-page PDF. Action: attempt a zero-size crop. Expected: the
   tool refuses to run and explains that the crop area must have a size;
   no output file is produced.

---

## T-EDT-04 — Add Watermark

**Phase: 2** (research §8.2 Phase 2 list includes Watermark; §2.2: Watermark
appears in 8 of 9 top apps).

### 4.1 Purpose

Stamp text or an image across the pages of a PDF — for example to mark a
document as a draft or as confidential, or to brand it — in a way that is
visible on every chosen page but does not replace the page content.

### 4.2 Inputs

- One PDF file (required).
- Watermark content: text (typed by the user) or an image file (PNG/JPG).

### 4.3 Outputs

- One PDF file with the watermark applied to the selected pages.

### 4.4 Options and defaults

| Option | Values | Default |
|---|---|---|
| Watermark type | Text / Image | Text |
| Watermark text | Free text | Empty (user must type text when Text is chosen) |
| Watermark image | An image file | None (user must pick an image when Image is chosen) |
| Position | Centred / tiled across the page / a chosen corner | Centred |
| Rotation angle | 0° / 45° / 90° / a custom angle | 45° (diagonal) for text; 0° for image |
| Opacity | 10%–100% | 30% |
| Size | Small / Medium / Large / a percentage of page width | Medium (text) / 50% of page width (image) |
| Colour (text only) | A colour choice | Grey |
| Pages | All pages / a page range / first page only / all but first | All pages |
| Layer | Behind page content / in front of page content | Behind page content |

### 4.5 Behaviour rules

1. The preview shows the watermark on a sample page before the user runs
   the tool, updating as options change.
2. A text watermark is rendered in the chosen text, colour, size, rotation
   and opacity.
3. An image watermark is scaled to the chosen size, rotated as chosen, and
   drawn at the chosen opacity.
4. "Tiled" repeats the watermark across the whole page in a grid; "centred"
   places one watermark in the middle of the page.
5. "Behind page content" draws the watermark underneath the page's text
   and images; "in front" draws it over them. In both cases the watermark
   is part of the page content in the output, not an annotation.
6. The watermark is applied to every selected page with the same settings.
7. Running the tool twice adds a second watermark; it does not remove or
   replace an earlier one. (Removing a watermark is not part of this
   tool.)

### 4.6 Edge / error cases

- Empty watermark text with Text chosen, or no image with Image chosen:
  the tool refuses to run and says what is missing.
- An image file that cannot be read, or is not an image: rejected with an
  explanation.
- A page range naming pages that do not exist: rejected before running.
- Very small pages: the watermark is scaled down to fit inside the page
  rather than overflowing it.

### 4.7 Black-box test vectors

1. Input: a 2-page PDF. Action: text watermark "DRAFT", centred, 45°,
   30% opacity, all pages. Expected: output has 2 pages; both pages show
   the watermark text; the original page text is still present and
   selectable.
2. Input: a 1-page PDF. Action: choose Image watermark but pick no image,
   then run. Expected: the tool refuses to run and explains that an image
   must be chosen; no output file is produced.

---

## T-EDT-05 — Add Stamps

**Phase: Later** (not in the research §8 Phase 1, 2, or 3 lists; "Stamps"
is named in §1.1 under Edit & Annotate).

### 5.1 Purpose

Place ready-made image stamps onto pages — a quick visual mark such as an
approval, rejection, or review stamp — using the annotation toolbar.

### 5.2 Inputs

- One PDF file (required).
- A stamp chosen from the built-in stamp set, or an image file supplied
  by the user as a custom stamp.

### 5.3 Outputs

- One PDF file with the stamp placed as an annotation on the chosen page(s).

### 5.4 Options and defaults

| Option | Values | Default |
|---|---|---|
| Stamp | A built-in stamp, or a custom image | First built-in stamp |
| Size | Small / Medium / Large | Medium |
| Rotation | 0° / 90° / 180° / 270° | 0° |
| Opacity | 10%–100% | 100% |

### 5.5 Behaviour rules

1. The user picks a stamp and clicks (or drags) on a page to place it.
   Dragging sets the stamp's size; clicking places it at the default size.
2. A placed stamp is a stamp annotation: it can be selected, moved,
   resized, rotated and deleted in the same way as other annotations in
   T-EDT-01.
3. A custom stamp image is stored with the document (embedded in the
   output PDF) so the stamp still shows when the file is opened on
   another computer.
4. The same stamp can be placed on several pages without re-picking it.
5. The exact contents of the built-in stamp set are undetermined (see
   §17): the inventory and research name "Stamps" but do not list which
   stamps are included. The set must be defined from scratch in a later
   spec pass; no wording from any existing app's stamps may be copied.

### 5.6 Edge / error cases

- A custom image that cannot be read, or is not an image: rejected with
  an explanation.
- A stamp placed partly off the page edge is clipped to the page.
- Saving follows the same rules as T-EDT-01 §1.5 rules 10–12 (undo/redo,
  unsaved-changes tracking, save preserves the document).

### 5.7 Black-box test vectors

1. Input: a 1-page PDF. Action: place one built-in stamp in the middle of
   the page, save. Expected: output has 1 page containing one stamp
   annotation; the page's original content is unchanged.
2. Input: a 1-page PDF. Action: place a stamp, then delete it, then save.
   Expected: output contains no stamp annotation added by the session.

---

## T-EDT-06 — Header & Footer

**Phase: Later** (not in the research §8 Phase 1, 2, or 3 lists; §2.2:
Header & Footer appears in 2–3 of 9 top apps).

### 6.1 Purpose

Add repeated text at the top and/or bottom of pages — such as a document
title, a date, or a page count — applied consistently across the chosen
pages.

### 6.2 Inputs

- One PDF file (required).
- Header text and/or footer text (typed by the user). At least one of the
  two must be provided.

### 6.3 Outputs

- One PDF file with the header and/or footer text added to the selected
  pages.

### 6.4 Options and defaults

| Option | Values | Default |
|---|---|---|
| Header text | Free text; may include placeholders (see rule 3) | Empty |
| Footer text | Free text; may include placeholders (see rule 3) | Empty |
| Position (header) | Top-left / Top-centre / Top-right | Top-centre |
| Position (footer) | Bottom-left / Bottom-centre / Bottom-right | Bottom-centre |
| Font size | Small / Medium / Large | Small |
| Colour | A colour choice | Black |
| Margin from edge | A distance in millimetres | 10 mm |
| Pages | All pages / a page range / all but first page | All pages |
| Different first page | On / Off | Off |

### 6.5 Behaviour rules

1. The header text is placed at the top margin of each selected page; the
   footer text at the bottom margin. Neither overlaps the page's existing
   content unless the page content already reaches into the margin (see
   §17).
2. With "different first page" on, the first page gets no header/footer
   (or a different text, if the option supports it — see §17).
3. The text may include placeholders for the page number and the total
   page count. The exact placeholder syntax is undetermined (§17); the
   spec requires only that a page-number and a total-pages placeholder
   exist.
4. The header/footer is part of the page content in the output, not an
   annotation.
5. Running the tool twice adds a second header/footer; it does not remove
   or replace an earlier one.

### 6.6 Edge / error cases

- Both header and footer empty: the tool refuses to run and says text is
  needed.
- A page range naming pages that do not exist: rejected before running.
- Text too long to fit on one line at the chosen size: behaviour
  undetermined (§17).

### 6.7 Black-box test vectors

1. Input: a 3-page PDF. Action: footer text with a page-number
   placeholder, bottom-centre, all pages. Expected: output has 3 pages;
   each page shows a footer with its own page number (1, 2, 3 in order);
   the original page content is unchanged.
2. Input: a 1-page PDF. Action: leave both header and footer empty, then
   run. Expected: the tool refuses to run and explains that header or
   footer text is needed; no output file is produced.

---

## T-EDT-07 — Sign PDF

**Phase: Later.** Visual (drawn/typed/uploaded) signing only. Digital
certificate signing is a different tool (T-SEC-08, Phase 3 per §8.2).
Note the tension recorded in §17: "Fill & Sign / e-sign" appears in 9 of 9
top apps (§2.2) and is classed table-stakes (§2.3), but the research §8
phased plan does not place visual signing in Phase 1 or 2, so this spec
labels it Later and flags the gap rather than silently promoting it.

### 7.1 Purpose

Add a visible signature to a PDF — drawn by hand, typed in a handwriting
style, or uploaded as an image — placed on the page where the user wants
it, as a visible mark that the document was signed.

### 7.2 Inputs

- One PDF file (required).
- A signature in one of three forms: drawn (pointer strokes on a canvas),
  typed (text rendered in a handwriting-style font), or uploaded (an
  image file, PNG/JPG).

### 7.3 Outputs

- One PDF file with the signature placed on the chosen page(s).

### 7.4 Options and defaults

| Option | Values | Default |
|---|---|---|
| Signature source | Drawn / Typed / Uploaded image | Drawn |
| Typed signature text | Free text | Empty |
| Signature colour | Black / Blue / a colour choice | Blue |
| Size | Small / Medium / Large | Medium |
| Pages | The page where the signature is placed; optionally repeated on further pages | The placed page only |

### 7.5 Behaviour rules

1. **Drawn.** The user draws on a signature canvas with the pointer. The
   strokes are captured as the signature. The user can clear the canvas
   and redraw before placing the signature.
2. **Typed.** The user types their name; it is rendered in a handwriting-
   style font at the chosen colour and size. The font used is
   undetermined (§17).
3. **Uploaded.** The user picks an image file; it is used as the
   signature image, scaled to the chosen size.
4. The signature is placed by clicking (or dragging to size) on a page,
   in the same manner as a stamp (T-EDT-05). It can be moved, resized
   and deleted before saving.
5. A signature the user has created in a session can be saved for reuse
   in later sessions. Whether signatures are stored, where, and for how
   long is undetermined (§17); no signature is ever sent anywhere.
6. A placed signature is a visible mark on the page. It is **not** a
   cryptographic digital signature and it does not prove who signed or
   that the document is unchanged afterwards. The tool must not describe
   it as a certified or legally verified signature.
7. Saving follows the same rules as T-EDT-01 §1.5 rules 10–12.

### 7.6 Edge / error cases

- Drawn canvas left blank, typed text empty, or no image uploaded: the
  tool refuses to place a signature and says what is missing.
- An uploaded file that is not an image, or cannot be read: rejected
  with an explanation.
- A signature placed partly off the page edge is clipped to the page.
- Password-protected or modification-forbidden input: handled per §0.2.

### 7.7 Black-box test vectors

1. Input: a 1-page PDF. Action: draw a signature (any strokes), place it
   at the bottom of the page, save. Expected: output has 1 page; the page
   shows the signature image at the placed position; the original content
   is unchanged.
2. Input: a 1-page PDF. Action: choose Typed signature but leave the text
   empty, then try to place it. Expected: the tool refuses and explains
   that signature text is needed; no signature is placed.

---

## T-EDT-08 — Create PDF Form

**Phase: 3** (research §8.2 Phase 3 is the "Hard tools" phase; form
creation is the largest single page-logic area in the reference app per
§1.2 item 4, and §2.2 shows "Create fillable forms" in 6 of 9 top apps).

### 8.1 Purpose

Build a fillable form from a PDF: place form fields on pages so that
someone opening the file can type, choose, or tick answers directly in
the document instead of printing it.

### 8.2 Inputs

- One PDF file (required; may be blank or may already contain text).
- Field definitions placed by the user on pages.

### 8.3 Outputs

- One PDF file containing fillable form fields (AcroForm fields) at the
  placed positions.

### 8.4 Options and defaults

| Option | Values | Default |
|---|---|---|
| Field type | Text field / Checkbox / Radio button group / Dropdown list / Signature field | Text field |
| Field name | Free text (must be unique within the form) | An automatic name based on type and order |
| Required | Yes / No | No |
| Read-only | Yes / No | No |
| Default value | Free text (for text/dropdown fields) | Empty |
| Font size (text fields) | Small / Medium / Large / Automatic | Automatic |
| Multi-line (text fields) | Yes / No | No |
| Options (dropdown/radio) | A list of choices, one per line | Empty (user must add choices) |

### 8.5 Behaviour rules

1. The user picks a field type and drags a rectangle on a page to place
   the field there. The field's position and size come from the drag.
2. Each field has a name. Field names must be unique within the form; a
   duplicate name is rejected with an explanation naming the clash.
3. **Text field.** The person filling the form can type text into it. If
   multi-line is on, the field accepts line breaks; otherwise it is a
   single line.
4. **Checkbox.** The person filling the form can tick or untick it.
5. **Radio button group.** A group of buttons of which at most one can be
   selected at a time. Buttons in one group share a group name.
6. **Dropdown list.** The person filling the form picks one value from the
   list of choices. The list must contain at least one choice.
7. **Signature field.** A field reserved for a signature (visual signing
   per T-EDT-07, or digital signing per T-SEC-08, depending on the reader
   used). This tool only creates the field; it does not sign anything.
8. Placed fields can be selected, moved, resized, renamed and deleted
   before saving, in the same manner as annotations in T-EDT-01.
9. Field tab order follows the order in which fields were placed, top to
   bottom then left to right per page, unless the user changes it.
   Whether the user can change tab order is undetermined (§17).
10. Saving writes a new PDF containing the form fields. The fields are
    real, fillable AcroForm fields, not images or annotations.
11. Undo/redo and unsaved-changes tracking follow T-EDT-01 §1.5 rules
    10–11.

### 8.6 Edge / error cases

- A dropdown or radio group with no choices: the tool refuses to save
  that field and says choices are needed.
- A duplicate field name: rejected per rule 2.
- A field dragged to zero size: rejected; the field is not created.
- A field placed partly off the page edge is clipped to the page.
- Opening a PDF that already contains form fields: existing fields are
  shown and can be edited or deleted like new ones. (Whether this is
  in scope for Phase 3 is undetermined, see §17.)

### 8.7 Black-box test vectors

1. Input: a 1-page blank PDF. Action: place a text field named for a
   person's name and a checkbox, save. Expected: output has 1 page; it
   contains two AcroForm fields of the expected types at the placed
   positions; a PDF reader can type into the text field and tick the
   checkbox.
2. Input: a 1-page blank PDF. Action: place two text fields with the same
   name. Expected: the second field is rejected with an explanation
   naming the duplicate; only one field with that name exists.
3. Input: a 1-page blank PDF. Action: place a dropdown field with no
   choices, then save. Expected: the tool refuses to save the field and
   explains that choices are needed.

---

## T-EDT-09 — PDF Form Filler

**Phase: 2** (research §8.2 Phase 2: "form fill via PDFium"; research §7.2:
"Form filling is PDFium-only").

### 9.1 Purpose

Fill in the fields of an existing fillable PDF form — type answers, pick
from lists, tick boxes — and save the filled-in document.

### 9.2 Inputs

- One PDF file that already contains fillable form fields (required).
- The values the user enters into the fields.

### 9.3 Outputs

- One PDF file: the same form with the entered values stored in its
  fields. The fields remain fillable in the output (they are not
  flattened) unless the user chooses flattening, which is a separate
  tool (T-SEC-04).

### 9.4 Options and defaults

| Option | Values | Default |
|---|---|---|
| Highlight fillable fields | On / Off | On |
| Save a copy | Yes / No (save over the input) | Yes — save a copy |

### 9.5 Behaviour rules

1. The tool opens the form and shows its pages. Fillable fields are
   visibly highlighted so the user can find them.
2. Clicking a text field lets the user type into it. The text respects
   the field's own limits (maximum length, single- or multi-line) as
   defined in the form.
3. Clicking a checkbox toggles it. Clicking a radio button selects it and
   deselects the other buttons in its group. Clicking a dropdown shows
   its choices; picking one sets the field.
4. A required field left empty is reported when the user tries to save:
   the tool lists the empty required fields and asks whether to save
   anyway or go back. It does not silently discard the warning.
5. The entered values are stored in the form fields in the output file;
   the form's field definitions themselves are unchanged.
6. Tab order follows the form's own tab order.
7. If the input PDF contains no form fields at all, the tool reports that
   there is nothing to fill and does not produce an output file.

### 9.6 Edge / error cases

- A field whose value exceeds its maximum length: extra characters are
  not accepted.
- A dropdown choice list that is empty in the source form: the field
  cannot be filled; the tool reports it.
- A read-only field: shown but not editable; clicking it explains that
  it is read-only.
- Password-protected or modification-forbidden input: handled per §0.2.
- XFA forms: the inventory states this tool covers XFA forms. How XFA
  forms are rendered and filled, and whether they are supported at all
  by the Phase 2 engine, is undetermined (§17) — the research report
  names XFA only in the inventory line and gives no engine guidance.

### 9.7 Black-box test vectors

1. Input: a 1-page PDF form with one text field, one checkbox, and one
   dropdown with two choices. Action: type a value, tick the checkbox,
   pick the second choice, save. Expected: output form holds all three
   entered values; the fields remain fillable.
2. Input: a 1-page PDF with no form fields. Action: open in the form
   filler. Expected: the tool reports that the file has no fields to fill
   and produces no output file.
3. Input: a 1-page PDF form with one required text field. Action: leave
   the required field empty and save. Expected: the tool warns that a
   required field is empty and asks whether to save anyway or go back.

---

## T-EDT-10 — Invert Colors

**Phase: Later** (not in the research §8 Phase 1, 2, or 3 lists; "Colors"
is named in §1.1 under Edit & Annotate).

### 10.1 Purpose

Make a dark-mode version of a PDF by inverting its colours, so light pages
become dark and dark text becomes light.

### 10.2 Inputs

- One PDF file (required).

### 10.3 Outputs

- One PDF file with the same page count, each page's colours inverted.

### 10.4 Options and defaults

| Option | Values | Default |
|---|---|---|
| Pages | All pages / a page range | All pages |
| Invert images as well | Yes / No | Yes (see §17 — the allowed inputs do not say whether images are inverted) |

### 10.5 Behaviour rules

1. Every colour on a selected page is replaced by its inverse: white
   becomes black, black becomes white, and other colours become their
   colour-inverse.
2. Text remains text and stays selectable; inversion changes colour values
   only, it does not turn pages into images.
3. Page size, page order, annotations and form fields are unchanged.
4. Running the tool twice on its own output returns the colours to (or
   close to) the original. Exact round-trip fidelity is undetermined
   (§17).

### 10.6 Edge / error cases

- A page that is already mostly dark: inversion still applies; the tool
  does not refuse dark inputs.
- A page range naming pages that do not exist: rejected before running.
- Pages containing images: whether embedded images are inverted follows
  the "Invert images as well" option (see §17).

### 10.7 Black-box test vectors

1. Input: a 1-page PDF with black text on a white background. Action:
   invert all pages. Expected: output has 1 page; the text is still
   selectable; the page background is dark and the text is light.
2. Input: a 2-page PDF. Action: invert page 2 only. Expected: output has
   2 pages; page 1 is unchanged; page 2 is inverted.

---

## T-EDT-11 — Adjust Colors

**Phase: Later** (not in the research §8 Phase 1, 2, or 3 lists; "Colors"
is named in §1.1 under Edit & Annotate).

### 11.1 Purpose

Tune the look of pages by adjusting brightness, contrast, saturation and
similar colour settings, without changing the text or layout.

### 11.2 Inputs

- One PDF file (required).

### 11.3 Outputs

- One PDF file with the same page count, each selected page recoloured
  according to the chosen adjustments.

### 11.4 Options and defaults

| Option | Values | Default |
|---|---|---|
| Brightness | −100 to +100 | 0 (no change) |
| Contrast | −100 to +100 | 0 (no change) |
| Saturation | −100 to +100 (0 = greyscale) | 0 (no change) |
| Pages | All pages / a page range | All pages |

### 11.5 Behaviour rules

1. The preview shows the effect of the current settings on a sample page
   before the user runs the tool, updating as the sliders change.
2. Each adjustment is applied uniformly to the whole of every selected
   page.
3. Adjustments combine: brightness, contrast and saturation are all
   applied together when more than one is changed from zero.
4. Text remains text and stays selectable; the adjustment changes colour
   values only.
5. Page size, page order, annotations and form fields are unchanged.
6. The exact set of adjustments beyond brightness, contrast and
   saturation (for example hue, temperature, or per-channel controls) is
   undetermined (§17): the inventory names this tool only as "Tune
   brightness, contrast, saturation and similar settings", and "similar
   settings" is not enumerated in the allowed inputs.

### 11.6 Edge / error cases

- All adjustments left at zero: the tool reports that nothing would
  change and does not produce an output file (or produces an identical
  copy — see §17).
- A page range naming pages that do not exist: rejected before running.

### 11.7 Black-box test vectors

1. Input: a 1-page PDF with a colour image. Action: set saturation to
   −100 (greyscale), all pages. Expected: output has 1 page; the page
   renders in greyscale; the text is still selectable.
2. Input: a 1-page PDF. Action: leave all adjustments at zero and run.
   Expected: the tool reports that nothing would change (see §11.6).

---

## T-EDT-12 — Background Color

**Phase: Later** (not in the research §8 Phase 1, 2, or 3 lists; "Colors"
is named in §1.1 under Edit & Annotate).

### 12.1 Purpose

Change the background colour of pages — for example to give a document a
coloured background or to replace a white background with a tinted one.

### 12.2 Inputs

- One PDF file (required).

### 12.3 Outputs

- One PDF file with the same page count, each selected page showing the
  chosen background colour behind its content.

### 12.4 Options and defaults

| Option | Values | Default |
|---|---|---|
| Background colour | A colour choice | Light grey |
| Pages | All pages / a page range | All pages |

### 12.5 Behaviour rules

1. The chosen colour is drawn behind all existing page content on each
   selected page. Existing text, images and annotations stay visible on
   top of it.
2. The background is part of the page content in the output, not an
   annotation.
3. The preview shows the colour on a sample page before the user runs
   the tool.
4. Running the tool twice replaces the background colour with the new
   choice rather than layering a second background. (Whether replacement
   is by removing the earlier background or by drawing over it is an
   implementation matter; the visible result is a single background
   colour.)
5. Page size, page order, text and images are unchanged.

### 12.6 Edge / error cases

- Choosing a background colour identical to the page's existing
  background: the tool runs and produces an output that looks unchanged;
  it is not treated as an error.
- A page range naming pages that do not exist: rejected before running.
- A background colour that makes existing text unreadable (for example
  black background with black text): the tool warns the user in the
  preview but still allows the run if the user confirms. (Whether the
  warning exists is undetermined, see §17.)

### 12.7 Black-box test vectors

1. Input: a 1-page PDF with black text on white. Action: set the
   background to light blue, all pages. Expected: output has 1 page; the
   page background is light blue; the text is unchanged and selectable.
2. Input: a 2-page PDF. Action: set a background colour on page 1 only.
   Expected: output has 2 pages; page 1 has the new background; page 2
   is unchanged.

---

## T-EDT-13 — Change Text Color

**Phase: Later** (not in the research §8 Phase 1, 2, or 3 lists; "Colors"
is named in §1.1 under Edit & Annotate).

### 13.1 Purpose

Change the colour of the text in a document — for example to make body
text a different colour throughout — without changing the wording or
layout.

### 13.2 Inputs

- One PDF file (required).

### 13.3 Outputs

- One PDF file with the same page count, the selected text recoloured.

### 13.4 Options and defaults

| Option | Values | Default |
|---|---|---|
| New text colour | A colour choice | Red |
| Scope | All text / text of one chosen colour only | All text |
| Pages | All pages / a page range | All pages |

### 13.5 Behaviour rules

1. With scope "All text", every text run on the selected pages is
   recoloured to the new colour.
2. With scope "one chosen colour only", only text currently rendered in
   the chosen source colour is recoloured; all other text is unchanged.
3. Recolouring changes colour values only: wording, font, size, position
   and line breaks are unchanged, and text stays selectable.
4. Text that is part of an image is not recoloured (it has no text layer).
5. Annotations and form-field text are not recoloured by this tool.
   (Whether form-field text is in scope is undetermined, see §17.)

### 13.6 Edge / error cases

- A document with no text layer (scanned images only): the tool reports
  that there is no text to recolour and produces no output file.
- Choosing a source colour that matches no text in the document: the tool
  reports that no text matched and produces no output file.
- A page range naming pages that do not exist: rejected before running.

### 13.7 Black-box test vectors

1. Input: a 1-page PDF with black body text. Action: change all text to
   red. Expected: output has 1 page; the text reads the same and is
   selectable; its colour is red.
2. Input: a 1-page PDF with black text and one blue heading. Action:
   recolour only blue text to green. Expected: output has 1 page; the
   heading is green; the black body text is unchanged.

---

## T-EDT-14 — Scanner Effect

**Phase: Later** (not in the research §8 Phase 1, 2, or 3 lists; this tool
is PUBLIC-PAGE status in the inventory, observed on the public tool
directory, not named in the research report).

### 14.1 Purpose

Give a PDF the look of a scanned paper document — as if the pages had
been printed and scanned — for a document that needs to look like a scan.

### 14.2 Inputs

- One PDF file (required).

### 14.3 Outputs

- One PDF file with the same page count, each selected page rendered
  with a scanned-paper appearance.

### 14.4 Options and defaults

| Option | Values | Default |
|---|---|---|
| Effect strength | Light / Medium / Strong | Medium |
| Pages | All pages / a page range | All pages |

### 14.5 Behaviour rules

1. The tool changes the visual rendering of each selected page so it
   looks like a scan: slightly uneven background tone and softened,
   slightly imperfect edges and text, as a scanned page would show.
2. The exact visual ingredients of the effect (which artefacts are added,
   and how strong each is at each strength level) are undetermined
   (§17): the allowed inputs name only the one-line purpose "Give a PDF
   the look of a scanned paper document" and give no further definition.
   This section must not invent a precise recipe; the recipe is a later
   spec decision.
3. Page size and page order are unchanged.
4. Whether the output text remains selectable document text or becomes
   an image is undetermined (§17) and must be decided before
   implementation, because it changes what the tool can be used for.

### 14.6 Edge / error cases

- A page range naming pages that do not exist: rejected before running.
- A document that is already a scanned image: the effect still applies;
  the tool does not refuse scanned inputs.

### 14.7 Black-box test vectors

1. Input: a 1-page clean digital PDF (black text on white). Action:
   apply the scanner effect at Medium strength. Expected: output has 1
   page; the page visibly differs from the input (scanned appearance);
   page size is unchanged.
2. Input: a 2-page PDF. Action: apply the effect to page 2 only.
   Expected: output has 2 pages; page 1 is unchanged; page 2 shows the
   scanned appearance.

---

## T-EDT-15 — Remove Annotations

**Phase: Later** (not in the research §8 Phase 1, 2, or 3 lists; named in
the UI/UX research Sejda catalogue and on the public tool directory).

### 15.1 Purpose

Strip annotations from a PDF — comments, highlights, links and similar
mark-up — leaving the document's own text and images untouched, so the
file reads clean.

### 15.2 Inputs

- One PDF file (required).

### 15.3 Outputs

- One PDF file with the same page count and the same page content,
  minus the removed annotations.

### 15.4 Options and defaults

| Option | Values | Default |
|---|---|---|
| Annotation types to remove | All types / only selected types (comments, highlights, links, drawings, stamps, free-text) | All types |
| Pages | All pages / a page range | All pages |

### 15.5 Behaviour rules

1. Every annotation of the selected types on the selected pages is
   removed from the output file.
2. Page text, images, form fields and document metadata are unchanged.
   (Whether form fields count as annotations for this tool is
   undetermined, see §17.)
3. Content that was drawn as part of the page (not stored as an
   annotation) is not removed: the tool removes annotations only, it
   does not erase page content.
4. Links are annotations: with links selected for removal, link
   annotations are removed, but the visible link text on the page stays.
5. If the input contains no annotations of the selected types, the tool
   reports that there was nothing to remove and produces no output file
   (or produces an identical copy — see §17).

### 15.6 Edge / error cases

- A document with no annotations at all: reported per rule 5.
- A page range naming pages that do not exist: rejected before running.
- Password-protected or modification-forbidden input: handled per §0.2.

### 15.7 Black-box test vectors

1. Input: a 1-page PDF containing one highlight annotation and one
   sticky-note comment. Action: remove all annotations. Expected:
   output has 1 page; it contains no annotations; the page text is
   unchanged and selectable.
2. Input: a 1-page PDF containing one highlight and one link annotation.
   Action: remove only highlights. Expected: output has 1 page; the
   highlight is gone; the link annotation is still present.

---

## T-EDT-16 — Remove Blank Pages

**Phase: 2** (research §8.2 Phase 2 list includes Remove blank pages;
§2.3 classes it as niche, 1 of 9 apps).

### 16.1 Purpose

Find pages with no content and delete them, so a document with accidental
blank pages (for example from a scan) becomes shorter without losing any
real content.

### 16.2 Inputs

- One PDF file (required).

### 16.3 Outputs

- One PDF file containing only the non-blank pages, in their original
  order. If no blank pages are found, no output file is produced and the
  tool reports that.

### 16.4 Options and defaults

| Option | Values | Default |
|---|---|---|
| What counts as blank | Strictly empty / allow near-blank (see rule 2) | Strictly empty |
| Preview before deleting | Show the list of pages to delete and ask for confirmation / delete immediately | Show the list and ask |

### 16.5 Behaviour rules

1. The tool examines every page and classifies it as blank or non-blank.
2. **Strictly empty:** a page is blank only if it contains no text, no
   images, no drawings and no annotations. A page with only a page
   number, a header/footer, or a watermark counts as non-blank under the
   strict definition.
3. **Near-blank:** the allowed inputs do not define what "near-blank"
   means (for example, how much faint content still counts as blank).
   The threshold and the definition are undetermined (§17). Until they
   are defined, only the strict definition is specified.
4. Before deleting, the tool shows the list of pages it found blank (page
   numbers) and asks the user to confirm. The user can un-select pages
   from the list to keep them.
5. Deleting pages renumbers the remaining pages; bookmarks pointing at
   deleted pages are handled as undetermined (§17).
6. Page content of the kept pages is unchanged.

### 16.6 Edge / error cases

- A document with no blank pages: the tool reports that none were found
  and produces no output file.
- A document where every page is blank: the tool refuses to delete all
  pages (the output would be an empty document) and explains why.
- A page containing only an annotation (for example a lone comment) on
  an otherwise empty page: under the strict definition it is non-blank
  (rule 2); the tool reports it as kept.

### 16.7 Black-box test vectors

1. Input: a 5-page PDF where pages 2 and 4 are completely empty.
   Action: remove blank pages, confirm. Expected: output has 3 pages,
   containing the original pages 1, 3 and 5 in order, with content
   unchanged.
2. Input: a 3-page PDF with no blank pages. Action: remove blank pages.
   Expected: the tool reports that no blank pages were found and produces
   no output file.
3. Input: a 2-page PDF where both pages are empty. Action: remove blank
   pages. Expected: the tool refuses to delete all pages and explains
   why; no output file is produced.

---

## Phase summary

| Phase | Tools | Count |
|---|---|---|
| Phase 1/2 | T-EDT-01 PDF Editor (annotation subset) | 1 |
| Phase 2 | T-EDT-03 Crop PDF, T-EDT-04 Add Watermark, T-EDT-09 PDF Form Filler, T-EDT-16 Remove Blank Pages | 4 |
| Phase 3 / DEFERRED | T-EDT-02 Edit PDF Text (true in-place editing with reflow), T-EDT-08 Create PDF Form | 2 |
| Later (not in §8 Phases 1–3) | T-EDT-05 Add Stamps, T-EDT-06 Header & Footer, T-EDT-07 Sign PDF, T-EDT-10 Invert Colors, T-EDT-11 Adjust Colors, T-EDT-12 Background Color, T-EDT-13 Change Text Color, T-EDT-14 Scanner Effect, T-EDT-15 Remove Annotations | 9 |
| **Total** | | **16** |

---

## 17. UNDETERMINED

Behaviours the allowed inputs do not determine. None of these is invented
in this document; each needs a later spec decision (or a feasibility spike)
before implementation.

1. **Tool-page pattern source.** `spec/ui-spec.md` did not exist when this
   document was written, so §0.1 follows the per-tool page pattern in the
   research report §3.2. If `ui-spec.md` later differs, this document must
   be reconciled with it.
2. **Output file-name suffixes.** The exact suffix appended to each tool's
   output file name (§0.2 rule 5) is not specified in the allowed inputs.
3. **T-EDT-01 — viewer layout.** Whether the editor shows one page at a
   time or a continuous scroll of pages is not determined by the allowed
   inputs.
4. **T-EDT-01 — annotation author name.** Whether an author name is
   attached to annotations, what its default is, and where it is stored
   are not determined.
5. **T-EDT-01 — shapes.** Whether shape annotations are filled, outline-
   only, or offer a fill choice is not determined.
6. **T-EDT-01 — scale limits.** Maximum document size / page count the
   editor must handle, and rendering behaviour for very large documents
   beyond on-demand page rendering, are not determined.
7. **T-EDT-02 — overflow.** What happens when edited text no longer fits
   in its paragraph's area (clip, grow over neighbours, or refuse the
   edit) is not determined.
8. **T-EDT-02 — unavailable fonts.** Behaviour when the paragraph's font
   is not embedded and not available on the system is not determined.
9. **T-EDT-02 — scope limits.** Behaviour for paragraphs spanning a page
   break, and for text inside form fields, is not determined.
10. **T-EDT-02 — feasibility.** No engine path is identified in the
    allowed inputs: research §7.2 states Rust has no good path for true
    text editing/reflow. A feasibility spike must precede any schedule.
11. **T-EDT-03 — annotations on cropped pages.** How every reader treats
    annotations clipped by a crop is not determined; the rule in §3.5.7
    states the intended behaviour only.
12. **T-EDT-05 — built-in stamp set.** Which stamps the built-in set
    contains is not determined by the allowed inputs.
13. **T-EDT-06 — header/footer overlap.** Behaviour when page content
    already reaches into the header/footer margin is not determined.
14. **T-EDT-06 — different first page.** Whether "different first page"
    means no header/footer on page 1 or a different text on page 1 is not
    determined.
15. **T-EDT-06 — placeholders.** The exact placeholder syntax for page
    number and total page count is not determined.
16. **T-EDT-06 — long text.** Behaviour when header/footer text is too
    long to fit on one line is not determined.
17. **T-EDT-07 — signature storage.** Whether created signatures are
    stored for reuse, where, and for how long are not determined.
18. **T-EDT-07 — typed signature font.** Which handwriting-style font is
    used for typed signatures is not determined.
19. **T-EDT-07 — phase tension.** "Fill & Sign / e-sign" is table-stakes
    (9/9 apps, research §2.2–§2.3) but the §8 phased plan does not place
    visual signing in Phase 1 or 2. Whether visual signing should be
    promoted into Phase 2 needs a roadmap decision; this spec does not
    promote it on its own.
20. **T-EDT-08 — tab order editing.** Whether the user can change field
    tab order (beyond the default placement order) is not determined.
21. **T-EDT-08 — editing existing forms.** Whether opening a PDF that
    already contains form fields and editing them is in scope for Phase 3
    is not determined.
22. **T-EDT-09 — XFA forms.** The inventory states this tool covers XFA
    forms, but the allowed inputs give no engine guidance on how XFA
    forms are rendered or filled, or whether the Phase 2 engine supports
    them at all.
23. **T-EDT-10 — images.** Whether embedded images are inverted, and the
    exact meaning of the "Invert images as well" option, are not
    determined by the allowed inputs.
24. **T-EDT-10 — round-trip fidelity.** Whether inverting twice returns
    colours exactly to the original is not determined.
25. **T-EDT-11 — extra adjustments.** Which adjustments beyond brightness,
    contrast and saturation exist ("similar settings") is not determined.
26. **T-EDT-11 — all-zero run.** Whether running with all adjustments at
    zero produces an identical copy or is refused is not fully determined;
    §11.6 states the preferred behaviour (refuse with an explanation)
    as a spec choice to be confirmed.
27. **T-EDT-12 — low-contrast warning.** Whether the tool warns when the
    chosen background colour makes existing text unreadable is not
    determined.
28. **T-EDT-13 — form-field text.** Whether form-field text is recoloured
    by this tool is not determined.
29. **T-EDT-14 — effect recipe.** The visual ingredients of the scanner
    effect and their strength at each level are not determined; the
    allowed inputs give only the one-line purpose.
30. **T-EDT-14 — text selectability.** Whether output text remains
    selectable document text or becomes an image is not determined and
    must be decided before implementation.
31. **T-EDT-15 — form fields.** Whether form fields count as annotations
    for removal is not determined.
32. **T-EDT-15 — no-op run.** Whether a run that finds nothing to remove
    produces an identical copy or no output file is not fully determined;
    §15.5 rule 5 states the preferred behaviour (report, no file) as a
    spec choice to be confirmed.
33. **T-EDT-16 — near-blank definition.** What counts as "near-blank"
    (thresholds, faint content, speckles) is not determined.
34. **T-EDT-16 — bookmarks.** How bookmarks pointing at deleted pages are
    handled is not determined.

---

*End of Edit & Annotate spec. Sources: `spec/inventory.md` §3;
`RESEARCH-OPTION-1-CLEANROOM.md` §1.1, §1.2, §2, §7, §8. No file under
`~/workspace/cit-pdf-fork/` was opened. No code was written. All wording
is freshly composed functional description.*
