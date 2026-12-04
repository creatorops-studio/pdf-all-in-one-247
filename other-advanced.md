PDF All in One 247 Functional Spec v1.0 — 2026-12-04 — Apache-2.0 (spec text)

# Other / Advanced — Functional Spec

Group: Other / Advanced. Tools in this group: 2 (T-OTH-01, T-OTH-02).
Source inputs for this document: `spec/inventory.md` (§9) and
`RESEARCH-OPTION-1-CLEANROOM.md` (§1.1, §1.2, §2, §7, §8). No other
source was used. All wording below is freshly composed functional
description; no UI strings, help text, error messages, or translations
were copied from any existing app. No code is included.

Page pattern note: both tools follow the standard per-tool page pattern
defined in `ui-spec.md` (header with back navigation, name, one-line
description, favourite control, search hint; file input step beside an
options panel; a single verb-labelled primary action; a result panel in
place after a run). That pattern is not re-specified here. The one
exception is T-OTH-02 Engine Settings, which is a settings screen, not
a tool page — see its section.

Phase summary: Phase 1 — 1 tool (T-OTH-02). Phase 3 — 1 tool (T-OTH-01).
No tool in this group is in Phase 2.

---

## T-OTH-01 — PDF Workflow Builder

**Phase: 3** (complex; it can only exist once the tool set it chains is
already built, so it comes after the MVP and parity phases).

### Purpose

Let a user chain several PDF tools together into one reusable processing
pipeline, then run the whole chain on a set of input files in a single
pass. The point is repeatable multi-step work: instead of opening one
tool, saving its output, opening the next tool, and repeating, the user
defines the sequence once and replays it. Comparable pipeline/automation
features exist in only 2 of the 9 top apps surveyed (research §2.2),
so this is a niche capability, not a table-stakes one.

### Inputs

- One or more PDF files (the pipeline's starting input).
- A pipeline definition: an ordered list of tool steps, where each step
  names one of the app's tools and carries that tool's own settings.
- Optionally, a previously saved pipeline definition loaded from storage.

### Outputs

- One processed PDF per input file (or the set of files a step in the
  chain produces, e.g. one file per page for a split step), produced by
  passing each file through every step in order.
- A saved pipeline definition that can be re-run later on different
  input files.
- A run report: which steps ran, in which order, and the outcome of
  each step for each input file.

### Options + defaults

- Pipeline steps: an ordered list; empty by default (the user adds
  steps one at a time). There is no fixed maximum stated in the inputs
  (see UNDETERMINED).
- Per-step settings: each step exposes exactly the options of the tool
  it wraps, with that tool's own defaults. Changing a step's settings
  does not change the same tool's defaults elsewhere in the app.
- Pipeline name: user-supplied text; unnamed pipelines are given a
  generated name (see UNDETERMINED for the naming rule).
- Run scope: the pipeline runs on every input file supplied for the run
  (default). Whether a pipeline can be run on a subset of its inputs is
  UNDETERMINED.
- Save/load/share: a pipeline definition can be saved under a name,
  loaded again later, and shared with another user of the app (see
  UNDETERMINED for the sharing mechanism and file format).

### Behavior rules

1. A pipeline is an ordered list of tool steps. The output of step N
   is the input of step N+1. A step that produces several files from
   one input (for example a split) feeds each of those files through
   the remaining steps independently.
2. Steps are added by choosing a tool from the app's tool set and then
   configuring that tool's options. A step may only wrap a tool that
   exists in the app build the user is running; a pipeline that
   references a tool that is not available must not run silently
   (see rule 7).
3. Steps can be reordered (moved earlier or later in the list) and
   removed. Removing a step does not affect the settings of the
   remaining steps. Reordering a step re-links the chain so the new
   order is what runs.
4. A step can be duplicated, producing a second step with the same tool
   and settings, placed immediately after the original. (Duplication is
   a convenience for chains that apply the same tool twice with
   different settings; the underlying inputs do not confirm or deny
   this, so it is listed here as specified behavior per the task brief
   and flagged in UNDETERMINED.)
5. Running a pipeline processes input files one at a time through the
   whole chain. Progress is reported per file and per step, so the user
   can see which step is currently running.
6. Step failure behavior: if a step fails on a given input file, the
   default is to stop processing that file, mark it as failed at that
   step, and continue with the next input file. The run report records
   the failing step and the reason in plain language. Whether the user
   can choose a different failure mode (stop the whole run, or skip the
   failed step and continue the chain for that file) is UNDETERMINED.
7. A pipeline whose definition references a tool that is missing in the
   current build (for example a pipeline shared from a newer version)
   is shown as unloadable for running: the user is told which step
   cannot be resolved and the run does not start. Loading the
   definition for viewing and editing is still permitted where
   possible.
8. A pipeline definition can be saved, loaded, and shared. Saving
   stores the ordered step list with each step's tool and settings plus
   the pipeline name. Loading restores exactly that definition.
   Sharing exports the definition in a form another copy of the app can
   import; the exact format and transport are UNDETERMINED.
9. A saved pipeline appears in the app's tool discovery (search and
   tool lists) as a runnable item, so a returning user can reach it
   without rebuilding it. Whether saved pipelines also appear in the
   favourites/recents rows is UNDETERMINED.
