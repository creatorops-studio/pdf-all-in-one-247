# Packaging — Windows installer (Velopack)

**Spec:** `architecture-spec.md` §8 (Velopack, update feed, code signing),
§3.5 (PDFium binary check), §9.4 (packaging smoke test).
**Plan:** `PHASE-1-PLAN.md` §3 step 9, milestone **M10**.
**Script:** `scripts/build-windows-installer.sh` runs the whole pipeline
below end to end (build → stage → `vpk pack` → SHA-256).

## 1. What the installer is

- **Tool:** Velopack, stable **1.2.161** (spec §3.1 — lockstep-versioned with
  the `vpk` CLI and the `velopack` Rust crate).
- **Install:** per-user, to `%LocalAppData%`, **no admin prompt**. Start Menu
  shortcut + uninstall entry. Portable zip is produced alongside the
  installer (spec §8.1).
- **Contents of the package** (everything the app needs on first launch):
  - `pdf-all-in-one-247.exe` — the release binary (egui/eframe UI shell +
    `pdf-core`).
  - `pdfium.dll` — the PDFium rendering binary (chromium/8125 build from
    `bblanchon/pdfium-binaries`, **7,586,816 B**; measured in spike D,
    `docs/spike-d-pdfium.md`). The app looks for it next to its own
    executable first (`crates/pdf-core/src/render.rs`,
    `candidate_library_paths`), so it must sit beside the exe in the
    package. The installer must verify it is present after install
    (spec §3.5); the app fails at startup with a plain message + a
    repair action if it is missing, never with a crash or a blank viewer.
  - `LICENSE` (Apache-2.0) + `THIRD-PARTY-LICENSES/pdfium.txt` (the
    BSD-style PDFium license; spec §3.3 requires the license text that
    ships with the binary to be included in the installer).
- **What is NOT in the installer** (spec §4, lazy-download design):
  Tesseract + tessdata (OCR / Auto-Rotate OSD), LibreOffice headless
  (office conversion). They download on first use, verified by SHA-256
  before use, and are cached under
  `%LocalAppData%\PDF All in One 247\engines\`.

## 2. Build machine requirements

| Tool | Version used for M10 | How to get it |
|---|---|---|
| Rust toolchain | 1.100.1 (rustup) | `rustup target add x86_64-pc-windows-gnu` |
| MinGW-w64 cross linker | GCC 13.2.0 (Ubuntu 24.04 `gcc-mingw-w64-x86-64`, `g++-mingw-w64-x86-64`) | `sudo apt-get install gcc-mingw-w64-x86-64 g++-mingw-w64-x86-64` |
| .NET SDK | 8.0.428 (the `vpk` CLI is a .NET tool and needs .NET SDK 8; users do not need .NET) | `dotnet-install.sh --channel 8.0` into `~/.dotnet` |
| `vpk` CLI | **1.2.161** | `dotnet tool install -g vpk --version 1.2.161` |

**Environment note (this VM):** `/tmp` is a 512 MB tmpfs — the .NET SDK
installer must run with `TMPDIR` pointed at a directory under `$HOME`,
or extraction fails with "No space left on device". System packages
installed with `apt` live on the VM overlay (`/`); if the VM/service
restarts, they may need reinstalling, while everything under
`$HOME` (cargo, .NET SDK, the repo, `target/`) survives. A cross-compile
interrupted that way resumes cleanly: `cargo` reuses `target/`.

**Build parallelism:** `CARGO_BUILD_JOBS=2` (plan §1). The release
profile is the workspace default (`opt-level = 3`, `lto = "fat"`,
`codegen-units = 1`); no separate Windows profile exists.

**Why MinGW-gnu, not MSVC/cargo-xwin:** the VM has no Windows SDK.
`x86_64-pc-windows-gnu` via MinGW cross-compiles with only apt packages;
`cargo-xwin` (MSVC target) would download the Windows SDK + CRT from
Microsoft and was not needed. The gnu binary is the one Velopack packs;
nothing in the app depends on the MSVC CRT.

## 3. Pipeline (what the script does)

```
cargo build --release --target x86_64-pc-windows-gnu
  CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
  CARGO_TARGET_X86_64_PC_WINDOWS_GNU_AR=x86_64-w64-mingw32-ar
  CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RANLIB=x86_64-w64-mingw32-ranlib
        ↓  target/x86_64-pc-windows-gnu/release/pdf-all-in-one-247.exe
stage  → dist/win-x64-stage/        (exe + pdfium.dll + licenses)
vpk pack --packId com.senguyen.pdfallinone247
         --packVersion <workspace version>   (0.1.0 for M10)
         --packDir dist/win-x64-stage
         --mainExe pdf-all-in-one-247.exe
         --packTitle "PDF All in One 247"
         --packAuthors "CreatorOps Studio"
         --outputDir dist/win-x64/
        ↓
