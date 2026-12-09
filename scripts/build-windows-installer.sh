#!/usr/bin/env bash
# Build the Windows installer for PDF All in One 247 (M10).
#
# Pipeline (see docs/packaging.md for the full rationale):
#   1. cross-compile the release binary for x86_64-pc-windows-gnu (MinGW)
#   2. stage exe + pdfium.dll + tesseract + licenses into dist/win-x64-stage/
#   3. vpk pack (Velopack 1.2.161) -> dist/win-x64/Setup.exe + nupkg + releases.win.json
#   4. SHA-256 for every artifact + BUILD-INFO.txt
#   5. unpack the .nupkg and verify pdfium.dll + exe inside it match
#      the staged hashes (M11b: a truncated pdfium.dll reached a
#      user's machine in the 2026-12-05 smoke test while Velopack
#      reported success — the pack step must fail loudly instead);
#      the same check covers the bundled tesseract files (M11c)
#
# Requirements: rust target x86_64-pc-windows-gnu, MinGW-w64 GCC,
# .NET SDK 8, `vpk` 1.2.161 on PATH. Binaries are NEVER committed:
# dist/ is git-ignored.
#
# Usage: scripts/build-windows-installer.sh [--skip-build]
#   --skip-build   reuse the already-built exe in
#                  target/x86_64-pc-windows-gnu/release/ (pack only)
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

PACK_ID="com.senguyen.pdfallinone247"
PACK_TITLE="PDF All in One 247"
PACK_AUTHORS="CreatorOps Studio"
MAIN_EXE="pdf-all-in-one-247.exe"
TARGET="x86_64-pc-windows-gnu"
PDFIUM_DLL="spikes/spike-d-pdfium/pdfium/win/bin/pdfium.dll"
PDFIUM_LICENSE="spikes/spike-d-pdfium/pdfium/licenses/pdfium.txt"

# M11c A2: vendored Tesseract Windows runtime (UB Mannheim 5.4.0;
# see third-party/tesseract-win64/README.md for provenance, the DLL
# closure, and hashes). tesseract.exe + libtesseract-5.dll are stored
# stripped of .debug sections (101 MB -> 4.2 MB); the other DLLs are
# pristine upstream bytes.
TESSERACT_DIR="third-party/tesseract-win64"

# Workspace version is the single source of truth for --packVersion.
VERSION="$(grep -m1 '^version' Cargo.toml | sed 's/.*"\([0-9.]*\)".*/\1/')"
STAGE_DIR="dist/win-x64-stage"
OUT_DIR="dist/win-x64"
EXE="target/$TARGET/release/$MAIN_EXE"

fail() { echo "ERROR: $*" >&2; exit 1; }

command -v cargo >/dev/null || fail "cargo not on PATH"
[ -f "$PDFIUM_DLL" ] || fail "pdfium.dll not found at $PDFIUM_DLL"
[ -f "$PDFIUM_LICENSE" ] || fail "PDFium license not found at $PDFIUM_LICENSE"
# M11c A2: the full Tesseract runtime closure is 26 DLLs + the exe.
[ -f "$TESSERACT_DIR/tesseract.exe" ] || fail "tesseract.exe not found at $TESSERACT_DIR"
[ -f "$TESSERACT_DIR/libtesseract-5.dll" ] || fail "libtesseract-5.dll not found at $TESSERACT_DIR"
[ "$(ls "$TESSERACT_DIR"/*.dll | wc -l)" = "26" ] || fail "expected 26 Tesseract DLLs in $TESSERACT_DIR (see third-party/tesseract-win64/README.md)"
[ -f "$TESSERACT_DIR/tessdata/eng.traineddata" ] || fail "eng.traineddata not found at $TESSERACT_DIR/tessdata"
[ -f "$TESSERACT_DIR/tessdata/osd.traineddata" ] || fail "osd.traineddata not found at $TESSERACT_DIR/tessdata"
[ -f "$TESSERACT_DIR/licenses/tesseract.txt" ] || fail "tesseract license not found at $TESSERACT_DIR/licenses"
[ -f "$TESSERACT_DIR/licenses/leptonica.txt" ] || fail "leptonica license not found at $TESSERACT_DIR/licenses"
[ -f "$TESSERACT_DIR/licenses/NOTICE-tesseract.txt" ] || fail "tesseract NOTICE not found at $TESSERACT_DIR/licenses"