10. Running a pipeline never modifies the input files in place; outputs
    are written as new files. Output naming follows the last step's
    output naming plus a marker that the file came from a pipeline
    run (exact naming rule UNDETERMINED).
11. A pipeline step that needs an engine that is not yet downloaded
    (see T-OTH-02) triggers the same download prompt as running that
    tool directly; the run waits for the user's decision and does not
    proceed past that step until the engine is available or the user
    cancels the run.

### Edge / error cases

- Empty pipeline (no steps): the run action is unavailable until at
  least one step exists.
- A step whose settings are invalid for the file reaching it (for
  example a page-range step referring to pages beyond the file's length
  after an earlier step removed pages): the step fails for that file
  under rule 6; the run report names the step and the file.
- Input file that is password-protected or damaged: the first step that
  needs to read the file fails for that file; other files continue.
- A pipeline saved while it references a tool that is later removed
  from the app: covered by rule 7.
- Very long chains or very large inputs: no limit is specified in the
  inputs; see UNDETERMINED.
- Cancelling a run mid-way: files already fully processed keep their
  outputs; the file in progress at cancellation is discarded (not
  partially written); remaining files are not started. This is
  specified behavior per the task brief's failure-behavior requirement;
  the inputs do not confirm the partial-file handling, so it is flagged
  in UNDETERMINED.

### Black-box test vectors

1. **Two-step chain, one file.** Input: a 4-page PDF. Pipeline:
   step 1 rotate all pages 90 degrees; step 2 compress with the
   standard compression setting. Expected: one output PDF with 4
   pages, each page rotated 90 degrees relative to the input, and a
   file size smaller than the input (or equal if the input was already
   minimal). Run report shows both steps succeeded.
2. **Reorder changes the result.** Input: a 6-page PDF. Pipeline A:
   step 1 delete page 1, step 2 extract pages 1–2. Pipeline B: the
   same two steps in reverse order. Expected: pipeline A produces a
   2-page output taken from the original pages 2–3; pipeline B
   produces a different 2-page output (taken from the original pages
   1–2, then page 1 deleted). The two outputs differ, proving order
   is honoured.
3. **Step failure does not kill the whole run.** Input: two PDFs, the
   second one damaged so it cannot be opened. Pipeline: a single
   rotate step. Expected: the first file produces a rotated output;
   the second file is reported as failed at the rotate step; the run
   finishes with a report showing one success and one failure, and
   the app does not crash.
4. **Save, reload, re-run.** Input: a 3-page PDF. Build a pipeline
   (rotate 180 degrees, then add page numbers), save it under a name,
   close the builder, reload the saved pipeline, run it on a different
   3-page PDF. Expected: the output of the second run matches what the
   same two steps applied manually would produce (pages rotated 180
   degrees, page numbers present).

---

## T-OTH-02 — Engine Settings

**Phase: 1** (needed from day one, because lazy-downloaded engines
exist from the MVP: OCR language data and the Office conversion engine
are lazy, per the task brief).

**This is a settings screen, not a tool page.** It does not take input
files, does not run a conversion, and does not follow the per-tool page
pattern. It is reached from the app's Settings area.

### Purpose

