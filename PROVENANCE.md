# PDF All in One 247 — Provenance Record (Clean-Room Spec, Phase 0)

**Spec version:** 1.0
**Date:** 2026-12-04
**Project:** PDF All in One 247 — a brand-new Rust PDF desktop application under its own license.
**License (spec text and intended implementation license):** MIT. The boss chose Option 1 (clean-room, own license) on 2026-12-04 ~09:26 and CONFIRMED Apache-2.0 on 2026-12-04 10:41, then changed the license to MIT on 2026-12-05 17:01 (see §1 timeline). Pro edition: Commercial License (see §1). This record is evidence of independent creation; it is not legal advice. Before selling the application or publishing it under a new license, have a qualified lawyer review this record and the license choice.

## 1. What was decided, and when (boss's orders, 2026-12-04–2026-12-05, Asia/Saigon)

| Time | Decision |
|---|---|
| ~08:06 | Fork the cit-pdf repository, add 1-Click Auto-Rotate, 12-language i18n (English default), rebrand, push to GitHub `senguyen` as a new public repo. |
| ~09:10 | Brand renamed by the boss: PDF-All-in-One, slug `pdf-all-in-one`. |
| ~09:12 | Rewrite the app in Rust. |
| ~09:15 | Rewrite the ENTIRE user interface from scratch in native Rust; research the best PDF-tool interfaces first (boss finds the current interface cluttered and hard to search). Boss asks whether rewriting changes the license — answer: NO, a rewrite from the original code is still a derivative work and must keep AGPL-3.0. |
| ~09:16 | Boss: "từ từ đã" — full pause. |
| ~09:17 | Research Option 1: build a completely new Rust app from the FEATURES of the top PDF apps + cit-pdf, under the boss's own license (clean-room, not a fork). |
| ~09:18 | Option 2 (keep forking cit-pdf) stated by the boss; he does not like it much — changing so much yet still having to keep the AGPL-3.0 license. Leaning to Option 1. |
| ~09:26 | **Boss approves Option 1: write the spec.** All 126 tools like cit-pdf; researched interface; local processing on the user's machine; heavy integrated engines downloaded on first use like cit-pdf does; build after the spec; no rush on timeline. |
| ~10:41 | **Boss approves all 7 open decisions as recommended + renames the app: PDF All in One 247, slug `pdf-all-in-one-247`** (old name PDF-All-in-One dropped — a live Android app "PDF All In One 60 Tools" uses the exact old name). Decisions: Apache-2.0; lazy LibreOffice headless for Office conversion; open-core (free core + paid Pro, price TBD by boss); Windows first, then macOS/Linux; English first for v1; AI out of v1, later; new name checked by web search — no exact-name match for "PDF All in One 247" (nearest: "PDF Tools 24x7", a different name); full trademark clearance still advised before launch. Spec files updated to the new name the same morning; historical mentions (09:10 rename, workspace paths) left unchanged. |
| 2026-12-05 ~17:01 | **Boss changes the free license from Apache-2.0 to MIT; Pro edition license decided: Commercial License** (closed source, commercial terms to be drafted when Pro is built; price TBD by boss). Free core = MIT, Pro = Commercial License. Spec files, LICENSE, Cargo.toml, and source headers updated the same evening; see CHANGELOG 2026-12-05. |

## 2. Who wrote this spec

The spec was written on 2026-12-04 by a Phase 0 spec team coordinated by the main agent, working as AI agents. Roles (runtime agent IDs are recorded for traceability; no personal names are involved):

