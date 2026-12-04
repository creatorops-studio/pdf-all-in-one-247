# Spike E — egui prototype

**Date:** 2026-12-04 · **Agent:** Spike Agent E · **Spec:** `ui-spec.md` §3–§5,
`architecture-spec.md` §2.1, §2.2, §2.6, §3.1, §9.3 · **Crate:**
`crates/app/` (the real app crate — the prototype replaces the skeleton
`main.rs`; a `src/lib.rs` was added so the kittest integration tests can
drive the real app) · **Plus one minimal module in `pdf-core`:**
`crates/pdf-core/src/render.rs` (new) + `pub mod render;` in `lib.rs`
(the real thumbnail path needed a rendering entry point; no existing
`pdf-core` code was changed).

## VERDICT: GO

**egui 0.37.0 + eframe 0.37.0 + rfd 0.17.2 as the UI shell: GO.** The pinned
versions compile on rustc 1.100.1 / edition 2024, the window opens at
1280×800, the Home layout meets the above-the-fold requirement (both rows
of Most Popular visible, not just the first), the async job pattern works
with progress/cancel, the command palette works, the tool-page pattern
works, and `egui_kittest` 0.37.0 runs headless. The thumbnail is **real**
(rendered through `pdf-core` → PDFium), not a placeholder.

Two spec-level findings need a decision before Phase 1 (see §7): the
spec's `egui_table 0.9.0` pin pulls **egui 0.35.0** as a second copy, so it
cannot be used in a 0.37 app as pinned; and egui **panics on a missing
glyph** by default, so UI text needs a font audit. Neither blocks the GO:
both have a known workaround (see §7.1–7.2).

## 1. Build check

| Item | Result |
|---|---|
| `egui = "0.37.0"`, `eframe = "0.37.0"`, `egui_table = "0.9.0"`, `rfd = "0.17"` (workspace pins, unchanged) | Compiles clean on rustc **1.100.1**, edition 2024 |
| Resolved (Cargo.lock) | egui **0.37.0**, eframe **0.37.0**, egui_table **0.9.0**, rfd **0.17.2**, egui_kittest **0.37.0**, pdfium-render **0.9.6**, lopdf **0.47.0** |
| First full `cargo build` (`CARGO_BUILD_JOBS=1`) | **13 m 09 s** (includes downloading all crates; VM: 1.5 shared CPUs, ~7.7 GB RAM) |
| First `cargo check` | ~3 m 54 s |
| Incremental build (one file touched) | **6.3 s** (app.rs), **8.7 s** (main.rs) |
| First test-profile build (`cargo test -p pdf-core`) | 5 m 20 s; later test runs 8–21 s |
| Full test suite time (after build) | kittest 3.2 s, render smoke 1.5 s |
| Warnings that matter | None from egui/eframe usage. Only: `egui_table` unused in the prototype (kept per pin — see §7.1), `tracing-subscriber` unused (pre-existing), and the pre-existing workspace `authors`/`homepage`/`repository` unused-field warnings in the root Cargo.toml. No deprecation warnings. |

No pinned version was changed. One dev-dependency addition:
`egui_kittest = { version = "=0.37.0", features = ["eframe"] }` in
`crates/app/Cargo.toml`. The `eframe` feature is required:
`egui_kittest` ships with **no default features**, and without it
`Harness::new_eframe` does not exist.

API facts learned while writing the prototype (0.37 differs from older
egui tutorials — see §7.3): `eframe::App::update` is gone; the trait now
requires `fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame)`
(the root `Ui` is passed in). `TopBottomPanel` / `SidePanel` are gone;
the unified API is `egui::Panel::top/right/bottom/left` +
`egui::CentralPanel`, all taking `&mut Ui` (not `&Context`), and the
width setter is `Panel::default_size`, not `default_width`.
`DroppedFile::path()` is a method returning `&Path`, not an `Option`
field. All of this is handled in the prototype; it is recorded here so
Phase 1 does not copy old-egui examples.

## 2. What was built

All in `crates/app/src/` (`main.rs`, `lib.rs`, `app.rs`, `registry.rs`,
`job.rs`, `dialogs.rs`) plus `crates/app/tests/kittest_flow.rs` and
`crates/pdf-core/src/render.rs` / `crates/pdf-core/tests/render_smoke.rs`.

### 2.1 Window — opens at 1280×800

