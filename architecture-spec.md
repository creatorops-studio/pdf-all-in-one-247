PDF All in One 247 Functional Spec v1.0 — 2026-12-04 — MIT (spec text)

# Architecture Specification — PDF All in One 247 (Phase 0)

**Document:** Architecture Specification, Functional Spec v1.0
**Date:** 2026-12-04
**License of this spec text:** MIT (changed from Apache-2.0 on 2026-12-05 by boss decision; see CHANGELOG).
**Status:** Phase 0 specification. No code, no Cargo project. This document describes
what the application must do and how it must be put together; it does not contain
implementation code.
**Inputs:** `RESEARCH-RUST-STACK.md` (primary input), `RESEARCH-OPTION-1-CLEANROOM.md`
§7–§8, and `spec/inventory.md` (the 126-tool list, spec IDs `T-…`).
**Clean-room note:** All wording in this document is freshly composed for this
specification. No text, string, identifier, or file layout has been copied from any
existing application or repository. Tool names used here are generic functional names
("Merge PDF", "Compress PDF") as listed in `spec/inventory.md`.

---

## 1. Overview and principles

### 1.1 What the application is

PDF All in One 247 is a native desktop toolbox for working with PDF files, written in
Rust, with a native (non-webview) user interface. It presents the 126 tools listed
in `spec/inventory.md` through a single application shell: a home screen with search,
six task categories, favourites and recents, and one consistent per-tool screen
pattern (add files → choose options → run → result with next-step actions).

The application is built in phases. Phase 1 ships a 10-tool minimum viable product
(Merge, Split, Compress, Rotate + 1-Click Auto-Rotate, Organize Pages, Images → PDF,
PDF → Images, PDF → Text, OCR PDF, Protect/Unlock). Phase 2 adds a further 10 tools.
Phase 3 takes on the hard tools (see §5). The architecture in this document must
support all 126 tools eventually, but it must not require all 126 to be built before
the first release. Adding one more tool must be a small, bounded piece of work:
one entry in the tool registry, one screen, one job definition, one set of tests.

### 1.2 Principles

1. **Local processing first.** All bundled and downloaded engines run on the user's
   own machine. A user's files are never uploaded to any server in order to be
   processed. The application is fully offline-capable for every bundled engine and
   for every engine once it has been downloaded and cached locally (see §4). There
   is no account, no sign-in, and no cloud processing step in any tool's normal path.
