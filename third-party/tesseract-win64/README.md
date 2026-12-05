# Tesseract for Windows — vendored runtime (M11c A2)

Bundled Tesseract OCR engine for the Windows installer, so Auto-Rotate
(T-ORG-09) and OCR (T-OCR-01) work on a machine that never installed
Tesseract. The app finds `tesseract.exe` next to its own exe
(`pdf-core::resolve_tesseract_binary`, same pattern as `pdfium.dll`).

## Source

- **Upstream:** UB Mannheim tesseract builds (the reference Windows
  builds of tesseract-ocr)
  <https://github.com/UB-Mannheim/tesseract>
- **Release used:** `v5.4.0.20240606` — the only release on that repo
  with a downloadable setup asset (checked 2026-12-05; the `v5.3.4`
  and `v5.5.3` tags carry no assets, so 5.4.0 is what can actually be
  fetched). Tesseract **5.4.0**; the OSD threshold (2.0) was tuned on
  5.3.4 — see CHANGELOG M11c for the version note and the Windows
  smoke-test item that re-checks OSD on the bundled build.
- **Installer downloaded:**
  `tesseract-ocr-w64-setup-5.4.0.20240606.exe`, 50,175,248 B,
  SHA-256 `c885fff6998e0608ba4bb8ab51436e1c6775c2bafc2559a19b423e18678b60c9`
  (no checksum is published in the release; this is the hash observed
  on download over TLS from github.com — re-check it on re-download).

## What is vendored here

The installer is an Inno Setup package (139 files, 249 MB: engine +
training tools + docs + man pages). Only the **runtime closure** of
`tesseract.exe` is vendored — computed with
`x86_64-w64-mingw32-objdump -p` (transitive `DLL Name` imports) from
`/tmp/dll-closure.py` (scratch, not committed):

| File | Bytes | Note |
|---|---|---|
| `tesseract.exe` | 126,348 | **stripped** (was 1,585,024) |
| `libtesseract-5.dll` | 4,197,120 | **stripped** (was 101,471,336) |
| 25 other DLLs | — | pristine upstream bytes (see below) |
| `tessdata/eng.traineddata` | 4,113,088 | pristine |
| `tessdata/osd.traineddata` | 10,562,727 | pristine |

Total vendored: ~36 MB. Every import the closure does not resolve is a
Windows system DLL (`KERNEL32`, `USER32`, `GDI32`, `msvcrt`,
`ADVAPI32`, `bcrypt`, `crypt32`, `WS2_32`) — verified, none missing.

## The strip step (why two files are not pristine)

`libtesseract-5.dll` ships with ~97 MB of `.debug_*` sections
(`.debug_info` alone is ~81 MB) and `tesseract.exe` with ~1.4 MB.
`strip --strip-debug` removes only those sections:

```sh
x86_64-w64-mingw32-strip --strip-debug tesseract.exe libtesseract-5.dll
```

Verification done 2026-12-05: export table identical before/after
(9,010 symbols), exe import table identical, no `.debug` sections
left. The other 25 DLLs have no debug sections, and `strip`
rewrites file bytes even when it removes nothing, so they were copied
**pristine** instead — the repo bytes for them are exactly the
upstream bytes. Reproduce: download the setup (hash above),
`7z x tesseract-ocr-w64-setup-5.4.0.20240606.exe`, compute the closure,
strip the two files, and compare against the hashes below.

## Hashes (SHA-256, vendored files)

```
f2e24376ef7d48a8465fd98bdedbaeacc32b1434498b9f137f41e32dad9c215d  tesseract.exe (stripped)
7673acb647ad5dc7ec38baa45f5bb674b56e58cf48371bd28bd37af68f6525e3  libtesseract-5.dll (stripped)
7d4322bd2a7749724879683fc3912cb542f19906c83bcc1a52132556427170b2  tessdata/eng.traineddata
9cf5d576fcc47564f11265841e5ca839001e7e6f38ff7f7aacf46d15a96b00ff  tessdata/osd.traineddata
```

Pristine (pre-strip) hashes, for audit against the setup contents:

```
babb405f4366b480d02cd8ff2bac8d497170f6c1711ce6f3d5d8bf0fb7fa6ed9  tesseract.exe
279488c41bd341edaa03dcd097faa33604ba330e6254ac97bcaf2229d8d7ac1a  libtesseract-5.dll
```

(The 24 other DLLs are pristine; their hashes are listed in the
build script's `BUILD-INFO.txt` at pack time, not duplicated here.)

## Layout at install time

The build script stages these next to the app exe (Velopack
`lib/app/`): `tesseract.exe` + the 25 DLLs beside it,
`tessdata/eng.traineddata` + `tessdata/osd.traineddata` under
`tessdata/` (the layout the Windows tesseract build searches
relative to its exe — no `TESSDATA_PREFIX` needed). The app spawns
the bundled binary, never a PATH lookup, when it is present.

## Licenses

- `licenses/tesseract.txt` — Apache License 2.0 (Tesseract itself;
  verbatim from the installer's `doc/LICENSE`).
- `licenses/leptonica.txt` — Leptonica license (BSD-style; fetched
  from <https://raw.githubusercontent.com/DanBloomberg/leptonica/master/leptonica-license.txt>).
- `licenses/NOTICE-tesseract.txt` — inventory of every bundled
  component with its license and upstream. The two full texts above
  are copied into the installer's `THIRD-PARTY-LICENSES/`; the NOTICE
  names the transitive image/codec libraries (libpng, libjpeg-turbo,
  libtiff, libwebp, zlib, …) with their upstream licences — a full
  lawyer-grade audit of those transitive texts is still open (see
  CHANGELOG M11c).

## Updating

To move to a newer UB Mannheim release: download the new setup,
record its SHA-256 here, re-extract, recompute the closure (the DLL
set changes between releases), re-strip, re-verify exports, update
the hashes above and `docs/packaging.md`, and re-run the Windows
smoke test (Auto-Rotate on the boss's real scan must still read 6×
270°).