Let the user see and manage where the app's processing engines come
from: which engines are built into the app, which have been downloaded
on demand, and which are not present yet. Some engines are large
(the Office conversion engine is the biggest single dependency in the
reference implementation, around 75 MB in its web form; a desktop
headless Office bundle is on the order of hundreds of MB), so they are
not all bundled with the installer. This screen is where the user
decides what to fetch, what to remove, and how much disk space the
engines use.

### Inputs

- No file inputs. The screen reads the current engine inventory from
  the app's local state.
- User actions: download an engine, remove a downloaded engine,
  retry a failed download.

### Outputs

- An engine list showing, for each engine, its status, version, and
  storage used.
- Download and removal actions that change which engines are present
  on disk.
- The disk-space total used by all engines.

### Options + defaults

- Engine list (status per engine): `bundled` (ships with the app),
  `downloaded` (fetched on demand and present on disk),
  `not downloaded` (available to fetch, not present). Default state at
  first launch: the engines that are bundled are present; the lazy
  engines are `not downloaded` until the user fetches them or a tool
  run asks for them.
- Engines shown (from the allowed inputs): the OCR engine and its
  language data; the Office conversion engine (used for
  Office/OpenDocument documents to PDF and, where applicable, PDF to
  Office formats); the PDF rendering engine. The exact engine list for
  the new app is UNDETERMINED — the inputs name these three engine
  families but do not fix a final catalogue.
- Per-engine actions: Download (only when status is `not downloaded`
  or when a newer version is available), Remove (only when status is
  `downloaded`; bundled engines cannot be removed from here).
- Storage used: shown per engine and as a total across all engines.
- Version info: shown per engine (the version of the engine currently
  present, and, where known, the newest version available).
- Download behaviour: downloads happen on demand when the user asks
  for them here, or when a tool run needs an engine that is not
  present (in which case the tool asks first). No engine is downloaded
  silently in the background. Whether downloads can be scheduled,
  paused, or resumed is UNDETERMINED.

### Behavior rules

1. The screen lists every engine the app knows about, each with its
   status (`bundled`, `downloaded`, or `not downloaded`), its version
   (when present), and the disk space it occupies (zero when not
   downloaded).
2. A `bundled` engine is always available; it has no Download or
   Remove action. Its version and storage used are still shown.
3. A `not downloaded` engine shows a Download action. Starting a
   download shows progress; when it finishes, the status becomes
   `downloaded` and the version and storage used update to the
   downloaded engine's values.
4. A `downloaded` engine shows a Remove action. Removing it deletes
   the engine files from disk, frees the storage it used, and returns
   its status to `not downloaded`. Removing an engine never deletes
   user documents or pipeline definitions.
5. If a newer version of an engine becomes available, the engine's row
   shows that an update exists and offers a Download action to fetch
   it; the old version is replaced only after the new one has been
   fully downloaded and verified. Whether version checking is
   automatic on opening the screen or only on demand is UNDETERMINED.
6. The total storage used by all engines is shown at the top or bottom
   of the list and updates after every download or removal.
7. When a tool run needs an engine that is `not downloaded`, the tool
   asks the user whether to download it now. If the user agrees, the
   download runs and the tool proceeds when it finishes. If the user
   declines, the tool run does not start and no partial output is
   produced.
8. OCR language data is managed here as part of the OCR engine: each
   language pack is a separately downloadable item with its own status
   and storage used, so a user who only needs one language does not
   have to fetch all of them. The exact set of language packs offered
   is UNDETERMINED (the product targets 12 languages overall, but the
   inputs do not state which of those have separate OCR language
   data).
9. A failed download (network error, interrupted download, or a
   downloaded file that fails verification) leaves the engine in its
   previous state (`not downloaded`, or the previous version if an
   update was being fetched), reports the failure in plain language,
   and offers a retry. A partially downloaded file is discarded, not
   left on disk as a usable engine.
10. Engine downloads and removals require no restart of the app to take
    effect; a newly downloaded engine is usable by the next tool run
    immediately.

### Edge / error cases

- No network when downloading: the download fails promptly with a
  plain-language message and a retry action; no engine state changes.
- Disk full during a download: the download stops, the partial file is
  discarded, the engine stays in its previous state, and the user is
  told the disk is full.
