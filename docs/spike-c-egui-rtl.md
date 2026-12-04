# Spike C — egui RTL (Arabic) verification

**Verdict: GO — with the conditions in §9.** Arabic renders correctly
shaped and the layout mirrors with bounded manual work; no framework
workaround or spec change is needed to ship RTL in v1. The gaps found
are concrete, small, and listed in §6–§8. The one structural limit is
that egui does **no paragraph-level bidi reordering** (§4.3) — mixed
Arabic/Latin strings render in logical order, which is readable but
not fully correct bidi; Phase 1 must decide whether that is acceptable
(see §9, condition 4).

Scope: architecture-spec §6.4 / U12, ui-spec §8 (esp. §8.3), arch §9.3
i18n screen tests. Prototype: spike E (egui 0.37.0 + eframe 0.37.0,
Home + Merge page, 1280x800). All Arabic/German strings in this spike
were composed fresh for testing; the app name stays Latin
"PDF All in One 247". Only Home + Merge are localised in the spike;
palette, category tool buttons, stub notices and the other tool pages
stay English (spike scaffolding, not a product decision).

## 1. Screenshots

| Screen | File | How produced |
|---|---|---|
| Home, Arabic | `docs/spike-c-home-ar.png` | kittest, headless (wgpu renderer) |
| Merge page, Arabic | `docs/spike-c-merge-ar.png` | kittest, headless (wgpu renderer) |
| Home, German | `docs/spike-c-home-de.png` | kittest, headless (wgpu renderer) |
| Home, Arabic (real window) | `spikes/spike-c-egui-rtl/xvfb-home-ar.png` | Xvfb + ffmpeg x11grab, `--lang ar` |
| Merge, Arabic (real window) | `spikes/spike-c-egui-rtl/xvfb-merge-ar.png` | Xvfb + ffmpeg x11grab, `--lang ar --tool merge` (zero files loaded, Run disabled) |

Arabic screenshots **can** be produced headless via kittest
(`Harness::render()` with the `wgpu` + `snapshot` features); Xvfb
was not needed for them. The Xvfb grabs exist only as a cross-check:
the real glow/software-GL window renders pixel-identically to the
kittest grabs (same mirroring, same shaping, no panic, no tofu).

## 2. Versions and environment

- egui 0.37.0, eframe 0.37.0, egui_kittest 0.37.0 (features
  `eframe` + `snapshot` + `wgpu`; `wgpu` is required for
  `Harness::render()`), epaint 0.37.0, harfrust 0.12.0 (MIT — the
  HarfBuzz port epaint shapes with), lopdf 0.47.0, pdfium-render 0.9.6.
- rustc/cargo 1.100.1 stable. `CARGO_BUILD_JOBS=1` throughout.
- Build times: incremental test-profile build + full `kittest_rtl`
  run ≈ 12–25 s; full workspace test run (`pdf-all-in-one-247` +
  `pdf-core`, 13 tests) ≈ 24 s incremental. First full build context
  from spike E: 13m09s. Debug binary build ≈ 8 s incremental.
- Final suite: **13/13 pass** — spike E 5 kittest + spike C 7
  (3 shaping probes + 4 UI tests) + 1 render smoke. No regressions.

## 3. Tests

`crates/app/tests/kittest_rtl.rs` (7 tests), run with
`CARGO_BUILD_JOBS=1 cargo test -p pdf-all-in-one-247 --test kittest_rtl -- --nocapture --test-threads=1`:

| Test | What it proves |
|---|---|
| `default_fonts_have_no_arabic_glyphs` | Default fonts lack Arabic glyphs; Tofu layout succeeds, Panic layout panics (caught, expected) |
| `arabic_word_is_shaped_with_naskh_font` | Shaping + RTL visual order with Noto Naskh Arabic |
| `mixed_arabic_latin_is_not_bidi_reordered` | No paragraph-level bidi reordering (logical order kept) |
| `default_fonts_cover_latin_cyrillic_vietnamese` | Default font covers de/es/fr/pt/ru; Vietnamese ệ (U+1EC7) missing |
| `arabic_home_renders_rtl` | Arabic Home: Merge card in right column, above-fold holds, screenshot saved |
| `arabic_merge_page_options_left_run_left` | Options panel left, Run button left, screenshot saved |
| `german_home_long_strings` | German overflow measured (180 px chips overflow), screenshot saved |

