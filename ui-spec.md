PDF All in One 247 Functional Spec v1.0 — 2026-12-04 — Apache-2.0 (spec text)

# UI Specification — Home, Search, Tool Pages, Recents, Onboarding, i18n

## Scope and status

This document is the UI specification for PDF All in One 247, a desktop application
that runs locally on the user's machine. It defines, in functional terms only,
how a user finds a tool, opens it, runs it, and gets back to the next job.
It is the standard that every tool-group specification references for the
per-tool page pattern (see §5): a group spec describes what its tools *do*;
it does not re-describe the page chrome, the file list, the options panel,
the run button, or the result panel, because those are defined here, once,
for all 126 tools.

This spec contains no code and no copied interface text from any existing
application. All wording below is freshly composed functional description.
Where a screen needs a label, this spec states what the label must convey,
not a slogan to reproduce. Final display wording in each of the 12 supported
languages is a translation task (see §8), not a copy task.

Inputs used: the UI/UX research report, §10 (information-architecture
proposal), and `spec/inventory.md` (the 126-tool list, spec IDs `T-*`).
Nothing was taken from any existing application's source or locale files.

Reading guide: §1 states the goals and the pass/fail tests. §2 places all
126 tools in the browse taxonomy. §3 defines search. §4 defines the Home
screen. §5 defines the one tool-page pattern. §6 defines recents and
favourites. §7 defines onboarding. §8 defines language handling. §9 defines
keyboard access, accessibility, the acceptance test, and the patterns this
app deliberately does not copy. §10 lists what the research did not settle.

---

## 1. Design goals and the design test

### 1.1 The problem this spec fixes

The product decision behind this app is that the previous interface was
messy and tools were hard to find: a new user could not tell where a job
lived, and a returning user had to hunt again every time. This spec treats
findability as a functional requirement, not a cosmetic preference. Every
rule below exists to remove one cause of that complaint:

- Too many tools shown at once, with no order a user can predict.
- Tools grouped under vague headings that do not match the words a user
  would use for their own job.
- A miscellaneous bucket where tools go to disappear.
- No way to reach a tool by typing what the user wants to achieve.
- No memory of what the user already uses, so every session starts over.
- Tool pages that each behave differently, so learning one tool does not
  help with the next.

### 1.2 Design goals

1. **One obvious way in for a first-time user.** The most common jobs are
   visible without scrolling, without typing, and without knowing any tool
   name.
2. **One fast way in for a returning user.** The tool they use most is
   reachable in one click or two keystrokes, every session.
3. **Three independent ways in, always available.** Search, browse by
   task group, and favourites/recents. If one fails, another succeeds
   without scrolling or backtracking.
4. **One home per tool.** Every tool lives in exactly one browse category
   (§2). It may be *found* through many search terms, but it is *listed*
   in one place only, so a user who browses always finds it in the same
   place.
5. **One page pattern for every tool.** Learn the pattern once; every tool
   after that is only a new set of options, never a new layout (§5).
6. **File-first, not tool-first, when a file is already in hand.** Dropping
   a file asks what the user wants to do with that file, instead of
   forcing the user to pick a tool first and then find the file again.
7. **Nothing empty on screen.** A section with nothing in it is hidden,
   not shown with an apologetic placeholder (see §4.7 and §6).
8. **Local and offline by default.** Favourites, recents, and recent files
   are stored on the user's machine. No account is required to use any
   of the mechanisms in this spec.

### 1.3 The design test (acceptance criteria)

These are pass/fail tests, run on a first-time user profile (no favourites,
no recents, no files seeded) and on a returning profile separately:

- **T1 — First-time find, under 10 seconds.** A person who has never seen
  the app, asked to merge two PDFs, reaches the Merge tool page in under
  10 seconds, without help. The timed walkthrough is specified in §9.3.
  The same test is repeated for Compress and for PDF-to-Word.
- **T2 — Returning reach, 1 click or 2 keystrokes.** A returning user
  reaches their most-used tool in one click (favourite, recent, or Most
  Popular card) or by opening the command palette and typing two
  characters, then confirming.
- **T3 — Unknown tool, still found.** A user who does not know the tool
  name, and types only what they want to achieve in plain words (for
  example, a sentence about making a file smaller so it can be emailed),
  is shown the right tool as the first search result.
- **T4 — Wrong guess, still recovered.** A user who opens the wrong tool
  can get back to Home and to the right tool without re-reading any
  instructions, using only Back and search.
- **T5 — No dead ends.** No screen in the app shows a bare failure message
  with no next step. Every empty or no-match state offers at least one
  concrete action (see §3.6 and §4.7).

---

## 2. Categories — six task groups plus All Tools

### 2.1 The tension, stated plainly

The research proposed six categories holding roughly four to six tools
each — a total of about 24 to 36 tools. This application has 126 tools
(`spec/inventory.md`). The proposal's category *names* and *direction
rules* are kept, because they are the part the evidence supports. Its
tool budget is not kept, because it cannot hold 126 tools. This spec
resolves the tension as follows, and this resolution is binding:

1. **The six categories stay, and they hold more tools.** Each category
   holds between 12 and 33 tools (see §2.3). A category is not a flat
   list: inside a category, tools are grouped into collapsible
   subsections of 3–8 tools each, so no single expanded view ever shows
   more than about 8 tool cards at once (§2.4).
2. **Search is the primary finder, not browsing.** Browsing is the
   fallback for users who want to explore; search is the mechanism a
   user is expected to use for any tool outside the most popular few
   (§3). The Home screen is designed so that search is the most
   prominent element on it (§4.1).
3. **No seventh category is created.** There is no "Others", "General",
   "Advanced", or "Miscellaneous" bucket. Every tool has a real home
   under one of the six task groups. Two inventory entries fit their
   assigned home weakly; those two are flagged in §2.5 and in §10
   rather than hidden in a junk drawer.
4. **The Most Popular six and the task chips carry the first session.**
   A first-time user never needs to browse a 33-tool category: the six
   most common jobs are on the Home screen above the fold (§4).

### 2.2 The six categories

| # | Category | Rule for what belongs here | Direction / scope rule |
|---|---|---|---|
| 1 | Organize Pages | Changes the page-level structure of a PDF: its order, its pages, its bookmarks, its layers, what is attached to it, how its pages are numbered or sized. The document's visible content is not rewritten; its assembly is. | Input is a PDF; output is a PDF with a different structure. |
| 2 | Convert to PDF | Produces a PDF from something that is not a PDF. | Input is not a PDF; output is a PDF. |
| 3 | Convert from PDF | Produces something that is not a PDF from a PDF. | Input is a PDF; output is not a PDF. |
| 4 | Edit & Annotate | Changes the visible content of a PDF or adds marks to it: text, images, cropping, stamps, headers and footers, forms, colour, or a visible signature. Includes opening a PDF to read and mark it up. | Input is a PDF; output is a PDF with changed visible content. |
| 5 | Optimize & Repair | Makes a PDF smaller, cleaner, straighter, faster to open, or usable again: compression, archival conversion, deskew, repair, flattening, removing blank pages, making scanned pages searchable. | Input is a PDF; output is a PDF that is smaller, cleaner, or usable. The job is about the file, not about what it says. |
| 6 | Secure & Share | Controls who can open, change, copy, print, or trust a PDF, and describes it for sharing: passwords, permissions, certificates, timestamps, sanitising, and document properties. | Input is a PDF; output is a PDF with different access or trust properties, or a report about those properties. |

Notes on boundaries, because the boundaries are where users get lost:

- **Convert direction is decided by the output, not the input alone.**
  A tool whose output is a PDF belongs in Convert to PDF even if its
  input is an image, a document, or an e-book. A tool whose output is
  not a PDF belongs in Convert from PDF even if the output is another
  document format. Two deliberate exceptions are recorded in §2.5:
  PDF-to-PDF/A and PDF-to-Greyscale both output a PDF, but are placed
  by function (archival standard; colour removal) rather than by
  direction, and the reason is stated there.
- **Visible signature vs certificate signature.** A drawn, typed, or
  uploaded signature that appears on the page belongs in Edit &
  Annotate (it changes visible content). A certificate-based digital
  signature, its validation, and its timestamp belong in Secure & Share
  (they change trust properties). The two are different jobs and must
  not be merged into one card.
