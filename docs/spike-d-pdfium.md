# Spike D — pdfium-render 0.9.6 binding verification

**Date:** 2026-12-04 · **Agent:** Spike Agent D · **Spec:** `architecture-spec.md`
§2.4, §3.1, §3.3, §3.5, §10 item U2 · **Crate:** `spikes/spike-d-pdfium/`
(standalone crate, own `Cargo.toml`, empty `[workspace]` table so it is not a
member of the repo workspace) · **Full run log:** `spikes/spike-d-pdfium/out/run-1.log`

## VERDICT: GO

`pdfium-render` **0.9.6** (exact pin, crates.io checksum
`ea2a078e29ca04924cfd9f5c718b9175d6dbe54ef0959322ae2055dcdb83f5cf`) is
approved as the v1 rendering adapter, **provided packaging does the binary
work described in §2** — the crate ships no PDFium binary, and the spec's
"Bundled" label for E2 understates what packaging must do (see §7.2).
Rendering, text-with-positions, form fill, encrypted-input errors, and the
serialised thread gateway were all verified end-to-end on this VM
(rustc/cargo **1.100.1**, edition 2024, Linux x86-64, 1.5 shared CPUs,
~7.7 GB RAM). No copyleft anywhere in the normal dependency tree.

## 1. Build check

| Item | Result |
|---|---|
| `pdfium-render = "=0.9.6"`, edition 2024, `rustc 1.100.1` | Compiles clean |
| First clean build, `pdfium-render` only (60 packages in lock) | **98 s** (`CARGO_BUILD_JOBS=2`) |
| Full build after adding `image = "0.25"` (spike-only, for PNG stats) | ~191 s + 49 s incremental; lock grows to 148 packages |
| Warnings that matter | None. Only warning was `unused dependency` for the placeholder `main` before any API was called; it disappears once the crate is used. No deprecation warnings. |
| Build-time network | crates.io only. **No PDFium download at build time** — the crate never fetches a binary. |

Two compile notes from writing the spike (API facts, not problems):
`PdfPages::get()` takes `PdfPageIndex` (`i32`); `PdfBitmap::width()/height()`
return `i32` (`Pixels`).

## 2. HOW THE BINARY ARRIVES (U2 — RESOLVED)

**The crate does not include PDFium.** `pdfium-render` binds to a PDFium
dynamic library **at run time** (`Pdfium::bind_to_library(path)`;
`Pdfium::default()` tries `./` then the system library). There is no
build-time download, no runtime download, and no system-library requirement.
The app/packaging must supply the binary. The documented source is the
community repackaging **bblanchon/pdfium-binaries** (not a Google official
distribution).

**Release used:** tag `chromium/8125` = PDFium **158.0.8125.0**,
`https://github.com/bblanchon/pdfium-binaries/releases/download/chromium/8125/pdfium-<platform>.tgz`.
This matches the crate default feature `pdfium_latest` = `pdfium_8125`
(spec §3.1 confirmed).

### Measured sizes (U2 — exact bytes)

| Platform | Archive (tgz) | Archive SHA-256 | Extracted binary | Binary bytes |
|---|---|---|---|---|
| Linux x64 | `pdfium-linux-x64.tgz` 3,828,800 B | `e1c3ce6e270cb5e0c20816b379ad9f2c1309972697c505f508de92bf5e7d6659` | `lib/libpdfium.so` | **8,049,768 B (7.68 MiB)** |
| **Windows x64 (target platform)** | `pdfium-win-x64.tgz` 3,904,987 B | `9a964261760cff52570aabf038ab346d3a5034dd8b30d0d5fe8861235d356b8b` | `bin/pdfium.dll` | **7,586,816 B (7.24 MiB)** |
| macOS arm64 / x64 (tgz only, binary not extracted) | `pdfium-mac-arm64.tgz` 3,540,999 B / `pdfium-mac-x64.tgz` 3,749,070 B | — | — | not measured on this VM |
| Windows arm64 / x86 (tgz only) | 3,654,486 B / 3,763,547 B | — | — | not measured |