The kittest harness keeps its default `MissingGlyphPolicy::Panic`
deliberately: any Arabic glyph the installed fonts lack fails the
test loudly instead of rendering silent tofu. Production sets Tofu
(see §7).

## 4. Fonts and shaping — the gating question (U12)

### 4.1 Default font: no Arabic, tofu by default (not panic)

`FontDefinitions::default()` is Ubuntu-Light, Hack, NotoEmoji-Regular,
egui-icons — no Arabic. `has_glyph` is false for Arabic letters, true
for Latin. With the default policy a missing Arabic glyph renders as
a tofu box, it does **not** crash the app.

**Correction of spike E §6.2:** spike E reported "egui panics on a
missing glyph by default". That is wrong. `MissingGlyphPolicy`'s
default is **Tofu** (`epaint-0.37.0/src/text/fonts.rs`, `#[default]
Tofu`; egui `Context` docs: "The default is to draw a box"). The
panic spike E hit came from **egui_kittest's harness builder**, which
defaults to `MissingGlyphPolicy::Panic`
(`egui_kittest-0.37.0/src/builder.rs:50`; `with_missing_glyph_policy(Tofu)`
is opt-in). So in the shipped app a missing glyph is a tofu box, not
a crash — still a defect (unreadable text), just not a crash. The
font plan in §7 is built on the corrected fact.

### 4.2 Shaping: works, with a real Arabic font

epaint 0.37 shapes text with **harfrust 0.12.0** (HarfBuzz port, MIT).
`text_layout.rs: shape_text()` calls
`buffer.guess_segment_properties()`, so Arabic runs are shaped
(joined cursive forms) and glyphs come back in visual (right-to-left)
order. Verified empirically with Noto Naskh Arabic Regular
(`/usr/share/fonts/truetype/noto/NotoNaskhArabic-Regular.ttf`,
SIL Open Font License 1.1, Google Fonts):

- "دمج" (Merge): shaped width 21.50 vs 21.55 for the isolated
  letters summed — narrower, i.e. letters joined. (Small delta: د
  does not join leftward, so only م+ج join.)
- "محمد" (all four letters join): shaped 28.13 vs 28.39 isolated —
  narrower, and the first glyph on screen is د, the *last* logical
  character, i.e. correct RTL visual order.
- The screenshots confirm it by eye: every Arabic string on Home and
  Merge is connected cursive, correct reading order, no isolated
  forms, no tofu, in both the kittest grabs and the real Xvfb window.

**Shaping is NOT a NO-GO.** egui + a good Arabic font shapes Arabic
correctly. No custom shaping crate is needed.

### 4.3 Bidi: shaping yes, paragraph-level reordering no

`segment_into_runs` segments by font face, **not** by script; the
source comment says "would need script-aware splitting once RTL/bidi
support is added". There is no paragraph-level bidi reordering across
runs; runs are laid out in logical order. Verified: "دمج PDF 2"
lays out left-to-right as `['ج', 'م', 'د', 'م', 'ج', 'P', 'D', 'F', '2']`
— the Arabic run leftmost, the digit rightmost (logical order, **not**
correct bidi visual order). Within a single Arabic run the RTL order
holds (§4.2).