`eframe::run_native` with `ViewportBuilder::with_inner_size([1280.0,
800.0])`, title "PDF All in One 247". Verified two ways: the kittest
above-the-fold test (viewport height measured ≈ 800) and a real window
under Xvfb (see §2.2). Under Xvfb the glow renderer falls back to
software GL (llvmpipe) with `libEGL warning: DRI3 error` lines in the
log, but the window opens and renders. The Windows (target-platform)
renderer path was not exercised on this VM.

### 2.2 Home screen (ui-spec §4) — screenshot + measurements

Screenshot: `docs/spike-e-home-1280x800.png` (real window, Xvfb,
1280×800, dark theme). Visible in it: top bar (app name left, search
field centre with "Search tools… (Ctrl+K)", Settings + EN right); hero
drop zone (~180 px) with "Drop PDF files here" + "Browse files…";
six "I want to…" chips in task language (Combine PDFs into one, Make a
PDF smaller, Turn a PDF into Word, Turn Word into a PDF, Sign a PDF,
Split a PDF into pages); Most Popular six in the fixed order (Merge,
Compress, Split, PDF to Word, JPG to PDF, Edit PDF); Browse by category
with collapsible sections (first expanded). No Favourites row, no
Recently Used row, no Recent Files section — first-run state, correctly
hidden while empty (§4.8).

**Above-the-fold (§4.9): HOLDS, with margin.** The kittest test
`home_above_the_fold_at_1280x800` asserts the recorded rects of the
search field, drop zone, chips row, and first Most Popular card all end
at or above y = 800. The screenshot shows more than the minimum: **both
rows** of the Most Popular grid are visible without scrolling.

### 2.3 File picker (rfd, async)

"Browse files…" (Home drop zone, tool-page drop zone, "Add more files")
opens the native picker via `rfd::AsyncFileDialog::pick_files`, driven
on a worker thread by a tiny hand-rolled `block_on` (park/unpark waker,
no async-runtime dependency). Results return through a channel; the
event loop never blocks. Adding files never clears existing files.
Add-time refusals are implemented: a non-PDF on a PDF tool is refused
with a message naming the file and the accepted types; a single-file
tool refuses a second file with the limit stated. **Not verified
interactively on this VM:** no user to click the dialog, and no
zenity/kdialog helper is installed (rfd's Linux backend needs a portal
or GTK dialog). The Windows native dialog still needs a manual check.

### 2.4 Progress + cancel + async job — the pattern, and its proof

`crates/app/src/job.rs`: worker thread → `mpsc` channel → UI polls
with non-blocking `try_recv` each frame → `ctx.request_repaint()`
while running → progress bar + percentage in the sticky bottom bar.
Cancel sets an `Arc<AtomicBool>`; the worker checks it every step
(~25 ms) and sends `Cancelled`; the page returns to its ready state
(notice: "Cancelled — nothing was changed. Ready to run again.") and a
fresh Run can start.

Proof (kittest, headless):
- `home_to_merge_run_to_result`: Run refused with 0 files and with 1
  file (Merge min = 2); starts with 2; **`start_run()` while a job runs
  returns `false`** — a second press cannot start a second job (the
  button is also disabled while running, so this is a second line of
  defence, not the only one); result panel appears within 10 s
  (fake job ≈ 2.5 s: 100 steps × 25 ms).
- `cancel_returns_to_ready_state`: cancel stops the job, no result is
  recorded, and a re-run completes.
- Run disabled reason is shown beside the button at all times
  ("Add 2 more files — Merge PDF needs at least 2.").

The job itself is **fake** (loop + sleeps, no PDF engine called) by
design — the UI never touches PDF bytes (§2.6). The channel / repaint /
cancel shape is the real one; the work inside the loop is what the real
orchestration call will replace.

### 2.5 Thumbnail — REAL (pdf-core → PDFium), not a placeholder

New `pdf-core::render` module: `render_page_rgba(path, page, dpi)` and
`page_count(path)`, both through one serialised `Mutex<Pdfium>` gateway
(spec §3.5), binding the library from `PDFIUM_LIB` env var, next to the
executable, or `./pdfium/lib/libpdfium.so`. A missing binary is a typed
error, never a crash. The app requests page counts + the first page's
bitmap on worker threads and uploads the RGBA bytes as an egui texture;
the UI never decodes a PDF itself (§2.6).

Proof:
- `crates/pdf-core/tests/render_smoke.rs`: renders
  `fixtures/text-4rot.pdf` p1 at 72 dpi via spike D's binary
  (`spikes/spike-d-pdfium/pdfium/lib/libpdfium.so`), asserts a
  non-empty bitmap with visible (non-white) pixels and a typed error
  for an out-of-range page. **Passed (1.48 s).**