**Spec §3.5 "~8 MB per platform" is CONFIRMED** (7.6–8.0 MB extracted per
platform measured; ~3.8–3.9 MB compressed). U2 is resolved for Linux and
Windows; macOS binary size still to be measured on a Mac runner (tgz size
suggests the same order).

### What the archive contains (Linux x64, verified by listing)

`LICENSE` (MIT, Benoit Blanchon packaging), `VERSION` (`MAJOR=158 MINOR=0
BUILD=8125 PATCH=0`), `args.gn`, `PDFiumConfig.cmake`, `include/` (public
PDFium C headers), `lib/libpdfium.so`, `licenses/` (**18 files** — see §6).
The Windows archive is the same layout with `bin/pdfium.dll`. The
`libpdfium.so` is dynamically linked, not stripped, and needs only
libc/libm/libpthread/libgcc_s (`ldd` verified).

### What packaging must do

1. At **packaging/CI time** (not at user-install or first-run time):
   download the per-platform `.tgz` from the fixed release URL above,
   verify the SHA-256, extract the single binary, and ship it **next to the
   executable** (the `Pdfium::default()` `./` lookup path).
2. Ship the license texts with it (§6): the top-level `LICENSE` plus the
   whole `licenses/` directory (or their contents folded into the in-app
   licences screen).
3. The app must bind by **explicit path** (`bind_to_library`), never rely on
   `Pdfium::default()` (on a user machine there is no system PDFium, so the
   fallback fails) and never on a system library.
4. Missing binary: verified — binding a nonexistent path returns typed
   `Err(LoadLibraryError(DlOpen { source: "./does-not-exist/libpdfium.so:
   cannot open shared object file: No such file or directory" }))`. The app
   must map this to the spec's plain startup message + reinstall action; the
   crate itself prints nothing. No crash, no blank viewer.
5. Supply-chain note: the binary comes from a **third-party community
   repackager**. Mitigations: pin tag `chromium/8125` + SHA-256 in CI, verify
   the release attestation file shipped in the same release
   (`pdfium-attestation.json`, 18,412 B), and consider mirroring the verified
   binary into project-owned release storage (the same principle as spec §4.3,
   which is written for lazy engines but should apply here too).

## 3. Render

Fixture `text-4rot.pdf` p1, Letter 612×792 pt. `PdfRenderConfig::new()
.scale_page_by_factor(dpi/72.0)`.

| Render | Requested | Bitmap | Time | Non-white px | Mean luma | PNG |
|---|---|---|---|---|---|---|
| Thumbnail 150 dpi | 1275×1650 | **1275×1650 exact** | 7 ms (1st), 4 ms (2nd) | 94,359 / 2,103,750 (4.49%) | 248.4 | 361,519 B |
| Full page 300 dpi | 2550×3300 | **2550×3300 exact** | 25 ms | 265,981 / 8,415,000 (3.16%) | 248.6 | 714,183 B |
| big-200 p1, 150 dpi | 1275×1650 | 1275×1650 | 1 ms | 11,986 (0.57%) | 254.0 | 75,134 B |
| big-200 p200, 150 dpi | 1275×1650 | 1275×1650 | 1 ms | 13,139 (0.62%) | 253.9 | 79,329 B |

- **Dimensions match exactly** at both resolutions. **Non-blank** in every
  case (non-white pixels + mean luma well below 255 + visual check: the
  150 dpi PNG was viewed — crisp, upright, correct text).
- **Stability: byte-identical.** Two 150 dpi renders of the same page give
  identical raw RGB (FNV-1a `0xa1794287a9cb60d9` both runs) and identical PNG
  size (361,519 B). Same bytes, not just perceptual.