# Linker: the persistent MinGW copy in $HOME (see docs/packaging.md §2).
# It survives VM restarts; plain apt-installed MinGW does not. The
# -win32 driver is used (the bare x86_64-w64-mingw32-gcc name is only an
# /etc/alternatives symlink, which a .deb extraction does not reproduce).
# Env overrides still win if set (e.g. to point at an apt install).
MINGW_BIN="${MINGW_BIN:-$HOME/opt/mingw-apt/usr/bin}"
LINKER="${CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER:-$MINGW_BIN/x86_64-w64-mingw32-gcc-win32}"
AR="${CARGO_TARGET_X86_64_PC_WINDOWS_GNU_AR:-$MINGW_BIN/x86_64-w64-mingw32-ar}"
RANLIB="${CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RANLIB:-$MINGW_BIN/x86_64-w64-mingw32-ranlib}"
[ -x "$LINKER" ] || fail "MinGW linker not found at $LINKER (see docs/packaging.md section 2)"

if [ "${1:-}" != "--skip-build" ]; then
    echo "== cross-compiling release binary ($TARGET, version $VERSION) =="
    CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}" \
    CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="$LINKER" \
    CARGO_TARGET_X86_64_PC_WINDOWS_GNU_AR="$AR" \
    CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RANLIB="$RANLIB" \
        cargo build --release --target "$TARGET"
fi
[ -f "$EXE" ] || fail "built exe not found at $EXE"

echo "== staging $STAGE_DIR =="
rm -rf "$STAGE_DIR" "$OUT_DIR"
mkdir -p "$STAGE_DIR/THIRD-PARTY-LICENSES" "$OUT_DIR"
cp "$EXE" "$STAGE_DIR/$MAIN_EXE"
cp "$PDFIUM_DLL" "$STAGE_DIR/pdfium.dll"
cp LICENSE "$STAGE_DIR/LICENSE"
cp "$PDFIUM_LICENSE" "$STAGE_DIR/THIRD-PARTY-LICENSES/pdfium.txt"
# M11c A2: Tesseract runtime beside the exe (the app resolves it
# like pdfium.dll) + tessdata under tessdata/ (the layout the
# Windows tesseract build searches relative to its exe).
cp "$TESSERACT_DIR/tesseract.exe" "$TESSERACT_DIR"/*.dll "$STAGE_DIR/"
mkdir -p "$STAGE_DIR/tessdata"
cp "$TESSERACT_DIR/tessdata/eng.traineddata" "$TESSERACT_DIR/tessdata/osd.traineddata" "$STAGE_DIR/tessdata/"
cp "$TESSERACT_DIR/licenses/tesseract.txt" "$TESSERACT_DIR/licenses/leptonica.txt" "$TESSERACT_DIR/licenses/NOTICE-tesseract.txt" "$STAGE_DIR/THIRD-PARTY-LICENSES/"
# M20: LibreOffice licences + attribution (the engine is downloaded
# on first use, not bundled — but the licences ship with the app so
# the LGPL/MPL attribution is present even before the download).
cp third-party/libreoffice/MPL-2.0.txt third-party/libreoffice/LGPL-3.0.txt third-party/libreoffice/LIBREOFFICE-NOTICE.txt "$STAGE_DIR/THIRD-PARTY-LICENSES/"

command -v vpk >/dev/null || fail "vpk not on PATH (dotnet tool install -g vpk --version 1.2.161; needs .NET SDK 8)"
# vpk has no --version flag (it exits 1): read the version from
# `vpk --help` ("Velopack CLI 1.2.161, ..."), falling back to the
# dotnet global-tool list.
VPK_VERSION="$(vpk --help 2>/dev/null | sed -n 's/^ *Velopack CLI \([0-9.]*\).*/\1/p' | head -1)"
[ -n "$VPK_VERSION" ] || VPK_VERSION="$(dotnet tool list -g 2>/dev/null | awk '$1 == "vpk" { print $2 }')"
[ -n "$VPK_VERSION" ] || VPK_VERSION="unknown"
echo "== vpk [win] pack (Velopack $VPK_VERSION) =="
vpk "[win]" pack \
    --packId "$PACK_ID" \
    --packVersion "$VERSION" \
    --packDir "$STAGE_DIR" \
    --mainExe "$MAIN_EXE" \
    --packTitle "$PACK_TITLE" \
    --packAuthors "$PACK_AUTHORS" \
    --runtime win-x64 \
    --outputDir "$OUT_DIR"