- kittest `real_pdf_page_count_and_thumbnail`: adds the real fixture on
  the Merge page, waits for the page count to arrive in the file list
  and the thumbnail texture to upload, asserts the status names the
  real path ("Thumbnail: first page, rendered through pdf-core
  (PDFium), …"). **Passed (1.57 s).**

Provisional note (recorded in the module docs): `page_count` is served
through the rendering adapter because `pdf-core::document` is still a
skeleton with no page-count API. Once the document model lands, page
count must move to `document` and that function must be removed.

### 2.6 Command palette (Ctrl+K)

Overlay window anchored centre-top, above the current screen; closing
returns to the exact screen unchanged. Typing filters (max 8 results);
Up/Down + Enter + Escape work; empty query shows Most Popular; `/`
opens it from Home. Search implements the spec §3.3 ranking tiers
(name-prefix > name-substring > keyword/synonym > task-phrase >
description) — a test caught the first flat-filter version ranking
Merge above Compress for "com" and it was fixed to the tiered ranking.
Fuzzy tolerance (§3.4, one typo) is **not** implemented; format-group
headings ("to PDF" / "from PDF") and category group headings are
**not** implemented (flat list); Vietnamese keywords (§3.7) are not in
the prototype registry (12 tools, English only). Kittest test
`command_palette_ctrl_k_filter_enter_escape` passes (Ctrl+K → type
"com" → Enter opens Compress; reopen → Escape leaves the screen
unchanged).

### 2.7 Tool page (Merge stub, ui-spec §5) — screenshot

Screenshot: `docs/spike-e-merge-tool-page-1280x800.png` (opened with a
`--tool merge` dev flag added to `main.rs` for screenshots/manual
checks). Visible: header (Back to Home, Favourite toggle, Ctrl+K hint,
name + one-line description); Step 1 drop zone + "Browse files…" +
"0 files added — 2 more needed before you can run" + "Add more files";
options panel on the right (~300 px: "Insert a blank page between
documents" checkbox with explanation, output name pre-filled
`merged.pdf`, output folder line); sticky bottom action bar with Cancel
left, the disabled reason, and the "Merge PDFs" button bottom-right
(disabled until 2 files). Reorder: **up/down buttons** on Merge rows
only (order matters); drag reorder not implemented (see §7.5). Result
panel after success: output name + size, Open / Show in folder /
Save as, "Continue with" (Compress, Split). Open / Show in folder /
Save as are **stubs** that set a notice saying so — no output file
exists because the job is fake. "Continue with" opens the next tool
with the output added as its input (fake file entry). The spec's
"Continue with" default after Merge also lists Protect; Protect is not
in the prototype registry, so only Compress + Split are offered.

### 2.8 Tests

`cargo test -p pdf-all-in-one-247 -p pdf-core`: **all pass** — 5
kittest tests + 1 render smoke test (0 pre-existing lib unit tests in
either crate). `egui_kittest` **runs headless on this VM** with no
workaround: no display, no window, no GPU. The only headless
workarounds needed were in the prototype, not the harness:
`Harness::builder().with_accessibility_check(false)` (see §7.6) and
ASCII-only UI glyphs (see §7.2).

Tests:
`home_above_the_fold_at_1280x800`,
`home_to_merge_run_to_result`,
`cancel_returns_to_ready_state`,
`command_palette_ctrl_k_filter_enter_escape`,
`real_pdf_page_count_and_thumbnail`.

## 3. The async-job pattern as implemented

```
UI thread                          Worker thread (job::start_fake_job)
---------                          -----------------------------------
start_run() ──► spawn thread ─────► 100 steps × 25 ms sleep
  (refuses if a job is already        check AtomicBool cancel each step
   running or min_files unmet)        send Progress(f32) each step
poll_channels() each frame:            on cancel → send Cancelled, exit
  try_recv (non-blocking)              on finish → send Done{name, size}
  Progress → update bar
  Done → result panel
  Cancelled → ready state
  while running → ctx.request_repaint()
cancel_run() ──► cancel.store(true)
```

Second-Run guard is enforced in two places: the button is disabled
while `job.is_some()`, and `start_run()` returns `false` when a job
exists (asserted in the kittest flow test).

## 4. What is stub vs real

| Item | State |
|---|---|
| Window 1280×800, Home layout, chips, Most Popular, categories | Real (screenshot + tests) |
| File picker (rfd async, worker thread) | Real wiring; interactive click not verified on this VM (no dialog helper installed); Windows manual check still needed |
| File list (name + size + page count) | Real — page count via pdf-core → PDFium |
| Thumbnail | **Real** (pdf-core → PDFium bitmap; tests prove it) |
| Async job, progress, cancel, second-Run guard | Real pattern; the *work* is fake (sleeps, no PDF written) |
| Command palette (Ctrl+K, filter, nav, Enter/Esc, max 8) | Real; no fuzzy matching, no group headings |
| Search ranking tiers (§3.3) | Real (tiered, tested) |
| Tool page pattern, options panel, sticky Run + reason | Real (Merge; other tools share the pattern with one generic option) |
| Reorder | Up/down buttons only; drag reorder not built |
| Result panel (name + size, Continue with) | Real shape; output file is fake |
| Open / Show in folder / Save as | **Stubs** (notice only) |
| Settings, language switcher, help | Stubs (notice only) |
| Favourites | In-memory toggle only; no persistence, no Favourites row (empty) |
| Recents / Recent Files | Not built (hidden while empty, correctly) |
| Onboarding (§7.1), file-drop sheet (§7.3) | Not built (Home drop opens Merge for PDFs — recorded gap) |
| i18n (12 languages), RTL/Arabic | Not built; English only |
| Output-folder choice (§5.3) | Static text only, no picker |

## 5. Files

- `crates/app/src/main.rs` — entry point, `--headless` smoke, `--tool <name>` dev flag
- `crates/app/src/lib.rs` — library root (added so tests can drive the app)
- `crates/app/src/app.rs` — UI shell: Home, palette, tool page, job polling
- `crates/app/src/registry.rs` — 12-tool registry, Most Popular order, task chips, tiered search
- `crates/app/src/job.rs` — fake async job: thread + channel + cancel
- `crates/app/src/dialogs.rs` — rfd async picker on a worker thread (tiny `block_on`)
- `crates/app/tests/kittest_flow.rs` — 5 headless UI tests
- `crates/pdf-core/src/render.rs` — rendering requests via PDFium (new module)
- `crates/pdf-core/tests/render_smoke.rs` — real render test
- `crates/app/Cargo.toml` — only change: added `egui_kittest` dev-dep (with `eframe` feature); pins untouched
- `docs/spike-e-home-1280x800.png` — Home screenshot (real window, Xvfb)
- `docs/spike-e-merge-tool-page-1280x800.png` — Merge page screenshot

## 6. Spec issues — found, not silently worked around

### 6.1 `egui_table 0.9.0` pulls egui 0.35.0, not 0.37 — pin table inconsistent

`cargo tree -p pdf-all-in-one-247 -i egui@0.35.0` shows
`egui 0.35.0 ← egui_table 0.9.0 ← pdf-all-in-one-247`. The lockfile
contains **both** egui 0.37.0 (the app, via eframe) and egui 0.35.0
(via egui_table). The prototype compiles only because it never uses
`egui_table` (hence the unused-dependency warning). If Phase 1 uses
`egui_table` 0.9.0 widgets inside this 0.37 app, the two egui versions'
types will not mix — it will not work as pinned. **Needs a decision:**
find an `egui_table` (or `egui_extras`) release that tracks egui 0.37,
or drop the table crate and hand-roll virtualised lists. Do not write
Phase 1 table code against 0.9.0 assuming it shares the app's egui.

### 6.2 egui panics on a missing glyph (default policy)

The first kittest run failed on all 4 tests with
`No glyph for "▾" (U+25BE) in Proportional. Installed fonts:
["Ubuntu-Light", "egui-icons"]` — a panic inside `epaint`, not a
tofu box. The prototype's language button used "EN ▾"; the star
(★/☆), arrows (←↑↓) and ✕ carry the same risk. All UI glyphs were
switched to ASCII (`< Back to Home`, `* Favourite`, `^`/`v`, `x`,
`EN`). **Before shipping:** audit every UI string against the fonts
the app actually bundles/ships on Windows, or set
`MissingGlyphPolicy::Tofu` and accept tofu boxes instead of a crash.
This also affects the 12-language plan — a font that covers Vietnamese,
Chinese, Arabic, etc. is a separate, real work item, not a given.

### 6.3 egui 0.37 API breaks vs older examples (spec-neutral, recorded)

See §1: `App::update` → `App::ui(&mut Ui, …)`,
`TopBottomPanel`/`SidePanel` → unified `Panel`, `default_width` →
`default_size`, `DroppedFile::path()` is a method. The spec does not
prescribe these APIs, so nothing in the spec is wrong — but any Phase 1
code copied from pre-0.37 egui examples will not compile. Budget for
reading the 0.37 docs, not old tutorials.

### 6.4 What §4–§5 does not fit, or leaves open, in egui's model

- **Left sidebar (§4 intro).** The spec's Home description opens with
  "The left sidebar is navigation only — Home, All Tools, Favourites,
  Recent Files, Settings". The prototype has **no sidebar** (top bar
  only); navigation is Back + palette + Home. A sidebar at 1280×800
  would take ~200 px from the main column and put pressure on the
  above-the-fold rule. **Clarification needed:** is the sidebar
  required, or is the top bar + palette the intended navigation?