- **Page count:** `spike-b-big-200page.pdf` reports **200 pages** (correct).
- **All 200 pages @150 dpi: 143 ms wall = 0.72 ms/page** on this VM.
  (Per-page `Instant` millisecond sums total only 17 ms because most renders
  take <1 ms and integer-ms truncates to 0 — the wall clock is the honest
  number; do not quote 0.09 ms/page.)
- Timings are indicative only (1.5 shared CPUs on this VM), not a benchmark.

## 4. Text with positions — AGREE with `pdftotext -bbox`

- **Coordinate system (measured):** PDF points, **origin bottom-left**.
  `PdfPageText::segments()` returns one segment per text line; each segment
  has `bounds()` (tight glyph extents). Per character:
  `tight_bounds()` (glyph ink) and `loose_bounds()` (font box).
  The spec does not state the coordinate system — the adapter must convert
  to the UI's top-left origin (flip `y` against page height).
- p1: **837 chars** extracted, text content correct (first segment:
  "Rotation test page: this page displays 0 degrees clockwise from
  upright.").
- Comparison, line 1, page height 792 pt (`pdftotext -bbox` y is top-origin,
  converted with `pdf_y = 792 − poppler_y`):

| Box | L | B | R | T (pt) |
|---|---|---|---|---|
| poppler line-1 word box ("Rotation" … "upright.") | 72.000 | 697.309 | 485.296 | 709.334 |
| pdfium segment[00] | 73.144 | 697.153 | 484.165 | 709.464 |
| **Δ segment − poppler** | **+1.144** | **−0.156** | **−1.131** | **+0.130** |
| pdfium char 'R' loose bounds vs poppler "Rotation" | ΔL **0.000** | ΔB **−0.221** | — | — |
| pdfium char 'R' tight bounds | 73.144 | 700.000 | 80.892 | 709.334 (top matches poppler exactly) |

**Verdict: AGREE.** Vertical agreement is within ~0.2 pt; the ~1.1 pt
horizontal deltas are the expected difference between tight glyph-ink
extents (pdfium segments) and word boxes with side bearings (poppler).
Loose char bounds match poppler essentially exactly. The rendering trait
should expose segment bounds (tight) and document that they are ink extents,
or expose loose bounds where word-box semantics are wanted.

## 5. Form fill — WORKED (with evidence)

- Fixture (new, Spike D): `fixtures/spike-d-form-1field.pdf` (863 B,
  md5 `02c7d6f89646715e5b4258de3769c4bf`) — 1 Letter page, label "Name:" +
  one AcroForm text field `FullName`, rect [72 700 300 720],
  `/NeedAppearances true`. Generated by
  `spikes/spike-d-pdfium/gen_form_fixture.py` (hand-written minimal PDF, no
  PDF library); entry appended to `fixtures/MANIFEST.md`. Verified with
  pdfinfo (`Form: AcroForm`).
- API path (this is the finding for the adapter author): there is **no
  document-level field enumeration**. Fields are reached via page widget
  annotations: `page.annotations()` → `PdfPageAnnotation::as_form_field_mut()`
  → `PdfFormField::as_text_field_mut()` → `PdfFormTextField::set_value(&str)`.
  `PdfDocument::form()` is present; `PdfForm` itself only exposes
  `form_type()` and `field_values(pages)`.
- Result: 1 annotation on p1, type `Text`, name `Some("FullName")`;
  value **before `None` → `set_value("Ada Lovelace")` → after
  `Some("Ada Lovelace")`**; `save_to_file` wrote `out/form-filled.pdf`
  (978 B); **re-opened and re-read: value `Some("Ada Lovelace")`**;
  raw saved bytes contain `Ada Lovelace`; independent check —
  `pdftotext out/form-filled.pdf -` prints `Name:` then `Ada Lovelace`,
  and pdfinfo still reports `Form: AcroForm`.
- XFA/JavaScript forms were not tested (out of scope per spec §5 G9).

## 6. Encrypted input — clean typed error, no panic, no blank render

`load_pdf_from_file(path, None)` on spike B's encrypted outputs:

| File | Result |
|---|---|
| `enc-v1-rc4-40.pdf` | `Err(PdfiumLibraryInternalError(PasswordError))` |
| `enc-v2-rc4-128.pdf` | `Err(PdfiumLibraryInternalError(PasswordError))` |
| `enc-v4-aes-128.pdf` | `Err(PdfiumLibraryInternalError(PasswordError))` |
| `enc-v5-aes-256-r6.pdf` | `Err(PdfiumLibraryInternalError(PasswordError))` |
| `enc-v2-rc4-128.pdf` + `Some("user-pass")` | `Ok`, 3 pages (sanity) |
| `enc-v2-rc4-128.pdf` + `Some("wrong-pass")` | `Err(PdfiumLibraryInternalError(PasswordError))` |

Load fails before any page is accessible, so a blank render is impossible
through this path. The inner `PasswordError` is `FPDF_ERR_PASSWORD`
(`src/error.rs`). The adapter must map this variant to the "password
required / wrong password" user message.

## 7. Thread-safety / serialised gateway

**API contract (verified from crate source + docs + live test):**

- Default features are `pdfium_latest`, `image_latest`, **`thread_safe`**
  (`pdfium-render-0.9.6/Cargo.toml`). With `thread_safe`, the crate wraps
  the bindings in `ThreadSafePdfiumBindings`, which holds a mutex:
  "We acquire the lock on the first call to `FPDF_InitLibrary()`, and release
  the lock on the last call to `FPDF_DestroyLibrary()`"
  (`src/bindings/thread_safe.rs`). Every Pdfium call is serialised as if
  single-threaded; the docs state explicitly this offers no performance
  benefit but prevents crashes.
- **Live test:** one `Pdfium` in an `Arc`, shared across **4 scoped threads**,
  each loading the 200-page document and rendering 2 pages @150 dpi.
  Completed with **no panic**, all bitmaps 1275×1650, wall 44 ms vs
  summed render 39 ms — i.e. effectively serial, as designed.
- **Gateway the adapter must implement** (this is binding):
  1. Exactly **one `Pdfium` instance per process**, held in an `Arc` and
     shared; `Pdfium::new` may only be called once per process — a second
     call fails with `PdfiumLibraryBindingsAlreadyInitialized` (source-verified
     error variant).
  2. All rendering/text/form calls go through that one handle; never create
     a second `Pdfium`, never call raw `FPDF_*` bindings from another module.
  3. Never disable the `thread_safe` feature: it is default-on, but a future
     `default-features = false` would silently drop the mutex. Pin it
     explicitly (`features = ["thread_safe"]`) and keep a multi-thread test
     like §7's in CI.
  4. Parallelism lives **above** the gateway (job preparation, next file),
     never inside concurrent Pdfium calls — exactly spec §3.5.

## 8. Licenses

### Crate

`pdfium-render` 0.9.6: **MIT OR Apache-2.0** (crates.io + crate `Cargo.toml`).
Direct dependencies (from `Cargo.lock`): bitflags, bytemuck, bytes, chrono,
console_error_panic_hook, console_log, image, itertools 0.15.0, js-sys,
libloading, log, maybe-owned, once_cell, utf16string, vecmath, wasm-bindgen,
wasm-bindgen-futures, web-sys.

### PDFium binary

- **BSD-3-clause**, `licenses/pdfium.txt` inside the release `.tgz`:
  "Copyright 2014 The PDFium Authors" — redistribution in source or binary
  form permitted provided the copyright notice, conditions, and disclaimer
  are retained/reproduced, and the Google name is not used for endorsement.
  **The exact text is retrievable at bundling time**: it ships in every
  release archive (verified in both the Linux and Windows archives, which
  each contain `LICENSE` + 19 `licenses/` entries). Packaging must copy
  `licenses/pdfium.txt` (and the third-party texts below) into the installer
  and the in-app licences screen, per spec §3.3.
- The archive's `licenses/` directory holds **17 third-party texts** for code
  compiled into the binary: abseil (Apache-2.0), agg23, dragonbox
  (Apache-2.0 / Boost), fast_float (MIT), freetype (FTL), harfbuzz (Old MIT),
  highway (Apache-2.0), icu (Unicode V3), lcms, libjpeg_turbo,
  libopenjpeg (BSD-2), libpng, llvm-libc (Apache-2.0 with LLVM Exceptions),
  simdutf, zlib. All permissive; **none copyleft**. (Full texts were skimmed
  by header only — the bundling step must copy them verbatim, not re-derive
  them.)

### Transitive dependencies — NO copyleft in the normal tree

- Normal (non-dev, non-WASM, Linux) dependency tree: ~110 crates, all
  **MIT / Apache-2.0 / BSD-2-Clause / BSD-3-Clause / ISC (libloading) /
  Zlib / Unlicense-or-MIT / CC0-1.0-or-Apache-2.0 / 0BSD-or-MIT-or-Apache-2.0**.
  Full license table was produced from the registry manifests during this
  spike (see run notes; the lockfile is `spikes/spike-d-pdfium/Cargo.lock`).
- **No GPL, LGPL, or AGPL in the normal tree. No NO-GO.**
- Two audit caveats for the CI license check (not blockers):
  1. `r-efi 6.0.0` in the lockfile is licensed
     `MIT OR Apache-2.0 OR LGPL-2.1-or-later` — an **OR** license with a
     permissive choice available, and it is **not** in the normal Linux build
     tree (UEFI-target dep of getrandom). A naive lockfile-wide audit would
     false-positive on the LGPL alternative; the audit must evaluate the
     real target tree and OR-license choices.
  2. Several lockfile entries show no top-level `license =` field in a quick
     manifest scan (arbitrary, console_error_panic_hook, console_log,
     crunchy, interpolate_name, libfuzzer-sys, wasip2, wasm-bindgen-futures,
     web-sys, wit-bindgen) — all are **WASM-target or dev-only** and none is
     in the normal Linux tree; the audit must either scope to the target tree
     or verify their license files individually.
- Weight note: `image` 0.25 with default features pulls in `rav1e`/`ravif`
  (AVIF encode) and the whole `image` codec tree — that is where the lock
  grows from 60 to 148 packages. The real app should use `image` with
  `default-features = false` + only `png`/`jpeg` (and whatever else it
  needs) to slim the tree. This is a size/build-time note, not a license
  issue (`rav1e` is BSD-2, `ravif` BSD-3).

## 9. Performance summary (this VM, indicative only)

| Operation | Time |
|---|---|
| Thumbnail 150 dpi, Letter text page | 4–7 ms |
| Full page 300 dpi, Letter text page | 25 ms |
| 200 pages @150 dpi (all pages) | 143 ms wall (0.72 ms/page) |
| 4 threads × 2 renders @150 dpi (serialised) | 44 ms wall |
| First clean build (`pdfium-render` only) | 98 s |
| Full build incl. `image` 0.25 | ~4 min total |

## 10. Spec issues, gaps, and UNDETERMINED items found

1. **U2 RESOLVED.** Exact sizes measured (§2): Linux `.so` 8,049,768 B;
   Windows `.dll` 7,586,816 B. macOS binary size still unmeasured (tgz
   sizes listed in §2).
2. **§3.5/§4.9 E2 — "Bundled" understates the mechanism.** `pdfium-render`
   ships no binary and performs no download. The binary must be fetched
   from a **third-party community repackager** (bblanchon/pdfium-binaries),
   not from Google, and shipped beside the exe. The spec should name the
   source, the pinning (tag + SHA-256), and the attestation check, and decide
   whether the verified binary is mirrored into project-owned storage (§2.5).
3. **No runtime version check.** The crate couples to PDFium build 8125 via
   the `pdfium_latest`/`pdfium_8125` feature flag, but nothing at runtime
   verifies the loaded binary *is* build 8125 — binding a mismatched binary
   fails silently (or crashes in the worst case). Packaging must guarantee
   the match; consider a startup version assertion if the crate exposes one
   (none was found in the API surface used here).
4. **Form-field access path is annotation-based.** The spec's trait surface
   says "fill a form field" without saying how fields are found. In this
   crate version there is no document-level field list; the adapter must walk
   each page's widget annotations (§5). Record this in the adapter design.
5. **`thread_safe` is default-on, not guaranteed-on.** If a future
   `Cargo.toml` uses `default-features = false`, the mutex silently
   disappears. Pin the feature explicitly and keep a multi-thread test (§7.3).
6. **Text coordinate system unstated in the spec.** Measured: PDF points,
   origin bottom-left; segment bounds are tight glyph-ink extents (§4). The
   spec should state this so the UI conversion (flip `y`) is not guessed.
7. **Do not rely on `Pdfium::default()`.** It tries `./` then the system
   library; on user machines the system lookup fails. Bind to the bundled
   path explicitly (§2.4).
8. **Fixture-manifest discrepancy (spike A, flagged not fixed):**
   `fixtures/MANIFEST.md` says `text-4rot.pdf` has "11 lines/page", but p1
   actually has **13 non-empty text lines** (verified with
   `pdftotext -f 1 -l 1`; the 150 dpi render visibly shows 13 lines, and
   pdfium returned ≥12 segments — only the first 12 were printed). Spike A's
   manifest entry should be corrected by its owner.
9. **Hayro fallback not verified here.** The trait-substitution path stays
   open per spec §3.5/§5 G8, but hayro's limits (read-only, no encrypted
   files, unoptimised) were not re-tested in this spike; no alternative is
   needed because the verdict is GO.

