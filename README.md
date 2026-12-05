# PDF All in One 247 — Functional Spec, v1.0

**Date:** 2026-12-04
**Status:** Phase 0 complete — specification only. No implementation code exists; no repository has been created.
**License (spec text and implementation license):** MIT. The boss chose Option 1 (clean-room, own license) on 2026-12-04 ~09:26 and CONFIRMED Apache-2.0 on 2026-12-04 10:41, then changed the license to MIT on 2026-12-05 17:01 (see § Decisions below and CHANGELOG). **Pro edition (paid, one-time purchase, price TBD by boss): Commercial License — closed source, commercial terms to be drafted when Pro is built. Free core = MIT, Pro = Commercial License.**
**Clean-room statement:** this spec was written without access to the reference application's source code. Only functional knowledge was used: what each tool does, its inputs and outputs, its options and defaults, and its observable behavior. All wording in these files is freshly composed. No source code, UI strings, translations, icons, or layouts were copied from any existing application. The full provenance record is in `PROVENANCE.md` — read it before using this spec to implement anything.

## What this spec is

A complete functional specification for a brand-new Rust PDF desktop application, **PDF All in One 247**: 126 tools, a researched native user interface, local on-device processing, and heavy engines downloaded on first use. It is the input to Phase 1 (implementation). An implementer who has read only this spec — and never the reference application's source — must be able to build the application from it.

## File index

| File | Contents |
|---|---|
| `inventory.md` | The verified 126-tool inventory: every tool, its fresh spec ID, one-line purpose, group, and verification status (REPORT / PUBLIC-PAGE). The single source of truth for tool coverage. |
| `convert-to-pdf.md` | Tools T-C2P-01..33 — 33 tools that build a PDF from another format. |
| `organize-manage.md` | Tools T-ORG-01..28 — 28 page-organization tools, including Rotate PDF with 1-Click Auto-Rotate. |
| `edit-annotate.md` | Tools T-EDT-01..16 — 16 editing and annotation tools. |
| `convert-from-pdf.md` | Tools T-CFP-01..15 — 15 tools that export a PDF to another format. |
| `compress-optimize.md` | Tools T-CMP-01..13 — 13 compression and optimization tools (the six target-size variants are one implementation with a target-size parameter). |
| `security.md` | Tools T-SEC-01..10 — 10 signing and security tools. |
| `view-inspect.md` | Tools T-VEW-01..05 — the viewer, comparison, metadata, and page measurement. |
| `ocr-ai.md` | Tools T-OCR-01..04 — OCR, image/table extraction, AI preparation. |
| `other-advanced.md` | Tools T-OTH-01..02 — Workflow Builder and Engine Settings. |
| `ui-spec.md` | The complete UI specification: 6 categories + All tools, the Ctrl+K command palette, home layout, the standard per-tool page pattern, recents/favourites, onboarding, i18n and RTL. Includes the mapping of all 126 tools to exactly one UI category. |
| `architecture-spec.md` | Layers, component choices (lopdf, pdfium-render, printpdf/krilla, Tesseract, egui/eframe, Velopack), local processing, the lazy-download mechanism for heavy engines, data and privacy rules, updates, and testing. Includes the 126-tool → engine mapping and the phase map. |
| `test-vectors.md` | Every black-box test vector from the nine group specs, consolidated per tool with source references, plus a gaps list. |
| `PROVENANCE.md` | The clean-room record: who wrote the spec, which sources were used, what was NOT accessed, dates, and the residual risks. |
| `README.md` | This file. |

## How to read it

- **Implementers:** start with `ui-spec.md` and `architecture-spec.md`, then read the group file(s) for the tools you are building. Every tool section gives purpose, inputs, outputs, options and defaults, numbered behavior rules, edge/error cases, and black-box test vectors. The test vectors in `test-vectors.md` are the acceptance criteria.
- **Testers:** start with `test-vectors.md`. Each vector states an input description and the expected observable output.
- **Reviewers:** start with `inventory.md` (coverage) and `PROVENANCE.md` (clean-room integrity), then the phase map in `architecture-spec.md` Appendix B.

## Coverage — 126 tools

| Group | Tools |
|---|---|
| Convert to PDF | 33 |
| Organize & Manage | 28 |
| Edit & Annotate | 16 |
| Convert from PDF | 15 |
| Compress & Optimize | 13 |
| Sign & Security | 10 |
| View & Inspect | 5 |
| OCR / Extract / AI | 4 |
| Other / Advanced | 2 |
| **Total** | **126** |

## Phases — read this before planning

The authoritative MVP is the 10-tool list from the research report §8.1: Merge PDF, Split PDF, Compress PDF, Rotate PDF + 1-Click Auto-Rotate, Organize Pages, Images → PDF, PDF → Images, PDF → Text, OCR PDF, Protect / Unlock. Phase 2 adds ~10 tools and Phase 3 the hard tools (see `architecture-spec.md` Appendix B).

**Warning:** the per-group "Phase 1" labels in the group files sum to more than 10, because tool families share implementations (the six compress target-size variants are one implementation; Multi Tool overlaps Organize Pages; the image-conversion family shares one path). Do NOT plan from the summed labels. Plan from the MVP-10 list; the group labels mark which implementation a tool belongs to, not ten separate MVP slots.