dist/win-x64/
  PDFAllInOne247Setup.exe      (the installer users run)
  com.senguyen.pdfallinone247-0.1.0-full.nupkg
  releases.win.json            (update feed manifest)
  *.sha256                     (SHA-256 for every artifact)
```

`dist/` is git-ignored (binaries are never committed). The script also
writes `dist/win-x64/BUILD-INFO.txt` with the git commit, toolchain
versions, and artifact sizes/hashes for the release record.

## 4. Verification done on Linux (M10)

The Windows smoke test itself (install + one merge job end to end, spec
§9.4) can only run on a real Windows machine and is **not** part of this
document — see §6. What is verified on the Linux build VM:

1. `vpk pack` exits 0 and produces `Setup.exe` + `-full.nupkg` +
   `releases.win.json`.
2. The `.nupkg` is a zip: it contains `pdf-all-in-one-247.exe`,
   `pdfium.dll`, and the license files at the package root, no extra
   top-level directory.
3. `pdfium.dll` in the package is byte-identical to the spike-D measured
   binary (7,586,816 B; SHA-256 in `BUILD-INFO.txt`).
4. `releases.win.json` names the same version as the staged exe
   (Velopack writes the version from `--packVersion`; the exe carries the
   workspace version `0.1.0`).
5. `file pdf-all-in-one-247.exe` reports `PE32+ executable (GUI)
   x86-64, for MS Windows`; `objdump -p` shows no unexpected
   Linux-only dependency.
6. The staged exe runs `--headless` only under Wine — **not available on
   this VM, not attempted** (see §6).

## 5. Code signing — BLOCKER for a real release

Spec §8.3: **"Ship signed on every platform from v1. An unsigned release
is not a release."** Certificate: **OV (Organisation Validation)** — EV
no longer buys instant SmartScreen trust (Microsoft removed the shortcut
in March 2024). Expect reputation build-up: the first releases on a new
OV certificate will still see SmartScreen warnings until downloads and
reputation accumulate; the download page and first-run experience must
explain this.

**Status for M10:** the installer built here is **UNSIGNED**. No
certificate exists in this repo or on this VM, and none may be committed
(the certificate and key live in CI secrets, never in the repository).
Signing is a boss decision + purchase (OV certificate for
CreatorOps Studio) and then happens inside the packaging step. The M10
artifact is a test installer only: installing it on a real Windows
machine will show SmartScreen/Defender warnings, which is expected for
an unsigned build.

## 6. What still needs a real Windows machine (M10 smoke test, §9.4)

Run on the boss's Windows machine, in this order:

1. Run `PDFAllInOne247Setup.exe` (per-user install, no admin prompt
   expected); confirm Start Menu shortcut + uninstall entry exist.
2. Confirm `pdfium.dll` is present next to the installed exe (the
   installer check of spec §3.5).
3. Launch the app; confirm the home screen renders (no GPU required —
   software renderer fallback) and no "rendering engine is missing"
   error appears.
4. Run one **Merge PDF** job (T-ORG-01) end to end with two fixture
   PDFs and confirm the output opens.
5. Update path (delta apply + restart, the Velopack issue #947
   watch-item in §8.1): install 0.1.0, then publish a 0.1.1 feed and
   confirm the in-app update applies and restarts cleanly. Only after
   this is M10 fully closed.

## 7. Known gaps / follow-ups (not M10 blockers)

- **App-side Velopack wiring is not in the binary yet.** The `velopack`
  Rust crate (stable 1.2.161, spec §3.1) is not a dependency of
  `crates/app`, so the app has no update-check UI, no
  `VelopackApp::build().run()` install/update hooks, and no update feed
  URL in Settings (spec §8.1/§8.2). The installer installs and runs
  without it; the wiring is a separate, small follow-up before any
  release that promises auto-updates.
- **Update feed host is undecided.** Spec §8.1 allows a static HTTPS
  host or GitHub Releases; `releases.win.json` is produced by `vpk
  pack` but is not published anywhere yet.
- **No installer icon.** No `.ico` exists in the repo; `vpk pack` runs
  without `--icon` and Velopack supplies its default. Supply a real
  icon before a public release.
- **No file associations** in v1 (spec §9.4 lists them as a per-release
  manual-QA item, "if any").
- **U2 (exact PDFium binary size)** is now measured: 7,586,816 B
  (spike D) — the packaging spike confirms it; the spec's §10 U2 row
  still says UNDETERMINED until the coordinator records the
  measurement in CHANGELOG.md.