## 11. Reproduce

```sh
cd ~/workspace/pdf-all-in-one-247/spikes/spike-d-pdfium
export PATH="$HOME/.cargo/bin:$PATH" CARGO_BUILD_JOBS=2
cargo build --release            # pdfium-render =0.9.6 exact, edition 2024
# Binary (already fetched; re-fetch with):
# curl -sL -o pdfium/pdfium-linux-x64.tgz \
#   https://github.com/bblanchon/pdfium-binaries/releases/download/chromium/8125/pdfium-linux-x64.tgz
# tar xzf pdfium/pdfium-linux-x64.tgz -C pdfium
PDFIUM_LIB=./pdfium/lib/libpdfium.so ./target/release/spike-d-pdfium
# outputs: out/*.png, out/form-filled.pdf, out/run-1.log
```

## 12. Files produced

- `spikes/spike-d-pdfium/Cargo.toml`, `Cargo.lock`, `src/main.rs`
  (verification program), `gen_form_fixture.py`
- `spikes/spike-d-pdfium/pdfium/` — downloaded release archives
  (`pdfium-linux-x64.tgz`, `pdfium-win-x64.tgz`) + extracted Linux
  `lib/libpdfium.so`, `win/bin/pdfium.dll`, `LICENSE`, `VERSION`,
  `include/`, `licenses/` (kept as the bundling evidence; ~24 MB)
- `spikes/spike-d-pdfium/out/` — `text4rot-p1-150dpi.png`,
  `text4rot-p1-150dpi-run2.png`, `text4rot-p1-300dpi.png`,
  `big200-p1-150dpi.png`, `big200-p200-150dpi.png`, `form-filled.pdf`,
  `run-1.log`
- `fixtures/spike-d-form-1field.pdf` (+ manifest entry appended)
- This report: `docs/spike-d-pdfium.md`