## Deliberately deferred or undecided

These are specified as deferred or open, not promised. Do not advertise them as available before the stated condition is met.

- **True in-place text editing with reflow** (T-EDT-02) — deferred; no good Rust path exists.
- **Create PDF Form** (T-EDT-08) — Phase 3.
- **Digital-signature creation** (T-SEC-08) — deferred; no good Rust path; never hand-roll cryptography.
- **Repair PDF** (T-CMP-13) — deferred; no Rust qpdf binding.
- **PDF → Word / Excel** (T-CFP-07/08) and **Office → PDF** (T-C2P-01..03) — Phase 3, pending the boss's decision on the Office-conversion approach (bundle a lazy LibreOffice headless engine, defer, or use a cloud service — the cloud option breaks the offline/privacy story).
- **AI features** (chat/summarize/translate) — out of MVP scope; 7 of 9 top apps have them, but they need a model/API.
- **Timestamp (RFC 3161)** (T-SEC-10) — the ONE exception to offline-local: it requires a network timestamp authority. When offline it is unavailable, never faked.

## Rules that apply everywhere

- **Local processing:** files never leave the user's machine. All bundled and downloaded engines work offline once present.
- **Lazy engines:** heavy engines download on first use to the user's local data directory, are checksum-verified before first use, cached, and work offline afterwards. See `architecture-spec.md` §4 and `other-advanced.md` (Engine Settings).
- **Auto-Rotate (corrected rule):** the needed final `/Rotate` value EQUALS the dominant text angle θ (0→0, 90→90, 180→180, 270→270). The (360−θ) mapping is wrong for 90°/270° and must never be used. Full rules in `organize-manage.md` (T-ORG-09).
- **Passwords:** never stored, never logged, never displayed. See `security.md`.
- **i18n:** English default; 12 languages (en, vi, zh-CN, es, hi, ar with RTL, pt, fr, de, ja, ko, ru). All user-visible text is written fresh; translations must be done fresh, never copied from any existing locale files.
- **No copied expression:** if a behavior in a group file is marked UNDETERMINED, it is genuinely unknown from the allowed inputs. Do not fill it in by looking at the reference application. Resolve it by a spec-team black-box decision or a boss decision, and record the resolution.

## Reconciliation note (cross-references)

The nine group specs were written while `ui-spec.md` was still in progress, so they reference the per-tool page pattern from the research report §3.2. `ui-spec.md` implements that pattern as the standard. **Treat `ui-spec.md` as authoritative for all page chrome, search, home screen, and navigation.** If any group file disagrees with `ui-spec.md` on chrome or navigation, `ui-spec.md` wins; the tool-specific behavior in the group file still stands. Record any such conflict found during Phase 1 in the spec's change log (to be created by the implementation team).

## Decisions (boss, 2026-12-04 10:41 — all 7 open items resolved as recommended)

(From the research report §8.4 and the spec's UNDETERMINED lists. Decided by the boss in the main chat, 10:41.)

1. **License: MIT** (changed from Apache-2.0 on 2026-12-05 17:01 by boss decision; Apache-2.0 was the research recommendation confirmed on 2026-12-04 10:41).
2. **Office conversion: bundle a lazy LibreOffice headless engine** (downloaded on first use, like the reference app; no cloud service — the cloud option would break the offline/privacy story). PDF → Word/Excel and Office → PDF move from Phase 3/deferred into the implementation plan under this approach.
3. **Money model: open-core — free core + paid Pro (one-time purchase).** The Pro price is decided by the boss later; do not set a price in the spec or the implementation without his order.
4. **Target OS order: Windows first, then macOS/Linux.**
5. **i18n scope for v1: English first.** The other 11 languages come after v1 (fresh translations are a real cost; never copy locale files from any existing application).
6. **AI features: explicitly out of v1; in scope later.**
7. **Trademark / name: RENAMED to "PDF All in One 247", slug `pdf-all-in-one-247`.** The old name "PDF-All-in-One" was dropped because a live Android app, "PDF All In One 60 Tools" (iNetwork Tech, on Google Play since May 2026), uses the exact old name for the same kind of product. A web search on 2026-12-04 found NO exact-name match for "PDF All in One 247" (nearest hit: "PDF Tools 24x7", a different name). This is a search, not a formal trademark clearance — do a full clearance check before launch.

The spec files were updated to the new name on 2026-12-04 ~10:43 (headers, titles, product-name mentions, data directory). Historical mentions in `PROVENANCE.md` (the 09:10 rename to the old name, workspace paths) were deliberately left unchanged.

## What Phase 1 needs next

1. An implementation team **separate from the spec team**, working from this spec only, with no access to the reference application's source (see `PROVENANCE.md` §5).
2. A new repository containing **only** these spec files to start; implementation code is added under the same MIT license.
3. Phase 0 verification spikes before committing to the stack: Tesseract OSD on real rotated scans; lopdf AES encryption support; egui RTL behavior; PDFium binding; egui prototype (window + file picker + progress + thumbnail).
4. A spec change log (new file) for any correction found during implementation — changes go through the spec process, never by copying from the reference application.