| Role | Agent ID | Delivered |
|---|---|---|
| Phase 0 coordinator | 66925ad4-b319-49f6-9b10-d48df3d72dcd | This spec set (coordination, verification, README, PROVENANCE) |
| Inventory agent | 2c95cafa-7dea-47b9-aaad-7b8585cd7592 | `inventory.md` (126-tool inventory) |
| Convert to PDF writer | f68cdd05-7b7b-46df-b276-faa99aed98c3 | `convert-to-pdf.md` (33 tools) |
| Organize & Manage writer | 0c59fcb2-16f6-4582-9134-ec4efe79fc34 | `organize-manage.md` (28 tools, incl. Auto-Rotate) |
| Edit & Annotate writer | 3be17606-457c-4682-be27-42da469f0aaa | `edit-annotate.md` (16 tools) |
| Convert from PDF writer | 5936111b-e36d-4648-ae0a-2483e8c2c1f4 | `convert-from-pdf.md` (15 tools) |
| Compress & Optimize writer | 77db4a32-0329-457b-9a40-94587187aa64 | `compress-optimize.md` (13 tools) |
| Sign & Security writer | 85c2dc3f-cebc-46fa-995f-75654402063b | `security.md` (10 tools) |
| View & Inspect writer | 2b282dd4-54fe-4ebd-898b-3c9b7878de00 | `view-inspect.md` (5 tools) |
| OCR / Extract / AI writer | 0596d26f-b5f8-4f4b-a117-d52d8ac2916a | `ocr-ai.md` (4 tools) |
| Other / Advanced writer | bf85dfbf-65f9-4a2c-b41a-034588289572 | `other-advanced.md` (2 tools) |
| UI spec writer | d2829963-0b66-478f-b616-6431cad5a421 | `ui-spec.md` (126-tool UI mapping) |
| Architecture spec writer | 7b440a8b-493a-4313-9380-1f09be57918d | `architecture-spec.md` |
| Test-vector compiler | bd58b3d1-5de9-4a2e-b10f-505698644efe | `test-vectors.md` (349 vectors) |

No member of the spec team wrote implementation code during Phase 0. No implementation team exists yet.

## 3. Sources used (and only these)

1. `~/workspace/pdf-all-in-one-rust/RESEARCH-OPTION-1-CLEANROOM.md` (2026-12-04, 434 lines, 49,412 B) — feature matrix, 126-tool inventory by category, clean-room methodology, license comparison, stack recommendation, effort estimate, Option 1 vs Option 2 table.
2. `~/workspace/pdf-all-in-one-rust/RESEARCH-UI-UX-TOP-PDF-APPS.md` (2026-12-04, 440 lines, 46,918 B) — how top PDF apps organize their tools; the information-architecture proposal.
3. `~/workspace/pdf-all-in-one-rust/RESEARCH-RUST-STACK.md` (2026-12-04, 271 lines, 38,716 B) — Rust crate, OCR, UI-framework, packaging, and testing research.
4. `~/workspace/cit-pdf-fork/TS-WORK-STATUS.md` — feature/idea-level parts ONLY: the Auto-Rotate design summary and its corrected rotation rule, and the pointer that a tool inventory exists. No identifier names, file paths, function names, or code were taken from it. (See §4 for what was NOT taken.)
5. Public tool-index web pages, fetched as text for black-box observation of tool names and one-line purposes (inventory agent, 2026-12-04): https://www.bentopdf.com/ (118 tool cards), https://www.bentopdf.com/docs/getting-started, https://www.ithub.directory/pdf-document-tools/bentopdf, https://www.ilovepdf.com/, https://www.sejda.com/, https://docs.stirlingpdf.com/Tools/. https://tools.pdf24.org/en/ was fetched but JS-rendered and contributed nothing. All one-line purposes in `inventory.md` are fresh paraphrases, never copied verbatim.
6. The boss's own orders and constraints as recorded in §1 (126 tools, local processing, lazy-downloaded engines, researched interface, MIT license — boss changed from Apache-2.0 on 2026-12-05).

## 4. What was NOT accessed (the wall)