2. **One exception, stated explicitly — Timestamp (RFC 3161).** The Timestamp tool
   (T-SEC-10) is network-required by its nature: a trusted time stamp can only be
   issued by an external timestamp authority over the network. This is the single
   tool whose core function needs the network. Behaviour:
   - When offline, the tool must not pretend to work. It shows as unavailable with
     a plain explanation ("Timestamp needs an internet connection to reach a
     timestamp authority") and offers no fake or locally generated substitute.
   - When online, only the document hash is sent to the timestamp authority, never
     the document itself. The authority, its address, and the hash algorithm used
     must be visible to the user before the request is sent.
   - No other tool may gain a network dependency by accident. Any future tool that
     needs the network must be specified the same way (explicit, opt-in per use,
     hash-or-minimum-data only) and approved as a spec change.
3. **No silent data loss.** A tool never overwrites an input file in place unless
   the user explicitly chooses that destination. Default output goes to a new file
   next to the input or to a user-chosen folder, with a distinct name. A failed job
   leaves the input untouched and reports what happened.
4. **Lossless where the format allows it.** Page rotation, reordering, deletion,
   and merging change the document structure, not the page content. Rotation is
   applied by setting the page rotation entry, not by re-rendering the page.
5. **Honest capability.** A tool that is not yet built, or whose engine is not yet
   downloaded, or whose input the engine cannot handle, says so plainly. The
   application never shows a control that silently does nothing, and never claims
   a capability it does not have (see §4.8 and §5).
6. **Small download, pay-as-you-go weight.** Heavy engines are not bundled into the
   installer. They download on first use, are verified before use, and are cached
   locally afterwards (see §4). The base installer stays small enough to download
   quickly; a user who only merges and splits PDFs never downloads an office
   converter or an OCR language pack.
7. **Replaceable engines.** Every engine sits behind a narrow interface (a trait)
   owned by the orchestration layer. The user interface never calls an engine
   directly, and no tool's behaviour depends on the internal details of one
   particular library. If an engine is replaced later (for example a pure-Rust
   renderer replacing the native PDFium binary), only the adapter behind the
   interface changes.
8. **Deterministic, testable core.** The document engine (`pdf-core`, §2.3) has no
   user-interface dependency, no network dependency, and no hidden global state.
   Every operation can be run headlessly against fixture files and its output
   re-parsed and checked (see §9).

### 1.3 Platforms and release order

Windows is the first platform (installer, auto-update, and code signing are all
specified Windows-first in §8). macOS and Linux follow using the same engine and
user-interface code, with platform-specific packaging only. Nothing in the
architecture may assume a Windows-only capability in the shared layers; platform
differences live in the packaging and storage layers only.

---

## 2. Layered architecture

The application is one Rust workspace with a strict layering. A layer may only call
the layer directly below it. No layer may skip a layer, and no layer may call upward.

```
┌─────────────────────────────────────────────────────────────────┐
│  Layer 1 — UI shell (egui / eframe)                             │
│  Home, search palette, tool screens, progress, results, dialogs │
├─────────────────────────────────────────────────────────────────┤
│  Layer 2 — Tool orchestration                                   │
│  Tool registry, job runner, input validation, progress/cancel,  │
│  output naming, recents/favourites, error mapping               │
├─────────────────────────────────────────────────────────────────┤
│  Layer 3 — pdf-core engine                                      │
│  Document model, page operations, text/image extraction,        │
│  creation, encryption, metadata, rendering requests             │
├─────────────────────────────────────────────────────────────────┤
│  Layer 4 — Format engines (adapters behind traits)              │
│  Rendering · OCR · office conversion · image codecs · ebook     │
├─────────────────────────────────────────────────────────────────┤
│  Layer 5 — Storage                                              │
│  Settings, recents/favourites, engine cache, logs               │
└─────────────────────────────────────────────────────────────────┘
```

### 2.1 Layer 1 — UI shell (egui / eframe)

- Owns everything the user sees and touches: the home screen, the Ctrl+K command
  palette, the six categories, the per-tool screens, file pickers, progress bars,
  result panels, settings screens, and the Engine Settings screen (§4.7).
- Holds only *presentation* state: which screen is open, what the user typed, which
  files are listed, which options are selected, and the progress reported by the
  layer below. It holds no PDF bytes, no parsed document, and no engine handle.
- Runs jobs asynchronously. A long job never blocks the interface: the job runs on
  a worker thread, reports progress through a channel, and the interface repaints
  on progress. The user can cancel a running job from every tool screen.
- Uses native file dialogs through the dialog helper (`rfd`), and accepts files
  dropped onto the window from the operating system.
- Must remain usable while an engine is downloading (§4): the tool screen stays
  responsive, shows download progress, and offers cancellation.

### 2.2 Layer 2 — Tool orchestration

- Owns the **tool registry**: one entry per tool with its spec ID (for example
  `T-ORG-01`), display name, category, one-line description, search keywords and
  synonyms, task phrasing, accepted input types, output type, and minimum/maximum
  input files. No tool ships without a registry entry. The home screen, the search
  palette, favourites, and recents all read from this registry; there is no second
  list of tools anywhere.
- Owns the **job runner**: validates inputs (file exists, is a PDF where a PDF is
  required, page ranges are in range, passwords supplied where needed), starts the
  work on a worker thread, streams progress and per-page results, supports
  cancellation, and maps engine errors into plain-language user messages. A job
  that fails part-way reports which files succeeded, which failed, and why.
- Owns **output naming**: default output names are derived from the input name and
  the tool (never overwriting the input by default), and collisions are resolved by
  a visible suffix, never by silent overwrite.
- Owns **engine readiness checks**: before starting a job, it asks Layer 5 whether
  the required engine is present. If the engine is a lazy engine that has not been
  downloaded yet, it triggers the download flow (§4) instead of starting the job.
- Owns **recents and favourites bookkeeping**: a tool counts as "recently used"
  only on a successful run; opening a tool and abandoning it does not pollute
  recents. Recent files are stored as paths only (§7).

### 2.3 Layer 3 — pdf-core engine

`pdf-core` is a single engine crate with **zero user-interface dependencies**. It
is the only layer that understands PDF structure. It owns:

- **Document model.** Open, parse, and represent a PDF document: page tree,
  page boxes and rotation, metadata, bookmarks, attachments, optional-content
  layers, annotations, form fields, embedded files, and encryption state. All
  operations on a document go through this model; no other layer parses PDF bytes.
- **Page operations.** Merge, split, reorder, delete, extract, duplicate, reverse,
  rotate (including the Auto-Rotate decision, §2.6), insert blank pages, divide
  pages, N-up layout, booklet imposition, posterize, overlay, and combine-to-single
  -page. These are structural operations on the document model.
- **Text and image extraction.** Plain-text extraction with layout where the
  adapter provides it, image extraction, table extraction, and preparation of
  structured exports (text, JSON, Markdown, CSV).
- **Creation.** Building new PDFs from images, text, Markdown, tables, and
  rendered pages, including standards-compliant output where the creation adapter
  supports it (see §3).
- **Encryption and permissions.** Password protection, unlocking, permission flags,
  flattening, sanitising, and metadata removal.
- **Rendering requests.** `pdf-core` does not render pixels itself. It asks the
  rendering adapter (Layer 4) for a page bitmap at a requested resolution, and
  hands the bitmap back upward for thumbnails, previews, and OCR input.

`pdf-core` never touches the network, never reads settings, never shows a dialog,
and never writes a log containing file contents. It returns typed errors (not
panics) for damaged, truncated, encrypted-without-password, and otherwise hostile
input.

### 2.4 Layer 4 — Format engines (adapters behind traits)

Each capability in this layer is an **adapter**: a small module that implements a
narrow interface defined by Layer 2/3 and delegates to one concrete library or
external engine binary. The interface is the contract; the library behind it is
replaceable. The adapters are:

- **Rendering adapter** — page → bitmap, text with positions, form filling.
  Backed by PDFium through `pdfium-render` in v1 (§3). The interface must be
  written so a pure-Rust renderer (hayro) can replace it without touching the UI
  or `pdf-core` callers.
- **OCR adapter** — page image → recognised text, and page image → orientation
  (0°/90°/180°/270°) with confidence. Backed by Tesseract in v1, with the
  pure-Rust `ocrs` path kept as a fallback behind a build flag (§3, §5).
- **Office-conversion adapter** — office and open-document formats → PDF, and
  PDF → office formats. Backed by a lazy-downloaded headless office engine (§4);
  the boss decision on which engine is still open (§5, §10).
- **Image-codec adapter** — encode/decode of raster formats (JPEG, PNG, WebP,
  BMP, TIFF, HEIC where the platform codec permits) and vector input (SVG).
  Bundled (§4).
- **Ebook/archive adapter** — EPUB/MOBI/FB2/CBZ and similar container formats →
  PDF. Classification uncertain; see §4.9 and §10.
- **Timestamp adapter** — the single network adapter (§1.2, point 2). It sends
  only a document hash to a timestamp authority and returns the timestamp token.
  It is the only adapter allowed to open a network connection, and it must refuse
  to run when offline with a clear message.

### 2.5 Layer 5 — Storage

Owns all durable local state (§7): application settings, the tool registry's
user data (favourites, recents, frequent tools), the lazy-engine cache (§4), and
logs. Storage is file-based under the user's local application data directory.
No layer above Layer 5 reads or writes these files directly; all access goes
through this layer's functions, so the on-disk layout can change without touching
tools or the UI.

### 2.6 Boundary rules (binding)

1. **The UI never touches PDF bytes directly.** The UI never opens, parses, or
   writes a PDF file. All PDF work goes through the orchestration layer into
   `pdf-core`. A UI module that imports a PDF library is a layering violation.
2. **The UI never calls an engine adapter directly.** The UI asks the
   orchestration layer to run a job; the orchestration layer selects the adapter.
   The UI never holds an engine handle, a renderer, or an OCR session.
3. **`pdf-core` never depends on the UI, the network, or settings.** It takes
   explicit parameters and returns explicit results. If a behaviour needs a user
   choice (for example a password, or a conflict resolution), the caller supplies
   the choice; `pdf-core` never prompts.
4. **Engines never depend on each other.** The OCR adapter does not call the
   rendering adapter directly; `pdf-core` supplies the rendered image. The office
   adapter does not call `pdf-core` directly; the orchestration layer passes it
   files and receives files back. This keeps each engine independently testable
   and independently downloadable.
5. **Errors cross layers as values, not crashes.** Every layer returns typed
   errors. A damaged input file, a missing engine, a failed download, or a wrong
   password is an error value that becomes a user-visible message, never a panic
   and never a silent failure.
6. **No layer stores a password.** Passwords are held in memory only for the
   duration of the job that needs them, then cleared. They are never written to
   disk or to logs (§7).

### 2.7 Cross-cutting: Auto-Rotate (1-click) — the differentiator

Auto-Rotate is a mode of the Rotate PDF tool (T-ORG-09), not a separate tool.
Its pipeline crosses layers in the prescribed order:

1. The orchestration layer takes each page in turn and asks `pdf-core` for the
   text on that page with baseline angles (text-angle vote, weighted by text
   length, snapped to the nearest cardinal 0°/90°/180°/270°).
2. For pages with no usable text (scanned pages), `pdf-core` asks the rendering
   adapter for a grayscale render (~150 dpi) and the OCR adapter runs orientation
   detection on it (Tesseract orientation detection), returning an angle and a
   confidence.
3. A dimension heuristic may support a decision but **never rotates on its own**.
4. The rotation is applied only when confidence is above a tuned threshold; a
   low-confidence page is left unchanged and reported as such. A failure on one
   page never aborts the remaining pages.
5. The rotation is applied losslessly by setting the page rotation entry in the
   document model — page content is not re-encoded.
6. Per-page result: page number, applied rotation (0/90/180/270), confidence,
   and the method that decided it. Progress is reported after every page.
7. **Mapping rule (corrected):** the page rotation entry is set to the detected
   text angle θ itself, not to (360 − θ). This must be verified on real rotated
   PDFs in the Phase 0 spike, not assumed.

---

## 3. Component and dependency choices

Versions are pinned in the lockfile. No dependency floats on a wildcard range.
All chosen crates are 0.x except where noted, so every minor upgrade is a
deliberate migration pass with a changelog review, never an automatic pickup.

### 3.1 Dependency table

| Component | Version | License | Role |
|---|---|---|---|
| lopdf | 0.47.0 | MIT | PDF structure operations: read and rewrite existing PDFs at object level — merge, split, rotate, reorder, metadata, encrypt/decrypt, compress. The foundation of `pdf-core`. Requires Rust 1.85+, Rust 2024 edition. Pin ≥ 0.42.0 (earlier versions had a stack-overflow on deeply nested objects; see §9.3). |
| pdfium-render | 0.9.6 | MIT/Apache-2.0 (crate); PDFium binary BSD-style — see §3.3 | Rendering, thumbnails, text extraction with positions, form filling, annotation editing, signature reading. Binds Google PDFium. Version is coupled to PDFium builds via feature flags (0.9.6 targets PDFium build 8125). |
| printpdf | 0.13.0 | MIT | High-level creation of new PDFs (text, shapes, images, layers) for simple documents. Built on lopdf. Its read/re-save and render paths are experimental and must not be used for editing existing files. |
| krilla | 0.8.2 | MIT/Apache-2.0 | High-quality creation of new PDFs on top of pdf-writer, including PDF/A and PDF/UA output where the rules can be checked. No text layout, tables, or page breaking — a graphics-level API, not a layout engine. Used for standards-compliant creation, including PDF → PDF/A where feasible (Phase 2). |
| pdf-writer | 0.15.0 | MIT/Apache-2.0 | Low-level type-safe PDF writer underneath krilla. Used directly only if krilla or printpdf prove too high-level for a specific creation task. |
| pdf-extract | 0.12.x lineage | MIT | Plain-text extraction only, dependency-light, no external binaries. Used for PDF → Text where positions are not needed. If pdfium-render is already in the build, it may serve this role instead; the choice is per-tool, behind the same extraction interface. Exact latest version was not verified on the research date — confirm from crates.io before pinning (§10). |
| tesseract-rs | 0.4.0 (or kreuzberg-tesseract, see §3.2) | Apache-2.0 (bindings); Tesseract engine Apache-2.0 | OCR and orientation detection. Builds/bundles Tesseract + Leptonica from source, or links a system install via a feature flag. |
| ocrs | 0.14.0 | MIT/Apache-2.0 | Pure-Rust OCR fallback only (see §3.2 and §5). Not a Tesseract replacement. |
| egui + eframe | 0.37.0 | MIT/Apache-2.0 | User interface. Immediate-mode UI in plain Rust; AccessKit accessibility enabled by default; `egui_kittest` 0.37.0 is the UI test harness (§9). Pin both crates together — they release in lockstep and break APIs across minors. |
| egui_extras / egui_table | egui_table 0.9.0 | MIT/Apache-2.0 | Virtualized tables and lists for page lists, file lists, and large result sets. |
| rfd | 0.17 | MIT/Apache-2.0 | Native file dialogs (open/save) with an async API that does not block the event loop. |
| Velopack | stable 1.2.161 | MIT | Installer and auto-updates (§8). Rust crate, lockstep-versioned with the `vpk` CLI. |
| hayro | 0.9.0 | MIT/Apache-2.0 | Pure-Rust rendering fallback, held in reserve behind the rendering trait. Not used in v1. Read-only by design; cannot open encrypted files; not yet performance-optimised. |

### 3.2 OCR — Tesseract is the OCR engine; ocrs is a fallback only

- **Primary:** Tesseract, accessed through `tesseract-rs` 0.4.0 (builds/bundles
  Tesseract + Leptonica from source, so users install nothing) or its actively
  maintained fork `kreuzberg-tesseract` (4.10.4 / 5.0.0-rc line, Tesseract 5.5.1,
  C++17, better cross-compilation). The choice between the two is a Phase 0
  spike decision: pick the one that builds cleanly on the Windows CI runner and
  produces a working bundled build; record the decision and do not revisit it
  without a reason. The older wrappers `leptess` 0.14.0 (no release since
  February 2023) and `tesseract` 0.15.2 are not chosen.
- Tesseract is the only OCR path with a proven orientation-detection mechanism:
  orientation and script detection returns an orientation in degrees plus a
  confidence, and independent testing got 40 out of 40 pages upright. The OCR
  adapter must expose that orientation result, not only recognised text.
- **Fallback:** `ocrs` 0.14.0, behind a build flag, for a future pure-Rust build.
  Its limits are binding constraints on any plan that uses it: Latin alphabet
  only (CJK needs a separate fork), early-preview accuracy, no built-in
  orientation API (auto-rotate on `ocrs` would need scoring OCR at four
  rotations, at four times the cost), and external ONNX model files. It must
  never be presented to the user as equivalent to Tesseract.
- **Deskew is not rotate.** Correcting a few degrees of tilt (deskew) and fixing
  a 90°/180° page (rotate) are different features with different mechanisms and
  must not be conflated in the UI or the spec.

### 3.3 Licenses — rules for the whole stack

- **No copyleft in the stack.** Every crate above is MIT and/or Apache-2.0.
  Tesseract is Apache-2.0. The PDFium native binary is BSD-style. No GPL, LGPL,
  or AGPL component is permitted anywhere in the dependency tree, including
  transitive dependencies and build tools that ship in the binary.
- **CI license audit must fail the build on any copyleft dependency.** The audit
  runs on every commit and on every release build (for example a `cargo deny`
  license check plus a full license inventory). A build that introduces a copyleft
  dependency fails; it is not a warning. The audit also covers lazy-downloaded
  engines: an engine whose license is copyleft may not be added to the download
  catalogue at all (see §4.3).
- **PDFium binary license — verify when bundling.** The BSD-style license text
  for the exact PDFium build shipped must be verified against the binary's
  source at bundling time, and the license and attribution text must be included
  in the installer and in an in-app licences screen. Do not quote the license
  from memory; read the text that ships with the binary.
- **Attribution screen.** The application must have a licences/attributions
  screen listing every bundled and lazy-downloaded engine with its license.
  This is a release-blocking requirement, not documentation polish.
- **Rejected on license grounds:** Slint (GPLv3 or royalty-free-with-attribution
  — an attribution condition on a paid product; not chosen) and any commercial
  SDK that requires a paid production license. If a future engine choice
  introduces a license condition (attribution display, royalty, or source
  disclosure), the choice must be re-approved as a spec change before adoption.

### 3.4 What was considered and not chosen

- **Slint 1.18.1** (runner-up UI): the only 1.x UI framework assessed, best
  native look (Fluent style), but no native file dialogs, in-app-only drag and
  drop, thinner tables, no verified first-party UI test harness, and the
  GPLv3/royalty-free-with-attribution license. Revisit only if the UI framework
  decision is reopened.
- **iced 0.14.0:** clean architecture, but a slow release cadence and no
  accessibility support at all.
- **Dioxus 0.7 / Tauri 2:** both are webview-based on desktop today. Excluded by
  the native-UI requirement. Tauri remains the documented fallback if that
  requirement is ever relaxed, because it is the only stack where every hard
  desktop requirement is satisfiable today with maintained components.
- **pdf2 1.8.0, rusty_pdf_core 0.2.0, pdf-rs:** watched, not adopted. Too young
  or too small in adoption for a shipping toolbox core.
- **pdftotext-rs / pdfraw:** newer text extractors worth a look for
  layout-preserving extraction later; not core dependencies in v1.
- **qpdf:** no mature Rust binding was found. Linearization and structural
  repair therefore have no Rust API path (§5). Bundling the qpdf binary is a
  Phase 3 option, not a v1 dependency.

### 3.5 PDFium — the one native binary, and its constraints

- The PDFium binary is **~8 MB per platform** (one secondary source; exact byte
  size not independently verified — see §10). It is bundled (§4) because the
  viewer needs it from first launch.
- PDFium makes no thread-safety guarantees. `pdfium-render` serialises calls
  behind a mutex by default. The architecture must treat this as a hard rule:
  **all PDFium calls go through one serialised gateway** in the rendering
  adapter. No other module calls into PDFium, directly or indirectly. Rendering
  is therefore single-threaded at the engine level; parallelism lives in the job
  layer (for example preparing the next file while one renders), never inside
  concurrent PDFium calls.
- A missing PDFium binary at runtime means the application cannot render. The
  installer must verify the binary is present after install, and the application
  must fail at startup with a plain message and a repair action (reinstall),
  not with a crash or a blank viewer.
- The rendering trait must be written so the pure-Rust hayro renderer can be
  substituted later without changing callers. The trait covers: open document,
  page count, render page to bitmap at a resolution, extract text with positions,
  and fill a form field. Anything PDFium-specific (for example PDFium build
  feature flags) stays inside the adapter.

### 3.6 Version discipline

- `egui`/`eframe` are 0.x with breaking minors (a past minor renamed the main
  update function and unified panels). Pin exact versions in `Cargo.lock`,
  upgrade deliberately, and budget a migration pass per upgrade. Never float a
  wildcard version in a shipping build.
- The same applies to `lopdf`, `pdfium-render`, `printpdf`, `krilla`, and
  `tesseract-rs`/`kreuzberg-tesseract`: all 0.x, all capable of breaking an API
  in a minor release.
- The lockfile is committed. Release builds always build from the committed
  lockfile, never from freshly resolved versions.

---

## 4. Lazy-download mechanism

### 4.1 Requirement (from the boss)

Heavy integrated engines are **not bundled** in the installer. They download on
first use, exactly as the reference behaviour the boss asked for ("like cit-pdf
does" — heavy modules load on demand, not up front). A user who never uses a tool
that needs a heavy engine never downloads it, never pays its disk cost, and never
waits for it.

### 4.2 Trigger — first use of a tool needing the engine

- The trigger is the first use of a tool that needs the engine. "Use" means the
  user presses Run (or the tool otherwise starts work), not merely opening the
  tool screen. Opening a screen, reading its options, or hovering a button must
  never start a download.
- Before the download starts, the tool screen shows what is about to happen:
  the engine name, the approximate download size, and that the download happens
  once and is then cached for offline use. The user confirms (one button:
  "Download and continue"). There is no silent background download of a heavy
  engine.
- If the same engine serves several tools, the first tool to need it triggers the
  download; later tools find it already cached and start immediately.
- If the user cancels the download, the job does not start, no partial engine is
  kept as if it were complete (§4.4), and the tool returns to its ready state.

### 4.3 Download source, integrity, and licensing gate

- **Source.** Engines download only from the project's own release distribution
  (the same host that serves application updates, or project-owned release
  storage). No engine is fetched from a third-party mirror, a user-supplied URL,
  or an arbitrary address. The download URL for each engine version is fixed in
  the engine catalogue shipped with the application, not constructed from user
  input.
- **Checksum and signature verification before first use.** Every engine package
  ships with a published checksum (SHA-256) and a signature from the project.
  After download, the application verifies the checksum and the signature
  *before* the engine is used for the first time. Verification failure means the
  engine is rejected, the downloaded bytes are deleted, and the user sees a plain
  message ("The downloaded engine could not be verified") with a retry action.
  A failed verification is never bypassed, retried silently with a different
  source, or treated as a warning.
- **Licensing gate.** An engine enters the download catalogue only after its
  license has been checked: permissive (MIT/Apache-2.0/BSD-style/MPL) or
  otherwise compatible with distribution inside this application. A copyleft
  engine is never added to the catalogue. The catalogue records each engine's
  license, and the in-app licences screen (§3.3) lists lazy engines alongside
  bundled ones.
- **Atomic install.** A download lands in a temporary file first. Only after
  verification succeeds is it moved into its final cache location. A crash or
  cancellation mid-download never leaves a half-installed engine that a later
  run mistakes for a good one.

### 4.4 Download destination and local cache

- **Destination.** Engines live in the user's local application data directory,
  under a dedicated `engines/` folder (for example, on Windows, under
  `%LocalAppData%\PDF All in One 247\engines\`), one subfolder per engine and
  version. Engine files never live in the installation folder (which may be
  read-only for a per-user install) and never in a temporary folder that the
  operating system may clean.
- **Cache behaviour.** Once downloaded and verified, an engine works fully
  offline. No network check is made before using a cached engine, and no
  expiry forces a re-download. A cached engine is used as-is until the
  application explicitly updates it (§4.6).
- **Per-language data.** OCR language data is cached per language, in the same
  `engines/` area, one file (or folder) per language code. Downloading one
  language never downloads another.

### 4.5 Progress UI, cancellation, and retry

- **Progress UI.** Every download shows a real progress indicator: engine name,
  bytes downloaded out of total bytes, percentage, and current speed where the
  server provides a content length. If the server does not provide a length, the
  indicator shows bytes downloaded and an indeterminate state, and says so.
  The download runs on a worker thread; the interface stays responsive, and the
  user can use other tools while a download proceeds in the background, except
  that the tool waiting on the engine stays in its waiting state.
- **Cancellation.** The user can cancel a download at any time. Cancellation
  deletes the partial download, leaves no half-installed engine, and returns
  the tool to its ready state. Cancelling a download is never an error.
- **Retry on failure.** A failed download (network drop, server error, timeout)
  shows what happened in plain language, keeps no partial file as if complete,
  and offers a retry button. Retries are user-initiated, not automatic and not
  unbounded: one automatic retry for a transient network error is permitted,
  after which the user must press retry. Repeated failures must not hammer the
  server; each retry waits longer than the last (back-off) and the UI says the
  download will be retried only when the user asks.
- **Offline at download time.** If there is no network when a lazy engine is
  needed, the tool shows as unavailable with a clear explanation ("This tool
  needs the [engine name] engine, which is downloaded on first use. Connect to
  the internet once to download it (about [size]); afterwards it works
  offline."). It never crashes, never shows a blank screen, and never runs a
  degraded substitute without saying so.

### 4.6 Version management and updates

- **Versioned cache.** Each cached engine records its version in a small manifest
  next to the engine files. The application knows, for each engine, which version
  it has and which version the current application release expects.
- **Application updates do not silently invalidate engines.** When the application
  updates, cached engines keep working unless the new release declares a minimum
  engine version. If a newer engine version is required, the next use of a tool
  needing that engine triggers the same first-use flow (with the size and the
  reason shown), and the old version is removed only after the new one verifies.
- **Engine updates are separate from application updates.** An engine may be
  updated without shipping a new application version (for example a new OCR
  language model). Such an update is announced in the Engine Settings screen and
  applied on next use of the affected tool, or immediately if the user chooses
  "Update now". An engine update never starts silently during a job.
- **Rollback.** If a newly downloaded engine version fails its self-check on
  first use, the application falls back to the previously cached version if one
  exists, reports the failure, and does not delete the known-good version until
  a replacement has verified.

### 4.7 Storage accounting and removal (Engine Settings)

- **Engine Settings screen.** A dedicated settings screen lists every engine:
  name, purpose, bundled or downloaded, version, size on disk, and last used.
  It shows the total disk used by all downloaded engines.
- **Removal.** The user can remove any downloaded engine from Engine Settings.
  Removal deletes the engine files and frees the space, and the next use of a
  tool needing that engine triggers the first-use download flow again. Removing
  an engine never removes user files, settings, favourites, or recents.
- **Bundled engines cannot be removed** from this screen (they are part of the
  installation). The screen says so where it applies.
- **Accounting honesty.** Sizes shown are measured from the disk, not quoted
  from the catalogue. If a download is interrupted, the partial file's size is
  shown separately as "incomplete download" until it is deleted or resumed.

### 4.8 Unavailable-engine behaviour (binding)

When a tool's engine cannot be provided — not downloaded and no network, download
failed, verification failed, or the engine was removed — the tool **shows as
unavailable with a clear explanation, not a crash**. The tool's screen remains
openable so the user can read what it does and what it needs; the Run control is
disabled with the reason beside it, and the action that would fix it (download,
retry, connect to the internet) is offered as a button. The application never
hides the tool, never shows a blank screen, and never substitutes a weaker
engine silently. If a weaker fallback exists (for example `ocrs` for OCR), the
screen must name it, state its limits, and let the user choose it explicitly.

### 4.9 Engine table — bundled vs lazy

"Bundled" means shipped inside the installer and present from first launch.
"Lazy" means downloaded on first use per §4.2, verified per §4.3, cached per §4.4.

| # | Engine | Bundled / Lazy | Reason |
|---|---|---|---|
| E1 | lopdf 0.47.0 (structure operations) | **Bundled** (compiled in) | Small, pure Rust, needed by almost every tool from first launch. No download makes sense. |
| E2 | PDFium binary via pdfium-render 0.9.6 (rendering, thumbnails, text with positions, form fill) | **Bundled** | Small (~8 MB per platform, unverified exact size — §10), and needed by the viewer from first launch. The application cannot show a page without it. |
| E3 | printpdf 0.13.0 (simple creation) | **Bundled** (compiled in) | Small, pure Rust, needed by creation tools in the MVP. |
| E4 | krilla 0.8.2 + pdf-writer 0.15.0 (standards-compliant creation, PDF/A where feasible) | **Bundled** (compiled in) | Small, pure Rust, needed by creation and PDF/A tools. |
| E5 | pdf-extract 0.12.x lineage (plain-text extraction) | **Bundled** (compiled in) | Small, dependency-light, no external files. |
| E6 | Image codecs (JPEG, PNG, WebP, BMP, TIFF encode/decode; SVG rasterisation for input) | **Bundled** | Small libraries, needed by image tools from first launch. HEIC decode depends on a platform codec where available; if the platform cannot decode HEIC, the tool reports that plainly rather than failing silently (see §10). |
| E7 | Tesseract core (OCR engine + orientation detection) | **Lazy** | A C++ engine with native libraries: several MB of binaries that only OCR and Auto-Rotate users need. Downloading it for every user would bloat the base installer for a minority feature. Trigger: first Run of OCR PDF (T-OCR-01) or Auto-Rotate (mode of T-ORG-09). |
| E8 | Tesseract language data (`tessdata`, per language) | **Lazy, per language, on first use** | Each language is a separate data file. The first OCR/Auto-Rotate use downloads the language(s) the user selects (default: the interface language where a matching trained data file exists, plus English as a fallback). Additional languages download when first selected. Orientation data (`osd`) downloads together with the first OCR language, because Auto-Rotate needs it. |
| E9 | ocrs ONNX models (text detection + text recognition) | **Lazy** (fallback only) | Only needed if the pure-Rust fallback path is selected. Models are external downloads; they are never fetched unless the fallback is explicitly chosen. |
| E10 | Office-conversion engine (headless office suite — see §5) | **Lazy** | Very large — on the order of hundreds of MB. Bundling it would multiply the installer size several times over for a feature only some users need. This is the largest single lazy engine and the main reason the lazy mechanism exists. Trigger: first Run of any Word/Excel/PowerPoint/OpenDocument → PDF tool, or any PDF → Word/Excel tool. **Engine choice still open — boss decision required (§5, §10).** |
| E11 | Ebook-conversion engine (EPUB/MOBI/FB2 → PDF) | **Uncertain — see §4.10** | No engine has been selected. If it is a small pure-Rust reader, it may be bundled; if it needs the office engine or a separate converter, it is lazy and shares that engine's download. Marked UNDETERMINED (§10). |
| E12 | Timestamp authority client (RFC 3161) | **Neither — network service** | Not a downloaded engine. It is a network call to an external authority, made per use, sending only the document hash (§1.2). No engine is cached for it. |
| E13 | qpdf binary (linearization, structural repair, `--check`) | **Not in v1 — deferred** | No Rust binding exists. Bundling the binary is a Phase 3 option. Until then, Linearize (T-CMP-09) and Repair (T-CMP-13) are deferred tools (§5), not lazy engines. |

**Counts.** Bundled engines: 6 (E1–E6). Lazy engines: 4 (E7–E10, counting
Tesseract core, language data, ocrs models, and the office engine as four entries;
language data is one entry covering many per-language files). Network service, not
an engine: 1 (E12). Uncertain: 1 (E11). Deferred, not in v1: 1 (E13).

### 4.10 Uncertain classifications (stated, not guessed)

- **E11, ebook conversion:** the research did not settle which engine converts
  EPUB/MOBI/FB2 to PDF, or how large it is. Do not assume it is bundled and do
  not assume it rides on the office engine. Resolve in the Phase 0 spike: if
  the chosen path is small and pure-Rust, bundle it; if it needs the office
  engine, mark it lazy and sharing E10's download; if it needs a third engine,
  add it to this table as a new lazy entry.
- **HEIC decode (inside E6):** whether HEIC decoding is available on all target
  platforms without an extra codec download is unverified. If a platform needs a
  codec, that codec is either bundled per platform or the HEIC tools report the
  limitation; the decision is a Phase 0 spike item (§10).
- **SVG → PDF (T-C2P-07) and PDF → SVG (T-CFP-06):** the vector conversion path
  (which library renders or writes SVG) was not settled by the research. It is
  expected to be small and bundled, but the exact library is UNDETERMINED (§10).

---

## 5. Known gaps, with the chosen approach for each

Honest statement of what the chosen Rust stack cannot do well yet, and what the
application does about each gap. None of these gaps may be hidden from the user
or promised for v1.

| # | Gap | Chosen approach |
|---|---|---|
| G1 | **PDF ↔ Word/Excel (and PowerPoint/OpenDocument) conversion.** Table-stakes in 9 out of 9 top apps, but no good pure-Rust path exists. | **Lazy headless office engine (E10).** Spec the mechanism fully (§4): download on first use, verify, cache, work offline afterwards. **Boss decision still open:** which engine, and whether to accept a download of hundreds of MB. Until the boss decides, the affected tools (T-C2P-01–03, T-C2P-18–20, T-CFP-07–08, and related) are specified as *engine-pending*: their screens, options, and outputs are specified, but they ship only when the engine decision lands. They must never be shown as working before the engine exists. Alternatives the boss may still choose instead: defer to Phase 3, or a cloud conversion service — the cloud option would break the offline/privacy principle (§1.2) and must be approved explicitly as a principle exception if ever chosen. |
| G2 | **True text editing and reflow** (click a paragraph, change wording, text reflows — T-EDT-02). No Rust crate reflows text on an existing page. | **Deferred to Phase 3.** Not in v1 or Phase 2. In the meantime the application offers what Rust can do honestly: overlay-based visual edits (cover with a rectangle and place new text — labelled as visual-only, because it breaks the underlying text layer), annotation, and watermark/header/footer tools. The Edit Text tool screen must not promise reflow until a real path exists. |
| G3 | **Digital-signature creation** (sign with an X.509 certificate — T-SEC-08). `pdfium-render` reads signatures and exposes digest helpers only; nothing in pure Rust creates a standards-compliant PKCS#7 signature. | **Deferred to Phase 3.** Do not hand-roll signing. Phase 1–2 offer visual signing (drawn/typed/uploaded signature image, T-EDT-07) and signature *validation* (T-SEC-09, reading only), both clearly labelled so a user never mistakes a visual signature for a cryptographic one. Creation waits for a dedicated signing library or an external tool integration, decided by a Phase 3 feasibility spike. |
| G4 | **PDF/A conversion of arbitrary files** (T-CMP-08). krilla creates PDF/A for *new* documents; there is no pure-Rust way to convert an arbitrary existing PDF to PDF/A. | **krilla where feasible (Phase 2).** For new documents and for rebuildable content, use krilla's PDF/A path. For arbitrary existing PDFs, the tool must report per file whether a compliant conversion is achievable, and must not claim PDF/A compliance it cannot verify. Full arbitrary conversion is a Phase 3 spike item. |
| G5 | **Linearization and structural repair** (T-CMP-09 Linearize, T-CMP-13 Repair). No Rust binding to qpdf exists; qpdf is the reference for linearization, structural repair, and checking. | **Deferred.** No Rust API path in v1. The Phase 3 option is bundling the qpdf binary (C++, Artistic-2.0 — license must be checked before adoption) or accepting a reduced repair scope built on lopdf (recover what the object model can parse, report the rest as unrecoverable). Until then, both tools are deferred and must not appear as working tools. |
| G6 | **ocrs as a pure-Rust OCR fallback.** Latin alphabet only, early preview, no orientation API, and in one November 2026 benchmark it recognised 1,743 of 1,955 words against Tesseract's 1,877. | **Fallback only, never a Tesseract replacement.** Kept behind a build flag for a future pure-Rust build. Auto-rotate on `ocrs` would need OCR at four rotations with scoring (four times the cost) and a test corpus; that design is not approved for v1. If the fallback is ever offered to a user, its screen must state the limits (Latin only, lower accuracy, no orientation detection). |
| G7 | **Redaction (true removal of text and images).** No crate offers it; it needs content-stream surgery plus font/subset cleanup. | **Not in v1.** Visual covering is not redaction and must never be labelled as such. True redaction is a Phase 3 item, and only with a large test corpus proving the underlying text and images are actually gone (re-parse and search the output). |
| G8 | **High-fidelity rendering without PDFium.** The best pure-Rust renderer (hayro 0.9.0) is feature-incomplete, unoptimised, and cannot open encrypted files. | **Accept PDFium as an isolated module (E2).** The rendering trait (§3.5) keeps the hayro substitution path open. If the pure-Rust goal ever becomes absolute, v1 preview and thumbnails would be weaker or missing — that trade-off must be stated to the boss at the time, not discovered later. |
| G9 | **Form filling is PDFium-only; XFA and JavaScript are out of scope everywhere in Rust.** | Form filling (T-EDT-09) uses the PDFium adapter. If PDFium were ever dropped, form tools go with it. XFA forms and JavaScript in PDFs are out of scope for v1 and must be reported as unsupported when encountered, not silently ignored. |
| G10 | **PDF Editor (T-EDT-01) as a full annotation editor.** The reference implementation is the heaviest subsystem in its class; Rust has no equivalent ready-made editor. | Phased: Phase 1–2 ship annotation as discrete tools (highlight, comment, stamps, watermark) built on `pdf-core` + PDFium annotation support. A full in-place visual editor is a Phase 3 design item, not a v1 promise. |

---

## 6. Internationalisation (i18n) architecture

### 6.1 Languages

Twelve languages: English (en), Vietnamese (vi), Chinese Simplified (zh-CN),
Spanish (es), Hindi (hi), Arabic (ar), Portuguese (pt), French (fr), German (de),
Japanese (ja), Korean (ko), Russian (ru). **English is the default** and the
fallback for any missing string: if a string has no translation in the selected
language, the English text is shown and the gap is logged for the translation
pass. The application never shows a raw key (for example `tools.merge.title`)
to the user.

### 6.2 Fresh translations (clean-room rule)

All translations are written fresh for this application. **No string is copied
from any previous locale file.** Translations are produced by new machine
translation plus human review, or by professional translation. Reusing translated
strings from another application would contaminate the clean-room claim, so the
translation pipeline starts from the English source strings in this project only.
The cost is real (12 languages × the full key set) and is part of the Phase 1
estimate; it is not a task that can be skipped by copying.

### 6.3 String-key discipline (binding rule)

- **No hardcoded user-visible English in code paths.** Every string the user can
  see — button labels, headings, descriptions, option names, error messages,
  tooltips, empty states, progress text — comes from the string catalogue by key.
  A hardcoded user-visible string in a code path is a defect, caught by review
  and by a check that scans for user-facing literals.
- Keys are namespaced by area (`common.*`, `home.*`, `tools.<tool-id>.*`,
  `errors.*`, `settings.*`, `engines.*`). Tool names, one-line descriptions,
  keywords, synonyms, and task phrasings live in the tool registry (§2.2) and
  are translated through the same catalogue.
- Plurals, numbers, dates, and file sizes are formatted through locale-aware
  formatting, not by concatenating English fragments. A sentence is never built
  by joining translated fragments in code order; each full sentence is one key.
- Error messages are user-facing strings with keys, not engine error text.
  Engine diagnostics go to the log (§7); the user sees a translated,
  plain-language message.

### 6.4 RTL (Arabic) support in egui

- Arabic is right-to-left. The UI shell must support RTL layout: text alignment,
  reading order, and mirrored placement of directional controls (back/forward,
  start/end alignment) follow the selected language's direction. This is a
  first-class requirement, not a post-release fix.
- RTL in a native Rust UI is unverified and must be tested directly in the
  Phase 0 spike: render the home screen and one tool screen in Arabic, check
  alignment, mirroring, and text shaping, and record what egui handles and what
  needs manual work. The spike result decides whether RTL needs custom layout
  code or a framework workaround before Phase 1.
- Numbers, file sizes, and file paths stay left-to-right inside RTL text, as
  users expect; only the surrounding interface direction flips.

### 6.5 Language switcher

- A language switcher is present in Settings and reachable from the home screen.
  Changing the language applies immediately to the whole interface without a
  restart, and the choice is stored in settings (§7) and remembered across
  launches.
- The switcher lists languages by their own native names (for example "Tiếng
  Việt", "العربية"), not by English names, so a user can find their language
  without reading English.
- The download catalogue (§4) and the OCR language list (§4.9, E8) are separate
  from the interface language: a user may run the interface in Vietnamese and
  OCR a document in English. The two choices must not be confused in the UI.

### 6.6 Translation workflow

- The English source strings are the single source of truth. A key is added in
  English first; translations follow. A release may ship with a language marked
  incomplete (shown as such in the switcher, with a coverage percentage) rather
  than shipping untranslated keys, but English-first is the default and the
  Phase 1 goal is full coverage of the 12 languages for the shipped tools.
- Machine-quality translations are acceptable for v1 only where they have been
  reviewed for the shipped tool screens; unreviewed machine output must be
  flagged in the translation pass and reviewed before the strings reach a
  release that presents them as final.

---

## 7. Data and privacy

### 7.1 What is stored locally

All of the following live on the user's own machine, under the local application
data directory (Layer 5, §2.5). Nothing in this list leaves the machine.

| Stored | Contents | Notes |
|---|---|---|
| Settings | Interface language, theme, default output folder, update channel, engine preferences, onboarding seen | Plain local file. No account, no identifier. |
| Recents | Last tools used (tool IDs + time of successful run) | At most the last 6 distinct tools. Successful runs only. |
| Favourites | Starred tool IDs | User-chosen. |
| Recent files | Last output file paths + tool used + time | **Paths only.** Never file contents, never thumbnails of user files. A moved or deleted file shows greyed as "File moved". At most the last 8 outputs. |
| Engine cache | Downloaded engines + version manifests (§4.4) | Under `engines/`. Removable from Engine Settings. |
| Logs | Application log: job start/finish, errors, engine downloads, version info | See §7.3. Rotated and size-capped. |

### 7.2 What is NEVER stored or sent

- **File contents.** The contents of a user's PDF (or any input file) are never
  written to a log, a cache, a recent-files entry, a crash report, or any network
  request — with the single exception of the Timestamp tool, which sends only a
  document hash (§1.2), never the document.
- **Passwords.** Passwords are held in memory only for the duration of the job
  that needs them, then cleared. They are never written to disk, to logs, to
  settings, or to recent-files entries. A password-protected file's password is
  never stored to "remember" it.
- **Document text, images, or metadata** extracted during a job are held in
  memory for that job and discarded when it finishes, except for the output file
  the user explicitly asked for.
- **Telemetry.** There is no usage telemetry, no analytics, and no tracking
  identifier in v1. If telemetry is ever proposed, it is a spec change requiring
  explicit opt-in, and this section must be updated first.

### 7.3 Logs

- Logs record events, not content: job started/finished (tool ID, file name —
  name only, not path where avoidable — file size, page count), errors by code,
  engine downloads (engine, version, size), and application version.
- Logs never contain file contents, document text, passwords, or full file paths
  containing personal folder names beyond what is needed to diagnose a failure;
  where a path is needed, only the file name is logged.
- Logs are capped in size and rotated. The user can open the log folder from
  Settings and can clear logs.

### 7.4 Crash-report behaviour

- **Opt-in only.** Crash reporting is off by default. The first time the
  application crashes, the user is asked whether to send a report; nothing is
  sent without that explicit choice. The choice is remembered and changeable
  in Settings.
- A crash report contains: application version, operating system version, the
  stack trace, and the tool that was running (by ID). It contains **no file
  contents, no file names, no document text, and no passwords**.
- If the user declines, the crash is logged locally only (§7.3).

### 7.5 Working files and temporary data

- Jobs work on temporary copies where the operation requires it; temporary files
  live in the operating system's temp area and are deleted when the job finishes
  or the application exits. A job that is cancelled deletes its partial output.
- The application never leaves a user's document in a temp folder after the job
  ends.

---

## 8. Updates and distribution

### 8.1 Velopack — installer and auto-updates

- **Packaging tool:** Velopack (stable 1.2.161, MIT). One tool produces the
  Windows `Setup.exe` installer, full and delta update packages, and a portable
  zip, from the release build output.
- **Install:** per-user install to `%LocalAppData%`, **no admin prompt**.
  Start Menu shortcut and an uninstall entry are created. The installer verifies
  after install that the PDFium binary (E2) is present (§3.5).
- **Delta updates:** the application checks its update feed (a static HTTPS host
  or GitHub Releases), downloads the delta package, applies it, and restarts.
  Delta packages keep updates small. The feed is the same for everyone — there
  are no staged rollouts in Velopack itself; a staged rollout, if ever wanted,
  is done by publishing the feed change later, not by a Velopack feature.
- **Update UI is ours to build.** The application owns the update prompt, the
  progress display, the restart, and the "what's new" text. An update never
  starts a download without telling the user, and never restarts the application
  while a job is running: if a job is running, the update waits or asks.
- **Portable zip:** a portable build is produced alongside the installer for
  users who prefer it. The portable build keeps its settings, recents, and
  engine cache next to the executable (portable mode), not in the per-user
  application data folder.
- **Build requirement:** the `vpk` CLI is a .NET tool and needs .NET SDK 8 on
  the build machine. Users do not need .NET.
- **Known watch-item:** update-apply stalls have been reported on some Windows
  setups (Velopack issue #947, July 2026 report). The apply path must be tested
  on a real Windows machine in the packaging smoke test (§9.4), not only on CI.

### 8.2 Release channels

- **Stable** is the default channel and the only channel in v1. It receives
  tested releases.
- **Beta** may be added later for users who opt in. A beta build is a separate
  install that does not replace the stable install, and its update feed is
  separate. Adding a beta channel is a spec change, not an implicit consequence
  of having an updater.
- The update feed URL and the channel are visible in Settings. The user can
  turn automatic update checks off; manual "Check for updates" remains.

### 8.3 Code signing

- **Ship signed on every platform from v1.** Unsigned Windows builds trigger
  SmartScreen and Defender warnings; unsigned macOS builds are blocked by
  Gatekeeper by default. An unsigned release is not a release.
- **Certificate: OV (Organisation Validation).** EV no longer buys instant
  SmartScreen trust: Microsoft removed the EV instant-reputation shortcut in
  March 2024. Do not pay the EV premium for that reason. Expect reputation
  build-up: the first releases on a new OV certificate will still see
  SmartScreen warnings until the certificate accumulates downloads and
  reputation. Plan for this honestly — the download page and the first-run
  experience must explain it, and support must expect the question.
- Signing happens inside the packaging step (Velopack needs its own binaries
  signed at specific points; the same principle applies to any MSI/NSIS path).
  The certificate and key live in CI secrets, never in the repository.
- **MSIX / Microsoft Store** is a later channel, not v1. It needs a Store
  identity and publisher, and its process details were not verified in the
  research (§10). Existing in-house MSIX experience (from the CleanRename work)
  is to be reused rather than re-researched when the channel is taken up.
- **macOS notarization:** Apple Developer ID plus notarization is a separate
  process (Apple Developer Program, ~$99/year — cost and process not verified
  on the research date; confirm before promising macOS). Confirm before
  committing to a macOS release date.

---

## 9. Testing approach

### 9.1 Fixture corpus (first, before tools)

- Before writing tools, collect a fixture set and commit it under the engine
  tests area with a manifest stating, for each fixture, the expected page count,
  text, rotation, and behaviour. Fixtures must include: 1-page and multi-page
  PDFs; rotated pages; encrypted PDFs (with known passwords); PDFs with forms,
  annotations, and embedded images; PDFs with unusual fonts and missing
  ToUnicode maps; a damaged cross-reference table; incremental updates; and
  files spanning PDF 1.4 through PDF 2.0.
- The corpus is a living asset: every bug found in a real user file that can be
  shared becomes a new fixture (sanitised) with a regression test.

### 9.2 Engine tests — round-trip and golden files

- **Per-operation tests.** For every operation (merge, split, rotate, reorder,
  metadata, password, compress), assert on the **re-parsed output**: open the
  result with lopdf *and* with pdfium-render and check page count, text, and
  rotation. "No error" is not a passing test.
- **Round-trip property.** For generated documents, `parse(generate(x)) == x`:
  generating a document and re-parsing it must reproduce the intended content.
- **Golden-file tests.** For every operation, keep an input file plus an expected
  output (or the expected SHA-256 of a canonicalised output). lopdf output is
  deterministic enough for byte comparison *if* metadata and dates are
  controlled — tests set a fixed creation/modification date, or compare after
  stripping the trailer and file identifier.
- **Rendering comparison by pixel difference, not byte equality.** For renders,
  compare thumbnails by perceptual hash or a pixel-difference threshold, never
  by exact bytes: font rendering varies by platform. This is the approach used
  by the hayro and krilla visual test suites.
- **Hostile-input tests.** Truncated files, huge nesting depth (the lopdf
  GHSA-6fj4-rcr3-r7rr case — the stack-overflow via deeply nested objects,
  fixed in lopdf 0.42.0), zero-page PDFs, password-protected files without a
  password, and files with broken cross-references must all produce a graceful
  typed error, never a panic. Run the corpus under a fuzzer if time allows.
- **OCR and orientation tests.** A fixed set of rendered pages at 0°/90°/180°/270°
  with known ground truth and confidence thresholds; assert the rotation
  *decision*, not just the recognised text. Include low-text pages, where the
  correct decision is "leave unchanged".

### 9.3 UI tests — egui_kittest, one per tool screen

- **`egui_kittest` 0.37.0** drives the real application through the AccessKit
  tree: query buttons and inputs by role and label, synthesise clicks and
  typing, assert state, and take screenshots (0.37 adds video recording of
  tests). Write one kittest test per tool screen: open the screen, set inputs,
  run the job against a tiny fixture PDF, and assert that the output file exists
  and the status text is correct.
- **Hermetic tests.** UI tests run jobs against temp-directory fixtures, stub
  the update checker and any network, and never touch a real user file.
- **Screenshot and golden tests.** Render each tool screen once, store reference
  images, and diff on CI with a tolerance. `egui_kittest` supports snapshot
  comparison with an update-snapshots workflow.
- **i18n screen tests.** At least the home screen and one tool screen are
  screenshot-tested in Arabic (RTL) and in one long-string language (German),
  to catch layout overflow and mirroring failures early.

### 9.4 Integration and packaging tests

- **CI matrix:** run the engine and UI test suites on Windows, macOS, and Linux.
- **Packaging smoke test:** run `vpk pack`, install the result on a Windows
  runner, launch the executable, and run one merge job end to end. Also test
  updating from the previous version (delta apply plus restart) on a real
  Windows machine, covering the known Velopack apply-stall watch-item (§8.1).
- **Manual QA checklist per release:** install signed versus unsigned behaviour;
  update from the previous version; file associations if any; launch with no
  GPU (software renderer fallback); and a 200-page PDF performance sanity check.
- **License audit in CI** (§3.3) runs on every commit and blocks the release if
  a copyleft dependency enters the tree.

---

## 10. Open questions / UNDETERMINED list

Anything the research did not settle. No item here may be silently assumed in
implementation; each needs a spike, a decision, or a boss answer before the
affected work is committed.

| # | Item | Status |
|---|---|---|
| U1 | **PDF ↔ Word/Excel engine choice (G1).** Which headless office engine, its exact download size, its license, and whether the boss accepts a download of hundreds of MB. | UNDETERMINED — boss decision open. Blocks the office-conversion tools. |
| U2 | **Exact PDFium binary size per platform.** Quoted as ~8 MB from one secondary source; not independently verified. | UNDETERMINED — measure in the first packaging spike. |
| U3 | **Exact Tesseract binary + tessdata sizes.** Binary size impact was not verified numerically; expect several MB of libraries plus models, not tens of MB. Per-language data file sizes also unverified. | UNDETERMINED — measure in the first packaging spike; the sizes feed the download-confirmation text (§4.2). |
| U4 | **ocrs ONNX model sizes.** Not verified. | UNDETERMINED — measure before promising anything about the fallback path. |
| U5 | **Ebook-conversion engine (E11).** Which engine converts EPUB/MOBI/FB2 to PDF, how large it is, bundled or lazy. | UNDETERMINED — Phase 0 spike. |
| U6 | **HEIC decode availability per platform.** Whether every target platform can decode HEIC without an extra codec download. | UNDETERMINED — Phase 0 spike. |
| U7 | **SVG conversion path.** Which library renders SVG input and writes SVG output (T-C2P-07, T-CFP-06). | UNDETERMINED — Phase 0 spike; expected small and bundled, not confirmed. |
| U8 | **Exact latest pdf-extract version and release date.** The 0.12.x lineage was evidenced via a fork note, not from the crate's own page. | UNDETERMINED — confirm from crates.io before pinning. |
| U9 | **Tesseract binding choice.** `tesseract-rs` 0.4.0 vs `kreuzberg-tesseract` (4.10.4 / 5.0.0-rc). | UNDETERMINED — Phase 0 spike: whichever builds cleanly on the Windows CI runner with a working bundled build wins; record the decision. |
| U10 | **MSIX / Microsoft Store process details.** Not verified in depth. | UNDETERMINED — later channel; reuse in-house CleanRename MSIX experience when taken up. |
| U11 | **macOS notarization cost and process.** Apple Developer Program ~$99/year quoted but not verified; notarization steps not verified. | UNDETERMINED — confirm before promising macOS. |
| U12 | **RTL in egui.** Arabic layout, mirroring, and text shaping in the native UI are unverified and were never verified in a browser for the reference app either. | UNDETERMINED — Phase 0 spike must render Arabic screens directly (§6.4). |
| U13 | **Slint UI-test tooling (if the UI decision were ever reopened).** No first-party harness equivalent to `egui_kittest` was verified. | UNDETERMINED — moot while egui is chosen; recorded so the decision is not reopened on an assumption. |
| U14 | **Whether Slint 1.18 fixed OS file-drop paths.** Not verified. | UNDETERMINED — moot while egui is chosen. |
| U15 | **`oar-ocr` quality.** Appears in crate rankings; not evaluated. | UNDETERMINED — evaluate before any OCR decision that involves it; not a v1 dependency. |
| U16 | **Auto-Rotate confidence threshold.** The threshold above which a rotation is applied must be tuned on a real test corpus; the reference test shows even correct runs include low-confidence pages. | UNDETERMINED — tune in the Phase 0 Tesseract OSD spike on real rotated scans. |
| U17 | **lopdf AES encryption support.** The MVP Protect/Unlock tool assumes lopdf's encryption covers the needed algorithms; verify before committing the tool. | UNDETERMINED — verify in the Phase 0 spike. |
| U18 | **Money model, target OS order beyond Windows-first, i18n scope for v1, AI features, and the trademark check.** RESOLVED by the boss on 2026-12-04 10:41 — see `README.md` § Decisions: open-core (free core + paid Pro), Windows first, English first for v1, AI out of v1, renamed to "PDF All in One 247". | RESOLVED — boss decisions recorded in `README.md`. |

---

## Appendix A — Tool-to-engine mapping (126 tools)

Mapping from `spec/inventory.md` to the engines in §4.9. "Primary" is the engine
that does the work; "also" lists engines involved. Tools marked *engine-pending*
or *deferred* are not shippable until the gap in §5 is resolved.

| Inventory group (count) | Tools (spec IDs) | Primary engine | Also / notes |
|---|---|---|---|
| Convert to PDF (33) | T-C2P-01–03, 18–20, 29, 32 (office/OpenDocument/Visio/WPS) | E10 office engine — **lazy, engine-pending (U1)** | PDF output assembled by E1/E3/E4. |
| Convert to PDF (33) | T-C2P-04–11 (JPG/PNG/WebP/SVG/BMP/HEIC/TIFF/Images) | E6 image codecs + E3/E4 creation — **bundled** | HEIC decode per U6; SVG per U7. |
| Convert to PDF (33) | T-C2P-12–17 (Text/Markdown/JSON/XML/CSV/RTF) | E3/E4 creation — **bundled** | RTF may need E10 if rich-text fidelity requires it — spike item. |
| Convert to PDF (33) | T-C2P-21–28, 30–31, 33 (ODG/EPUB/MOBI/FB2/CBZ/XPS/Email/WPD/Pages/PUB/PSD) | E11 ebook engine — **uncertain (U5)**; email/archive paths to be settled in spike | PSD via E6 image path where feasible. |
| Organize & Manage (28) | T-ORG-01–09, 11–18, 23–28 (merge/split/multi/reorder/extract/delete/rotate/reverse/mix/booklet/N-up/poster/overlay/bookmarks/numbering/page-size) | E1 lopdf — **bundled** | Thumbnails and preview via E2. Auto-Rotate mode of T-ORG-09 also uses E7+E8 (lazy). T-ORG-10 custom degrees uses E2 render path. |
| Organize & Manage (28) | T-ORG-19–22 (attachments, layers) | E1 lopdf — **bundled** | |
| Edit & Annotate (16) | T-EDT-01, 03–09, 15–16 (editor/crop/watermark/stamps/header-footer/sign-visual/forms/fill/remove-annotations/remove-blank) | E1 + E2 (PDFium form fill + annotations) — **bundled** | Full visual editor phased (§5, G10). Form creation writes new fields via E4/pdf-writer. |
| Edit & Annotate (16) | T-EDT-02 (Edit PDF Text) | — **deferred to Phase 3 (G2)** | No Rust path. |
| Edit & Annotate (16) | T-EDT-10–14 (invert/adjust/background/text colour, scanner effect) | E2 render + E6 re-encode — **bundled** | Colour changes are render/re-encode operations, not text-layer edits. |
| Convert from PDF (15) | T-CFP-01–06 (PDF → JPG/PNG/WebP/BMP/TIFF/SVG) | E2 render + E6 codecs — **bundled** | SVG output per U7. |
| Convert from PDF (15) | T-CFP-07–08 (PDF → Word/Excel) | E10 office engine — **lazy, engine-pending (U1)** | |
| Convert from PDF (15) | T-CFP-09–12 (PDF → CSV/JSON/Markdown/Text) | E5/E2 extraction — **bundled** | Table extraction via E1 + E2 positions. |
| Convert from PDF (15) | T-CFP-13–15 (PDF → CBZ/ZIP/Greyscale) | E1 + E6 — **bundled** | |
| Compress & Optimize (13) | T-CMP-01–07 (compress + 6 target-size variants) | E1 + E2 render + E6 re-encode — **bundled** | The 6 variants are one implementation with different target parameters. |
| Compress & Optimize (13) | T-CMP-08 (PDF → PDF/A) | E4 krilla where feasible — **bundled, Phase 2 (G4)** | Arbitrary-file conversion not promised. |
| Compress & Optimize (13) | T-CMP-09, T-CMP-13 (Linearize, Repair) | E13 qpdf binary — **deferred (G5)** | No Rust path in v1. |
| Compress & Optimize (13) | T-CMP-10–12 (Rasterize, Deskew, Font to Outline) | E2 render + E1 — **bundled** | Deskew is tilt correction, not rotation (§3.2). |
| Sign & Security (10) | T-SEC-01–07 (protect/unlock/permissions/flatten/sanitize/remove-metadata/remove-restrictions) | E1 lopdf — **bundled** | Encryption algorithms per U17. |
| Sign & Security (10) | T-SEC-08 (Digital Signature) | — **deferred to Phase 3 (G3)** | Visual signature is T-EDT-07, not this tool. |
| Sign & Security (10) | T-SEC-09 (Validate Signature) | E2 signature reading — **bundled** | Read-only. |
| Sign & Security (10) | T-SEC-10 (Timestamp) | E12 timestamp authority — **network-required (§1.2)** | The single network-required tool. |
| View & Inspect (5) | T-VEW-01–05 (view/compare/metadata/page-dimensions) | E2 render + E1 — **bundled** | Compare uses E2 renders + text diff. |
| OCR / Extract / AI (4) | T-OCR-01 (OCR PDF) | E7+E8 Tesseract — **lazy** | Fallback E9 ocrs, lazy, fallback-only (G6). |
| OCR / Extract / AI (4) | T-OCR-02–04 (extract images/tables, prepare for AI) | E1 + E2 + E5 — **bundled** | |
| Other / Advanced (2) | T-OTH-01 (Workflow Builder) | Orchestration layer (§2.2) chaining registered tools — **bundled** | Phase 3 design item; reuses existing tool jobs, adds no engine. |
| Other / Advanced (2) | T-OTH-02 (WASM Settings) | — **not applicable** | A settings page of the reference web app, not a tool in this native app. Its function (choosing where processing modules load from) is replaced by Engine Settings (§4.7). |

**Mapping summary.** Of the 126 tools: the MVP 10 are all bundled-engine tools
except OCR PDF (lazy Tesseract) and Auto-Rotate's OSD path (lazy Tesseract);
the bulk of Organize, Edit (except true text editing), Convert-from (except
Office), Compress (except PDF/A-arbitrary, Linearize, Repair), Security
(except signature creation), View, and Extract tools run on bundled engines;
the office-conversion family and the ebook family depend on lazy or
not-yet-decided engines; true text editing, signature creation, linearization,
and repair are deferred to Phase 3.

---

## Appendix B — Phase map (what ships when)

| Phase | Scope (from research §8) | Architecture notes |
|---|---|---|
| 0 — Spec + spike | Functional spec, UI spec, framework spike, PDFium binding spike, Tesseract OSD verification on real rotated scans, license + provenance setup | Resolves U2, U3, U9, U12, U16, U17; narrows U1, U5, U6, U7. |
| 1 — MVP (10 tools) | App shell, `pdf-core`, the 10 MVP tools, i18n infrastructure + 12 languages, fixture + kittest tests, Windows installer via Velopack | Bundled engines E1–E6 + lazy E7/E8. |
| 2 — Parity push (+10 tools) | Watermark, Page numbers, Crop, Metadata edit, N-up, Booklet, Flatten, Remove blank pages, Extract images, PDF → PDF/A (krilla where feasible); form fill via PDFium; batch processing | Still no deferred tools. |
| 3 — Hard tools | Office-conversion decision, true text editing, redaction, digital signatures, repair/linearize, AI features (needs a model/API) | Each needs its own feasibility spike and spec amendment before work starts. |

---

*End of Architecture Specification v1.0 — 2026-12-04.*