- Removing an engine while a tool run is using it: removal is refused
  while the engine is in use, and the user is told a job is using it.
  (The inputs do not specify this case; it is specified here as
  required safe behavior and flagged in UNDETERMINED.)
- Engine download that completes but fails verification: treated as a
  failed download under rule 9; the engine is not marked downloaded.
- User opens Engine Settings while a download started from a tool run
  is in progress: the in-progress download is shown with its progress
  on this screen.

### Black-box test vectors

1. **Lazy OCR language data, first use.** Fresh install (OCR engine
   present, language data for the test language `not downloaded`).
   Open Engine Settings: the OCR language pack shows status
   `not downloaded` with zero storage used. Download it. Expected:
   status becomes `downloaded`, storage used is greater than zero,
   version info is shown, and the total storage figure increases by
   the same amount. Running the OCR tool afterwards on a scanned page
   in that language now proceeds without asking to download again.
2. **Remove frees space and re-asks.** With an Office engine
   downloaded, note the total storage figure. Remove the Office
   engine from Engine Settings. Expected: its status returns to
   `not downloaded`, its storage used returns to zero, and the total
   storage figure drops by the amount it previously occupied.
   Running a Word-to-PDF conversion afterwards asks the user whether
   to download the engine again instead of failing silently.
3. **Failed download leaves state unchanged.** With networking
   disabled, attempt to download a `not downloaded` engine. Expected:
   the download fails with a plain-language message, a retry action
   is offered, and the engine still shows `not downloaded` with zero
   storage used; no partial engine file is left behind.
4. **Bundled engine cannot be removed.** Open Engine Settings and
   inspect a bundled engine's row. Expected: no Remove action is
   offered for it, while its version and storage used are still
   displayed.

---

## UNDETERMINED

Behaviors that could not be determined from the allowed inputs
(`spec/inventory.md` and `RESEARCH-OPTION-1-CLEANROOM.md` §§1.1, 1.2,
2, 7, 8). None of these was invented above; where a rule had to be
stated to satisfy the task brief (numbered rules flagged inline), the
gap is recorded here.

**T-OTH-01 — PDF Workflow Builder**

1. Maximum number of steps in a pipeline, and any limit on input file
   count or size for a pipeline run.
2. Whether a pipeline supports branching, conditions, or parallel
   steps, or is strictly a linear ordered list (this spec assumes
   linear, per the task brief).
3. The naming rule for an unnamed pipeline.
4. Whether a pipeline can be run on a subset of its inputs, or always
   on every input supplied.
5. The sharing mechanism and file format for pipeline definitions
   (export file, copy/paste text, or another transport), and whether
   imported pipelines are verified before use.
6. Whether saved pipelines appear in favourites/recents, and how they
   are ordered in search results.
7. Whether the user can choose a step-failure mode other than the
   default (stop that file, continue with the next file) — e.g. stop
   the whole run, or skip the failed step and continue the chain.
8. The exact output-naming rule for pipeline outputs.
9. Step duplication (rule 4): the allowed inputs do not confirm or
   deny a duplicate-step action.
10. Cancellation mid-run (edge case): the inputs do not confirm that a
    partially processed file is discarded rather than kept.
11. Whether a pipeline step can take settings that depend on the output
    of an earlier step (for example a page range that refers to the
    page count after a previous step).

**T-OTH-02 — Engine Settings**

12. The exact final engine catalogue for the new app (which engines
    exist beyond the three families named here: OCR, Office
    conversion, PDF rendering), and which of them are bundled versus
    lazy by default.
13. The exact set of separately downloadable OCR language packs, and
    whether any language data is bundled by default.
14. Whether engine version checks are automatic when the screen opens
    or only on demand, and how often the app looks for newer engine
    versions.
15. Whether engine downloads can be paused, resumed, or scheduled,
    and any download size limits or warnings.
16. Whether engines are downloaded from the app's own distribution
    host or a third-party source, and how downloads are verified
    (checksum/signature method).
17. Removal of an engine while a tool run is using it (edge case):
    the inputs do not specify whether removal is refused or queued.
18. Whether Engine Settings shows engines for tools that are not yet
    installed or are planned for a later phase (e.g. engines only
    needed by Phase 3 tools).