- **Metadata.** Viewing or changing document properties (author, title)
  belongs in Secure & Share, because properties travel with the file
  when it is shared and are part of what a recipient sees about it.
  Removing metadata entirely (stripping it for privacy) also belongs
  in Secure & Share.
- **Bookmarks, layers, attachments.** These describe or carry the
  document's structure, so they belong in Organize Pages, not in Edit
  or Secure.
- **Page numbers and labels.** Numbering pages is a structural act
  (it changes the assembly, not the wording), so it belongs in
  Organize Pages.
- **The viewer.** Opening a PDF to read it is not a conversion, an edit,
  or a security act. It is placed in Edit & Annotate (§2.5) because
  the viewer is the surface where annotation happens; this placement
  is flagged as provisional in §10.

### 2.3 Category sizes

| Category | Tools |
|---|---|
| Organize Pages | 30 |
| Convert to PDF | 33 |
| Convert from PDF | 18 |
| Edit & Annotate | 18 |
| Optimize & Repair | 15 |
| Secure & Share | 12 |
| **Total** | **126** |

### 2.4 Collapsible subsections inside a category

Because no category may present itself as one flat list of 12–33 cards,
each category is divided into collapsible subsections. Rules:

- A subsection holds 3–8 tools that share one sub-task (for example,
  inside Convert to PDF: office documents; images; data and text;
  e-books and other formats).
- A subsection heading states the sub-task and the tool count.
- Subsections are collapsed by default except the first subsection of a
  category, which is expanded on first opening. Expanding one subsection
  does not collapse the others.
- Collapsed/expanded state is remembered per category across sessions,
  stored locally.
- A category heading always shows the category name and the total tool
  count for that category.
- The "All tools" view lists the same six categories in the same order,
  with the same subsections, on one scrollable page. It is a browse view,
  not a search view: it does not replace the command palette (§3).
- Subsection groupings are a presentation device only. They do not
  change a tool's category, its registry entry, or its search behaviour.

Suggested subsection groupings (binding in structure, advisory in exact
wording — the implementing team may rename a subsection heading if the
sub-task it states stays the same):

- **Organize Pages (30):** Join and split (Merge, Split, Multi Tool,
  Extract Pages, Delete Pages, Duplicate & Organize, Add Blank Page,
  Reverse Pages); Turn and arrange (Rotate, Rotate by Custom Degrees,
  Alternate & Mix, Duplex Collate, Divide Pages, N-Up, Booklet,
  Posterize, Combine to Single Page, Overlay); Attachments, layers and
  bookmarks (Add / Extract / Edit Attachments, Layers, Edit Bookmarks,
  Table of Contents); Numbering and sizing (Page Numbers, Page Labels,
  Bates Numbering, Fix Page Size).
- **Convert to PDF (33):** Office documents (Word, Excel, PowerPoint,
  RTF, ODT, ODS, ODP, ODG, WPD, WPS, Pages, PUB, VSD); Images (JPG,
  PNG, WebP, SVG, BMP, HEIC, TIFF, Images to PDF, PSD); Data and text
  (Text, Markdown, JSON, XML, CSV); Books and other files (EPUB, MOBI,
  FB2, CBZ, XPS, Email, PSD is listed under Images — see mapping table).
- **Convert from PDF (18):** To images (JPG, PNG, WebP, BMP, TIFF,
  SVG); To editable documents and data (Word, Excel, CSV, JSON,
  Markdown, Text); To packages and extracts (CBZ, ZIP, Extract Images,
  Extract Tables, Prepare for AI); Appearance change with a non-PDF
  result is not in this group — Greyscale stays here by the exception
  in §2.5.
- **Edit & Annotate (18):** Edit and view (Viewer, Editor, Edit Text,
  Form Filler, Create Form); Page appearance (Crop, Watermark, Stamps,
  Header & Footer, Background Colour, Text Colour, Adjust Colours,
  Invert Colours, Scanner Effect); Clean up (Remove Annotations,
  Remove Blank Pages); Sign visibly (Sign PDF).
- **Optimize & Repair (15):** Shrink (Compress, Compress to 100 KB,
  200 KB, 500 KB, 1 MB, 2 MB, Compress for Email — grouped as one
  target-size subsection, see §2.5); Make usable (OCR, Deskew, Repair,
  Linearize, Rasterize, Font to Outline, PDF/A).
- **Secure & Share (12):** Lock and unlock (Protect, Unlock, Change
  Permissions, Remove Restrictions); Trust (Digital Signature, Validate
  Signature, Timestamp); Clean and describe (Flatten, Sanitize, Remove
  Metadata, View Metadata, Edit Metadata).

### 2.5 Placement decisions that need a reader's attention

Three placements in the mapping table are judgement calls, not
mechanical applications of the direction rule. Each is recorded here so
a later reviewer can move the tool deliberately, with the count effect
stated, rather than discovering a silent inconsistency:

- **PDF to PDF/A (T-CMP-08)** is placed in Optimize & Repair, although
  the research's example list put it under Convert from PDF. Reason:
  its job is to bring a PDF into compliance with an archival standard;
  the user wants a better PDF, not a different format. Moving it to
  Convert from PDF would make that category 19 and Optimize 14.
- **PDF to Greyscale (T-CFP-15)** is placed in Convert from PDF, per
  the inventory, although its output is a PDF. Reason recorded in the
  inventory: it is grouped with the other PDF-to-X extractions. This
  is the weakest direction-rule exception in the table; a reviewer may
  move it to Optimize & Repair (where colour removal sits naturally
  beside Rasterize) — that would make Convert from PDF 17 and
  Optimize 16. Either home is defensible; the spec keeps the
  inventory's home so the counts reconcile, and flags the alternative
  in §10.
- **View PDF (T-VEW-01)** is placed in Edit & Annotate, because the
  viewer is the surface from which annotation starts. It is the only
  tool in the table whose home is chosen by adjacency rather than by
  function. If a dedicated viewer shell is built, this entry should be
  revisited (§10).
- **PDF Workflow Builder (T-OTH-01)** is placed in Organize Pages: it
  organises tools into a sequence, which is an organising job. This is
  the second-weakest fit in the table; it is a chain of tools, not a
  page operation. It is kept here rather than in a junk drawer, and
  flagged in §10.
- **WASM Settings (T-OTH-02)** is placed in Optimize & Repair: it
  chooses where the processing modules load from, which affects
  processing speed and availability. It is not a normal tool card: see
  §2.6. Its placement is flagged in §10.
- **Sign PDF (T-EDT-07, visible signature)** stays in Edit & Annotate
  while Digital Signature (T-SEC-08) sits in Secure & Share. This split
  is deliberate (§2.2) and must survive translation: the two tools must
  not be given the same display name in any language.

### 2.6 Two entries that are not ordinary tool cards

- **View PDF (T-VEW-01)** is the viewer. It must be reachable from
  search, from its category, from Recent Files, and from any result
  panel's Open action. It is not required to have the standard options
  panel of §5.3 when opened only to read; when opened to annotate, it
  follows the Editor pattern instead.
- **WASM Settings (T-OTH-02)** is a settings page, not a job. It must
  be reachable from search and from Settings, and it must not occupy a
  card in the Most Popular row, the Favourites row, or the Home
  category sections. In the All Tools view it appears at the end of
  its category subsection, visually marked as a settings entry rather
  than a tool card. It is counted in the 126 for inventory purposes;
  it is not counted as a tool a user would "run" in the sense of §5.

### 2.7 Complete mapping table — all 126 tools, one home each

Every row below gives the spec ID from `inventory.md`, the tool name,
and exactly one of the six UI categories. Coverage is 126/126. No tool
appears twice; no tool is left unplaced; there is no "Others" row.

#### 2.7.1 Organize Pages — 30 tools