- **Drag reorder (§5.2).** egui can do it (drag deltas + manual row
  swapping) but it is not free: there is no built-in sortable-list
  widget. Buttons were used instead — which §9.1 also requires as the
  keyboard-accessible alternative. Drag is feasible in Phase 1; it is
  a few days' work, not a blocker.
- **"Primary button shows progress" (§5.4).** In egui the natural
  shape is a separate progress bar beside/below the button (what the
  prototype does), not a button that morphs into a progress display.
  The requirement is satisfiable either way; the prototype's reading
  (bar + %, button disabled) should be confirmed as acceptable.
- **Palette group headings (§3.2, §3.6).** "to PDF / from PDF" groups
  and category groups, and the empty-query Favourites/Recents groups,
  need custom palette rows (headings + indented results). Doable in
  egui; not built in the prototype.
- **RTL (§6.4, ui-spec §8.3).** Not tested in this spike. egui's RTL
  support is still unverified — the architecture spec already flags
  this as a spike item, and it remains open. Arabic mirroring of the
  top bar / options panel / action bar will need a dedicated pass.
- **Accessibility (§9.2).** The prototype fails kittest's built-in
  accessibility check: bare `TextEdit`s and small text buttons
  ("x", "^"/"v") have no accessible names. The check is disabled in
  the tests with a comment saying so. Phase 1 must add
  `Response::labelled_by` / accessible labels before this can be
  turned back on.