Practical effect in the UI: pure-Arabic labels are correct. Mixed
strings (file rows like `1. a.pdf — 98 KB — 3 صفحة`, result line
`merged.pdf — 293 KB`) render all parts visibly with no clipping,
but in logical order rather than Unicode-bidi order. Readable, but a
native reader will notice digit/word placement inside mixed rows is
not quite right. Phase 1 must decide: accept logical order for mixed
rows, or split mixed strings into separate LTR/RTL widgets (the
file row already keeps filename + size as one label — splitting it
into a Latin label + an Arabic label is a small, known fix), or add a
bidi crate for the few mixed strings. This is the one place where
ui-spec §8.3 / arch §6.4 ("numbers, file sizes, paths stay LTR inside
RTL text") is under-specified — see §8.

### 4.4 Continuation-glyph quirk (cursor hazard, display-safe)

`layout_shaped_run` / `emit_continuation_glyphs`
(`text_layout.rs:485-512, 286-293, 391-398`) assumes clusters arrive
in increasing byte order. harfrust returns RTL glyphs in decreasing
cluster order, so the end-of-run flush emits spurious zero-width
continuation glyphs: "دمج" (3 chars) yields **5 glyph slots** (3 shaped
+ 2 zero-width, advance 0.0, chars م and ج). This breaks egui's own
"one glyph slot per char" invariant. Invisible for display-only
labels (the screenshots are unaffected), but a cursor/selection
hazard for **editable** Arabic text (`TextEdit`): cursor positions
and selections can land on phantom slots. Phase 1 must audit any
Arabic text editing (search field, output filename) with a real
Arabic input test before shipping editable Arabic fields as done.

## 5. What the screenshots show

### 5.1 Arabic Home (`spike-c-home-ar.png`)

- Top bar mirrors: app name at the far **right**, search field
  right-aligned with the Arabic hint, language button (AR) +
  "الإعدادات" (Settings) at the far **left**.
- Drop zone centred; task chips row starts at the **right** (first
  chip, Merge, rightmost). Headings right-aligned
  ("الأكثر استخداماً", "الفئة حسب التصفح").
- Most Popular: Merge card in the **right** column
  (measured x 859..1272, width 413; columns 8..420 / 433..846 /
  859..1271 — three equal columns inside the viewport).
- Category tool buttons right-aligned; the open section's
  CollapsingHeader arrow sits on the **left** of its heading and
  collapsed sections show ▶ pointing **right** — the arrow is NOT
  mirrored (see §6).
- Above-the-fold (§4.9): **holds**. Search y 2..30, drop zone
  y 41..151, chips y 166..186, first Most Popular card y 225..309 —
  all above the 800 px fold.

### 5.2 Arabic Merge page (`spike-c-merge-ar.png`)

- **Options panel on the LEFT** (measured x 0..300), heading
  "الخيارات" right-aligned — the panel side is an explicit
  `Panel::left` in RTL / `Panel::right` in LTR, not automatic.
- **Run button bottom-LEFT** (measured x 308..401), Cancel
  bottom-right — exactly ui-spec §8.3. Header back link
  "الرئيسية إلى العودة >" at top-right with the mirrored `>` arrow.
- File rows: name rightmost, reorder/remove controls (∧ ∨ ×) to
  its left; "الملفات: 2" right-aligned; no clipping.
- Result panel: "جاهز ملفك — تم" and `merged.pdf — 293 KB`
  right-aligned; Open/Show/Save buttons right-aligned; the Latin
  filename + size keep LTR order inside the RTL line.
- **Checkbox not mirrored:** the blank-page checkbox square sits at
  the far **left** edge of the options panel while its label text is
  right-aligned — egui `Checkbox` always draws the box left of the
  label, even in RTL (see §6).
- **Notice not localised:** the line "Done — your file is ready
  below." renders in English, left-aligned, above the Arabic result
  heading — the Run-action notice string is not in the language
  table and the notice label has no RTL alignment (see §6).
- Output filename field `merged.pdf`: Latin text, left-aligned —
  correct for Latin content, but the field has no explicit alignment
  (only the search field got `TextEdit::align`).

### 5.3 German Home (`spike-c-home-de.png`) — two real defects

1. **Task chips overflow 180 px.** The chips row is x 8..1460
   against a 1280 viewport; the last chip is clipped mid-word
   ("PDF-Da…"). The row is a plain horizontal row with no wrap and
   no scroll. This is a layout bug, not an egui limit — Phase 1
   needs a wrapping row (`horizontal_wrapped`) or a horizontal
   scroll for the chips.
2. **Most Popular cards overflow the viewport.** Cards measure
   **677 px wide** (runs 8..684, 697..1202 at y=280); the third
   column is clipped at the viewport edge. Root cause, verified in
   source: `egui::Grid` defaults to `wrap_text(false)`, so
   `Ui::wrap_mode()` returns `TextWrapMode::Extend` inside grid
   cells (`ui.rs:615-623`) — button text does not wrap, the card
   widens to its longest unwrapped line (the German one-liner,
   ≈ 677 px), and the grid total reaches ≈ 2055 px. The card width
   fed to `add_sized` was 476 px (available width 1452 px, itself
   inflated by the overflowing chips row widening the ScrollArea
   content) — the unwrapped text wins over `add_sized`. Fix:
   `Grid::new(...).wrap_text(true)` (or `.wrap()` on the card
   buttons) so cards stay at the computed column width.
- Above-the-fold, vertical: **holds** (first card y 225..309, same
  as Arabic). Horizontal fit does **not** hold — the third column
  is clipped — so the German screen fails the spirit of §4.9 even
  though nothing is below the fold.

## 6. Automatic vs manual

| Behaviour | egui 0.37.0 does it | What Phase 1 must do |
|---|---|---|
| Arabic shaping (joining, RTL order within a run) | **Yes** — harfrust (see §4.2) | Ship an Arabic font (§7) |
| Horizontal rows flip under an RTL context | **Yes** — `Layout::prefer_right_to_left()` (`layout.rs:316`); `Ui::horizontal()` flips to right-to-left automatically (`ui.rs:2506`); `CollapsingHeader` header row flips too | Wrap rows in the RTL context (`rtl_row` / `rtl_context`, `app.rs:232-251`) |
| Headings / labels right-aligned | No | `section_heading` / `aligned_label` with `Layout::top_down(Align::Max)` (`app.rs:204-221`) |
| TextEdit alignment | No (defaults left) | `TextEdit::align(Align2::RIGHT_CENTER)` in RTL (search field done; output filename field still to do) |
| Options panel side | No | Explicit `Panel::left` in RTL / `Panel::right` in LTR (`app.rs:1023-1025`) + record rect/side in measurements |
| Action-bar button sides (Run left, Cancel right in RTL) | No | Two explicit branches (`app.rs`, action bar) |
| Most Popular grid order | **No — and Grid cannot be in an RTL context at all** | Reverse the card order per row in RTL (`app.rs:912-915`); see note below |
| Card width | No (see §5.3 defect 2) | Compute width once outside the Grid (`app.rs:926`); add `Grid::wrap_text(true)` in Phase 1 |
| Chips row overflow | No | Wrapping row or horizontal scroll (Phase 1) |
| Checkbox box position | **No** — box always left of label | Custom checkbox widget, or accept box-left (Phase 1 decision; visible in both Arabic screenshots) |
| CollapsingHeader disclosure arrow | **No** — arrow stays left, ▶ points right when collapsed | Custom header, or accept LTR arrow (Phase 1 decision) |
| Bidi reordering of mixed strings | **No** (§4.3) | Accept logical order, or split mixed rows into LTR/RTL labels, or add a bidi crate (Phase 1 decision) |
| Numbers / sizes / paths stay LTR | Partly — LTR runs stay LTR, but their *position* follows logical order, not bidi order (§4.3) | Per-string review in Phase 1; file rows are the main case |
| Missing-glyph handling | **Yes** — default policy is Tofu, not Panic (§4.1) | Set Tofu explicitly in production + ship fonts that cover the 12 languages (§7) |
| Language switch | No | Full switcher by native names (§8.1) is Phase 1; the spike uses a cycle button (EN→AR→DE) as scaffolding |

**Grid RTL note (found empirically, root-caused in source):**
`GridLayout::new` (`grid.rs:104-110`) says `// TODO(emilk): respect
current layout` and `debug_assert!(initial_available.min.x.is_finite(),
"Grid not yet available for right-to-left layouts")` — a Grid inside
an RTL context panics on a NaN width. The spike hit this ("Negative
desired size: [NaN 84.0]") when the whole Home content was wrapped in
an RTL context, and fixed it by keeping the Grid in an LTR context
and reversing the card order instead. A second Grid trap: computing a
card width from `ui.available_width()` **inside** a grid cell returns
the previous frame's column width and feeds a feedback loop (Arabic
Merge card stuck at x 525..819, width 294, stable across frames);
computing it once outside the Grid fixed it (x 859..1272, width 413).

**Borrow-pattern note (for Phase 1 authors):** `rtl_row` / `rtl_context`
do not hand `&mut self` to their callback, so any action inside a
row must be recorded in a local and applied after the row (the
`move_up`-style pattern, used in the header, file rows and result
rows). A closure that captures `self` twice does not compile
(E0500/E0501).

## 7. Font plan

All fonts below are SIL Open Font License 1.1 (free to bundle,
including commercially), except egui's built-in defaults.

| Languages | Font | Source / licence | Status |
|---|---|---|---|
| en, de, es, fr, pt, ru | Ubuntu-Light (egui default, Proportional family, first) | Bundled with egui | Verified: `has_glyph` true for ß ä ñ é ã ж Я |
| ar | **Noto Naskh Arabic Regular** (this spike) | `/usr/share/fonts/truetype/noto/NotoNaskhArabic-Regular.ttf`, Google Fonts, OFL 1.1 | **Verified**: shaping + coverage (§4.2). Noto Sans Arabic is the sans alternative in the same directory if the UI wants a sans look — it was not tested; Naskh is the tested choice |
| vi | **Noto Sans** (extra face) | Google Fonts, OFL 1.1 | **Gap found**: Ubuntu-Light lacks precomposed Vietnamese vowels with stacked diacritics (ệ U+1EC7 false; Đ U+0110 and ơ U+01A1 true). Vietnamese needs the extra face — do not assume the default font covers it |
| zh-CN, ja, ko | Noto Sans CJK SC / JP / KR | `NotoSansCJK-*.ttc`, OFL 1.1 (present on this VM) | Present on system; **load + `has_glyph` probe still to do in Phase 1** (`.ttc` collections need a load check) |
| hi | Noto Sans Devanagari | OFL 1.1 (present on this VM) | Present on system; load + `has_glyph` probe still to do in Phase 1 |

**How fonts are installed (spike code, `crates/app/src/i18n.rs:470-530`,
`crates/app/src/main.rs:95-96`):** the Arabic face is appended to
the **end** of the Proportional family after Ubuntu-Light, so Latin
text keeps Ubuntu-Light and Arabic falls through to Naskh; the
Monospace family is untouched. Production must install the full set
above the same way (append, never replace the first face), and must
set `MissingGlyphPolicy::Tofu` explicitly in the eframe creation
closure (as `main.rs` already does) so the app **never panics** on a
missing glyph — the worst case is a visible tofu box, which the
kittest suite is designed to catch (harness keeps Panic, §3).
Ship a font-coverage test per language (the `has_glyph` probes in
`kittest_rtl.rs` are the template) so a missing glyph fails CI
instead of reaching a user.

**Font file sizes (for the installer budget):** Noto Naskh Arabic
Regular ≈ 200 KB class; Noto Sans CJK `.ttc` files are large
(several MB per weight — consider shipping only the needed weights,
or the per-language lazy-download pattern the spec already uses for
Tesseract data, arch §6.4/E8). Exact sizes are a Phase 1 packaging
measurement, not measured in this spike.

## 8. Spec issues found (wrong / unclear / UNDETERMINED)

1. **Spike E §6.2 is wrong** — see §4.1. MissingGlyphPolicy default
   is Tofu, not Panic; the panic came from the kittest harness
   default. (Docs fix, not a spec fix.)
2. **ui-spec §8.3, "primary button bottom-left" in RTL** — verified
   achievable, but only with an explicit branch; egui does not mirror
   button placement automatically. The spec states the outcome, not
   the mechanism — fine as written, but Phase 1 should not expect
   the framework to do it.
3. **ui-spec §8.3 does not mention checkboxes or disclosure arrows.**
   egui cannot mirror either (Checkbox box always left; CollapsingHeader
   arrow always left and ▶ always points right). The spec should say
   whether box-left checkboxes and LTR arrows are acceptable in
   Arabic, or require custom widgets. Currently UNDETERMINED in the
   spec.
4. **arch §6.4 / ui-spec §8.3, "numbers, file sizes, paths stay LTR
   inside RTL text"** — under-specified for mixed strings. egui has
   no bidi (§4.3), so "stay LTR" is true at the run level but the
   *position* of the LTR run follows logical order, not Unicode-bidi
   order. The spec needs a per-string rule (or an explicit acceptance
   of logical order) for file rows, result lines and notices that mix
   Arabic with filenames/sizes/digits.
5. **§4.9 above-the-fold** — holds vertically in Arabic and German,
   but the German screen breaks horizontal fit (third Most Popular
   column clipped, §5.3). The spec states no horizontal-fit rule for
   long strings; recommend adding one ("no horizontal overflow at
   1280x800 in any supported language") and a wrapping/scrolling rule
   for chip rows.
6. **Grid + RTL is absent from the spec.** egui's Grid has no RTL
   mode and panics in an RTL context (§6 note). Any grid in the app
   needs the order-reversal treatment. Worth one line in arch §6.4.
7. **Editable Arabic text is absent from the spec.** The
   continuation-glyph quirk (§4.4) makes `TextEdit` cursor/selection
   in Arabic a Phase 1 audit item; the spec's RTL section only covers
   display text.
8. **U12 itself** — can now be resolved: see §9. The spike's scope
   limits (only Home + Merge localised; cycle-button switcher instead
   of the §8.1 native-name switcher; notices in English) are
   scaffolding, not spec findings.

## 9. Verdict and conditions

**GO for egui RTL as specified (U12 resolved: GO).** Arabic shapes
correctly with Noto Naskh Arabic, the layout mirrors with the manual
work in §6, the app never panics on a missing glyph (Tofu + font
plan), and Arabic screenshots are producible headless via kittest.
No custom shaping crate and no framework workaround is needed.

Conditions for Phase 1 (all bounded, none architectural):

1. Ship the font set in §7 (Naskh for Arabic; Noto Sans for
   Vietnamese; CJK + Devanagari with load/`has_glyph` probes);
   set `MissingGlyphPolicy::Tofu` explicitly; keep the
   Panic-policy kittest tests as the CI gate.
2. Do the §6 manual work as written: RTL context wrappers,
   right-aligned headings/labels, explicit panel and action-bar
   sides, grid order reversal + width computed outside the Grid.
3. Fix the two German defects before calling long-string layout
   done: wrap/scroll the chips row, and set `Grid::wrap_text(true)`
   (or `.wrap()` on card buttons) so Most Popular cards stay at the
   computed column width.
4. Decide the three UNDETERMINED items from §8 (checkbox/arrow
   mirroring, mixed-string bidi, editable-Arabic cursor audit) and
   record the decision in the spec — the recommended defaults are:
   accept box-left checkboxes and LTR arrows for v1 (visible but
   minor), split mixed file rows into separate LTR/RTL labels
   instead of adding a bidi crate, and audit `TextEdit` in Arabic
   before shipping editable Arabic fields.
5. Localise the Run-action notices and the output-filename field
   alignment (§5.2), and build the §8.1 native-name language
   switcher (the spike's cycle button is scaffolding).

No alternative is needed. For the record, had shaping failed, the
fallback would have been a custom shaping crate (e.g. driving
harfrust directly for text layout, or `rustybuzz`/`harfbuzz` bindings)
at an estimated several days of layout work plus a TextEdit cursor
rewrite — that fallback is **not** required: egui already ships the
shaping (harfrust) and it works.

## 10. Code changed (spike C)

- `crates/app/src/i18n.rs` (new) — `Language` (EN/AR/DE),
  fresh AR/DE string tables, Arabic font path + `install_spike_fonts`.
- `crates/app/src/app.rs` — `language` state + cycle switcher,
  `rtl_context` / `rtl_row` (lines 232-251),
  `section_heading` / `aligned_label` (204-221), grid order
  reversal + hoisted card width (912-926), options panel side
  (1023-1025), action-bar branches, RTL file/header/result rows.
- `crates/app/src/main.rs` — `--lang ar|de|en` flag, font install,
  explicit `MissingGlyphPolicy::Tofu` (line 95).
- `crates/app/Cargo.toml` — dev-deps `egui` + `image`;
  `egui_kittest` features extended with `wgpu` + `snapshot`.
- `crates/app/tests/kittest_rtl.rs` (new) — 7 tests (§3).
- `spikes/spike-c-egui-rtl/README.md` — Xvfb grab notes.

No spec files and nothing under `~/workspace/pdf-all-in-one-rust/`
were touched. Clean-room rule honoured: only the spec files at the
repo root, public library docs and crates.io sources were read; no
existing app's locale files, strings or code were reused.