| Spec ID | Tool name | UI category |
|---|---|---|
| T-ORG-01 | Merge PDF | Organize Pages |
| T-ORG-02 | Split PDF | Organize Pages |
| T-ORG-03 | PDF Multi Tool | Organize Pages |
| T-ORG-04 | Duplicate & Organize | Organize Pages |
| T-ORG-05 | Extract Pages | Organize Pages |
| T-ORG-06 | Delete Pages | Organize Pages |
| T-ORG-07 | Add Blank Page | Organize Pages |
| T-ORG-08 | Reverse Pages | Organize Pages |
| T-ORG-09 | Rotate PDF | Organize Pages |
| T-ORG-10 | Rotate by Custom Degrees | Organize Pages |
| T-ORG-11 | Alternate & Mix | Organize Pages |
| T-ORG-12 | Duplex Collate | Organize Pages |
| T-ORG-13 | Divide Pages | Organize Pages |
| T-ORG-14 | N-Up PDF | Organize Pages |
| T-ORG-15 | PDF Booklet | Organize Pages |
| T-ORG-16 | Posterize PDF | Organize Pages |
| T-ORG-17 | Combine to Single Page | Organize Pages |
| T-ORG-18 | PDF Overlay | Organize Pages |
| T-ORG-19 | Add Attachments | Organize Pages |
| T-ORG-20 | Extract Attachments | Organize Pages |
| T-ORG-21 | Edit Attachments | Organize Pages |
| T-ORG-22 | PDF OCG (Layers) | Organize Pages |
| T-ORG-23 | Edit Bookmarks | Organize Pages |
| T-ORG-24 | Table of Contents | Organize Pages |
| T-ORG-25 | Page Numbers | Organize Pages |
| T-ORG-26 | Add Page Labels | Organize Pages |
| T-ORG-27 | Bates Numbering | Organize Pages |
| T-ORG-28 | Fix Page Size | Organize Pages |
| T-VEW-05 | Page Dimensions | Organize Pages |
| T-OTH-01 | PDF Workflow Builder | Organize Pages |

#### 2.7.2 Convert to PDF — 33 tools

| Spec ID | Tool name | UI category |
|---|---|---|
| T-C2P-01 | Word to PDF | Convert to PDF |
| T-C2P-02 | Excel to PDF | Convert to PDF |
| T-C2P-03 | PowerPoint to PDF | Convert to PDF |
| T-C2P-04 | JPG to PDF | Convert to PDF |
| T-C2P-05 | PNG to PDF | Convert to PDF |
| T-C2P-06 | WebP to PDF | Convert to PDF |
| T-C2P-07 | SVG to PDF | Convert to PDF |
| T-C2P-08 | BMP to PDF | Convert to PDF |
| T-C2P-09 | HEIC to PDF | Convert to PDF |
| T-C2P-10 | TIFF to PDF | Convert to PDF |
| T-C2P-11 | Images to PDF | Convert to PDF |
| T-C2P-12 | Text to PDF | Convert to PDF |
| T-C2P-13 | Markdown to PDF | Convert to PDF |
| T-C2P-14 | JSON to PDF | Convert to PDF |
| T-C2P-15 | XML to PDF | Convert to PDF |
| T-C2P-16 | CSV to PDF | Convert to PDF |
| T-C2P-17 | RTF to PDF | Convert to PDF |
| T-C2P-18 | ODT to PDF | Convert to PDF |
| T-C2P-19 | ODS to PDF | Convert to PDF |
| T-C2P-20 | ODP to PDF | Convert to PDF |
| T-C2P-21 | ODG to PDF | Convert to PDF |
| T-C2P-22 | EPUB to PDF | Convert to PDF |
| T-C2P-23 | MOBI to PDF | Convert to PDF |
| T-C2P-24 | FB2 to PDF | Convert to PDF |
| T-C2P-25 | CBZ to PDF | Convert to PDF |
| T-C2P-26 | XPS to PDF | Convert to PDF |
| T-C2P-27 | Email to PDF | Convert to PDF |
| T-C2P-28 | WPD to PDF | Convert to PDF |
| T-C2P-29 | WPS to PDF | Convert to PDF |
| T-C2P-30 | Pages to PDF | Convert to PDF |
| T-C2P-31 | PUB to PDF | Convert to PDF |
| T-C2P-32 | VSD to PDF | Convert to PDF |
| T-C2P-33 | PSD to PDF | Convert to PDF |

#### 2.7.3 Convert from PDF — 18 tools

| Spec ID | Tool name | UI category |
|---|---|---|
| T-CFP-01 | PDF to JPG | Convert from PDF |
| T-CFP-02 | PDF to PNG | Convert from PDF |
| T-CFP-03 | PDF to WebP | Convert from PDF |
| T-CFP-04 | PDF to BMP | Convert from PDF |
| T-CFP-05 | PDF to TIFF | Convert from PDF |
| T-CFP-06 | PDF to SVG | Convert from PDF |
| T-CFP-07 | PDF to Word | Convert from PDF |
| T-CFP-08 | PDF to Excel | Convert from PDF |
| T-CFP-09 | PDF to CSV | Convert from PDF |
| T-CFP-10 | PDF to JSON | Convert from PDF |
| T-CFP-11 | PDF to Markdown | Convert from PDF |
| T-CFP-12 | PDF to Text | Convert from PDF |
| T-CFP-13 | PDF to CBZ | Convert from PDF |
| T-CFP-14 | PDFs to ZIP | Convert from PDF |
| T-CFP-15 | PDF to Greyscale | Convert from PDF |
| T-OCR-02 | Extract Images | Convert from PDF |
| T-OCR-03 | Extract Tables | Convert from PDF |
| T-OCR-04 | Prepare PDF for AI | Convert from PDF |

#### 2.7.4 Edit & Annotate — 18 tools

| Spec ID | Tool name | UI category |
|---|---|---|
| T-VEW-01 | View PDF | Edit & Annotate |
| T-VEW-02 | Compare PDFs | Edit & Annotate |
| T-EDT-01 | PDF Editor | Edit & Annotate |
| T-EDT-02 | Edit PDF Text | Edit & Annotate |
| T-EDT-03 | Crop PDF | Edit & Annotate |
| T-EDT-04 | Add Watermark | Edit & Annotate |
| T-EDT-05 | Add Stamps | Edit & Annotate |
| T-EDT-06 | Header & Footer | Edit & Annotate |
| T-EDT-07 | Sign PDF | Edit & Annotate |
| T-EDT-08 | Create PDF Form | Edit & Annotate |
| T-EDT-09 | PDF Form Filler | Edit & Annotate |
| T-EDT-10 | Invert Colors | Edit & Annotate |
| T-EDT-11 | Adjust Colors | Edit & Annotate |
| T-EDT-12 | Background Color | Edit & Annotate |
| T-EDT-13 | Change Text Color | Edit & Annotate |
| T-EDT-14 | Scanner Effect | Edit & Annotate |
| T-EDT-15 | Remove Annotations | Edit & Annotate |
| T-EDT-16 | Remove Blank Pages | Edit & Annotate |

#### 2.7.5 Optimize & Repair — 15 tools

| Spec ID | Tool name | UI category |
|---|---|---|
| T-CMP-01 | Compress PDF | Optimize & Repair |
| T-CMP-02 | Compress to 100 KB | Optimize & Repair |
| T-CMP-03 | Compress to 200 KB | Optimize & Repair |
| T-CMP-04 | Compress to 500 KB | Optimize & Repair |
| T-CMP-05 | Compress to 1 MB | Optimize & Repair |
| T-CMP-06 | Compress to 2 MB | Optimize & Repair |
| T-CMP-07 | Compress for Email | Optimize & Repair |
| T-CMP-08 | PDF to PDF/A | Optimize & Repair |
| T-CMP-09 | Linearize PDF | Optimize & Repair |
| T-CMP-10 | Rasterize PDF | Optimize & Repair |
| T-CMP-11 | Deskew PDF | Optimize & Repair |
| T-CMP-12 | Font to Outline | Optimize & Repair |
| T-CMP-13 | Repair PDF | Optimize & Repair |
| T-OCR-01 | OCR PDF | Optimize & Repair |
| T-OTH-02 | WASM Settings | Optimize & Repair |

#### 2.7.6 Secure & Share — 12 tools

