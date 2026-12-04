# Spike B — lopdf 0.47.0 verification report

- **Date:** 2026-12-04
- **Spike:** Phase 0, architecture-spec §10 item **U17** (lopdf AES encryption support)
- **Spec inputs:** `security.md` (T-SEC-01 Protect, T-SEC-02 Unlock), `architecture-spec.md`
  §2.3 (pdf-core), §3.1 (lopdf 0.47.0), §9.2 (round-trip / golden-file / hostile-input tests)
- **Clean-room note:** worked from the spec files and public lopdf docs/source only.
  No file under `cit-pdf-fork/` and no old-team handover was opened. All fixture
  prose and all spike code are freshly written for this spike.

## VERDICT: GO — with two mandatory pdf-core rules

**lopdf 0.47.0 is GO as the pdf-core foundation**, on rustc 1.100.1, edition 2024.
All five encryption algorithms the spec could want are verified working in both
directions against an independent producer/reader (pypdf 7.2.0); merge/split/
rotate/metadata/bookmarks round-trip and re-parse cleanly under lopdf **and**
poppler (`pdfinfo`/`pdftotext`); no hostile input panicked or hung; no copyleft
dependency was found.

The GO is conditional on two rules that pdf-core **must** encode (both are
lopdf API traps, found by testing, not by reading claims):

1. **pdf-core must ensure a trailer `/ID` exists before encrypting with
   R2–R4.** lopdf's R2–R4 key derivation mixes in the first `/ID` element, and
   `EncryptionState::try_from` fails with `Decryption(MissingFileID)` when the
   loaded document has none. lopdf's own writer never generates an `/ID`
   (it writes the trailer as-is), so any document lopdf itself created or
   merged has no `/ID` until pdf-core adds one. V5/AES-256 (R6) does not need
   `/ID`. (Verified: no-`/ID` input fails V1/V2/V4, succeeds V5.)
2. **pdf-core must open encrypted files ONLY via `Document::load_with_password`
   (or `load_mem_with_password`), never via plain `Document::load` +
   `Document::decrypt()`.** A plain load of an encrypted file succeeds but
   loads **zero objects** (the raw bytes stay inside the throwaway `Reader`);
   the subsequent `decrypt()` then returns `Ok(())` while the document stays
   empty (0 pages, empty text). It is a silent no-op success. The
   load-with-password path decrypts correctly during load (verified by the
   unlock round-trip below). The Unlock tool (T-SEC-02) must therefore be
   implemented as load-with-password → save, which was verified to produce a
   genuinely unprotected file.

## Environment and versions (exact)