echo "== checksums + build info =="
(
    cd "$OUT_DIR"
    sha256sum -- * > SHA256SUMS.txt 2>/dev/null || true
)
{
    echo "PDF All in One 247 — Windows installer build info"
    echo "version: $VERSION"
    echo "git commit: $(git rev-parse HEAD)"
    echo "git status clean: $(git status --porcelain | wc -l) dirty files"
    echo "rustc: $(rustc --version)"
    echo "linker: $("$LINKER" --version | head -1)"
    echo "vpk: $VPK_VERSION"
    echo "pdfium.dll bytes: $(stat -c%s "$PDFIUM_DLL")"
    echo "pdfium.dll sha256: $(sha256sum "$PDFIUM_DLL" | cut -d' ' -f1)"
    echo "tesseract: UB Mannheim 5.4.0.20240606 (see third-party/tesseract-win64/README.md)"
    echo "tesseract.exe bytes: $(stat -c%s "$TESSERACT_DIR/tesseract.exe")"
    echo "tesseract.exe sha256: $(sha256sum "$TESSERACT_DIR/tesseract.exe" | cut -d' ' -f1)"
    echo "libtesseract-5.dll sha256: $(sha256sum "$TESSERACT_DIR/libtesseract-5.dll" | cut -d' ' -f1)"
    echo "tessdata eng sha256: $(sha256sum "$TESSERACT_DIR/tessdata/eng.traineddata" | cut -d' ' -f1)"
    echo "tessdata osd sha256: $(sha256sum "$TESSERACT_DIR/tessdata/osd.traineddata" | cut -d' ' -f1)"
    echo "tesseract dll count: $(ls "$TESSERACT_DIR"/*.dll | wc -l)"
    echo "libreoffice pinned: 25.8.7 (first-use download, see third-party/libreoffice/LIBREOFFICE-NOTICE.txt)"
    echo "exe bytes: $(stat -c%s "$EXE")"
    echo "exe sha256: $(sha256sum "$EXE" | cut -d' ' -f1)"
    echo "artifacts:"
    ls -l "$OUT_DIR"
} > "$OUT_DIR/BUILD-INFO.txt"