| Spec ID | Tool name | UI category |
|---|---|---|
| T-SEC-01 | Protect PDF | Secure & Share |
| T-SEC-02 | Unlock PDF | Secure & Share |
| T-SEC-03 | Change Permissions | Secure & Share |
| T-SEC-04 | Flatten PDF | Secure & Share |
| T-SEC-05 | Sanitize PDF | Secure & Share |
| T-SEC-06 | Remove Metadata | Secure & Share |
| T-SEC-07 | Remove Restrictions | Secure & Share |
| T-SEC-08 | Digital Signature | Secure & Share |
| T-SEC-09 | Validate Signature | Secure & Share |
| T-SEC-10 | Timestamp PDF | Secure & Share |
| T-VEW-03 | View Metadata | Secure & Share |
| T-VEW-04 | Edit Metadata | Secure & Share |

**Coverage check:** 30 + 33 + 18 + 18 + 15 + 12 = 126. Every spec ID
in `inventory.md` appears exactly once above. The six compress
target-size variants (T-CMP-02–T-CMP-07) are separate registry entries
and separate search results, grouped together in one collapsible
subsection; each opens the Compress page with that target already
selected (see §5.3 and §10).

---

## 3. Search — the command palette as the primary finder

Search is the primary finder for any tool outside the most popular few.
Browsing (§2, §4.6) is the secondary path. This section is binding on
behaviour; the exact visual styling of the palette is not specified here.

### 3.1 Triggers

- **Keyboard, everywhere:** `Ctrl+K` on Windows and Linux, `Cmd+K` on
  macOS. Works from Home, from any tool page, from All Tools, and from
  Settings. It never requires the user to click into a field first.
- **Keyboard, Home only:** the `/` key when the Home screen is focused
  opens the palette. On a tool page, `/` types into whatever field has
  focus and must not open the palette.
- **Pointer:** clicking the search field pinned at the top of every
  screen (§4.1) opens the palette. The field is a real input: typing in
  it directly is equivalent to opening the palette and typing there.
- **Hint:** the search field's placeholder text states the shortcut in
  words (the key combination for the current platform). The hint is
  visible without hovering and without opening the palette.

### 3.2 Overlay behaviour

- Search opens as an overlay (a command palette) centred near the top
  of the window, above the current screen. It does not navigate away
  from the current screen, hide it, or replace it with a filtered list.
  Closing the palette returns the user to exactly the screen they were
  on, unchanged.
- Results update on every keystroke. No Enter key is required to start
  searching, and no separate search button exists.
- At most 8 results are shown at once. If more match, the list scrolls
  inside the palette; the palette itself does not grow to cover the
  whole window.
- Keyboard navigation: Up/Down moves the selection; Enter opens the
  selected tool; Escape closes the palette without opening anything.
  The first result is selected by default when the query is non-empty,
  so typing followed by Enter opens the top result.
- Each result shows, in order: the tool name; its category, shown as a
  small secondary label; and its one-line description. A favourited
  tool shows a star marker in its result row.
- When a format query matches tools in both convert directions, the
  results are grouped under two group headings, "to PDF" first, then
  "from PDF", so the user can see the direction at a glance.
- When a category name matches, the matching category is shown as a
  group heading with its tools beneath it, rather than as a single row.
- The palette closes after a tool is opened. Opening a tool from the
  palette counts as a use for recents only when that tool's Run later
  completes successfully (§6.2), not when it is merely opened.

### 3.3 Match ranking (highest to lowest)

Ranking is applied in this order. Within the same rank, the boost rules
of §3.5 apply.

1. **Exact and prefix match on the tool name.** Typing the first letters
   of a tool name returns that tool first.
2. **Synonyms.** Every tool carries a synonym list in its registry entry
   (§3.7). A synonym match ranks below a name match and above a task
   match. Example classes of synonym, not an exhaustive list: combining
   words for Merge; shrinking / making smaller / reducing size for
   Compress; separating / cutting for Split.