| Item | Value |
|---|---|
| lopdf | **0.47.0** (exact pin `=0.47.0`; Cargo.lock checksum `c6ad532ff9262dd4bfd6e085400cbb39959d48cb8d08518b01b68f77bdf6feca`) |
| rustc / cargo | **1.100.1** (stable; spec requires ≥ 1.85, Rust 2024 edition — compiles clean) |
| Build | Standalone crate `spikes/spike-b-lopdf/` (own `[workspace]`, not a workspace member). First release build **1m 36.6 s** with `CARGO_BUILD_JOBS=2` (deps included); incremental rebuild ~3.5 s. **No warnings from lopdf or its dependencies** (only 2 warnings from the spike's own code, since fixed). |
| Second reader/producer | poppler `pdfinfo`/`pdftotext`; pypdf **7.2.0** + `cryptography` 51.0.0 (in a throwaway venv; only a test tool, not a project dependency) |
| Fixtures | `fixtures/spike-b-*.pdf` (12 files, see `fixtures/MANIFEST.md`); hand-written minimal PDFs, fixed `/ID` and fixed dates |
| Test passwords | user `user-pass`, owner `owner-pass` (test-only constants) |

## 1. Encryption capability table (U17 — tested, not claimed)

Source document: `spike-b-base-3page.pdf` (3 pages, text markers alpha/bravo/charlie).
`/P` shown is the raw signed value; `Permissions::all()` writes `P=-4`
(all permission bits set). CFM is the `/CF /StdCF /CFM` name (`?` = no `/CF` dict,
as correct for V1/V2).

| Algorithm (lopdf name) | Write | Read (lopdf) | Read by pypdf | Wrong password | No password |
|---|---|---|---|---|---|
| RC4-40 (V1, R2, `V=1 R=2`, no `/Length`) | ✅ OK, 1,609 B | ✅ user + owner open, text OK | ✅ user + owner open, text OK | `InvalidPassword` ("invalid password for encrypted PDF") | plain load OK, 0 pages; `extract_text` → `PageNumberNotFound(1)` |
| RC4-40 (V2, R3, `V=2 R=3 Length=40`) | ✅ OK, 1,622 B | ✅ | ✅ | `InvalidPassword` | same as above |
| RC4-128 (V2, R3, `V=2 R=3 Length=128`) | ✅ OK, 1,619 B | ✅ | ✅ | `InvalidPassword` | same as above |
| AES-128 (V4, R4, `V=4 R=4 Length=128 CFM=AESV2`) | ✅ OK, 1,917 B | ✅ | ✅ | `InvalidPassword` | same as above |
| AES-256 R6 (V5, `V=5 R=6 Length=256 CFM=AESV3`) | ✅ OK, 2,059 B | ✅ | ✅ | `InvalidPassword` | same as above |
| AES-256 R5 | ❌ **not offered** — `EncryptionVersion::R5` exists but is `#[deprecated]` ("proprietary Adobe extension… should not be used in newly produced documents") | not tested (no R5 producer available) | — | — | — |

Cross-producer, other direction (pypdf encrypts → lopdf opens): RC4-40, RC4-128,
AES-128, AES-256 all open with the user **and** the owner password
(`PROBE-PW-OK pages=3`, page-1 text length 23); wrong password →
`InvalidPassword`. Full interop in both directions for all five algorithms.

Other encryption findings (each tested):

- **Permissions survive a re-parse.** V4 with only `COPYABLE_FOR_ACCESSIBILITY`
  set (no print / no copy / no modify): `/P=-3392` (`0xfffff2c0`),
  `PRINTABLE(bit2)=false COPYABLE(bit4)=false MODIFIABLE(bit3)=false` on
  re-parse; file still opens with the user password and text extracts.
- **Unlock (T-SEC-02 flow) works for all five variants:** `load_with_password`
  → `save` → reloaded file has `is_encrypted=false` and full text.
  (This is the flow pdf-core must use; see verdict rule 2.)
- **Wrong password is a typed error, never a panic:** `load_with_password` →
  `Error::InvalidPassword`; `decrypt(wrong)` after plain load →
  `Decryption(IncorrectPassword)`. Empty password also → `InvalidPassword`.
- **Double-encrypt is refused:** `encrypt()` on a plain-loaded encrypted file →
  `Err(AlreadyEncrypted)`. `decrypt()` on an unprotected file →
  `Err(NotEncrypted)`.
- **Empty user password is accepted by lopdf** (V4 with user `""` encrypts and
  opens with `""`). The spec's non-empty-password rule (T-SEC-01 rule 1/6) must
  therefore be enforced by the app/UI, not by lopdf.
- **No-`/ID` input:** V1/V2/V4 fail at state construction with
  `Decryption(MissingFileID)`; V5 succeeds. (Verdict rule 1.)
- **Owner password opens the file** as well as the user password in every
  variant (both lopdf and pypdf), so a distinct permissions password (spec
  UNDETERMINED #2) is representable: owner password authenticates and the
  `Permissions` flags are stored in `/P`.

### What Protect / Unlock CAN and CANNOT promise (for the spec)

- **CAN promise:** password protection with a user password and a separate
  owner/permissions password; two strength levels at minimum — **standard
  AES-128 (V4/R4)** and **strongest AES-256 (V5/R6)** — plus legacy RC4-40 /
  RC4-128 for compatibility with old files. Default should be **AES-256 (R6)**.
  Wrong-password refusal with a typed error; unlock producing a genuinely
  unprotected file; permission flags (no-print / no-copy / etc.) stored in the
  file and honoured by compliant readers (verified in `/P` on re-parse).
- **CANNOT promise:** AES-256 R5 (deprecated proprietary extension — do not
  offer); encryption of a document that has no `/ID` with R2–R4 unless pdf-core
  first supplies an `/ID` (fix in pdf-core, not a lopdf gap); any password
  policy (minimum length etc.) — lopdf accepts empty passwords, so the app
  must enforce the rules; opening an encrypted file without a password
  (lopdf yields an empty 0-page document, not an error — pdf-core must check
  `is_encrypted()` / page count after load and report "password required").

## 2. Round-trips (architecture-spec §9.2)

Merge/split implemented in the spike with lopdf primitives only
(renumber + materialise inherited page attributes + rebuild page tree).
Every output was re-parsed with lopdf **and** with poppler.

| Operation | lopdf re-parse | poppler (`pdfinfo` / `pdftotext`) | Result |
|---|---|---|---|
| Merge 3p + 2p → 5p | pages=5, rotations `[0,0,0,0,0]`, all 5 text markers found, 2,128 B, 0.30 ms | Pages: 5; text in order alpha/bravo/charlie/delta/echo | **PASS** |
| Split pages 2..3 of merged | pages=2, bravo=true, charlie=true, alpha=false, 2,103 B | Pages: 2; bravo, charlie only | **PASS** |
| Rotate: set `/Rotate` 90/180/270 on 3 pages | stored `[90, 180, 270]`; text still extracts; 1,482 B vs 1,542 B orig (no re-encode) | Pages: 3; all text extracts | **PASS** |
| Rotated fixture on load | stored `[90, 180, 270, 0]` as written | — | **PASS** |
| Metadata edit (Title/Author) | `load_metadata`: Title "Spike B Edited Title", Author "Spike B Edited Author", pages=3 | `pdfinfo` shows the new Title/Author | **PASS** |
| Bookmarks (1 per page) | `get_toc`: 3 entries, titles "Spike B chapter 1/2/3", pages `[1,2,3]`, errors `[]` | Pages: 3 (outline not shown by pdfinfo) | **PASS** |
| Determinism: same merge twice | byte-identical, sha256 `c1b858b157e82c1a264153cfdd3852b01620469e46da9bcbd509575f24dccbbf` both runs (also identical to the merge output) | — | **PASS — byte-identical** |

Determinism notes: the merge output contains **no `/ID`** (lopdf's writer never
generates one) and the fixed `CreationDate` from the source Info dict, so
golden-file tests can compare bytes directly once metadata/dates are fixed —
nothing varies between runs. (But see verdict rule 1: that same missing `/ID`
is why a merged file cannot be V1/V2/V4-encrypted until pdf-core adds one.)

Two lopdf API behaviours pdf-core must code around (found while testing):

- `extract_text(&pages)` fails the **whole call** with `PageNumberNotFound(n)`
  if any requested page number is out of range — clamp ranges or use
  `extract_text_chunks` (per-page results).
- The spike's first merge attempt produced a file poppler read fine but lopdf's
  `extract_text` rejected with `DictType { expected: "Font", found: "Pages" }`:
  the cause was the spike's own bug (a new object id collided with an existing
  font id because `max_id` had not been updated before `add_object`). Lesson
  for pdf-core: always keep `Document::max_id` in sync when inserting objects
  directly into `document.objects`; `renumber_objects_with` + `add_object`
  are only safe together if `max_id` is current. Not a lopdf defect.

## 3. Hostile inputs (typed error, never panic)

Each case was run in a subprocess under `timeout 30` so a panic (exit 101) or
hang (exit 124) could not kill the suite. **No panic, no hang in any case.**

| Input | Observed behaviour |
|---|---|
| Truncated (55% cut, no xref/trailer) | `Document::load` returns **Ok** with 3 pages — but only page 1 has content (content_len 54); pages 2–3 are empty shells (content_len 0, no fonts). 7 objects recovered of 10. lopdf rebuilds the xref/catalog but cannot invent missing objects. pdf-core must validate page *contents*, not just page count. |
| Zero-page PDF (`Count 0`) | Load Ok, pages=0; `extract_text` → `PageNumberNotFound(1)` ("page number not found"). Typed error, no panic. |
| Deeply nested objects, depth 2,000 / 20,000 / 100,000, inline in catalog **and** as a standalone indirect object | Load returns Ok with **0 pages** in <1 s at every depth (catalog object fails to parse and is dropped: `catalog()` → `ObjectNotFound((2, 0))`, objects=1). **No stack overflow, no hang — the GHSA-6fj4-rcr3-r7rr fix holds** (lopdf ≥ 0.42.0 claim confirmed). But note the shape: Ok-with-gutted-document, not `Err`. pdf-core must treat "load Ok but no catalog / 0 pages" as invalid input. |
| Broken xref (object-1 offset corrupted to 9999999999) | **Fully recovered**: load Ok, 3 pages, all content streams and fonts intact, all text extracts. lopdf rebuilds the xref table. |
| Encrypted file, no password | Plain load Ok with **0 pages**, `is_encrypted=true`; `extract_text` → `PageNumberNotFound(1)`. (See verdict rule 2: this is not a usable document.) |
| Encrypted file, wrong password | `load_with_password` → `Error::InvalidPassword` ("invalid password for encrypted PDF"). Typed, no panic. |
| Not a PDF (plain text) | `Parse(InvalidFileHeader)` ("couldn't parse input"). |
| Empty file (0 bytes) | `Parse(InvalidFileHeader)` ("couldn't parse input"). |

**Spec-expectation mismatch to flag (not a NO-GO):** architecture-spec §9.2
says broken-xref / truncated / deeply-nested / zero-page inputs "must all
produce a graceful typed error". lopdf instead **recovers** when it can
(broken xref: full recovery; truncated: partial recovery) and returns
**Ok-with-a-gutted-document** when it cannot (deep nesting, encrypted
without password). It never panics, which is the safety property that
matters — but pdf-core cannot rely on `Err` to detect bad input. It must
validate after every load: catalog present, page count ≥ 1, and (for the
operations that need it) page contents present. The spec's §9.2 wording
should be amended to "typed error **or** a validated recovered document;
never a panic, never a silently hollow document passed to a tool".

## 4. Performance (single run, ~200-page PDF)

Source: `spike-b-big-200page.pdf`, 200 pages, 65,115 B. Times are the
assemble + save round trip (load + operate + save), release build, this VM.

| Operation | Result | Time |
|---|---|---|
| Merge 200p + 3p → 203 pages (59,503 B) | 203 pages, re-parse OK | **10.3 ms** |
| Split pages 50..150 → 101 pages (57,456 B) | 101 pages, re-parse OK | **2.3 ms** |
| Rotate: set `/Rotate 90` on all 200 pages (63,477 B) | rotations `[90, 90, 90, …]`, re-parse OK | **9.7 ms** |

No performance concern for pdf-core at this scale; even 10× larger documents
would stay far under a second for structural operations. (Rendering/OCR are
separate engines and were not timed here.)

## 5. Transitive dependencies and licenses

Resolved from the spike's `Cargo.lock`: **lopdf 0.47.0 + 89 further crates**
(90 packages total including the spike itself; the list below counts the 90
non-spike lock entries). Licenses were read from each crate's own `Cargo.toml`
in the local registry. **No copyleft dependency was found.**

License summary (all are permissive): MIT / Apache-2.0 (alone or `OR`) for
the large majority, including lopdf itself (**MIT**), `aes`, `cbc`, `md-5`,
`sha2`, `flate2`, `nom`, `rayon`, `chrono`, `thiserror`, `encoding_rs`,
`indexmap`, `stringprep`, `brotli-decompressor`; BSD-3-Clause
(`alloc-no-stdlib`, `alloc-stdlib`, `brotli-decompressor` dual); Zlib
(`miniz_oxide` triple, `tinyvec` triple, `zlib-rs`); `0BSD OR MIT OR
Apache-2.0` (`adler2`); `Unlicense OR MIT` (`memchr`); `(MIT OR Apache-2.0)
AND Unicode-3.0` (`unicode-ident`, `unicode-normalization`,
`unicode-properties`).

**One flag (not a NO-GO):** `r-efi 6.0.0` declares
`MIT OR Apache-2.0 OR LGPL-2.1-or-later`. LGPL appears only as one arm of an
`OR` triple-license; the MIT/Apache-2.0 arms satisfy the spec's no-copyleft
rule (§3.3), and `r-efi` is a Windows-target transitive dependency
(`getrandom` → UEFI target). The CI license audit (`cargo deny`) should be
configured to accept `OR`-licensed crates on their permissive arm, and to
fail on any crate whose *only* license is copyleft — `r-efi` must not be
counted as copyleft by a naive scanner.

Full list (crate — version — license): adler2 2.0.1 — 0BSD OR MIT OR
Apache-2.0; aes 0.9.2 — MIT OR Apache-2.0; alloc-no-stdlib 2.0.4 —
BSD-3-Clause; alloc-stdlib 0.2.4 — BSD-3-Clause; android_system_properties
0.1.7 — MIT OR Apache-2.0; autocfg 1.5.1 — Apache-2.0 OR MIT; bitflags
2.13.2 — MIT OR Apache-2.0; block-buffer 0.12.1 — MIT OR Apache-2.0;
block-padding 0.4.2 — MIT OR Apache-2.0; brotli-decompressor 5.0.3 —
BSD-3-Clause/MIT; bumpalo 3.20.4 — MIT OR Apache-2.0; cbc 0.2.1 — MIT OR
Apache-2.0; cc 1.12.0 — MIT OR Apache-2.0; cfg-if 1.0.5 — MIT OR Apache-2.0;
chacha20 0.10.2 — MIT OR Apache-2.0; chrono 0.4.45 — MIT OR Apache-2.0;
cipher 0.5.2 — MIT OR Apache-2.0; const-oid 0.10.3 — Apache-2.0 OR MIT;
core-foundation-sys 0.8.7 — MIT OR Apache-2.0; cpubits 0.1.1 — MIT OR
Apache-2.0; cpufeatures 0.3.1 — MIT OR Apache-2.0; crc32fast 1.5.6 — MIT OR
Apache-2.0; crossbeam-deque 0.8.8 — MIT OR Apache-2.0; crossbeam-epoch
0.9.21 — MIT OR Apache-2.0; crossbeam-utils 0.8.23 — MIT OR Apache-2.0;
crypto-common 0.2.2 — MIT OR Apache-2.0; digest 0.11.3 — MIT OR Apache-2.0;
ecb 0.2.1 — MIT OR Apache-2.0; either 1.19.0 — MIT OR Apache-2.0;
encoding_rs 0.8.35 — (Apache-2.0 OR MIT) AND BSD-3-Clause; equivalent
1.0.3 — Apache-2.0 OR MIT; find-msvc-tools 0.1.16 — MIT OR Apache-2.0;
flate2 1.1.11 — MIT OR Apache-2.0; futures-core 0.3.34 — MIT OR Apache-2.0;
futures-task 0.3.34 — MIT OR Apache-2.0; futures-util 0.3.34 — MIT OR
Apache-2.0; getrandom 0.4.3 — MIT OR Apache-2.0; hashbrown 0.17.2 — MIT OR
Apache-2.0; hybrid-array 0.4.15 — MIT OR Apache-2.0; iana-time-zone 0.1.65
— MIT OR Apache-2.0; iana-time-zone-haiku 0.1.2 — MIT OR Apache-2.0;
indexmap 2.14.2 — Apache-2.0 OR MIT; inout 0.2.6 — MIT OR Apache-2.0; itoa
1.0.19 — MIT OR Apache-2.0; js-sys 0.3.107 — MIT OR Apache-2.0; libc
0.2.191 — MIT OR Apache-2.0; log 0.4.35 — MIT OR Apache-2.0; lopdf 0.47.0
— MIT; md-5 0.11.0 — MIT OR Apache-2.0; memchr 2.8.3 — Unlicense OR MIT;
miniz_oxide 0.9.1 — MIT OR Zlib OR Apache-2.0; nom 8.0.0 — MIT; num-traits
0.2.19 — MIT OR Apache-2.0; pin-project-lite 0.2.19 — Apache-2.0 OR MIT;
proc-macro2 1.0.107 — MIT OR Apache-2.0; quote 1.0.47 — MIT OR Apache-2.0;
r-efi 6.0.0 — MIT OR Apache-2.0 OR LGPL-2.1-or-later (see flag above); rand
0.10.4 — MIT OR Apache-2.0; rand_core 0.10.1 — MIT OR Apache-2.0; rangemap
1.9.0 — MIT/Apache-2.0; rayon 1.12.0 — MIT OR Apache-2.0; rayon-core
1.13.0 — MIT OR Apache-2.0; rustversion 1.0.23 — MIT OR Apache-2.0; sha2
0.11.0 — MIT OR Apache-2.0; shlex 2.0.1 — MIT OR Apache-2.0; simd-adler32
0.3.10 — MIT; slab 0.4.12 — MIT; stringprep 0.1.5 — MIT/Apache-2.0; syn
2.0.119 — MIT OR Apache-2.0; syn 3.0.10 — MIT OR Apache-2.0; thiserror
2.0.21 — MIT OR Apache-2.0; thiserror-impl 2.0.21 — MIT OR Apache-2.0;
tinyvec 1.13.3 — Zlib OR Apache-2.0 OR MIT; typenum 1.20.1 — MIT OR
Apache-2.0; unicode-bidi 0.3.18 — MIT OR Apache-2.0; unicode-ident 1.0.27
— (MIT OR Apache-2.0) AND Unicode-3.0; unicode-normalization 0.1.26 —
(MIT OR Apache-2.0) AND Unicode-3.0; unicode-properties 0.1.5 — (MIT OR
Apache-2.0) AND Unicode-3.0; wasm-bindgen 0.2.130 — MIT OR Apache-2.0;
wasm-bindgen-macro 0.2.130 — MIT OR Apache-2.0; wasm-bindgen-macro-support
0.2.130 — MIT OR Apache-2.0; wasm-bindgen-shared 0.2.130 — MIT OR
Apache-2.0; weezl 0.2.1 — MIT OR Apache-2.0; windows-core 0.62.2 — MIT OR
Apache-2.0; windows-implement 0.60.2 — MIT OR Apache-2.0; windows-interface
0.59.3 — MIT OR Apache-2.0; windows-link 0.2.1 — MIT OR Apache-2.0;
windows-result 0.4.1 — MIT OR Apache-2.0; windows-strings 0.5.1 — MIT OR
Apache-2.0; zlib-rs 0.6.9 — Zlib.

Note: the lock includes platform-specific crates (Windows, wasm) and
build-time crates that never ship in the Linux binary; the count above is
the full lockfile inventory, as the license audit needs it. Default lopdf
features pull in `chrono` (date handling) and `rayon` (parallelism).

## 6. Things the spec gets wrong / leaves UNDETERMINED (do not silently work around)

1. **U17 — RESOLVED by this spike.** lopdf 0.47.0 writes RC4-40, RC4-128,
   AES-128 and AES-256 (R6). The spec's T-SEC-01 options should offer
   **AES-128 (standard) and AES-256/R6 (strongest, default)**; RC4 levels
   may be offered only as legacy compatibility, never as the default.
   security.md UNDETERMINED #1 (exact algorithms/strength levels) and #11
   (password rules) can now be closed on the algorithm side; password
   length/character rules are still a spec/boss decision (lopdf enforces none).
2. **security.md UNDETERMINED #2** (separate open vs. permissions passwords):
   lopdf supports it — owner and user passwords are distinct inputs to
   `EncryptionVersion::*` and both authenticate. The spec can confirm the
   two-password model.
3. **security.md UNDETERMINED #12** (does Unlock also clear permission
   limits?): verified that load-with-password + save removes the `/Encrypt`
   dictionary entirely, so the unlocked output has **no password and no
   permission limits**. If the spec wants Unlock to preserve permission limits
   it would need a re-encrypt step; as specified ("removing the open password
   does not by itself change … permissions settings other than removing the
   password requirement", T-SEC-02 rule 6) the lopdf behaviour actually
   clears them too — the spec should state this explicitly either way.
4. **architecture-spec §9.2 wording** (see §3 above): "hostile inputs must
   produce a graceful typed error" does not match lopdf's actual behaviour
   (recover-or-Ok-with-gutted-document). Amend to require post-load validation
   instead of relying on `Err`.
5. **architecture-spec §9.2 golden-file claim** ("lopdf output is deterministic
   enough for byte comparison if metadata and dates are controlled"): **confirmed**
   — byte-identical across runs (sha256 `c1b858b1…`); the writer emits no `/ID`
   and no timestamps of its own. Golden tests only need fixed Info dates.
6. **architecture-spec §3.1** ("lopdf … Pin ≥ 0.42.0 (earlier versions had a
   stack-overflow…)"): confirmed — 0.47.0 survives 100,000-deep nesting
   without crashing. The pin is justified; keep `=0.47.0` (exact) in the
   workspace.
7. **Not a spec error, but a gap in the spec's fixture list (§9.1):** the corpus
   should include an **encrypted fixture with a known password** (now available
   as the spike's `out/enc-*.pdf` outputs) and a **no-`/ID` fixture**
   (`fixtures/spike-b-no-id-3page.pdf`), because both change encryption
   behaviour. The spike's outputs are reproducible from the fixtures + spike
   code, so they are not committed as fixtures themselves.

## 7. Reproduce

```sh
cd ~/workspace/pdf-all-in-one-247/spikes/spike-b-lopdf
python3 gen_fixtures.py                                   # rebuild fixtures
CARGO_BUILD_JOBS=2 cargo build --release                  # ~1m37s first time
./target/release/spike-b-lopdf run                         # full suite; writes out/results.txt
/tmp/spikeb-venv/bin/python cross_check.py                 # pypdf cross-producer check (needs pypdf + cryptography in that venv)
```

Key files: `Cargo.toml` (lopdf `=0.47.0`, standalone `[workspace]`),
`src/main.rs` (suite + `probe`/`probe-pw`/`debug` subcommands),
`gen_fixtures.py`, `cross_check.py`, `out/results.txt` (full run log),
`out/enc-*.pdf` (encrypted outputs), `out/merged-5page.pdf`,
`out/split-p2-3.pdf`, `out/rotated-set.pdf`, `out/metadata-edited.pdf`,
`out/bookmarked.pdf`, `out/unlocked-*.pdf`, `out/perf-*.pdf`,
`out/det-a.pdf` / `out/det-b.pdf` (byte-identical determinism pair).
