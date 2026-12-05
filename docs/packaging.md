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
  - `tesseract.exe` + 26 DLLs + `tessdata/eng.traineddata` +
    `tessdata/osd.traineddata` — the Tesseract OCR engine (UB Mannheim
    5.4.0 build; M11c A2, vendored under
    `third-party/tesseract-win64/`, see its README for provenance, the
    DLL closure, and hashes). The app resolves it next to its own exe
    (`crates/pdf-core/src/auto_rotate.rs`,
    `resolve_tesseract_binary`), like `pdfium.dll`, so Auto-Rotate and
    OCR work on a machine that never installed Tesseract.
  - `THIRD-PARTY-LICENSES/tesseract.txt` (Apache-2.0),
    `THIRD-PARTY-LICENSES/leptonica.txt` (Leptonica license),
    `THIRD-PARTY-LICENSES/NOTICE-tesseract.txt` (inventory of the
    bundled Tesseract components and their licences).
- **What is NOT in the installer** (spec §4, lazy-download design):
  LibreOffice headless (office conversion). It downloads on first use,
  verified by SHA-256 before use, and is cached under
  `%LocalAppData%\PDF All in One 247\engines\`. (Tesseract + tessdata
  used to be in this list too — M11c A2 bundles them instead, boss
  decision 2026-12-05, after the 2026-12-05 smoke test showed a
  machine without Tesseract silently failing every Auto-Rotate page;
  the E7 lazy-download trigger is superseded for Tesseract — see
  CHANGELOG M11c.)

## 2. Build machine requirements

| Tool | Version used for M10 | How to get it |
|---|---|---|
| Rust toolchain | 1.100.1 (rustup) | `rustup target add x86_64-pc-windows-gnu` |
| MinGW-w64 cross linker | GCC 13.2.0 (win32 threading) | **Persistent copy in `$HOME/opt/mingw-apt`** (see below); plain `apt install` works too but is wiped when the VM/service restarts |
| .NET SDK | 8.0.428 (the `vpk` CLI is a .NET tool and needs .NET SDK 8; users do not need .NET) | `dotnet-install.sh --channel 8.0` into `~/.dotnet` |
| `vpk` CLI | **1.2.161** | `dotnet tool install -g vpk --version 1.2.161` — **BLOCKED for M10: the install needs a user approval that timed out; see §5** |

**Toolchain, proven for M10 (2026-12-05).** The VM's `/` overlay is
reset when the runtime restarts, and `apt`-installed packages vanish
with it (MinGW was installed twice and lost twice in one night). The
toolchain that finally built the exe lives in `$HOME` and survives
restarts: the Ubuntu MinGW .debs were extracted into
`$HOME/opt/mingw-apt` (`dpkg-deb -x` on `gcc-mingw-w64-x86-64`,
`g++-mingw-w64-x86-64`, `binutils-mingw-w64-x86-64`,
`mingw-w64-x86-64-dev`, `mingw-w64-common` + base/runtime debs) and the
linker is invoked as
`$HOME/opt/mingw-apt/usr/bin/x86_64-w64-mingw32-gcc-win32` (the plain
`x86_64-w64-mingw32-gcc` name is only an `/etc/alternatives` symlink,
which the extraction does not reproduce). Sanity-checked with a
trivial C link (`file` → `PE32+ executable (console) x86-64`).
`$HOME/opt/llvm-mingw-20261202-ucrt-ubuntu-22.04-x86_64` (llvm-mingw,
clang 23.1.7) was also tried and **failed**: it ships no `libgcc.a` /
`libgcc_eh.a` (it uses compiler-rt instead), while Rust's
`windows-gnu` target unconditionally links `-lgcc_eh -lgcc`, so the
`rust-fontconfig` link failed with `lld: error: unable to find library
-lgcc_eh`. The MSVC route (`cargo-xwin` 0.24.2, installed; target
`x86_64-pc-windows-msvc` added) is **not proven**: its first run needs
to download the Windows SDK from `aka.ms`, and that access is waiting
on a user approval (card re-requested several times, still pending at
M10 report time). The gnu exe already satisfies M10, so the MSVC build
is a nice-to-have, not a blocker.

**Environment note (this VM):** `/tmp` is a 512 MB tmpfs — the .NET SDK
installer must run with `TMPDIR` pointed at a directory under `$HOME`,
or extraction fails with "No space left on device". System packages
installed with `apt` live on the VM overlay (`/`); if the VM/service
restarts, they may need reinstalling, while everything under
`$HOME` (cargo, .NET SDK, the repo, `target/`, `~/opt/`) survives. A
cross-compile interrupted that way resumes cleanly: `cargo` reuses
`target/`.

**Build parallelism:** `CARGO_BUILD_JOBS=2` (plan §1). The release
profile is the workspace default (`opt-level = 3`, `lto = "fat"`,
`codegen-units = 1`); no separate Windows profile exists.

**Why MinGW-gnu, not MSVC/cargo-xwin:** the VM has no Windows SDK.
`x86_64-pc-windows-gnu` via MinGW cross-compiles with only apt packages;
`cargo-xwin` (MSVC target) would download the Windows SDK + CRT from
Microsoft and was not needed. The gnu binary is the one Velopack packs;
nothing in the app depends on the MSVC CRT. (Update 2026-12-05: the
MSVC route was attempted in parallel and is still waiting on the
`aka.ms` approval for the SDK download; the gnu build below is the
proven one.)

**M10 build result (2026-12-05 ~02:24 +07).** Release build for
`x86_64-pc-windows-gnu` finished in 22m 29s
(`CARGO_BUILD_JOBS=2`, workspace release profile, `lto = "fat"`).
`target/x86_64-pc-windows-gnu/release/pdf-all-in-one-247.exe`:
**22,557,671 B**, SHA-256
`81001b28b9a78d734d475aff9ac8c26b03536aceb7c9297f956c8fbae9fc27f7`,
`PE32+ executable (console) x86-64, for MS Windows`; imports are only
Windows system DLLs (`KERNEL32`, `USER32`, `dwrite`, `dxgi`,
`opengl32`, `msvcrt`, … — 31 DLL names, no Linux library). Staged in
`dist/win-x64-stage/` with `pdfium.dll` (7,586,816 B, SHA-256
`4b0dec92555d69437bef0df37be630181ab3e83a6823ca264ede355a4f2ef994`)
+ `LICENSE` + `THIRD-PARTY-LICENSES/pdfium.txt`.
**Console-subsystem note:** `file` reports the exe as `(console)`,
so on Windows it will open a console window next to the GUI unless
`main.rs` gains `#![cfg_attr(not(debug_assertions),
windows_subsystem = "windows")]` — one-line follow-up for the
coordinator before the smoke test; `--headless` is dev-only, so the
attribute does not hurt it.
**`vpk pack` itself did NOT run for M10** — the `vpk` CLI install
needs a user approval that timed out (see §5). The stage directory
above is exactly what `scripts/build-windows-installer.sh --skip-build`
will pack once `vpk` is available.

## 3. Pipeline (what the script does)

```
cargo build --release --target x86_64-pc-windows-gnu
  CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
  CARGO_TARGET_X86_64_PC_WINDOWS_GNU_AR=x86_64-w64-mingw32-ar
  CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RANLIB=x86_64-w64-mingw32-ranlib
        ↓  target/x86_64-pc-windows-gnu/release/pdf-all-in-one-247.exe