3. **Task phrases.** Every tool carries one plain-language task sentence
   (§3.7) stating what a user wants to achieve with it. Matching words
   in that sentence returns the tool. A query phrased as a job ("make
   this file smaller so I can send it") must return the right tool
   first, even if the user never typed the tool's name.
4. **File formats and extensions.** Typing a format name or extension
   (word, docx, jpg, png, and equivalents) returns the conversion
   tools for that format in both directions, grouped as in §3.2.
   Format matching ranks below task matching when the query also
   matches a task sentence.
5. **Category names.** Typing a category name returns that category as
   a group heading with its tools beneath it (§3.2).

### 3.4 Fuzzy tolerance

- Matching is case-insensitive.
- Matching is diacritic-insensitive: a query typed without accents
  matches a name or keyword written with them, and vice versa. This
  applies in every supported language, not only Vietnamese.
- One typo is tolerated: a single wrong, missing, extra, or transposed
  character in a query word still matches the intended tool. Two or
  more errors in the same short word do not have to match.
- Fuzzy matching never outranks an exact match. If a query matches one
  tool exactly and another only fuzzily, the exact match ranks first.

### 3.5 Recents and favourites boost

- On an equal text match, a tool the user has used before ranks above a
  tool they have never used.
- On an equal text match, a favourited tool ranks above a non-favourited
  tool that has been used, and both rank above an unused tool.
- Boosting changes order only; it never hides a better text match. A
  strong name match for an unused tool still outranks a weak synonym
  match for a favourite.
- The boost uses only local usage history (§6). It never uses network
  data and never requires an account.

### 3.6 Empty-query and no-match behaviour

- **Empty query (palette opened, nothing typed).** The palette is a
  useful launcher even with no typing. It shows, in this order:
  1. Favourites (if any), up to 6.
  2. Recently used tools (if any), up to 6.
  3. The 6 Most Popular tools (§4.5).
  Each group has a small heading. Groups with nothing in them are
  omitted entirely, not shown empty.
- **Query typed, zero matches.** The palette must never show a bare
  failure message with nothing else. It must show, in order:
  1. A plain statement that no tool matches the typed query, quoting
     the query.
  2. Up to 3 closest tools by fuzzy match, under a heading that conveys
     "did you mean" in the current language.
  3. A button that opens the All Tools browse view.
  4. If the query looks like a file format the app does not support
     (a format name or extension with no conversion tool in either
     direction), an explicit statement that the app does not convert
     that format yet. The statement must name the format the user
     typed; it must not name formats the user did not ask about, and
     it must not promise future support.
- **Query typed, only weak matches.** If the best matches are all fuzzy
  or synonym matches with no name match, the palette still lists them,
  in ranking order, without any extra warning. The "did you mean"
  treatment is reserved for zero matches.

### 3.7 Tool registry (definition of done)

There is a single static tool registry that is the source of truth for
search, browse, and listing. It is built once at startup; adding a tool
means adding one registry entry, which automatically makes the tool
searchable, categorised, and listed. No tool is hand-wired into any
screen.

Each registry entry carries these fields:

| Field | Meaning | Required |
|---|---|---|
| `id` | The spec ID from `inventory.md` (for example, the Merge entry). Stable across releases; never reused for a different tool. | Yes |
| `name` | Display name of the tool. | Yes |
| `category` | Exactly one of the six categories in §2.2. | Yes |
| `one_line` | One sentence stating what the tool does. Shown under the tool name in search results, on cards, and on the tool page header. | Yes |
| `keywords` | Short search terms for the tool, including format names and extensions it accepts or produces. | Yes |
| `synonyms` | Alternative words a user might type instead of the tool name. | Yes — **no tool ships without synonyms** |
| `task_sentence` | One plain-language sentence stating what the user wants to achieve ("I want to…"). Used for task-phrase matching (§3.3) and for the Home task chips (§4.3). | Yes — **no tool ships without a task sentence** |
| `input_types` | The file types the tool accepts. Used by the file-drop sheet (§7.3) to filter suggestions and to grey out tools that cannot take the dropped file. | Yes |
| `output_types` | The file types the tool produces. Used by "Continue with" (§5.5) to offer only tools that can take the previous output as input. | Yes |
| `min_files` | Minimum number of input files for a Run to be allowed. | Yes |
| `max_files` | Maximum number of input files, or unlimited where the tool imposes no limit. | Yes |

Definition of done for a tool's registry entry: all fields above are
filled, `synonyms` has at least 3 entries, `task_sentence` is written
in plain task language (not a restatement of the tool name), and the
entry's category matches the mapping table in §2.7. A tool with an
incomplete registry entry does not ship, even if its processing code
is finished.

Synonym and keyword coverage must include, for every tool, the common
Vietnamese words a Vietnamese-speaking user would type for that job,
in addition to the English terms. This is a registry-content
requirement, not a translation requirement: the Vietnamese terms are
search keys, and they must work while the interface language is set
to English, and vice versa. The exact Vietnamese keyword list per tool
is a registry-content task for the implementing team; this spec requires
that it exists and is tested (§9.3), and does not prescribe the words.

---

## 4. Home screen layout (top to bottom)

The Home screen is a single window. The left sidebar is navigation
only — Home, All Tools, Favourites, Recent Files, Settings — and tools
are never hidden inside a sidebar tree. The main column contains, in
this order:

### 4.1 Top bar (always visible)

- Height is small (about one text row plus padding). It is visible on
  every screen, not only on Home.
- Left: the application name or mark.
- Centre: the search field, taking the full width of the main column.
  It is the single most prominent element on the screen. Its
  placeholder states the shortcut (§3.1).
- Right: a settings control and the language switcher (§8.1). The help
  control that re-opens onboarding (§7.2) also lives here.

### 4.2 Hero drop zone

- Directly under the top bar. A large drop area, roughly 180 px tall.
- Its main text invites the user to drop PDF files here or to browse
  for them. A secondary line states that images and office documents
  can also be dropped.
- Dropping a file here does **not** run any tool. It opens the
  "What do you want to do with this file?" sheet (§7.3), which
  suggests tools filtered by the dropped file's type.
- Clicking the drop zone opens the system file browser. Selecting
  files there has the same effect as dropping them.
- The drop zone accepts multiple files at once. Dropping two or more
  PDFs suggests Merge first (§7.3).

### 4.3 "I want to…" task chips

- One row directly under the drop zone. Six chips, each phrased as a
  task in plain language, not as a tool name. One chip per category,
  covering the six most common jobs:
  1. Combining PDFs into one (opens Merge).
  2. Making a PDF smaller (opens Compress).
  3. Turning a PDF into Word (opens PDF to Word).
  4. Turning Word into a PDF (opens Word to PDF).
  5. Signing a PDF (opens the visible Sign tool).
  6. Splitting a PDF into pages (opens Split).
- Clicking a chip opens the matching tool immediately, with no
  intermediate screen.
- The chip wording is task language from the registry's task sentences
  (§3.7), not marketing copy. The six chips are fixed; they do not
  change with usage. Personalisation belongs in the Favourites row and
  in the frequent-tool promotion (§6.3), not in the chips.

### 4.4 Favourites row

- Shown only if the user has favourited at least one tool. If there
  are no favourites, this row is omitted entirely — no heading, no
  empty box, no placeholder text.
- A horizontal row of up to 6 favourited tools, each a compact card
  showing an icon and the tool name only (no description). A seventh
  and further favourites are reached through the Favourites navigation
  item or the All Favourites view (§6.1).
- Order: most recently favourited first, unless the user has reordered
  them (reordering is optional; if implemented, the user's order wins).

### 4.5 Most Popular — six cards, fixed order

- A grid of 6 cards (3 columns by 2 rows), in this fixed order:
  1. Merge
  2. Compress
  3. Split
  4. PDF to Word
  5. JPG to PDF
  6. Edit PDF (the PDF Editor tool)
- Each card shows an icon, the tool name, and its one-line description.
- The order is fixed across sessions and across users, so that
  documentation, help, and the acceptance test (§9.3) can rely on it.
  The only addition allowed is the frequent-tool promotion in §6.3,
  which appends a seventh card labelled as the user's own frequent
  tool; it never reorders or replaces the six.
- These six cover the overwhelming majority of first sessions. They
  are the reason a first-time user does not need to browse a 33-tool
  category.

### 4.6 Browse by category

- Below the Most Popular grid. Six category sections, in the order
  given in §2.2, each with a heading stating the category name and its
  tool count, followed by its tools grouped into the collapsible
  subsections of §2.4.
- Sections are collapsible, and their collapsed state is remembered
  across sessions (§2.4).
- Each tool appears as a card with an icon, a name, and a one-line
  description, plus a star toggle (§6.1).
- A link at the bottom of this area opens the All Tools view (§2.4),
  which shows the same six categories with the same subsections on
  one scrollable page.

### 4.7 Recent Files

- At the bottom of the Home screen, shown only if at least one file
  has been processed in a previous session. If there are no recent
  files, this section is omitted entirely.
- Shows the last 6 output files (the full list holds 8 — see §6.4),
  each with the file name, the tool that produced it, and the time it
  was produced. Clicking a file opens it in the viewer. A repeat action
  on a row re-runs the same tool, with the file browser open so the
  user can pick a new input file.
- A file that has been moved or deleted since it was produced is shown
  greyed out with a plain statement that the file has moved, and its
  open action is disabled. It is not removed silently, and it is not
  shown as if it still worked.

### 4.8 First-run state

On first launch (no favourites, no recents, no recent files), Home
shows only: the top bar with search; the hero drop zone; the six task
chips; and the Most Popular six. No empty Favourites row, no empty
Recently Used row, no empty Recent Files section, and no placeholder
text apologising for an empty list. Empty states are invisible, not
apologetic (§1.2, goal 7).

### 4.9 Above-the-fold requirement

On a 1280×800 window, the user sees without scrolling: the search
field, the drop zone, the six task chips, and at least the first row of
the Most Popular grid. Merge is visible without scrolling and without
typing. This is a layout requirement, not a guideline: if the drop zone
or the chips grow, the Most Popular grid must still start above the
fold at this window size.

---

## 5. Per-tool page pattern (identical for every tool)

This is the standard pattern. Every tool-group specification references
this section instead of re-describing the page. A tool may add options
and may add tool-specific controls inside the areas defined below; it
may not change the header, the file-add step, the options panel
position, the run button's position or labelling rule, or the result
panel's position.

### 5.1 Header

- A back link that returns to Home. It is always in the same place on
  every tool page.
- The tool name, as a heading.
- One line of description directly under the name: the registry's
  `one_line` field (§3.7). No tool page has a longer introduction.
- A favourite star toggle, in the header, in the same place on every
  tool page. It reflects and changes the same favourite state as the
  star on the tool's cards and search results (§6.1).
- A search hint showing the palette shortcut, in the header, in the
  same place on every tool page.
- No tool page has a different header layout. The header does not
  contain options, file controls, or advertising.

### 5.2 Step 1 — Add files

- A drop zone with a browse control. Files can be dropped onto it or
  chosen through the system file browser.
- Below the drop zone, a file list. Each row shows the file name, its
  size, and its page count where the file is a PDF. Each row has a
  remove control.
- Where the order of files matters (Merge is the defining case), rows
  can be dragged to reorder. Where order does not matter, no reorder
  control is shown; showing a reorder control that does nothing is
  forbidden.
- An "add more files" control sits under the list. Adding files never
  clears the files already listed.
- A tool that accepts exactly one file refuses a second file with a
  plain message stating the limit and what to do (remove a file to
  continue). It must not fail silently, accept the file and ignore it,
  or replace the first file without telling the user.
- A tool that accepts files of a type it cannot use refuses them at
  add time with a plain message naming the file and the accepted
  types. It must not accept the file and fail only at Run time.
- The file list shows the count of files added and, where the registry
  states a minimum, how many more are needed before Run is allowed
  (§5.4).

### 5.3 Options panel

- Position: a panel on the right side of the tool page, about 300 px
  wide. It is in the same place on every tool page.
- Contents: only options that change the output. Every option has a
  default that produces a good result with zero changes: the primary
  button must work untouched, with no option changed.
- Advanced options sit behind a disclosure control (a "show more"
  control) and are never on the main path. An option that most users
  never need must not be visible by default.
- Each option states what it does in plain words next to its control.
  Options do not rely on the user already knowing the tool's
  terminology; where a term is unavoidable, the option carries a short
  explanation beside it.
- The panel includes, where the tool produces a file: an output-folder
  choice (same folder as the input by default, or a chosen folder) and
  a file-name field pre-filled with a sensible name derived from the
  input. The user may change both; neither is required.
- Options that do not apply to the files currently added are disabled
  with a short reason, not hidden without explanation and not left
  enabled to fail at Run time.
- Tool-specific panels (for example, a page-range picker on Split, or
  a target-size choice on Compress) live inside this panel, in the
  same position, following the same rules. The six compress target-size
  variants (T-CMP-02–T-CMP-07) open the Compress page with the
  corresponding target already selected; they are not six different
  page layouts.

### 5.4 Primary action button

- Position: bottom-right of the tool page, sticky on scroll, always
  visible. It never scrolls out of view and is never covered by the
  result panel.
- Label: the verb plus the object of the job (the action the tool
  performs, in the user's words). It is never a generic confirmation
  word. The label is fixed per tool and comes from the tool-group
  specification; this spec requires only that it name the job.
- State: disabled until the minimum input is met (the registry's
  `min_files`, plus any required option the tool-group spec states).
  While disabled, the button (or the text beside it) states the reason
  in plain words — for example, that at least two PDFs are needed to
  merge. A disabled button with no reason is a defect.
- A Cancel control sits beside the primary button. Cancelling returns
  the user to Home without saving anything and without asking for
  confirmation, unless a Run is already in progress (in which case
  Cancel stops the Run).
- While a Run is in progress, the primary button shows progress and
  cannot be pressed again. A second press must not start a second Run.
- On failure, the button returns to its enabled state, and the error
  is shown in the result area (§5.5) with a plain explanation and a
  retry action. The user's files and options are kept; a failed Run
  never clears the page.

### 5.5 Result panel and "Continue with"

- After a successful Run, the result appears in place on the same
  tool page, in a result panel. The user is not taken to a different
  screen, and the input files and options stay visible above it.
- The result panel states, in plain words, that the job is done, and
  shows the output file's name and size.
- It offers, as actions: Open (opens the output in the viewer),
  Show in folder (opens the containing folder with the file selected),
  and Save as (lets the user choose a different name or folder).
  Where the output is a set of files (for example, one file per page),
  Open opens the first file and the panel states how many files were
  produced, with Show in folder as the way to reach all of them.
- It offers "Continue with": the 2–3 most likely next tools for that
  output, as buttons. Each "Continue with" button opens the next tool
  with the output file already added as its input — the user does not
  re-upload. The next tools offered are chosen per tool by the
  tool-group specification, using the registry's `output_types` and
  `input_types` to guarantee the offered tool can actually take the
  output. Offering a next tool that cannot take the output is a defect.
  As a default where no group spec states otherwise: after Merge,
  offer Compress, Protect, and Split; after Compress, offer Protect
  and Save; after a PDF-to-Word conversion, offer the Editor.
- "Continue with" is optional. The user may ignore it and use Open,
  Show in folder, or Save as instead, or go Back to Home.
- A successful Run is the event that records the tool in Recently Used
  and the output in Recent Files (§6). Merely opening a tool, or a
  Run that fails, records nothing.

---

## 6. Recents / favourites rules

All state in this section is stored locally on the user's machine. No
account, no sign-in, and no network use are involved. Deleting the
app's local data clears favourites, recents, and recent files together.

### 6.1 Favourites

- A star toggle exists on every tool card (Home, All Tools, category
  sections), on every search result row, and in every tool page header.
  All three toggles reflect and change the same state.
- Starring a tool adds it to Favourites immediately. Un-starring
  removes it immediately, with no confirmation dialog.
- The Favourites row on Home (§4.4) shows at most 8 favourited tools;
  further favourites are reached through the Favourites navigation
  item, which lists all of them. The empty-query command palette
  (§3.6) shows at most 6.
- The Favourites navigation view lists favourited tools in the same
  card form as Home, grouped by category, with the same star toggle
  to remove them.
- Favourites never expire. A tool stays favourited until the user
  un-stars it, even if it is never used.

### 6.2 Recently used tools

- The list holds the last 6 distinct tools, most recent first.
- A tool enters the list when its Run completes successfully (§5.5).
  Opening a tool and abandoning it, opening it and cancelling, and a
  Run that fails, do not enter it. This rule exists so that browsing
  does not pollute the list.
- Re-running a tool that is already in the list moves it to the front;
  it does not create a duplicate entry.
- The list is shown in the empty-query command palette (§3.6) and in
  a "Recently used" row on Home, but the Home row appears only after
  the user has used at least 2 tools. With 0 or 1 used tools, the row
  is omitted entirely.
- The list is capped at 6 on screen. Older entries beyond 6 are
  dropped from display; the usage counts used for §6.3 are kept
  separately and are not capped at 6.

### 6.3 Frequently used — automatic promotion

- A tool used at least 3 times in 14 days is promoted into the Most
  Popular area as a 7th card, labelled so the user can tell it is
  their own frequent tool rather than one of the fixed six (§4.5).
- Promotion is automatic. The user can dismiss the promoted card with
  a close control on the card; dismissing it suppresses that tool's
  promotion for 14 days, after which it may be promoted again if it
  still meets the threshold.
- At most one promoted card is shown at a time. If two tools meet the
  threshold, the one used most recently is shown.
- Promotion never changes the fixed order of the core six, and never
  replaces one of them.
- The 14-day window is a rolling window counted from each use, not a
  calendar period.

### 6.4 Recent files

- The list holds the last 8 output files, most recent first. Home
  shows the first 6 (§4.7); the Recent Files navigation view shows
  all 8.
- Each entry records: the output file's path, the tool that produced
  it, the time it was produced, and its size.
- Only paths are stored, not file contents. If a file has been moved,
  renamed, or deleted since it was produced, its entry is shown
  greyed out with a plain statement that the file has moved, and its
  Open action is disabled (§4.7). The entry is kept until it ages out
  of the list of 8; it is not deleted silently on sight.
- A "repeat" action on a recent-file entry re-runs the tool that
  produced it, opening that tool's page with the file browser ready
  so the user can pick a new input file. It does not re-run the old
  job on the old file without the user choosing input.
- Recent files are outputs only. A file the user merely opened in the
  viewer, or dropped and then abandoned, is not a recent file.

### 6.5 First-run state (summary)

With no favourites, no recently used tools, and no recent files, Home
shows only search, the drop zone, the task chips, and the Most Popular
six (§4.8). No section in this chapter ever renders an empty state
with placeholder text.

---

## 7. Onboarding

### 7.1 First launch — one screen, under 60 seconds, skippable

- On first launch only, one screen is shown before Home. It makes
  exactly three points, in plain language:
  1. The app works offline — files stay on this computer.
  2. The command palette finds any tool from anywhere in the app,
     with its shortcut.
  3. Starring the tools used most keeps them waiting on Home.
- The screen has one primary action that dismisses it and opens Home,
  and a skip action with the same effect. Either action takes under
  60 seconds in total; there is no multi-page tour and no video.
- The screen offers, as a secondary link, a guided demonstration of
  Merge: choosing it opens the Merge tool page with its file list
  empty and its primary button disabled with its reason shown (§5.4),
  so the user sees the standard pattern once, on a real tool.
- No account is created or requested at any point in onboarding.

### 7.2 Re-opening onboarding, and no reappearing guidance

- A help control in the top bar (§4.1) re-opens the first-launch
  screen on demand, at any time.
- There are no tutorial videos, no multi-page tours, and no tooltips
  that reappear after being dismissed. Guidance that the user has
  dismissed stays dismissed.
- Contextual help lives inside the tool that needs it: an option that
  needs explanation carries its explanation beside it (§5.3), and a
  disabled button states its reason (§5.4). There is no separate help
  layer that pops up over the interface.

### 7.3 First file drop — "What do you want to do with this file?"

- The first time a file is dropped onto the Home drop zone (or chosen
  through it) before any tool has been picked, a sheet appears asking
  what the user wants to do with that file. The sheet is also shown on
  later drops; it is the normal behaviour of the drop zone, not a
  first-run-only feature. The "first" in this section's title refers
  to the first drop in a session's flow, not to a one-time tutorial.
- The sheet lists 4–6 suggested tools, filtered by the dropped file,
  using each tool's registry `input_types` (§3.7):
  - A PDF dropped suggests the PDF tools first: Merge, Split,
    Compress, Protect, and Edit, in that order when all apply.
    When two or more PDFs are dropped, Merge is listed first.
  - A Word document or an image dropped suggests the matching
    Convert-to-PDF tool first, followed by the PDF tools shown
    greyed out with a plain note that the file needs converting
    to PDF first. A greyed-out tool cannot be chosen from the
    sheet; choosing the conversion tool is the path to it.
  - A file type the app cannot take as input for any tool is met
    with a plain statement naming the type and stating that the
    app cannot use files of that type, plus a button back to Home.
    The sheet never lists tools the dropped file cannot feed.
- Choosing a tool from the sheet opens that tool's page with the
  dropped file already added to its file list (§5.2).
- The sheet has a close action that returns to Home without opening
  any tool and without discarding anything; the dropped file is not
  kept anywhere after the sheet is closed.

---

## 8. i18n in the UI

### 8.1 Language switcher

- The language switcher sits in the top bar (§4.1), next to Settings,
  and is visible on every screen. It is also present inside Settings.
  The two controls change the same setting.
- The switcher lists languages by their own names (the name of the
  language written in that language), not by flags and not by their
  English names.
- Changing the language applies immediately to the whole interface,
  including the current screen, with no restart and no confirmation.
  The choice is stored locally and remembered across sessions.
- The default language on first launch is English.

### 8.2 The 12 languages

English (en) is the default. The supported set is:

| Code | Language |
|---|---|
| en | English (default) |
| vi | Vietnamese |
| zh-CN | Chinese (Simplified) |
| es | Spanish |
| hi | Hindi |
| ar | Arabic |
| pt | Portuguese |
| fr | French |
| de | German |
| ja | Japanese |
| ko | Korean |
| ru | Russian |

- Every screen, label, message, option explanation, button, empty
  state, and error message in this spec must exist in all 12
  languages before the app is considered localised. A screen that
  falls back to English for untranslated strings is not finished;
  the fallback, if one is ever needed during development, must be
  visible in testing as a missing translation, not silently accepted.
- Tool names: a tool's display name is translated where a natural
  translation exists in that language; where the tool name is a
  format-based name (for example, a conversion between two format
  names), the format names stay as they are and only the surrounding
  words are translated. The rule is decided per tool during
  translation, and the decision is recorded in the translation files,
  not improvised per screen.
- Numbers, dates, file sizes, and times follow the conventions of the
  selected language and locale.

### 8.3 Arabic — right-to-left behaviour

- When Arabic is selected, the layout mirrors: the reading and
  navigation direction runs right to left.
- What flips: the order of the top bar (application mark moves to the
  right, settings and language controls to the left); the sidebar
  navigation (moves to the right side); the back link (points the
  other way and sits on the opposite side); the file list and option
  rows; the position of the primary action button (bottom-left
  instead of bottom-right); the direction of progress and of
  horizontal rows such as the task chips and the Favourites row.
- What does not flip: numbers, file sizes, and times keep their usual
  digit order; file paths keep their usual order; format names and
  extensions (docx, jpg, pdf) are not reversed; icons that depict a
  real object (a magnifier, a star, a folder) are not mirrored — only
  directional icons (back, forward, arrows indicating flow) mirror.
- The command palette, search field, and drop zone follow the same
  mirroring as the rest of the screen.
- Mirroring is a layout rule, not a translation rule: it applies to
  the whole interface whenever Arabic is selected, regardless of which
  screen the user is on.

### 8.4 Fresh translations (clean-room rule)

- All interface wording in all 12 languages is newly written for this
  app. No string, label, help text, or message is copied from any
  existing application's locale files or interface. This applies to
  English as well as to the other 11 languages: the English wording in
  this spec is the source text, and translators work from it.
- The task sentences and synonyms in the tool registry (§3.7) are
  translated per language as part of the same fresh-translation work,
  so that task-phrase search works in the user's own language.
- Vietnamese search keywords (§3.7) are search keys, not interface
  translations, and are maintained in the registry alongside the
  English keys.

---

## 9. Keyboard shortcuts, accessibility, the 10-second test, anti-patterns

### 9.1 Keyboard shortcuts

| Keys (Windows/Linux) | Keys (macOS) | Action |
|---|---|---|
| Ctrl+K | Cmd+K | Open the command palette, from any screen (§3.1). |
| / (Home focused) | / (Home focused) | Open the command palette from Home (§3.1). |
| Up / Down (palette open) | Up / Down | Move the selection in the palette (§3.2). |
| Enter (palette open) | Enter | Open the selected tool (§3.2). |
| Esc (palette open) | Esc | Close the palette without opening anything (§3.2). |
| Esc (tool page, no palette, no dialog) | Esc | Return to Home. |
| Alt+Left, or the Back control | Cmd+[ (where the platform supports it) | Return to Home from a tool page (same action as the header back link, §5.1). |
| Tab / Shift+Tab | Tab / Shift+Tab | Move focus forward / backward through every interactive element, in reading order (§9.2). |
| Space / Enter (on a focused control) | Space / Enter | Activate the focused control. |

- Shortcuts are shown where they apply: the palette shortcut inside
  the search field's placeholder, and the palette shortcut in every
  tool page header (§5.1). No shortcut is hidden in documentation
  alone.
- No shortcut overrides a text field's normal typing. The `/` key
  opens the palette only when Home is focused and no text field has
  focus; inside a text field it types a slash.
- The app must work fully with keyboard alone: every action reachable
  by pointer (opening a tool, adding files through the file browser,
  changing an option, running, opening a result, starring a tool) is
  reachable by keyboard. Drag-to-reorder is the one exception: where
  reordering matters, keyboard-accessible move controls (move up /
  move down on a file row) must also exist.

### 9.2 Accessibility basics (functional requirements)

- **Focus order.** Focus moves in reading order through the screen:
  top bar, then the main content top to bottom, then the primary
  action. Focus is always visible: the focused element has a clear
  visible outline that is not removed for styling reasons.
- **Focus never lost.** Opening the palette moves focus into it;
  closing it returns focus to the element that opened it. Opening a
  tool page moves focus to the page heading. After a Run, focus moves
  to the result panel's heading, so a keyboard user and a screen
  reader both land on the outcome.
- **Screen-reader labels.** Every interactive element has a label a
  screen reader can announce: icon-only controls (star, close,
  remove, back, settings, help) carry a text label for assistive
  technology even though they show no visible text. The star toggle
  announces its state (favourited or not) and its action. The primary
  button, when disabled, announces its reason, not only its disabled
  state. The file list announces the number of files and, for each
  row, the file name, size, and page count. The result panel announces
  completion and the output file name.
- **Status announcements.** Search results count, Run progress, Run
  completion, and Run failure are announced as status changes, not
  left for the user to discover by re-reading the screen.
- **Contrast and text.** Body text and control labels meet the
  platform's standard contrast minimum for normal text. Text is never
  conveyed by colour alone: a state shown in colour (for example, a
  completed Run) also has a text or icon marker.
- **No keyboard traps.** Focus can always leave any panel, dialog, or
  overlay with Tab/Shift+Tab or Escape. The palette, the file-drop
  sheet, and the result panel are all escapable.
- **Reduced motion.** If the platform requests reduced motion, the app
  disables non-essential animation (transitions, progress shimmer)
  and shows state changes instantly instead.

### 9.3 The 10-second test (acceptance procedure)

The test in §1.3 (T1) is run as follows, on a first-time user profile
(no favourites, no recents, no files seeded), on a 1280×800 window:

| Second | What the user does | What the app shows |
|---|---|---|
| 0–2 | Opens the app. | Search field, drop zone, task chips, and the first row of Most Popular are all above the fold. Merge is visible twice: as the first Most Popular card and as the chip for combining PDFs into one. |
| 2–4 | Clicks Merge (or types the first letters of its name in search and confirms — same destination). | The Merge tool page: drop zone and empty file list, with the primary button disabled and its reason shown ("add at least two PDFs"). |
| 4–8 | Drags two PDFs onto the drop zone (or browses and selects two). | Both files listed with sizes; the primary button enables. |
| 8–10 | Presses the primary button. | Progress, then the result panel with the output name and size, Open / Show in folder actions, and "Continue with" next tools. |

Failure budget — three independent paths converge on the same tool, and
that redundancy is the design, not an accident:

- If the user types a synonym instead of the name (for example, the
  word for combining), synonym matching returns Merge first, and the
  same 10 seconds apply.
- If the user drops the files onto the Home drop zone first, the
  suggestion sheet lists Merge first for two or more PDFs, and the
  same 10 seconds apply from the sheet onward.
- If the user types a task sentence instead ("make these into one
  file"), task-phrase matching returns Merge first.

The test is repeated for Compress (chip, Most Popular card, and search
by a task sentence about making a file smaller) and for PDF to Word
(Most Popular card and search by format). A run fails if any of the
three tools takes longer than 10 seconds from app open to its tool
page, or longer than 10 seconds from tool page open to a visible
result panel after the user has added valid input and pressed Run.

### 9.4 Anti-patterns NOT to copy

Each item below is a pattern observed in existing applications that
this spec deliberately does not reproduce. They are stated here in
this spec's own words, as prohibitions on this app's behaviour:

1. **Do not show dozens of tool cards on the Home screen.** A flat
   grid of 30 or more tools is the complaint this app replaces. Home
   shows at most 8 tool cards above the fold (§1.2, §4.9).
2. **Do not hide the long tail behind a verb menu with no search.**
   A navigation bar that names a few verbs and offers no way to type
   for the rest leaves every less-common tool unreachable.
3. **Do not hide tools inside an editor's menus with no directory.**
   Tools that only exist as menu items in an open document cannot be
   found before a document is open, and cannot be browsed at all.
4. **Do not create a miscellaneous bucket.** A category named for
   leftovers becomes the place tools go to become unfindable. Six
   categories, no seventh (§2.1).
5. **Do not open each tool in a separate window.** One window, in-app
   navigation, and Back always returns Home (§5.1). Chaining tools
   through "Continue with" (§5.5) must not spawn windows.
6. **Do not mix near-duplicate cards for one job.** One tool per
   distinct job. Where a capability is a variation of a tool (for
   example, summarising inside the viewer), it is an option or a mode
   inside that tool, not a separate card.
7. **Do not put search at the bottom of a list, or make it search
   files instead of tools.** Search is pinned at the top of every
   screen, opens a palette, and finds tools (§3, §4.1). Searching for
   files is a separate function of the Recent Files view, not a
   substitute for tool search.
8. **Do not show empty sections with apologetic placeholders.** An
   empty Favourites, Recents, or Recent Files section is hidden, not
   displayed empty (§4.8, §6.5).
9. **Do not let a failed Run clear the page.** A failed Run keeps the
   user's files and options and explains the failure with a retry
   action (§5.4).
10. **Do not let a disabled button stay silent.** Every disabled
    primary button states its reason in plain words (§5.4).

---

## 10. UNDETERMINED / open questions

These are questions the research did not settle, or decisions this
spec made provisionally that a later reviewer should revisit. None of
them blocks implementation of the rest of this spec; each is listed so
it is decided deliberately, not by accident during implementation.

1. **PDF to Greyscale (T-CFP-15) — Convert from PDF or Optimize &
   Repair?** This spec keeps the inventory's home (Convert from PDF)
   so the counts reconcile, although the tool's output is a PDF and
   colour removal sits naturally beside Rasterize in Optimize &
   Repair. Moving it would make Convert from PDF 17 and Optimize 16.
   Needs a deliberate decision; either home is defensible.
2. **View PDF (T-VEW-01) — where does the viewer live?** Placed in
   Edit & Annotate by adjacency (the viewer is where annotation
   starts). If a dedicated viewer shell is built, or if the viewer
   becomes the app's document home, this entry should be revisited
   and possibly given its own top-level entry point outside the six
   categories.
3. **PDF Workflow Builder (T-OTH-01) — is Organize Pages the right
   home?** Placed there because it organises tools into a sequence.
   It is a chain of tools, not a page operation, and it may deserve a
   different presentation — for example, a top-level entry point
   beside All Tools, or a mode inside the result panel's
   "Continue with" — rather than a card inside a category.
4. **WASM Settings (T-OTH-02) — tool or settings page?** Placed in
   Optimize & Repair and marked as a settings entry, not a tool card
   (§2.6). Unsettled: whether it should appear in search results at
   all, whether it belongs in Settings only, and what its display
   name should be in each language so users do not mistake it for a
   conversion job.
5. **Compress target-size variants (T-CMP-02–T-CMP-07) — six cards or
   one tool with presets?** This spec keeps six separate registry
   entries and six search results, each opening the Compress page with
   a target pre-selected. Unsettled: whether the browse view should
   show six cards or one Compress card with a target-size chooser
   inside the options panel. Showing six cards is faithful to the
   inventory; showing one is calmer. The decision affects the visible
   count in the Optimize & Repair category (15 entries vs 10 cards).
6. **Images to PDF (T-C2P-11) vs the single-format image tools
   (T-C2P-04–T-C2P-10).** The mixed-format tool overlaps the
   single-format tools. Unsettled: whether the file-drop sheet and
   search should prefer the mixed-format tool when a user drops
   images of more than one format, and whether the single-format
   tools should be hidden from the Home category view while staying
   searchable.
7. **"I want to…" chips — fixed six, or rotating?** This spec fixes
   the six chips. Unsettled: whether usage data should ever change
   them, and if so, by what rule and with what user control. The
   research supports fixed chips; no evidence supports rotating them.
8. **Vietnamese search keywords — exact list per tool.** This spec
   requires Vietnamese keywords for every tool (§3.7) but does not
   prescribe the words. The per-tool Vietnamese keyword list is an
   open content task, and it needs a Vietnamese-speaking reviewer to
   approve it before it ships.
9. **Format-support statement wording.** §3.6 requires an explicit
   statement when a user types an unsupported format, but the exact
   supported-format list the statement is checked against is owned by
   the tool-group specifications, not by this spec. This spec and the
   group specs must agree on one list, or the statement will be wrong
   for some formats.
10. **"Continue with" defaults.** §5.5 gives defaults (Merge →
    Compress, Protect, Split; Compress → Protect; PDF-to-Word →
    Editor). Unsettled: the full per-tool "Continue with" list for
    the remaining 123 tools. Each tool-group specification must state
    its tools' next tools; this spec cannot state them all.
11. **Recent-files repeat action — which file is the input?** §6.4
    says the repeat action re-runs the same tool with the file
    browser open for a new input. Unsettled: whether it should
    instead pre-fill the original input file when that file still
    exists. Pre-filling is faster; opening the browser is safer when
    the original input has moved.
12. **Frequent-tool promotion threshold.** §6.3 uses at least 3 uses
    in 14 days. That threshold is a guess, not a measured value.
    Unsettled: whether 3-in-14-days promotes too eagerly for daily
    users or too rarely for weekly users, and whether the threshold
    should be tuned after first use.
13. **Window size and the above-the-fold rule on smaller screens.**
    §4.9 states the requirement at 1280×800. Unsettled: the minimum
    window size the app supports, and what the Home screen shows
    above the fold at that minimum size.
14. **Search ranking weights.** §3.3 states the ranking order but not
    numeric weights, and §3.5 states the boost rule but not its
    strength. Unsettled: the exact scoring function. The implementing
    team must choose weights that pass the tests in §9.3, and record
    them where the search implementation lives.
15. **Onboarding demonstration.** §7.1 offers a guided demonstration
    of Merge. Unsettled: whether the demonstration should pre-fill
    sample files (so the user can press Run without having a PDF at
    hand) or open with an empty file list as this spec currently
    states. Pre-filling makes the demo runnable; an empty list makes
    the standard pattern clearer.

---

## Traceability

- Categories, search, Home layout, tool-page pattern, recents /
  favourites, onboarding, the 10-second test, and anti-patterns:
  UI/UX research report, §10 (§10.1–§10.10), restated here as
  implementable specification in fresh wording.
- The 126-tool list and spec IDs: `spec/inventory.md` (Phase 0
  inventory, 2026-12-04). Mapping coverage: 126/126 placed, one home
  each, no "Others" bucket (§2.7).
- Cross-references for group-spec writers: the per-tool page pattern
  is §5 of this document. Group specs must not re-define the header,
  file list, options panel position, primary button, or result panel;
  they define only their tools' processing, their options' contents,
  their primary-button labels, and their "Continue with" lists.