# M11b: verify the files INSIDE the packed .nupkg, not just the staged
# sources. The 2026-12-05 smoke test proved a pack can report success
# while the installed pdfium.dll is truncated (73.4% of the real file),
# so the build must fail here if the packaged bytes differ from what
# was staged. The in-nupkg hashes are also appended to BUILD-INFO.txt
# so the release record shows the packaged bytes, not only the sources.
echo "== verifying files inside the .nupkg =="
command -v unzip >/dev/null || fail "unzip not on PATH (needed to verify the .nupkg contents)"
NUPKG="$(ls "$OUT_DIR"/*-full.nupkg)"
[ -f "$NUPKG" ] || fail "no -full.nupkg found in $OUT_DIR"
VERIFY_DIR="$(mktemp -d)"
trap 'rm -rf "$VERIFY_DIR"' EXIT
unzip -q "$NUPKG" -d "$VERIFY_DIR"
[ -f "$VERIFY_DIR/lib/app/pdfium.dll" ] || fail "pdfium.dll missing inside $NUPKG"
[ -f "$VERIFY_DIR/lib/app/$MAIN_EXE" ] || fail "$MAIN_EXE missing inside $NUPKG"
# M11c: the bundled Tesseract files get the same treatment.
[ -f "$VERIFY_DIR/lib/app/tesseract.exe" ] || fail "tesseract.exe missing inside $NUPKG"
[ -f "$VERIFY_DIR/lib/app/libtesseract-5.dll" ] || fail "libtesseract-5.dll missing inside $NUPKG"
[ -f "$VERIFY_DIR/lib/app/tessdata/eng.traineddata" ] || fail "eng.traineddata missing inside $NUPKG"
[ -f "$VERIFY_DIR/lib/app/tessdata/osd.traineddata" ] || fail "osd.traineddata missing inside $NUPKG"
NUPKG_PDFIUM_SHA="$(sha256sum "$VERIFY_DIR/lib/app/pdfium.dll" | cut -d' ' -f1)"
NUPKG_EXE_SHA="$(sha256sum "$VERIFY_DIR/lib/app/$MAIN_EXE" | cut -d' ' -f1)"
SOURCE_PDFIUM_SHA="$(sha256sum "$PDFIUM_DLL" | cut -d' ' -f1)"
SOURCE_EXE_SHA="$(sha256sum "$EXE" | cut -d' ' -f1)"
[ "$NUPKG_PDFIUM_SHA" = "$SOURCE_PDFIUM_SHA" ] || fail "pdfium.dll inside nupkg ($NUPKG_PDFIUM_SHA) differs from staged source ($SOURCE_PDFIUM_SHA)"
[ "$NUPKG_EXE_SHA" = "$SOURCE_EXE_SHA" ] || fail "exe inside nupkg ($NUPKG_EXE_SHA) differs from built exe ($SOURCE_EXE_SHA)"
NUPKG_TESSERACT_SHA="$(sha256sum "$VERIFY_DIR/lib/app/tesseract.exe" | cut -d' ' -f1)"
NUPKG_TESSDATA_OSD_SHA="$(sha256sum "$VERIFY_DIR/lib/app/tessdata/osd.traineddata" | cut -d' ' -f1)"
SOURCE_TESSERACT_SHA="$(sha256sum "$TESSERACT_DIR/tesseract.exe" | cut -d' ' -f1)"
SOURCE_TESSDATA_OSD_SHA="$(sha256sum "$TESSERACT_DIR/tessdata/osd.traineddata" | cut -d' ' -f1)"
[ "$NUPKG_TESSERACT_SHA" = "$SOURCE_TESSERACT_SHA" ] || fail "tesseract.exe inside nupkg ($NUPKG_TESSERACT_SHA) differs from staged source ($SOURCE_TESSERACT_SHA)"
[ "$NUPKG_TESSDATA_OSD_SHA" = "$SOURCE_TESSDATA_OSD_SHA" ] || fail "osd.traineddata inside nupkg ($NUPKG_TESSDATA_OSD_SHA) differs from staged source ($SOURCE_TESSDATA_OSD_SHA)"
{
    echo "pdfium.dll sha256 (in nupkg): $NUPKG_PDFIUM_SHA"
    echo "exe sha256 (in nupkg): $NUPKG_EXE_SHA"
    echo "tesseract.exe sha256 (in nupkg): $NUPKG_TESSERACT_SHA"
    echo "osd.traineddata sha256 (in nupkg): $NUPKG_TESSDATA_OSD_SHA"
} >> "$OUT_DIR/BUILD-INFO.txt"
echo "nupkg contents verified: pdfium.dll + exe + tesseract match staged hashes"

echo "== done =="
ls -l "$OUT_DIR"
echo "NOTE: this installer is UNSIGNED (spec 8.3: signing needs an OV"
echo "certificate in CI secrets; see docs/packaging.md section 5)."
