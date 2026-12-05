#!/usr/bin/env bash
# Build the Windows installer for PDF All in One 247 (M10).
#
# Pipeline (see docs/packaging.md for the full rationale):
#   1. cross-compile the release binary for x86_64-pc-windows-gnu (MinGW)
#   2. stage exe + pdfium.dll + licenses into dist/win-x64-stage/
#   3. vpk pack (Velopack 1.2.161) -> dist/win-x64/Setup.exe + nupkg + releases.win.json
#   4. SHA-256 for every artifact + BUILD-INFO.txt
#   5. unpack the .nupkg and verify pdfium.dll + exe inside it match
#      the staged hashes (M11b: a truncated pdfium.dll reached a
#      user's machine in the 2026-12-05 smoke test while Velopack
#      reported success — the pack step must fail loudly instead)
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

# Workspace version is the single source of truth for --packVersion.
VERSION="$(grep -m1 '^version' Cargo.toml | sed 's/.*"\([0-9.]*\)".*/\1/')"
STAGE_DIR="dist/win-x64-stage"
OUT_DIR="dist/win-x64"
EXE="target/$TARGET/release/$MAIN_EXE"

fail() { echo "ERROR: $*" >&2; exit 1; }

command -v cargo >/dev/null || fail "cargo not on PATH"
[ -f "$PDFIUM_DLL" ] || fail "pdfium.dll not found at $PDFIUM_DLL"
[ -f "$PDFIUM_LICENSE" ] || fail "PDFium license not found at $PDFIUM_LICENSE"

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
NUPKG_PDFIUM_SHA="$(sha256sum "$VERIFY_DIR/lib/app/pdfium.dll" | cut -d' ' -f1)"
NUPKG_EXE_SHA="$(sha256sum "$VERIFY_DIR/lib/app/$MAIN_EXE" | cut -d' ' -f1)"
SOURCE_PDFIUM_SHA="$(sha256sum "$PDFIUM_DLL" | cut -d' ' -f1)"
SOURCE_EXE_SHA="$(sha256sum "$EXE" | cut -d' ' -f1)"
[ "$NUPKG_PDFIUM_SHA" = "$SOURCE_PDFIUM_SHA" ] || fail "pdfium.dll inside nupkg ($NUPKG_PDFIUM_SHA) differs from staged source ($SOURCE_PDFIUM_SHA)"
[ "$NUPKG_EXE_SHA" = "$SOURCE_EXE_SHA" ] || fail "exe inside nupkg ($NUPKG_EXE_SHA) differs from built exe ($SOURCE_EXE_SHA)"
{
    echo "pdfium.dll sha256 (in nupkg): $NUPKG_PDFIUM_SHA"
    echo "exe sha256 (in nupkg): $NUPKG_EXE_SHA"
} >> "$OUT_DIR/BUILD-INFO.txt"
echo "nupkg contents verified: pdfium.dll + exe match staged hashes"

echo "== done =="
ls -l "$OUT_DIR"
echo "NOTE: this installer is UNSIGNED (spec 8.3: signing needs an OV"
echo "certificate in CI secrets; see docs/packaging.md section 5)."