- **`/` shortcut (§3.1, §9.1).** Spec: `/` opens the palette only when
  Home is focused and no text field has focus. The prototype opens it
  on `/` whenever Home is shown, without a focus check — typing `/`
  into the Home search field would also open the palette. Minor; needs
  a focus guard in Phase 1.
- **File-drop sheet (§7.3).** Not an egui limitation — just not built.
  Home drops currently open Merge directly for PDFs, with an on-screen
  notice saying the sheet is not built yet. The sheet (4–6 suggested
  tools, greyed-out tools with a note, unsupported-type statement) is
  a normal Phase 1 screen.

### 6.5 UNDETERMINED items the prototype did not fill in

None filled in from memory of any existing app. The following spec
items remain UNDETERMINED as written and were left as stubs/gaps, not
guessed: the full 126-tool registry (prototype: 12 tools); Vietnamese
search keywords per tool (§10.8); search scoring weights (§10.14 —
the prototype chose simple tiers, recorded in `registry.rs`, not
weights); the "Continue with" list for tools other than Merge (§10.10);
the sidebar question (§6.4 above); the minimum window size (§10.13).

## 7. What would change the verdict

- **If `egui_table` is load-bearing for Phase 1** (page lists, file
  lists, large result sets) and no 0.37-compatible release exists,
  the choice is: hand-roll tables in egui (feasible — the file list in
  this prototype is already hand-rolled rows) or revisit the UI
  framework. That is a scope decision, not an egui rejection.
- **If the native-UI requirement is relaxed**, Tauri remains the
  documented fallback (architecture-spec §3.4). Nothing in this spike
  suggests relaxing it: the native shell works, and the two real risks
  (fonts, tables) are both solvable inside egui.
- Slint is **not** recommended as an alternative: the spec already
  rejects it on license grounds (GPLv3 / royalty-free-with-attribution),
  and nothing in this spike changes that.

## 8. Recommended next steps for Phase 1

1. Resolve the `egui_table` pin (§6.1) before writing any table code.
2. Decide the sidebar question (§6.4) — it changes the Home layout.
3. Font audit + glyph policy (§6.2), including the 12-language font plan.
4. Build the file-drop sheet (§7.3) — it is on the first-run path.
5. Turn the kittest accessibility check back on and fix the labels (§6.4).
6. Replace the fake job with the real orchestration call; the
   thread/channel/repaint/cancel shape is already the production shape.
7. Packaging must ship `libpdfium.so` / `pdfium.dll` next to the
   executable (spike D's binary location) — the app binds it at runtime
   and fails with a typed error if it is missing.
