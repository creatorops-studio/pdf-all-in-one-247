# Phase 1 Plan — PDF All in One 247

**Coordinator:** Phase 1 implementation coordinator (this agent).
**Spec:** the spec files at the repo root, v1.0 (15 files, 11,394 lines, 126 tools, 349 test vectors).
**License:** MIT (changed from Apache-2.0 on 2026-12-05 by boss decision). **App ID:** `com.senguyen.pdfallinone247` (to confirm
in the packaging spike). **Target:** Windows first, then macOS/Linux.
**v1 language:** English only. **AI:** out of v1. **Money:** open-core —
free core + paid Pro, one-time purchase; **price is decided by the boss
later — the team never sets a price.**
**GitHub:** no auth yet — work locally, do NOT push until auth exists.

## 0. Boss decisions already locked (README.md — spec — § Decisions, 2026-12-04 10:41)

1. MIT (changed from Apache-2.0 on 2026-12-05 by boss decision). 2. Office = lazy LibreOffice headless (no cloud).
3. Open-core, price TBD by boss. 4. Windows first. 5. English first.
6. AI out of v1. 7. Name "PDF All in One 247" (web search: no exact-name
match; full trademark clearance still required before launch).

## 1. Team (subagents, all work from the spec files at the repo root ONLY)

| Agent | Scope | Input spec | Output |
|---|---|---|---|
| **Spike A — OSD** | Tesseract OSD on real rotated scans; confidence-threshold tuning (U16); Auto-Rotate end-to-end verification (T-ORG-09 rule 14) | `organize-manage.md` T-ORG-09, `architecture-spec.md` §2.7/§3.2/§10 U16 | `docs/spike-a-osd.md` + fixture scans + verdict |
| **Spike B — lopdf** | lopdf AES encryption support (U17); merge/split/rotate round-trip proof; hostile-input behaviour | `security.md` T-SEC-01/02, `architecture-spec.md` §3.1/§9.2 | `docs/spike-b-lopdf.md` + verdict |
| **Spike C — egui RTL** | egui Arabic RTL: home + one tool screen, alignment/mirroring/text shaping (U12) | `ui-spec.md` §8, `architecture-spec.md` §6.4/§10 U12 | `docs/spike-c-egui-rtl.md` + screenshots + verdict |
| **Spike D — PDFium** | pdfium-render binding: render thumbnails, text with positions, form fill; binary size (U2); serialised gateway | `architecture-spec.md` §3.3/§3.5/§10 U2 | `docs/spike-d-pdfium.md` + verdict |
| **Spike E — egui prototype** | egui app: window + native file picker (rfd) + progress + thumbnail; job thread + cancel; kittest smoke | `ui-spec.md` §4–§5, `architecture-spec.md` §2.1/§9.3 | working prototype in `crates/app/` + `docs/spike-e-egui-proto.md` |
| **Core (after spikes)** | `pdf-core` implementation: document model, page ops, text/image extraction, creation, encryption | `architecture-spec.md` §2.3, group specs | `crates/pdf-core/` + tests |
| **UI (after spikes)** | Home, Ctrl+K palette, tool pages, recents/favourites, onboarding, Engine Settings | `ui-spec.md`, `architecture-spec.md` §4/§6/§7 | `crates/app/` + kittest tests |
| **Packaging (later)** | Velopack Windows installer, PDFium binary check, signing prep, update feed | `architecture-spec.md` §8/§10 U2/U3 | `docs/packaging.md` |

**Clean-room rule for every agent (binding):** read ONLY the spec files at the repo root + crates.io
docs + public library docs. NEVER open `~/workspace/cit-pdf-fork/` (any
file), never read the old TS/Rust team handovers, never reuse locale files,
UI strings, README prose, logo art, or code from any existing app. Every
user-visible string is written fresh in English. Where the spec says
UNDETERMINED, do NOT fill it in from memory of the reference app — report
it to the coordinator for a spike measurement or a boss decision.

**Environment constraint (this VM):** 4 CPU, ~7.7 GB RAM, ~730 MB free at
plan time. Builds must use `CARGO_BUILD_JOBS=2` (1 for egui crates). Spike
agents build ONE heavy crate at a time; do not run two `cargo build`
processes in parallel.

## 2. Spike order (Phase 0 verification — BEFORE the stack is committed)