- **No file under `~/workspace/cit-pdf-fork/` was opened by any spec writer except `TS-WORK-STATUS.md`** (see §3 item 4 for the limited use). In particular: no source code (TypeScript, HTML, or configuration), no locale/translation JSON files, no README text, no logo or icon files, no test files, and no git history of the reference repository.
- **No BentoPDF source** was opened by anyone on the spec team.
- **No implementation code** was written during Phase 0. No Cargo project was created; no repository was created.
- **No UI strings, help text, error messages, translations, icons, layouts, or branding** were copied from any existing application. Every user-visible word in this spec is freshly composed English. The 12-language translations do not exist yet and must be written fresh when i18n is implemented.
- **No tool behavior was invented.** Where the allowed inputs did not determine a behavior, the group specs record it as UNDETERMINED instead of guessing. The UNDETERMINED items are listed in each group file and summarized in `test-vectors.md` §GAPS.

## 5. How the wall was kept (method)

- **Spec-first, frozen inventory:** the 126-tool inventory (`inventory.md`) was written and verified first; all group writers worked from it, not from the reference application.
- **One home per tool; one source of truth per fact:** tool coverage is checked by spec ID (T-C2P/T-ORG/T-EDT/T-CFP/T-CMP/T-SEC/T-VEW/T-OCR/T-OTH). The UI mapping in `ui-spec.md` §2.7 places all 126 IDs exactly once; the architecture mapping in `architecture-spec.md` Appendix A maps all 126 tools to engines.
- **Fresh text only:** every description, option label, error case, and test vector in this spec is composed in new words. Generic functional tool names (e.g. "Merge PDF") are ideas, not copied expression.
- **Functional facts that crossed the wall** (permitted: ideas and facts, not expression): the list of which tools exist; what each tool does at a functional level; numeric/format facts from public standards (PDF structure, ISO 32000); the empirically proven Auto-Rotate rule (final `/Rotate` equals the dominant text angle θ — established by a real-PDF diagnostic in the stopped TS work and restated here as a functional rule, not as code).
- **Behavior verification only:** test vectors compare observable outputs (input description → expected observable output). No vector requires inspecting the reference application's source.
- **Separation to be enforced in Phase 1:** the implementation team must read ONLY this spec. It must not have the reference repository on its machines while implementing, must not paste reference source into AI sessions, and must not reuse locale files, README prose, logo art, or code from the reference. Spec changes during implementation go through the spec process (recorded in a change log), never by copying from the reference.
- **Provenance chain, stated honestly:** the research reports in §3 items 1–3 were themselves produced by a research team that observed the reference application (black-box runs and file counts) and read its public pages. The spec team did not repeat that observation of the source; it worked from the research reports and the public pages in §3 item 5. This record discloses that chain rather than hiding it.

## 6. Known weaknesses and residual risks (honest)

- **Single-team risk:** the spec writers and the future implementers are all AI agents coordinated by the same main agent. The minimum viable separation is what §5 describes: a frozen spec, no reference access during implementation, and this provenance record. It is weaker than two fully independent human teams and must be disclosed to the lawyer reviewing before commercial sale.
- **AI-assistant leakage risk:** an AI that has processed the research reports could reproduce phrasing from them. Mitigation applied: writers were instructed to compose fresh text and to list unknowns as UNDETERMINED; the coordinator spot-checked for copied strings (see §7). The same instruction must bind the implementation team.
- **Clean-room is a defense, not a certificate.** A court looks at process and result. If the finished application's user-visible text or code ends up substantially similar to the original's protected expression, the license claim weakens. Identical feature lists are fine (features are ideas); identical wording is not.
- **Version drift in the inventory:** the deployed reference site observed (v2.8.11, 118 tool cards) is newer than the cit-pdf v2.8.8 reference the research counted (126 tool pages). The 8-card gap is fully accounted for in `inventory.md` (6 compress target-size variants + View PDF + WASM Settings) with no UNACCOUNTED rows, but three placements are judgment calls recorded there as load-bearing (PDFs to ZIP; Fix Page Size; Page Numbers / Add Page Labels / Bates Numbering).
- **Trademark:** "PDF-All-in-One" is generic/descriptive; no single product owns the exact name, but no trademark search was performed. Do one before launch. (Superseded 2026-12-04 10:41 — see §1 timeline: the app was renamed to "PDF All in One 247" after a live Android app was found using the exact old name; the new name was checked by web search with no exact-name match, but a full clearance check before launch is still advised.)
- **Patent:** PDF itself is an open standard (ISO 32000); no known patent barrier for the core tools, but no patent search was performed.