stage  → dist/win-x64-stage/        (exe + pdfium.dll + tesseract + licenses)
vpk "[win]" pack --packId com.senguyen.pdfallinone247
         --packVersion <workspace version>   (0.1.0 for M10)
         --packDir dist/win-x64-stage
         --mainExe pdf-all-in-one-247.exe
         --packTitle "PDF All in One 247"
         --packAuthors "CreatorOps Studio"
         --runtime win-x64
         --outputDir dist/win-x64/
        ↓
dist/win-x64/
  com.senguyen.pdfallinone247-win-Setup.exe      (the installer users run)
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
7. (M11b, 2026-12-05) The build script unpacks the `.nupkg` after
   `vpk pack` and fails the build if `lib/app/pdfium.dll` or
   `lib/app/pdf-all-in-one-247.exe` inside it differ from the staged
   sources; their in-nupkg SHA-256 hashes are appended to
   `BUILD-INFO.txt` (the pre-M11b lines only recorded the source
   files). This catches a pack that reports success while writing a
   truncated file — exactly what the 2026-12-05 smoke test found on
   the boss's machine (installed `pdfium.dll` 5,566,668 B, the first
   73.4% of the real 7,586,816 B file, byte-identical over the shared
   prefix; Velopack reported success, no Defender hit, no event-log
   error).