| # | Spike | Why first | Blocks |
|---|---|---|---|
| A | Tesseract OSD on real rotated scans | Auto-Rotate is the differentiator; OSD was never runtime-verified (T-ORG-09 rule 14); sets the confidence threshold (U16) | Auto-Rotate mode of T-ORG-09; OCR tool |
| B | lopdf AES + round-trips | Protect/Unlock is an MVP tool; AES support is assumed, not verified (U17) | T-SEC-01/02 (MVP); all lopdf-based tools |
| D | PDFium binding | Viewer/thumbnails/text positions all depend on it; binary size unverified (U2) | Viewer, thumbnails, PDF→Images, form fill |
| E | egui prototype | Proves the UI shell pattern (async jobs, progress, cancel) before tool screens are built | All UI work |
| C | egui RTL | Arabic is a v1 language (spec §6.4); egui RTL is unverified (U12) | i18n RTL; can run in parallel with E (same egui app) |

**Verdict rule:** each spike ends GO or NO-GO with measured evidence
(numbers, logs, files). A NO-GO must propose a concrete alternative from
the spec's own fallback list (e.g. U9 binding choice, ocrs fallback,
hayro reserve) — never a silent stack change. A stack change that the
spec does not already allow is reported to the main agent for a boss
decision.

**Also resolved inside spikes (spec §10):** U3 (Tesseract binary +
tessdata sizes), U5 (ebook engine), U6 (HEIC decode), U7 (SVG path),
U8 (pdf-extract version), U9 (Tesseract binding). U1 (Office engine
choice) is RESOLVED by the boss: lazy LibreOffice headless — the
packaging spike measures its exact download size and license.

## 3. MVP build order (after all spikes are GO)

Per README.md (spec) + architecture-spec.md Appendix B — the MVP is the
10-tool list, NOT the summed per-group "Phase 1" labels:

1. App shell + tool registry + job runner + output naming (ui-spec.md §3.7, §5).
2. `pdf-core`: document model + merge/split/rotate (lossless `/Rotate`).
3. **Merge PDF** (T-ORG-01) → **Split PDF** (T-ORG-02) → **Rotate PDF +
   Auto-Rotate** (T-ORG-09) → **Organize Pages** (T-ORG-03/04).
4. **Compress PDF** (T-CMP-01 + 6 target-size variants as one implementation).
5. **Images → PDF** (T-C2P-11 family) → **PDF → Images** (T-CFP-01–06).
6. **PDF → Text** (T-CFP-12) → **OCR PDF** (T-OCR-01, lazy Tesseract).
7. **Protect / Unlock** (T-SEC-01/02).
8. Fixture corpus + round-trip/golden tests + kittest per tool screen
   (architecture-spec.md §9). License audit (`cargo deny`) in CI from day 1.
9. Windows installer via Velopack (signing prep; certificate lives in CI
   secrets, never in the repo).

**Deferred, never promised in v1:** true in-place text editing (T-EDT-02),
digital-signature creation (T-SEC-08), Repair (T-CMP-13), Linearize
(T-CMP-09) — all Phase 3. PDF→Word/Excel + Office→PDF ship only under the
lazy LibreOffice engine. AI features are out of v1.

## 4. Milestones & reporting

- **M0 (now):** repo skeleton + plan + CHANGELOG — DONE.
- **M1:** spike A verdict (OSD). **M2:** spike B verdict (lopdf AES).
  **M3:** spike D verdict (PDFium). **M4:** spike E verdict (egui proto).
  **M5:** spike C verdict (egui RTL). **M6:** stack committed (spike
  decisions recorded in `docs/` + CHANGELOG.md if any spec item resolved).
- **M7:** shell + registry + job runner running. **M8:** Merge/Split/Rotate
  (incl. Auto-Rotate) passing test vectors. **M9:** all 10 MVP tools
  passing test vectors. **M10:** Windows installer smoke test on a real
  Windows machine (Velopack pack + install + one merge job end-to-end).
- The coordinator reports every milestone to the main agent (plan + first
  spike result first, then one report per spike verdict and per milestone).

## 5. Spec change log discipline

- `CHANGELOG.md` is the ONLY place spec changes are recorded. Spec
  files are never edited directly except to fix a proven error, and then
  only with a CHANGELOG entry (date, file, section, reason, decided by).
- UNDETERMINED items are resolved by spike measurement, spec-team
  black-box decision, or boss decision — the source is named in the log.
- Conflicts between a group file and `ui-spec.md` on chrome/navigation:
  `ui-spec.md` wins; the conflict is logged.

## 6. Open items for the boss (via main agent — NOT decided by the team)

- Full trademark clearance for "PDF All in One 247" before launch
  (web search only so far).
- Pro price (open-core) — decided by the boss later.
- Lawyer review of the license + PROVENANCE.md before commercial sale.
- GitHub auth for `senguyen/pdf-all-in-one-247` (push blocked until then).