## 7. Verification performed by the coordinator (2026-12-04)

- Inventory: 126 tool rows counted by grep; per-group counts 33/28/16/15/13/10/5/4/2; REPORT 105, PUBLIC-PAGE 21, UNACCOUNTED 0.
- Group specs: every tool ID from the inventory appears in its group file (convert-to-pdf 33, organize 28, edit-annotate 16, convert-from-pdf 15, compress 13, security 10, view-inspect 5, ocr-ai 4, other-advanced 2; cross-references to other groups' IDs are prose mentions, not duplicate coverage).
- UI mapping: all 126 IDs appear exactly once in `ui-spec.md` §2.7 (verified by set comparison against the inventory; an earlier count of 93 was a faulty regex that missed the `C2P` group code, corrected and re-verified at 126).
- Test vectors: 349 vectors consolidated across 126 tools; no tool has fewer than 2; the Auto-Rotate end-to-end vector is present (T-ORG-09, vector 3).
- Contamination spot-check: the only occurrences of `bentopdf`, `cit-pdf`, or `kestrel` in the spec files are referential (a sources line, a compliance statement, and a "like cit-pdf" mechanism reference in the architecture spec) — no copied UI strings, code, or translations were found.
- Headers: every spec file carries "PDF All in One 247 Functional Spec v1.0 — 2026-12-04 — MIT (spec text)" (renamed from "PDF-All-in-One" on 2026-12-04 ~10:43 per the boss's 10:41 rename decision; license changed from Apache-2.0 to MIT on 2026-12-05 17:01 per the boss's decision).

## 8. File inventory (this spec set)

| File | Lines | Bytes |
|---|---|---|
| `inventory.md` | 238 | 24,066 |
| `convert-to-pdf.md` | 872 | 75,957 |
| `organize-manage.md` | 1,810 | 81,827 |
| `edit-annotate.md` | 1,373 | 60,102 |
| `convert-from-pdf.md` | 626 | 44,870 |
| `compress-optimize.md` | 487 | 34,424 |
| `security.md` | 893 | 42,031 |
| `view-inspect.md` | 581 | 27,811 |
| `ocr-ai.md` | 431 | 19,763 |
| `other-advanced.md` | 389 | 19,884 |
| `ui-spec.md` | 1,381 | 71,944 |
| `architecture-spec.md` | 986 | 73,868 |
| `test-vectors.md` | 1,107 | 73,197 |
| `README.md` | 101 | 9,480 |
| `PROVENANCE.md` | 119 | 13,765 |
| **Total (spec files)** | **11,394** | **672,989** |

(Line/byte counts as measured by the coordinator on 2026-12-04 from the final files.)

## 9. What Phase 1 must do before writing code

1. Form the implementation team with the separation rules in §5; confirm in writing that no implementer has accessed the reference source.
2. Create the new repository containing only these spec files; add implementation code under MIT.
3. Run the Phase 0 verification spikes: Tesseract OSD on real rotated scans; lopdf AES encryption support; egui RTL behavior; PDFium binding; egui prototype (window + file picker + progress + thumbnail).
4. Run a file-hash audit before first release: no reference-application file hashes present in the new repository.
5. Set up the CI license audit (fail on any copyleft dependency) and the spec change log.
6. Get the lawyer review (license + this record) before commercial sale; get the boss's decisions on the open items in `README.md` (license confirmation, Office engine, money model, OS order, i18n scope, AI features, trademark check).