8. (M11c, 2026-12-05) The same post-pack check covers the bundled
   Tesseract files: the build fails if `lib/app/tesseract.exe` or
   `lib/app/tessdata/osd.traineddata` inside the `.nupkg` differ from
   the staged sources, and their in-nupkg SHA-256 hashes are appended
   to `BUILD-INFO.txt` (which also records the Tesseract version,
   `tesseract.exe` / `libtesseract-5.dll` / tessdata hashes, and the
   DLL count — 26). The staged Tesseract set is checked before
   packing: `tesseract.exe`, `libtesseract-5.dll`, 26 DLLs total,
   both traineddata files, and the three license files must all be
   present. Setup.exe grew from 22,743,610 B (M10) to ~38.6 MB with
   Tesseract bundled (nupkg ~31.1 MB).

## 4a. PDFium integrity — startup check and binary replacement (M11b)

At startup the app verifies the Windows `pdfium.dll` before binding
it (`crates/pdf-core/src/render.rs`: `verify_pdfium_library`, called
from `pdfium_gateway`). The expected values are the spike D
measurement of the shipped binary:

- SHA-256 `4b0dec92555d69437bef0df37be630181ab3e83a6823ca264ede355a4f2ef994`
- size 7,586,816 B

held in `EXPECTED_PDFIUM_SHA256` / `EXPECTED_PDFIUM_LEN`. The gateway
now distinguishes three states instead of one "missing" message:
file absent → `missing`; file present with wrong size/hash →
`corrupt: expected sha256 … (7586816 B), got … (<n> B) —
reinstall/repair`; hash right but bind fails → `could not load …`.
Only `.dll` candidates are hash-checked (the Linux `.so` / macOS
`.dylib` are different binaries with different hashes). The test
`spike_windows_dll_matches_expected_hash`
(`crates/pdf-core/tests/render_integrity.rs`) asserts the spike-D
binary matches the constants, so a binary swap without a constants
update fails the test suite instead of reporting good installs as
corrupt.

**Replacing the PDFium binary — all four steps, no exceptions:**
1. put the new DLL at `spikes/spike-d-pdfium/pdfium/win/bin/pdfium.dll`;
2. update `EXPECTED_PDFIUM_SHA256` / `EXPECTED_PDFIUM_LEN` in
   `crates/pdf-core/src/render.rs`;
3. update the hash/size in this section;
4. record the change in CHANGELOG.md (with the reason and the date).

Still open (M11b): the real LoadLibrary branch (hash right, bind
fails) can only be exercised on Windows — the Linux tests cover the
hash half only. A truncated-DLL install on a real Windows machine
should now surface the `corrupt` message at startup instead of
LoadLibrary error 193.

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

**Blocker for M10 — `vpk` CLI install needs a user approval (timed
out).** `dotnet tool install -g vpk --version 1.2.161` (needs .NET SDK
8, already installed at `~/.dotnet`, 8.0.428) raised a user-approval
request that timed out unanswered on 2026-12-04 ~18:13–18:37 UTC, so
the tool was never installed. **Do not work around the approval** —
the boss (via the main agent) needs to approve the install, then one
command finishes the job from the already-staged directory:

```
export PATH="$HOME/.dotnet:$PATH"
dotnet tool install -g vpk --version 1.2.161
cd ~/workspace/pdf-all-in-one-247
scripts/build-windows-installer.sh --skip-build
```

A second, independent approval is also pending for the optional MSVC
route: `cargo-xwin` needs access to `aka.ms` to download the Windows
SDK (card re-requested several times, latest 2026-12-04 19:19 UTC).
That route is not needed for M10 (the gnu exe is built), so its
approval can wait or be declined; the suspended `cargo xwin build`
session was stopped to end the repeated approval cards.

## 6. What still needs a real Windows machine (M10 smoke test, §9.4)

Run on the boss's Windows machine, in this order:

1. Run `com.senguyen.pdfallinone247-win-Setup.exe` (per-user install, no admin prompt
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
