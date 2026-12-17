// Copyright (c) 2026 CreatorOps Studio
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in all
// copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.

//! UI shell — Home, command palette, and per-tool pages
//! (spec/ui-spec.md §3–§5, spec/architecture-spec.md §2.1).
//!
//! Layer 1 only: this module holds presentation state (which screen is
//! open, what the user typed, which files are listed, which options are
//! selected, progress reported from below). It holds no PDF bytes and
//! never calls an engine adapter directly (§2.6): PDF work goes through
//! `pdf-core` (`render_page_rgba`, `page_count`), and jobs run on worker
//! threads via `crate::job`.
//!
//! Prototype scope (spike E): one real tool page pattern shared by all
//! tools, a real async job runner (M7: Merge only — other tools report
//! themselves as not built yet), a real rfd file picker, a real PDFium
//! thumbnail for the first PDF, and a working command palette. All
//! display wording is freshly composed for this application.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::Arc;
use std::thread;

use egui::text::{LayoutJob, TextFormat};

use crate::dialogs;
use crate::i18n::{self, Language};
use crate::job::{self, JobHandle, JobMsg, JobRequest};
use crate::registry::{
    self, CATEGORIES, MOST_POPULAR, TOOLS, empty_query_groups_in, search_tools_grouped_in,
    tool_by_id,
};
use crate::storage;

/// One file listed on a tool page (ui-spec §5.2).
#[derive(Debug, Clone)]
pub struct InputFile {
    pub name: String,
    pub path: PathBuf,
    pub size_bytes: u64,
    /// Page count, filled in asynchronously through `pdf-core` once the
    /// rendering adapter has read the file. `None` while unknown.
    pub pages: Option<u32>,
}

/// Result of a successful run, shown in the result panel (§5.5).
/// The path is the real output file on disk; `pages` is the output
/// page count where the tool produces pages.
#[derive(Debug, Clone)]
pub struct JobResult {
    pub output_name: String,
    pub path: PathBuf,
    pub output_size: u64,
    pub pages: Option<usize>,
    /// Per-page Auto-Rotate results (M11c B, C5b): the rows of the
    /// results table. `None` for every other tool. Copied from
    /// `JobOutput` in `poll_channels`; confidence is `None` for
    /// TextVote/Failed pages and OSD refusals (U-20 still open — the
    /// table shows "—" there, it never invents a number), and the
    /// best (still low) confidence for weak/majority pages.
    /// Single-file runs render the old 4-column table from this
    /// field alone, so their behaviour is unchanged by M11e.
    pub rotation_results: Option<Vec<pdf_core::PageRotationResult>>,
    /// Per-file Auto-Rotate rows (M11e): one (output name, rows)
    /// entry per output file that carried rotation rows, in run
    /// order. `None` when no output carried rows. Multi-file runs
    /// render ONE merged 5-column table (Page | File | Final angle
    /// | Confidence | Method) from this field, so the batch is
    /// visible in one place instead of only the first file's table.
    pub rotation_by_file: Option<Vec<(String, Vec<pdf_core::PageRotationResult>)>>,
    /// Per-file result notes (M11-note): one (output name, note)
    /// entry per output file that carried a note, in run order.
    /// `None` when no output carried a note. The note strings are
    /// already localised when the job produces them (M11f: job.rs
    /// renders them in the run language), so the panel displays
    /// them as-is. The panel renders one note per file — a batch
    /// run prefixes each note with its file name so no file's
    /// note is lost, the way the merged table (M11e) keeps every
    /// file's rows instead of only the first file's.
    pub notes_by_file: Option<Vec<(String, String)>>,
    /// All output file paths, in run order (M18). The headline
    /// fields above describe the first output only; "Continue
    /// with" carries every path to a next tool that takes
    /// multiple files (e.g. Split → Merge), and only the first
    /// path to a single-file tool.
    pub all_paths: Vec<PathBuf>,
}

/// A running job: the worker handle plus the progress shown so far.
pub struct RunningJob {
    pub tool_id: &'static str,
    pub handle: JobHandle,
    pub progress: f32,
}

/// Messages from the metadata worker threads (page counts, thumbnails).
enum MetaMsg {
    Pages {
        path: PathBuf,
        result: Result<usize, String>,
    },
    /// One page thumbnail (M15): every page of every PDF input gets
    /// its own thumbnail, rendered through pdf-core (PDFium) at
    /// [`THUMB_DPI`]. `page` is 0-based.
    PageThumb {
        path: PathBuf,
        page: u32,
        result: Result<(u32, u32, Vec<u8>), String>,
    },
}

/// Thumbnail render resolution (M15): 48 dpi keeps a page preview
/// small (~60–90 px wide) while text stays recognisable. Rendering
/// happens on worker threads, so a many-page file never blocks the UI.
pub const THUMB_DPI: f32 = 48.0;

/// Thumbnail display width (M16, boss decision 8/12 20:09 — the
/// 72 px previews were too small to read and sat in a single row).
/// 132 px is ~1.8× the old size: at the 800 px default window the
/// central column fits 3 per row and the grid wraps
/// (`horizontal_wrapped` below) to as many rows as the file needs,
/// so every page stays visible by scrolling, not by squinting. The
/// 48 dpi render is ~408 px wide for a US-Letter page, so a 132 px
/// display is still a downscale — no render-cost increase.
pub const THUMB_DISPLAY_WIDTH: f32 = 132.0;

/// Which screen is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Home,
    Tool(&'static str),
    /// M15: the real settings screen (boss point 5) — language,
    /// default output folder, update channel, Tesseract status,
    /// clear recent files, reset. Reached from the top-bar Settings
    /// button; Back returns Home.
    Settings,
}

/// Split mode picked in the M17 Split panel (T-ORG-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SplitModeUi {
    /// Custom page ranges, one output file per range — or one file
    /// for all ranges when the merge toggle is on.
    #[default]
    Ranges,
    /// Consecutive chunks of N pages.
    Fixed,
    /// One output file per page.
    EveryPage,
    /// Greedy chunks by maximum output file size.
    MaxSize,
}

/// Unit of the M17 Split maximum-size field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SplitSizeUnit {
    /// Kilobytes (1024 bytes).
    #[default]
    Kb,
    /// Megabytes (1024 * 1024 bytes).
    Mb,
}

impl SplitSizeUnit {
    /// Short label shown in the unit picker (language-neutral, like
    /// the "dpi" suffix).
    pub fn label(self) -> &'static str {
        match self {
            SplitSizeUnit::Kb => "KB",
            SplitSizeUnit::Mb => "MB",
        }
    }

    /// The byte limit for a (possibly fractional) value in this unit.
    /// A non-positive or non-finite value maps to 0, which the panel
    /// validation rejects before any run.
    pub fn bytes(self, value: f64) -> u64 {
        if !value.is_finite() || value <= 0.0 {
            return 0;
        }
        let per_unit: f64 = match self {
            SplitSizeUnit::Kb => 1024.0,
            SplitSizeUnit::Mb => 1024.0 * 1024.0,
        };
        (value * per_unit).round().clamp(0.0, u64::MAX as f64) as u64
    }
}

/// Rotate mode picked in the M18 Rotate panel (T-ORG-09): the
/// one-click Auto-Rotate detection pipeline, one quarter-turn for
/// the selected pages, or a different quarter-turn per page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RotateModeUi {
    /// One quarter-turn for the selected pages (M8 behaviour).
    #[default]
    Manual,
    /// A different quarter-turn per page (M18).
    PerPage,
    /// The Auto-Rotate detection pipeline (M11c).
    Auto,
}

/// Compress mode picked in the M18 Compress panel (T-CMP-01):
/// compress by quality level, or shrink towards a target size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CompressModeUi {
    /// Quality level (High / Medium / Low / Custom).
    #[default]
    Quality,
    /// Target file size (100 KB … 2 MB).
    Target,
}

/// Watermark content picked in the M19 Watermark panel (T-EDT-04).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WatermarkKindUi {
    /// Typed text.
    #[default]
    Text,
    /// An image file.
    Image,
}

/// Compare view mode picked in the M21 Compare panel (T-VEW-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CompareModeUi {
    /// Old page left, new page right, differences boxed in red.
    #[default]
    SideBySide,
    /// New page with the changed regions boxed in red.
    Overlay,
}

/// Edit item kind picked in the M21 Edit panel (T-EDT-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EditKindUi {
    /// Typed text.
    #[default]
    Text,
    /// An image file.
    Image,
    /// An outlined rectangle.
    Rect,
    /// An outlined ellipse.
    Ellipse,
    /// A straight line.
    Line,
    /// A line with an arrow head.
    Arrow,
    /// A freehand stroke drawn on the pad.
    Freehand,
    /// A translucent highlight rectangle.
    Highlight,
    /// An opaque white rectangle (white-out).
    WhiteOut,
}

/// Signature kind picked in the M21 Sign panel (T-EDT-07).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SignKindUi {
    /// Typed name in a handwriting font.
    #[default]
    Type,
    /// Drawn on the pad with the mouse.
    Draw,
    /// An uploaded signature image.
    Upload,
}


/// Transparency preset picked in the M19 Watermark panel: the
/// preset percentage IS the opacity (25% is the faintest). `Custom`
/// means the opacity slider was set to a value no preset names —
/// the spec default 30% starts here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WatermarkTransparencyUi {
    /// Fully opaque (opacity 100%).
    None,
    /// Opacity 75%.
    P75,
    /// Opacity 50%.
    P50,
    /// Opacity 25% (faintest).
    P25,
    /// Any other opacity, set with the slider.
    #[default]
    Custom,
}

/// Watermark position picked in the M19 Watermark panel: one cell
/// of the 3×3 grid, or Mosaic tiling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WatermarkPositionUi {
    TopLeft,
    TopCenter,
    TopRight,
    MiddleLeft,
    #[default]
    Center,
    MiddleRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
    Mosaic,
}

/// Which pages the M19 Watermark panel stamps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WatermarkScopeUi {
    /// Every page.
    #[default]
    All,
    /// The pages in the range field.
    Pages,
    /// The first page only.
    FirstOnly,
    /// Every page except the first.
    AllButFirst,
}

/// Left / centre / right alignment, shared by the M19 Page Numbers
/// and Header & Footer panels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StampAlignUi {
    Left,
    #[default]
    Center,
    Right,
}

/// Margin size picked in the M19 Page Numbers panel (Small /
/// Recommended / Big — 36 / 54 / 72 pt, see pdf-core `stamp.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PageNumberMarginUi {
    Small,
    #[default]
    Recommended,
    Big,
}

/// Number format picked in the M19 Page Numbers panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PageNumberFormatUi {
    /// Plain digits.
    #[default]
    Digits,
    /// `Page {n}`.
    PageN,
    /// `Page {n} of {p}`.
    PageNOfP,
    /// The user's own text.
    Custom,
}

/// Small / Medium / Large font size, shared by the M19 Page Numbers
/// and Header & Footer panels (10 / 12 / 16 pt, see pdf-core
/// `stamp.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StampSizeUi {
    Small,
    #[default]
    Medium,
    Large,
}

/// Where the M26 Add Blank Page panel (T-ORG-07) inserts the
/// blank pages. `Before`/`After` take the page number from the
/// panel's text field; the default is the spec default, at the end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BlankPositionUi {
    /// Before the first page.
    Start,
    /// Before the typed page.
    Before,
    /// After the typed page.
    After,
    /// After the last page.
    #[default]
    End,
}

/// One entry of the M17 page editor working list (T-ORG-03/04).
#[derive(Debug, Clone, PartialEq)]
pub enum OrganizeEditorEntry {
    /// A page of an input file, with extra quarter-turns clockwise
    /// to apply at run time (0 = unchanged; 1 = 90°; accumulated
    /// per Rotate click, mod 4).
    Page {
        path: PathBuf,
        page: u32,
        turns: i16,
    },
    /// A blank page of an explicit size in points.
    Blank { width_pt: f32, height_pt: f32 },
}

/// One editor action collected while drawing the M17 page editor
/// grid, applied after the grid (the grid borrows the entry list).
enum OrgAction {
    Select(usize),
    Rotate(usize),
    Duplicate(usize),
    Delete(usize),
    MoveUp(usize),
    MoveDown(usize),
}

/// Rects recorded during the last Home frame, for the above-the-fold
/// check (ui-spec §4.9) and the kittest test.
#[derive(Debug, Clone, Copy, Default)]
pub struct LayoutMeasurements {
    pub search_rect: Option<egui::Rect>,
    pub drop_zone_rect: Option<egui::Rect>,
    pub chips_rect: Option<egui::Rect>,
    /// First Most Popular card (Merge) — must be visible without scrolling.
    pub popular_first_rect: Option<egui::Rect>,
    /// Viewport height at the time of measurement.
    pub viewport_height: f32,
    /// Rect of the tool-page options panel, if a tool page was shown.
    pub options_panel_rect: Option<egui::Rect>,
    /// Which side the options panel sits on: "left" or "right".
    pub options_panel_side: Option<&'static str>,
    /// Rect of the primary Run button on the tool page.
    pub run_button_rect: Option<egui::Rect>,
    /// Browse cards actually rendered on the last Home frame
    /// (expanded categories only). The M11d density test asserts
    /// this is >= 18 once every category is expanded.
    pub browse_cards_rendered: usize,
    /// Rect of the status bar, if one was shown.
    pub status_bar_rect: Option<egui::Rect>,
    /// Rect of the first Recent Files row, if one was shown
    /// (M12: the mockup row is 36 px tall).
    pub recent_first_rect: Option<egui::Rect>,
    /// Rect of the Sign drag preview (M22), if the Sign panel
    /// drew it on this frame — the kittest drags from inside it.
    pub sign_drag_preview_rect: Option<egui::Rect>,
}

/// Format a byte count the way a user expects to read it.
pub fn format_size(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = 1024 * KB;
    if bytes >= MB {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.0} KB", bytes as f64 / KB as f64)
    } else {
        format!("{} B", bytes)
    }
}

/// Format a [`pdf_core::PageSelection`] back to the typed notation
/// ("1-3, 5"), for the M19 test setters. `All` formats as the empty
/// string (the panels treat empty as all pages).
pub fn format_page_selection(selection: &pdf_core::PageSelection) -> String {
    match selection {
        pdf_core::PageSelection::All => String::new(),
        pdf_core::PageSelection::Ranges(ranges) => ranges
            .iter()
            .map(|(a, b)| {
                if a == b {
                    format!("{a}")
                } else {
                    format!("{a}-{b}")
                }
            })
            .collect::<Vec<_>>()
            .join(", "),
    }
}

/// Format a margin in millimetres back to the panel's text field:
/// whole numbers without a decimal point ("20", not "20.0").
pub fn trim_margin_text(mm: f32) -> String {
    if mm == mm.trunc() {
        format!("{}", mm as i64)
    } else {
        format!("{mm}")
    }
}

/// Parse a page-range field where empty means all pages.
fn parse_pages_field(text: &str) -> std::result::Result<pdf_core::PageSelection, String> {
    pdf_core::PageSelection::parse(text)
}

// ---------------------------------------------------------------------------
// M11d — approved palette + theme (boss decision 2026-12-05 10:45,
// mockup ~/workspace/pdf-ui-mockup/mockup.html).
//
// Colours are the approved ones, applied in exactly one place
// ([`apply_theme`]): accent #2563EB, one colour per category, success
// #22C55E, warning #F59E0B, error #EF4444, favourite star #FBBF24,
// background #1E1E1E / panel #262626 / border #383838 (M14 mockup
// palette, boss decision 8/12 14:28 — was M13 #262626 / #303030 /
// #3A3A3A).
//
// FONT COVERAGE (measured 2026-12-05 with fontTools on the bundled
// Ubuntu-Light TTF that egui ships): the geometric glyphs the
// investigation suggested (⧉ U+29C9, ✂ U+2702, ↻ U+21BB, ▣ U+25A3,
// ★ U+2605, ✓ U+2713, ↑/↓ U+2191/2193, → U+2192) are NOT in the
// font — rendering any of them is a tofu box in the shipped app and
// a panic under the kittest harness's Panic policy. The only
// symbol-like character the font does have is • (U+2022), used for
// the chip dots. Everything else is drawn with `epaint` (icon boxes
// with two-letter abbreviations, the favourite star, the result
// check mark) or kept ASCII (^/v/x on file rows).
// ---------------------------------------------------------------------------

/// Primary accent: Run button, focused search border, drop zone.
pub const ACCENT: egui::Color32 = egui::Color32::from_rgb(0x25, 0x63, 0xEB);
/// Run button hover (mockup).
pub const ACCENT_HOVER: egui::Color32 = egui::Color32::from_rgb(0x1D, 0x4E, 0xD8);
/// Lighter accent for small text on dark panels (group headings):
/// solid #2563EB is too dark for 12 px text on #262626.
pub const ACCENT_LIGHT_TEXT: egui::Color32 = egui::Color32::from_rgb(0x60, 0xA5, 0xFA);
/// Success green (also the Optimize & Repair category colour).
pub const SUCCESS: egui::Color32 = egui::Color32::from_rgb(0x22, 0xC5, 0x5E);
/// Warning amber.
pub const WARNING: egui::Color32 = egui::Color32::from_rgb(0xF5, 0x9E, 0x0B);
/// Error red.
pub const ERROR: egui::Color32 = egui::Color32::from_rgb(0xEF, 0x44, 0x44);
/// Favourite star gold.
pub const STAR: egui::Color32 = egui::Color32::from_rgb(0xFB, 0xBF, 0x24);
/// App background (M14 mockup palette, boss decision 8/12 14:28).
pub const BG: egui::Color32 = egui::Color32::from_rgb(0x1E, 0x1E, 0x1E);
/// Panel / card background (M14 mockup palette: was #303030 in M13).
pub const PANEL: egui::Color32 = egui::Color32::from_rgb(0x26, 0x26, 0x26);
/// Border grey (M14 mockup palette: `.card` border #383838).
pub const BORDER: egui::Color32 = egui::Color32::from_rgb(0x38, 0x38, 0x38);
/// M14 (mockup palette) — band fill for the top / status / action
/// bars: #232323.
pub const BAND: egui::Color32 = egui::Color32::from_rgb(0x23, 0x23, 0x23);
/// M14 (mockup palette) — 1 px divider between a band and the
/// content, and the Options panel inner edge: #333333.
pub const BAND_BORDER: egui::Color32 = egui::Color32::from_rgb(0x33, 0x33, 0x33);
/// M14 (mockup palette) — Options panel fill: #222222.
pub const OPTIONS_FILL: egui::Color32 = egui::Color32::from_rgb(0x22, 0x22, 0x22);
/// M12 (mockup `.card span`) — card one-line (tool description)
/// text #A8A8A8: the mockup's description grey, replacing egui's
/// fainter `weak_text_color` at 12 px.
pub const CARD_DESC: egui::Color32 = egui::Color32::from_rgb(0xA8, 0xA8, 0xA8);
/// M12 (mockup `.drop`) — hero drop-zone fill, accent at 8%
/// opacity: rgba(37, 99, 235, .08). A function, not a const:
/// `from_rgba_unmultiplied` is not const in egui 0.37.
pub fn drop_fill() -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(0x25, 0x63, 0xEB, 20)
}
/// M12 (mockup `.drop2`) — tool-page drop-zone dashed border grey.
pub const DROP2_BORDER: egui::Color32 = egui::Color32::from_rgb(0x3D, 0x3D, 0x3D);
/// M12 (mockup `.frow .meta`) — Recent Files meta grey #999999.
pub const META_GREY: egui::Color32 = egui::Color32::from_rgb(0x99, 0x99, 0x99);
/// M12 (mockup `.frow`) — Recent Files row divider #2C2C2C.
pub const ROW_DIVIDER: egui::Color32 = egui::Color32::from_rgb(0x2C, 0x2C, 0x2C);

/// M16 (boss decision 8/12 20:07 — \"cho thêm setting nền light nhé\"):
/// the app has two themes. Dark is the M14 mockup palette above
/// (the `BG`/`PANEL`/… consts keep those values, so the existing
/// M12/M14 colour tests still read them). Light is a NEW palette —
/// the M13 \"light\" palette (#262626/#303030) was dark grey, not
/// light at all, and the boss rejected it as flat/ugly, so it is NOT
/// reused here. The light palette follows the light look of the
/// public iLovePDF site (light-grey page, white cards, one strong
/// accent) as a layout/colour idea only — no asset or text of theirs
/// is copied. Accent #2563EB is the same in both themes.
///
/// Light palette (contrast measured 8/12/2026, WCAG ratios):
/// - window #F5F5F5, card/band/options/search #FFFFFF, border #DADCE0
/// - body text #1F2937 on white 14.7:1, card desc #5F6368 6.1:1,
///   meta #757575 4.6:1, accent #2563EB on white 5.2:1
/// - accent-as-text on dark stays #60A5FA (solid #2563EB is too dark
///   for 12 px text on #262626); on light it is #2563EB itself
///   (#60A5FA on white would be only 2.5:1)
/// - success heading #4ADE80 on dark / #15803D on light; success
///   border #14532D on dark / #86EFAC on light.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Dark,
    Light,
}

impl Theme {
    /// Stored name in `settings.json` (`"dark"` / `"light"`).
    /// Unknown values fall back to Dark, like the update channel.
    pub fn from_name(name: &str) -> Theme {
        match name {
            "light" => Theme::Light,
            _ => Theme::Dark,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Theme::Dark => "dark",
            Theme::Light => "light",
        }
    }

    pub fn palette(self) -> &'static Palette {
        match self {
            Theme::Dark => &DARK_PALETTE,
            Theme::Light => &LIGHT_PALETTE,
        }
    }
}

/// One theme's full surface/text palette. Every colour the UI paints
/// by hand comes from here (via [`PdfApp::palette`]); the module
/// consts above are the Dark values, kept for the M12/M14 tests.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg: egui::Color32,
    pub panel: egui::Color32,
    pub border: egui::Color32,
    /// Body text (`Visuals::text_color` / non-interactive widgets).
    /// Dark keeps egui's dark default (#8C8C8C) so the M14 look is
    /// unchanged; Light is #1F2937 (14.7:1 on white, darker than
    /// egui's light default #505050).
    pub text: egui::Color32,
    pub band: egui::Color32,
    pub band_border: egui::Color32,
    pub options_fill: egui::Color32,
    pub search_bg: egui::Color32,
    pub card_desc: egui::Color32,
    pub meta_grey: egui::Color32,
    pub row_divider: egui::Color32,
    pub drop2_border: egui::Color32,
    pub star_outline: egui::Color32,
    pub accent_text: egui::Color32,
    pub success_text: egui::Color32,
    pub success_border: egui::Color32,
}

/// Dark theme = the M14 mockup palette.
pub const DARK_PALETTE: Palette = Palette {
    bg: BG,
    panel: PANEL,
    border: BORDER,
    text: egui::Color32::from_rgb(0x8C, 0x8C, 0x8C),
    band: BAND,
    band_border: BAND_BORDER,
    options_fill: OPTIONS_FILL,
    search_bg: egui::Color32::from_rgb(0x19, 0x19, 0x19),
    card_desc: CARD_DESC,
    meta_grey: META_GREY,
    row_divider: ROW_DIVIDER,
    drop2_border: DROP2_BORDER,
    star_outline: egui::Color32::from_rgb(0x66, 0x66, 0x66),
    accent_text: ACCENT_LIGHT_TEXT,
    success_text: egui::Color32::from_rgb(0x4A, 0xDE, 0x80),
    success_border: egui::Color32::from_rgb(0x14, 0x53, 0x2D),
};

/// Light theme (M16, new — see the [`Theme`] docs).
pub const LIGHT_PALETTE: Palette = Palette {
    bg: egui::Color32::from_rgb(0xF5, 0xF5, 0xF5),
    panel: egui::Color32::from_rgb(0xFF, 0xFF, 0xFF),
    border: egui::Color32::from_rgb(0xDA, 0xDC, 0xE0),
    text: egui::Color32::from_rgb(0x1F, 0x29, 0x37),
    band: egui::Color32::from_rgb(0xFF, 0xFF, 0xFF),
    band_border: egui::Color32::from_rgb(0xDA, 0xDC, 0xE0),
    options_fill: egui::Color32::from_rgb(0xFF, 0xFF, 0xFF),
    search_bg: egui::Color32::from_rgb(0xFF, 0xFF, 0xFF),
    card_desc: egui::Color32::from_rgb(0x5F, 0x63, 0x68),
    meta_grey: egui::Color32::from_rgb(0x75, 0x75, 0x75),
    row_divider: egui::Color32::from_rgb(0xE8, 0xEA, 0xED),
    drop2_border: egui::Color32::from_rgb(0x9A, 0xA0, 0xA6),
    star_outline: egui::Color32::from_rgb(0x9A, 0xA0, 0xA6),
    accent_text: ACCENT,
    success_text: egui::Color32::from_rgb(0x15, 0x80, 0x3D),
    success_border: egui::Color32::from_rgb(0x86, 0xEF, 0xAC),
};
/// M12 — default window size (boss decision 2026-12-06 19:53: "cho
/// nó nhỏ thôi nhé. 1/2 hiện tại"). Literal half (640x400) was
/// measured and REJECTED: the merged C5b Auto-Rotate table needs a
/// 442 px central width (Method column ends at x=426..434 with the
/// 320 px Options panel at 640 wide, so Confidence shows "10." and
/// Method hides under the panel), file rows truncate the page count
/// ("pages..."), and the "Ctrl+K to search" hint clips at the panel
/// edge. 442 + 320 = 762 px is the smallest width that fits, so the
/// default is 800x500 (38 px slack for longer file names / DE
/// headers); 500 px is the smallest round height showing both Most
/// Popular rows plus the Browse heading. See CHANGELOG M12.
pub const DEFAULT_WINDOW_SIZE: [f32; 2] = [800.0, 500.0];
/// M12 — smallest window the user can drag to: 768 px keeps the
/// merged table fitting (central 448 px vs 442 px needed); 400 px
/// was probe-verified usable (first Popular card + Run + status bar
/// all visible).
pub const MIN_WINDOW_SIZE: [f32; 2] = [768.0, 400.0];
/// M12 — Home content max width (mockup `.win`: max-width 1180 px
/// with 20 px padding each side = 1140 px of content): at
/// 1920x1080 maximised the Most Popular cards stretched to ~610 px
/// wide with empty interiors and ~35% of the height below was dead
/// black space. Content wider than this is centred with equal
/// margins instead of stretching.
pub const CONTENT_MAX_WIDTH: f32 = 1140.0;
/// Faint accent fill for the selected palette row.
pub fn accent_faint() -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(0x25, 0x63, 0xEB, 60)
}

/// Category colour (M11d, approved palette). Unknown categories fall
/// back to the accent so a miscategorised tool is visible, not grey.
pub fn category_color(category: &str) -> egui::Color32 {
    match category {
        "Organize Pages" => egui::Color32::from_rgb(0x8B, 0x5C, 0xF6),
        "Convert to PDF" => egui::Color32::from_rgb(0x3B, 0x82, 0xF6),
        "Convert from PDF" => egui::Color32::from_rgb(0x06, 0xB6, 0xD4),
        "Edit & Annotate" => egui::Color32::from_rgb(0xF5, 0x9E, 0x0B),
        "Optimize & Repair" => egui::Color32::from_rgb(0x22, 0xC5, 0x5E),
        "Secure & Share" => egui::Color32::from_rgb(0xF4, 0x3F, 0x5E),
        _ => ACCENT,
    }
}

/// Apply the approved theme to a context, in the one place that does
/// it. Dark builds on `Visuals::dark()` with the M14 mockup
/// background / panel / border colours; Light builds on
/// `Visuals::light()` with the M16 light palette (see [`Theme`]).
/// Hovered and active widgets fill accent with a white label in both
/// themes (egui 0.37 paints button frames from `weak_bg_fill`, so
/// both fills are set — setting only `bg_fill` would leave hovered
/// buttons grey); the selection is accent, and the selection stroke
/// is accent too, which is what gives the search field its accent
/// border while focused (egui 0.37 paints a focused `TextEdit` frame
/// with `selection.stroke`). Text sizes are the spec sizes (Body 14,
/// Heading 19, Button 14) and the spacing is the denser M11d spacing.
pub fn apply_theme(ctx: &egui::Context, theme: Theme) {
    let pal = theme.palette();
    let mut visuals = match theme {
        Theme::Dark => egui::Visuals::dark(),
        Theme::Light => egui::Visuals::light(),
    };
    visuals.panel_fill = pal.bg;
    visuals.window_fill = pal.panel;
    // Body text comes from the palette, not from egui's defaults
    // (M16 fix: the first light-theme test asserted black text, but
    // `Visuals::light()` defaults to #505050 — and #505050 was never
    // the documented value. Dark keeps egui's dark default #8C8C8C,
    // so the M14 look is unchanged; Light is #1F2937, 14.7:1 on
    // white). Only the non-interactive stroke is set — button text
    // keeps its own egui default (#D7D7D7 dark / #3C3C3C light).
    visuals.override_text_color = Some(pal.text);
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, pal.text);
    // Search field background — `TextEdit` paints its background
    // from `text_edit_bg_color`, which defaults to
    // `extreme_bg_color` (egui 0.37 `Visuals::text_edit_bg_color`).
    // Dark #191919 (M14); light #FFFFFF.
    visuals.extreme_bg_color = pal.search_bg;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, pal.border);
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, pal.border);
    visuals.widgets.hovered.bg_fill = ACCENT;
    visuals.widgets.hovered.weak_bg_fill = ACCENT;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, ACCENT);
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, egui::Color32::WHITE);
    visuals.widgets.active.bg_fill = ACCENT;
    visuals.widgets.active.weak_bg_fill = ACCENT;
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0, ACCENT);
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0, egui::Color32::WHITE);
    visuals.selection.bg_fill = ACCENT;
    visuals.selection.stroke = egui::Stroke::new(1.5, ACCENT);
    ctx.set_visuals(visuals);
    // Text sizes are the spec sizes (Body 14, Heading 19, Button 14)
    // and the spacing is the denser M11d spacing. In egui 0.37 the
    // text styles live on `Style`, not on `Visuals`.
    ctx.style_mut_of(ctx.theme(), |style| {
        style
            .text_styles
            .insert(egui::TextStyle::Body, egui::FontId::proportional(14.0));
        style
            .text_styles
            .insert(egui::TextStyle::Heading, egui::FontId::proportional(19.0));
        style
            .text_styles
            .insert(egui::TextStyle::Button, egui::FontId::proportional(14.0));
        style.spacing.item_spacing = egui::vec2(6.0, 4.0);
        style.spacing.button_padding = egui::vec2(10.0, 6.0);
    });
}

/// Two-letter abbreviation for a tool icon box: the first letters of
/// the first two significant words ("to"/"a"/"an"/"&" skipped),
/// upper-cased. "Merge PDF" -> "MP", "PDF to Word" -> "PW".
/// Geometric glyphs would be tofu in the bundled font (see the M11d
/// note above), so the icon box shows this instead.
pub fn tool_abbrev(name: &str) -> String {
    name.split_whitespace()
        .filter(|w| !matches!(*w, "to" | "a" | "an" | "&"))
        .take(2)
        .filter_map(|w| w.chars().next())
        .collect::<String>()
        .to_uppercase()
}

/// Paint a five-point star inside `rect` (favourite marker): filled
/// gold when favourited, grey outline when not. Drawn with `epaint`
/// because ★ (U+2605) is not in the bundled font. The outline colour
/// comes from the palette (dark #666666 from the mockup, light
/// #9AA0A6 — #666666 would be too heavy on a white card).
fn paint_star(painter: &egui::Painter, rect: egui::Rect, filled: bool, outline: egui::Color32) {
    let c = rect.center();
    let outer = rect.width() / 2.0;
    let inner = outer * 0.42;
    let mut points = Vec::with_capacity(10);
    for i in 0..10 {
        let r = if i % 2 == 0 { outer } else { inner };
        let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
        points.push(egui::pos2(c.x + r * a.cos(), c.y + r * a.sin()));
    }
    if filled {
        painter.add(egui::Shape::convex_polygon(
            points,
            STAR,
            egui::Stroke::new(1.0, STAR),
        ));
    } else {
        painter.add(egui::Shape::convex_polygon(
            points,
            egui::Color32::TRANSPARENT,
            // Mockup `.card .star`: #666, 15 px (dark theme). An
            // earlier M12 draft brightened this to #A3A3A3 —
            // reverted: the mockup is the standard, and it shows
            // #666. The light theme passes its own outline colour.
            egui::Stroke::new(1.5, outline),
        ));
    }
}

/// M14 (mockup palette, boss decision 8/12 14:28) — which edge of a
/// panel's outer rect gets the 1 px [`BAND_BORDER`] divider.
enum BandEdge {
    Top,
    Bottom,
    Left,
    Right,
}

/// M14 — paint a 1 px band-border divider along one edge of a
/// panel's outer rect, AFTER `Panel::show` returns, so it covers
/// the panel's own separator row exactly (top bar bottom y=47,
/// action bar top y=434, status bar top y=479; Options panel inner
/// edge x=480 LTR). The band FILL is set on the panel's frame
/// (`.frame(Frame::side_top_panel(..).fill(..))`), never inside the
/// panel closure: the content `Ui` is clipped to the frame's inner
/// margin, so a fill painted there would miss the margins. Geometry
/// is unchanged from M12 — only the colours move. The divider colour
/// comes from the palette (dark #333333, light #DADCE0).
fn paint_band_divider(
    painter: &egui::Painter,
    rect: egui::Rect,
    edge: BandEdge,
    border: egui::Color32,
) {
    let line = match edge {
        BandEdge::Top => egui::Rect::from_min_max(
            egui::pos2(rect.min.x, rect.min.y),
            egui::pos2(rect.max.x, rect.min.y + 1.0),
        ),
        BandEdge::Bottom => egui::Rect::from_min_max(
            egui::pos2(rect.min.x, rect.max.y - 1.0),
            egui::pos2(rect.max.x, rect.max.y),
        ),
        BandEdge::Left => egui::Rect::from_min_max(
            egui::pos2(rect.min.x, rect.min.y),
            egui::pos2(rect.min.x + 1.0, rect.max.y),
        ),
        BandEdge::Right => egui::Rect::from_min_max(
            egui::pos2(rect.max.x - 1.0, rect.min.y),
            egui::pos2(rect.max.x, rect.max.y),
        ),
    };
    painter.rect_filled(line, 0.0, border);
}

/// Paint a dashed rounded-rect border (mockup `.drop` / `.drop2`):
/// egui has no dashed-rect primitive, so the four straight edges
/// are `Shape::dashed_line` runs (inset by the corner radius) and
/// the four corners are solid quarter-circle arcs in the same
/// stroke. Dash 8 px / gap 6 px, like a CSS `2px dashed` border.
fn paint_dashed_rounded_rect(
    painter: &egui::Painter,
    rect: egui::Rect,
    radius: f32,
    stroke: egui::Stroke,
) {
    let r = rect.shrink(stroke.width / 2.0);
    let dash = 8.0;
    let gap = 6.0;
    let edges = [
        [
            egui::pos2(r.min.x + radius, r.min.y),
            egui::pos2(r.max.x - radius, r.min.y),
        ],
        [
            egui::pos2(r.min.x + radius, r.max.y),
            egui::pos2(r.max.x - radius, r.max.y),
        ],
        [
            egui::pos2(r.min.x, r.min.y + radius),
            egui::pos2(r.min.x, r.max.y - radius),
        ],
        [
            egui::pos2(r.max.x, r.min.y + radius),
            egui::pos2(r.max.x, r.max.y - radius),
        ],
    ];
    for edge in edges {
        for shape in egui::Shape::dashed_line(&edge, stroke, dash, gap) {
            painter.add(shape);
        }
    }
    // Corner arcs: 6 segments each, solid, same stroke.
    let corners = [
        (egui::pos2(r.min.x + radius, r.min.y + radius), 180.0),
        (egui::pos2(r.max.x - radius, r.min.y + radius), 270.0),
        (egui::pos2(r.max.x - radius, r.max.y - radius), 0.0),
        (egui::pos2(r.min.x + radius, r.max.y - radius), 90.0),
    ];
    for (center, start_deg) in corners {
        let mut prev: Option<egui::Pos2> = None;
        for i in 0..=6 {
            let a = (start_deg + i as f32 * 15.0).to_radians();
            let p = egui::pos2(center.x + radius * a.cos(), center.y + radius * a.sin());
            if let Some(q) = prev {
                painter.line_segment([q, p], stroke);
            }
            prev = Some(p);
        }
    }
}

/// Paint a check mark inside `rect` (result heading): two line
/// segments. Drawn with `epaint` because ✓ (U+2713) is not in the
/// bundled font.
fn paint_check(painter: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    let stroke = egui::Stroke::new(2.5, color);
    painter.line_segment(
        [
            egui::pos2(rect.min.x + 2.0, rect.center().y),
            egui::pos2(rect.min.x + rect.width() * 0.42, rect.max.y - 3.0),
        ],
        stroke,
    );
    painter.line_segment(
        [
            egui::pos2(rect.min.x + rect.width() * 0.42, rect.max.y - 3.0),
            egui::pos2(rect.max.x - 2.0, rect.min.y + 3.0),
        ],
        stroke,
    );
}

/// A tool card (M11d): coloured icon box with the two-letter
/// abbreviation + name + one-line, in a clickable frame. `star`
/// paints the favourite star at the top corner when `Some(filled)`;
/// the star's rect is returned so the caller can tell a star click
/// (toggle favourite) from a card click (open the tool).
///
/// A free function, not a method, so it can be called from inside
/// the `rtl_context` closures (which already hold `&mut self`).
///
/// The card is a manual `interact` region, not a `Button`: the icon
/// box and the star are painted, and a `Button` cannot carry them.
/// The name and one-line are real `Label` widgets, so the card
/// still appears in the accesskit tree under the tool name (the
/// kittest flow test clicks the "Merge PDF" node and the click lands
/// on this region).
#[allow(clippy::too_many_arguments)]
fn tool_card(
    ui: &mut egui::Ui,
    tool: &registry::Tool,
    name: &str,
    one_line: &str,
    size: egui::Vec2,
    icon: f32,
    star: Option<bool>,
    rtl: bool,
    pal: &Palette,
) -> (egui::Response, Option<egui::Rect>) {
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let painter = ui.painter_at(rect);
    let hovered = resp.hovered();
    // Mockup `.card`: #262626 fill, 1 px #383838 border (the
    // approved BORDER), accent border on hover. An earlier
    // M12 draft used a lighter invented surface/border — reverted:
    // the mockup is the standard.
    painter.rect_filled(rect, 9.0, pal.panel);
    painter.rect_stroke(
        rect,
        9.0,
        egui::Stroke::new(1.0, if hovered { ACCENT } else { pal.border }),
        egui::StrokeKind::Middle,
    );
    // Icon box: category colour, two-letter abbreviation in white.
    // Mockup `.card .ico`: 19 px on the 40 px box, 15 px on the
    // 32 px mini box (M11d used 15/13 — the mockup sizes are
    // bigger and stay inside the box: "MP" at 19 px is ~24 px
    // wide). The two-letter icon is a mockup match — kept as-is.
    let icon_rect = if rtl {
        egui::Rect::from_min_size(
            egui::pos2(rect.max.x - 10.0 - icon, rect.min.y + (size.y - icon) / 2.0),
            egui::vec2(icon, icon),
        )
    } else {
        egui::Rect::from_min_size(
            egui::pos2(rect.min.x + 10.0, rect.min.y + (size.y - icon) / 2.0),
            egui::vec2(icon, icon),
        )
    };
    painter.rect_filled(icon_rect, 8.0, category_color(tool.category));
    painter.text(
        icon_rect.center(),
        egui::Align2::CENTER_CENTER,
        tool_abbrev(name),
        egui::FontId::proportional(if icon >= 40.0 { 19.0 } else { 15.0 }),
        egui::Color32::WHITE,
    );
    // Star (Most Popular only): top corner, mirrored in RTL.
    let star_rect = star.map(|filled| {
        let r = if rtl {
            egui::Rect::from_min_size(
                egui::pos2(rect.min.x + 8.0, rect.min.y + 8.0),
                egui::vec2(18.0, 18.0),
            )
        } else {
            egui::Rect::from_min_size(
                egui::pos2(rect.max.x - 26.0, rect.min.y + 8.0),
                egui::vec2(18.0, 18.0),
            )
        };
        paint_star(&painter, r, filled, pal.star_outline);
        r
    });
    // Text: name (strong) + one-line (small, muted), wrapped.
    let text_min_x = if rtl {
        rect.min.x + 10.0 + if star.is_some() { 28.0 } else { 0.0 }
    } else {
        rect.min.x + 10.0 + icon + 11.0
    };
    let text_max_x = if rtl {
        rect.max.x - 10.0 - icon - 11.0
    } else {
        rect.max.x - 10.0 - if star.is_some() { 28.0 } else { 0.0 }
    };
    let text_rect = egui::Rect::from_min_max(
        egui::pos2(text_min_x, rect.min.y + 10.0),
        egui::pos2(text_max_x.max(text_min_x + 10.0), rect.max.y - 10.0),
    );
    // Text: name (strong) + one-line (small, muted), wrapped.
    // Real `Label` widgets (not painted text) so the card still
    // appears in the accesskit tree under the tool name.
    let align = if rtl {
        egui::Align::Max
    } else {
        egui::Align::Min
    };
    let mut text_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(text_rect)
            .layout(egui::Layout::top_down(align)),
    );
    // Non-selectable: a selectable label senses click-and-drag for
    // text selection and would steal the card's click wherever the
    // text sits (found by the kittest star test — a click on the
    // one-line label did not open the tool).
    //
    // Mockup sizes: Most Popular card (84 px) name 14 / desc 12;
    // Browse mini card (64 px) name 13 / desc 11. Desc colour is
    // the mockup #A8A8A8 (CARD_DESC).
    let (name_size, desc_size) = if size.y >= 84.0 {
        (14.0, 12.0)
    } else {
        (13.0, 11.0)
    };
    text_ui.add(
        egui::Label::new(egui::RichText::new(name).strong().size(name_size)).selectable(false),
    );
    text_ui.add(
        egui::Label::new(
            egui::RichText::new(one_line)
                .size(desc_size)
                .color(pal.card_desc),
        )
        .selectable(false),
    );
    (resp, star_rect)
}

/// Method label for the Auto-Rotate results table (M11c B, C5b).
/// The short spec ids, not sentences: the table shows one per row.
/// M11f: the two engine codes (`text-vote`, `osd`) stay identical
/// in every language (like the tool ids); the two outcome words
/// (`unchanged`, `failed`) are translated.
fn rotation_method_label(lang: Language, method: pdf_core::DetectionMethod) -> &'static str {
    let t = i18n::app_strings(lang);
    match method {
        pdf_core::DetectionMethod::TextVote => t.method_text_vote,
        pdf_core::DetectionMethod::Osd => t.method_osd,
        pdf_core::DetectionMethod::OsdRetry => t.method_osd_retry,
        pdf_core::DetectionMethod::OsdMajority => t.method_osd_majority,
        pdf_core::DetectionMethod::Unchanged => t.method_unchanged,
        pdf_core::DetectionMethod::Failed => t.method_failed,
    }
}

/// Plain-language relative time for a Recent Files row (§4.7):
/// "just now", "5 minutes ago", "3 hours ago", "2 days ago".
/// English entry point — [`i18n::relative_time_in`] is the
/// localised version (M11f).
pub fn relative_time(unix: u64) -> String {
    i18n::relative_time_in(Language::English, unix)
}

/// One "Continue with" action (§5.5): another tool, or Save — the
/// Save-as action, not a tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ContinueAction {
    Tool(&'static str),
    SaveAs,
}

/// M20 — the first-use LibreOffice download's state on a tool page
/// or in Settings. `Downloading` carries the bytes received so far
/// and the expected total, when the server reported one.
#[derive(Debug, Clone, PartialEq)]
enum OfficeDownloadState {
    Idle,
    Downloading { received: u64, total: Option<u64> },
    Installing,
    Done,
    Failed(String),
}

/// M20 — messages from the LibreOffice download, update-check and
/// HTML-fetch worker threads, polled once per frame while active.
/// (`DownloadInstalling` is only constructed on Windows — the
/// `msiexec` step does not exist on other systems.)
#[allow(dead_code)]
enum OfficeWorkerMsg {
    DownloadProgress(u64, Option<u64>),
    DownloadInstalling,
    DownloadDone(PathBuf),
    DownloadFailed(String),
    UpdateResult(String),
    HtmlFetched(PathBuf),
}

/// M20 — which HTML source the HTML-to-PDF panel uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum HtmlSourceUi {
    #[default]
    File,
    Url,
    Paste,
}

/// One row in the palette: a small group heading, or a tool.
/// (The group labels come from the registry: "Favourites",
/// "Recently used", "Most Popular" — ui-spec §3.6.)
enum PaletteRow {
    Heading(&'static str),
    Tool(&'static registry::Tool),
}

/// One palette row label (name — category · one-line) with the
/// localised parts (M11f final wiring): the tool name/one-line come
/// from `i18n::tool_display`, the category from
/// `i18n::category_name`. The separators are punctuation only.
fn palette_row_label(lang: Language, tool: &registry::Tool) -> String {
    let (name, one_line) = i18n::tool_display(lang, tool.id).unwrap_or((tool.name, tool.one_line));
    let category = i18n::category_name(lang, tool.category).unwrap_or(tool.category);
    format!("{name}  —  {category} · {one_line}")
}

pub struct PdfApp {
    screen: Screen,
    /// Files per tool page, keyed by tool id. Adding files never clears
    /// the files already listed (§5.2).
    tool_files: HashMap<&'static str, Vec<InputFile>>,
    /// Favourite tool ids (header star toggles; Home row hidden while empty).
    favourites: HashSet<&'static str>,
    /// Successful results per tool, shown in the result panel (§5.5).
    results: HashMap<&'static str, JobResult>,
    /// The one running job, if any. A second Run cannot start while this
    /// is `Some` (§5.4).
    job: Option<RunningJob>,
    /// Receiver for the native file picker (rfd, async on a worker thread).
    picker_rx: Option<Receiver<Option<Vec<PathBuf>>>>,
    /// Which tool the pending picker result belongs to.
    picker_tool: Option<&'static str>,
    /// M15 (boss point 4): the pending picker was opened from the
    /// Home drop zone, so its files must NOT silently land on a tool
    /// page — they wait in `home_pending` until the user picks the
    /// tool to use next.
    picker_from_home: bool,
    /// M15: files picked on Home, waiting for the user to choose the
    /// tool to use next (the Home tool chooser). `None` = no pick
    /// waiting.
    home_pending: Option<Vec<PathBuf>>,
    /// Receiver for page-count / thumbnail worker threads.
    meta_rx: Option<Receiver<MetaMsg>>,
    /// Sender kept for the session so every metadata thread reports on
    /// the same channel.
    meta_tx: Option<std::sync::mpsc::Sender<MetaMsg>>,
    /// M15: uploaded thumbnail textures, one per page of every PDF
    /// input on the current tool page, keyed by (file path, 0-based
    /// page index). Replaces the old single first-page texture: the
    /// boss asked for thumbnails of ALL pages (iLovePDF-style grid).
    page_thumbs: HashMap<(PathBuf, u32), egui::TextureHandle>,
    /// M15: known page count per input file (filled from `MetaMsg::Pages`).
    thumb_pages: HashMap<PathBuf, u32>,
    /// M15: first thumbnail-render failure per input file, if any.
    thumb_failed: HashMap<PathBuf, String>,
    /// Human-readable thumbnail state ("N of M pages rendered", or why not).
    thumb_status: String,
    /// Command palette state.
    palette_open: bool,
    palette_query: String,
    palette_selected: usize,
    palette_just_opened: bool,
    /// Top-bar search field text (typing here opens the palette, §3.1).
    home_search: String,
    /// Merge option: insert a blank page between merged documents.
    /// Default off — the primary button must work untouched (§5.3).
    merge_blank_separator: bool,
    /// Merge (T-ORG-01, M18): the page selection typed per input
    /// file (empty = all pages) and the extra quarter-turns per
    /// file (0–3). `merge_error` is the first parse failure, shown
    /// in the panel and blocking the run.
    merge_pages: HashMap<PathBuf, String>,
    merge_rotate: HashMap<PathBuf, u8>,
    merge_error: Option<String>,
    /// Compress (T-CMP-01, M18): quality mode picks a quality level
    /// (High 85 / Medium 70 / Low 45 / Custom) plus the shared
    /// options; target mode shrinks towards a target file size
    /// (T-CMP-02..07). Defaults are the spec defaults (Medium,
    /// 150 dpi, remove unused objects, keep metadata and
    /// attachments).
    compress_mode: CompressModeUi,
    compress_quality: pdf_core::CompressQuality,
    compress_custom_quality: u8,
    compress_max_dpi: u32,
    compress_remove_unused: bool,
    compress_keep_metadata: bool,
    compress_keep_attachments: bool,
    compress_target: u64,
    /// Protect (T-SEC-01) option state (M9g). The passwords live
    /// here only while the user types them: `start_run` moves them
    /// into the job request and clears these fields, and
    /// `open_tool` clears them when the page changes — they are
    /// never stored, logged, or written to disk.
    protect_password: String,
    protect_confirm: String,
    protect_owner_password: String,
    protect_current_password: String,
    protect_strength: pdf_core::EncryptionStrength,
    /// Protect (T-SEC-01, M18): which actions the output allows.
    /// All true by default (the pre-M18 behaviour); unchecking one
    /// forbids that action in the locked file.
    protect_allow_print: bool,
    protect_allow_modify: bool,
    protect_allow_copy: bool,
    protect_allow_annotate: bool,
    protect_allow_fill: bool,
    protect_allow_accessibility: bool,
    protect_allow_assemble: bool,
    /// Unlock (T-SEC-02) option state (M9g): the input's current
    /// password. Cleared like the Protect passwords above.
    unlock_password: String,
    /// OCR (T-OCR-01) option state (M9g): languages with installed
    /// data (offered as checkboxes) and the picked ones. Default
    /// pick is English.
    ocr_available_languages: Vec<String>,
    ocr_selected_languages: Vec<String>,
    /// PDF to Images (T-CFP-01..05) option state (M9g): render
    /// resolution and JPEG quality. Defaults are the spec defaults
    /// (150 dpi, quality 85). M18 adds the page selection and the
    /// mode (render pages vs extract embedded images) for T-CFP-01.
    pdf_images_dpi: f32,
    pdf_images_quality: u8,
    pdf_images_selection_text: String,
    pdf_images_mode: pdf_core::PdfToImagesMode,
    /// Rotate (T-ORG-09) option state (M9g): Auto-Rotate, a manual
    /// quarter-turn, or a different quarter-turn per page (M18).
    /// Default is the M8 behaviour: manual 90° clockwise, all
    /// pages. `rotate_per_page_angles` is one slot per page of the
    /// first input (`None` = leave that page unchanged); it is
    /// re-sized when the first file's page count becomes known.
    rotate_mode: RotateModeUi,
    rotate_amount: pdf_core::Rotation,
    rotate_selection_text: String,
    rotate_scope: pdf_core::RotatePageFilter,
    rotate_per_page_angles: Vec<Option<pdf_core::Rotation>>,
    /// Images to PDF (T-C2P-04/11, M18): page size, orientation,
    /// margins, fit, and the rotation per input file (0–3
    /// quarter-turns clockwise).
    images_page_size: pdf_core::ImagesPageSize,
    images_orientation: pdf_core::ImagesOrientation,
    images_margin: pdf_core::ImagesMargin,
    images_fit: pdf_core::ImagesFit,
    images_rotations: HashMap<PathBuf, u8>,
    /// Watermark (T-EDT-04, M19) option state. Defaults are the
    /// spec defaults: text, Arial, 48 pt, grey `#808080`, no
    /// background, no shadow, 30% opacity, centred, 45° for text,
    /// under the page content, all pages.
    watermark_kind: WatermarkKindUi,
    watermark_text: String,
    watermark_font: String,
    watermark_font_size: u32,
    watermark_text_color: String,
    watermark_bg_color: String,
    watermark_shadow: bool,
    watermark_opacity: u8,
    watermark_transparency: WatermarkTransparencyUi,
    watermark_position: WatermarkPositionUi,
    watermark_rotation: u16,
    watermark_layer_over: bool,
    watermark_scope: WatermarkScopeUi,
    watermark_pages_text: String,
    watermark_image_path: Option<PathBuf>,
    /// Receiver for the native image picker (Watermark image).
    watermark_image_rx: Option<Receiver<Option<PathBuf>>>,
    /// Page Numbers (T-ORG-25, M19) option state. Defaults are the
    /// spec defaults: single pages, no cover, bottom centre,
    /// Recommended margin, all pages, start at 1, plain digits,
    /// Arial, Medium (12 pt), black, no background, no shadow,
    /// fully opaque.
    page_numbers_facing: bool,
    page_numbers_cover: bool,
    page_numbers_top: bool,
    page_numbers_align: StampAlignUi,
    page_numbers_margin: PageNumberMarginUi,
    page_numbers_pages_text: String,
    page_numbers_start_text: String,
    page_numbers_format: PageNumberFormatUi,
    page_numbers_custom: String,
    page_numbers_font: String,
    page_numbers_size: StampSizeUi,
    page_numbers_color: String,
    page_numbers_bg_color: String,
    page_numbers_shadow: bool,
    page_numbers_opacity: u8,
    /// Delete Pages (T-ORG-06, M19): the pages to remove, typed as
    /// a range ("1-3, 5"). Empty means nothing chosen yet.
    delete_pages_text: String,
    /// Extract Pages (T-ORG-05, M19): the pages to pull out, typed
    /// as a range, plus one-file vs one-file-per-page.
    extract_pages_text: String,
    extract_per_page: bool,
    /// Add Blank Page (T-ORG-07, M26) option state. Defaults are
    /// the spec defaults: at the end, one blank page, same size as
    /// the neighbouring page — opening the tool and pressing Run
    /// does exactly what M25 did.
    blank_position: BlankPositionUi,
    blank_page_text: String,
    blank_count_text: String,
    blank_size: job::BlankPageSize,
    /// Alternate & Mix (T-ORG-11, M26) option state. Defaults are
    /// the spec defaults: step 1, continue with the remaining
    /// files when one runs out.
    mix_step_text: String,
    mix_stop_when_exhausted: bool,
    /// Crop (T-EDT-03, M19): margins in millimetres (0 = no crop
    /// until the user defines one, per the spec) and the pages to
    /// crop (empty = all pages).
    crop_top_text: String,
    crop_bottom_text: String,
    crop_left_text: String,
    crop_right_text: String,
    crop_pages_text: String,
    /// Header & Footer (T-EDT-06, M19) option state. Defaults are
    /// the spec defaults: centred header/footer, Small (10 pt),
    /// black, 10 mm from the edge, all pages, same first page.
    header_text: String,
    footer_text: String,
    header_align: StampAlignUi,
    footer_align: StampAlignUi,
    header_footer_size: StampSizeUi,
    header_footer_color: String,
    header_footer_margin_text: String,
    header_footer_pages_text: String,
    header_footer_different_first: bool,
    /// Redact (T-SEC-11, M21) option state. The rectangle form
    /// holds millimetres from the page top-left; the stored rects
    /// are already converted to points (bottom-left origin) when
    /// the Add button is pressed, so the runner takes them as-is.
    redact_search: String,
    redact_match_case: bool,
    redact_find_phone: bool,
    redact_find_email: bool,
    redact_whole_page: bool,
    redact_pages_text: String,
    redact_rect_page_text: String,
    redact_rect_x_text: String,
    redact_rect_y_text: String,
    redact_rect_w_text: String,
    redact_rect_h_text: String,
    redact_rects: Vec<pdf_core::RedactRect>,
    redact_preview: Vec<pdf_core::RedactMatch>,
    redact_preview_ran: bool,
    /// Compare (T-VEW-02, M21) option state. Defaults are the spec
    /// defaults: side-by-side, sensitivity 50.
    compare_mode: CompareModeUi,
    compare_sensitivity: u8,
    /// Edit (T-EDT-01, M21) option state. Coordinates are
    /// millimetres from the page top-left, like the engine's
    /// `EditItem` fields; the freehand pad holds 0.0–1.0 strokes
    /// converted to millimetres when the item is added.
    edit_kind: EditKindUi,
    edit_page_text: String,
    edit_x_text: String,
    edit_y_text: String,
    edit_w_text: String,
    edit_h_text: String,
    edit_x2_text: String,
    edit_y2_text: String,
    edit_text: String,
    edit_font: String,
    edit_size_text: String,
    edit_color: String,
    edit_image_path: Option<PathBuf>,
    edit_image_rx: Option<Receiver<Option<PathBuf>>>,
    edit_items: Vec<pdf_core::EditItem>,
    edit_form_fields: Vec<String>,
    edit_form_values: HashMap<String, String>,
    /// Sign (T-EDT-07, M21) option state. Placement is
    /// millimetres from the page top-left; the draw pad holds
    /// 0.0–1.0 strokes shared with Edit freehand (one pad, one
    /// set of strokes — each panel consumes them its own way).
    sign_kind: SignKindUi,
    sign_name: String,
    sign_font: pdf_core::SignatureFont,
    sign_color: String,
    sign_image_path: Option<PathBuf>,
    sign_image_rx: Option<Receiver<Option<PathBuf>>>,
    sign_page_text: String,
    sign_x_text: String,
    sign_y_text: String,
    sign_width_text: String,
    sign_fields: Vec<pdf_core::SignField>,
    sign_field_kind: pdf_core::SignFieldKind,
    sign_field_page_text: String,
    sign_field_x_text: String,
    sign_field_y_text: String,
    sign_field_w_text: String,
    sign_field_text: String,
    /// M22 — PDF to SVG (T-CFP-06) page selection text (empty =
    /// all pages, same syntax as the other page fields).
    svg_selection_text: String,
    /// M22 — Digital Signature (T-SEC-08) option state. The
    /// certificate path is picked with the native dialog; the
    /// password is held only in memory for the run, never stored.
    digisign_cert_path: Option<PathBuf>,
    digisign_cert_rx: Option<Receiver<Option<PathBuf>>>,
    digisign_password: String,
    digisign_reason: String,
    digisign_location: String,
    digisign_visible: bool,
    digisign_invite_emails: String,
    digisign_invite_message: String,
    /// M22 — Redact (T-SEC-11): also remove document metadata
    /// (Info dict + XMP) when the run redacts.
    redact_metadata: bool,
    /// Shared draw pad strokes (Edit freehand + Sign draw).
    draw_pad: Vec<Vec<(f32, f32)>>,
    /// M20 — cached LibreOffice engine state, refreshed in
    /// `open_tool` for Office tools and in `open_settings`
    /// (never per frame: the check spawns `soffice --version`).
    office_status: Option<pdf_core::OfficeStatus>,
    /// M20 — the first-use LibreOffice download's state, plus the
    /// worker channel polled once per frame while downloading and
    /// the cancel flag for the worker thread.
    office_download: OfficeDownloadState,
    office_download_rx: Option<Receiver<OfficeWorkerMsg>>,
    office_download_cancel: Option<Arc<AtomicBool>>,
    /// M20 — result of the last "Check for updates" (the newest
    /// stable version, or the failure reason), plus its worker
    /// channel.
    office_update_result: Option<String>,
    office_update_rx: Option<Receiver<OfficeWorkerMsg>>,
    /// M20 — PDF-to-Office OCR toggles (one per tool page).
    pdf_to_word_ocr: bool,
    pdf_to_excel_ocr: bool,
    pdf_to_ppt_ocr: bool,
    /// M20 — PDF to Excel layout (false = one sheet, true = one
    /// sheet per page).
    excel_layout_multiple: bool,
    /// M20 — PDF/A level + allow-downgrade toggle.
    pdfa_level: pdf_core::PdfALevel,
    pdfa_allow_downgrade: bool,
    /// M20 — HTML to PDF source + options. `html_temp_input` is
    /// the temp file written for a pasted or downloaded page;
    /// `html_paste_written` is the paste text it was written from,
    /// so the file is only rewritten when the text changes.
    html_source: HtmlSourceUi,
    html_url_text: String,
    html_paste_text: String,
    html_paste_written: String,
    html_temp_input: Option<PathBuf>,
    html_fetching: bool,
    html_fetch_error: Option<String>,
    html_fetch_rx: Option<Receiver<OfficeWorkerMsg>>,
    /// M20 — HTML to PDF page options. Defaults are the spec
    /// defaults (A4, portrait, no margins, single long page on).
    html_page_size: pdf_core::HtmlPageSize,
    html_orientation: pdf_core::HtmlOrientation,
    html_margin: pdf_core::HtmlMargin,
    html_single_long: bool,
    /// Cached Tesseract availability for the Rotate page (M11c A3):
    /// `Some(true)` when `tesseract --version` runs, `Some(false)`
    /// when it does not, `None` before the page was ever opened.
    /// Refreshed in `open_tool` for T-ORG-09 (cheap, ~10 ms) so
    /// `options_ready` — called every frame — never spawns a
    /// process. `start_run` re-checks live as the second line of
    /// defence.
    rotate_tesseract_available: Option<bool>,
    /// Split (T-ORG-02) option state (M17). `split_ranges` is the
    /// user-defined list of ranges (one output file per range, or
    /// one file for all of them when `split_merge_ranges` is on);
    /// `split_range_input` is the typing buffer for the next range.
    /// `split_ranges_touched` records that the user defined ranges
    /// themselves — until then the spec default (one range covering
    /// all pages) is applied once the page count is known.
    split_mode_ui: SplitModeUi,
    split_ranges: Vec<(u32, u32)>,
    split_range_input: String,
    split_range_error: Option<String>,
    split_ranges_touched: bool,
    split_merge_ranges: bool,
    split_fixed_text: String,
    split_max_size_text: String,
    split_max_size_unit: SplitSizeUnit,
    split_compress_each: bool,
    /// Cached Split validation for the current panel state
    /// (`split_error` blocks the run; `split_unselected` is the
    /// warning list). Recomputed by `refresh_split_state` only when
    /// the mode, ranges, numbers, unit or first file's page count
    /// changes — the check reads the file, so never per frame.
    split_error: Option<String>,
    split_unselected: Vec<u32>,
    split_state_key: (
        SplitModeUi,
        Vec<(u32, u32)>,
        String,
        String,
        SplitSizeUnit,
        Option<u32>,
    ),
    /// Organize editor (T-ORG-03/04, M17): the working page list
    /// the editor grid shows and the run builds from. `organize_tool`
    /// + `organize_files_key` record which tool page and file list
    /// the entries were synced from; `organize_undo` is the undo
    /// stack (snapshots before each mutation, spec T-ORG-03 rule 8).
    organize_entries: Vec<OrganizeEditorEntry>,
    organize_selected: Option<usize>,
    organize_undo: Vec<Vec<OrganizeEditorEntry>>,
    organize_files_key: Vec<PathBuf>,
    organize_tool: Option<&'static str>,
    /// Output file name field, pre-filled with a sensible default (§5.3).
    output_name: String,
    /// Whether the user has typed a custom output name. A user-edited
    /// name is never overwritten by the automatic pre-fill.
    output_name_edited: bool,
    /// Output folder chosen by the user ("Choose folder"). `None` means
    /// the default: the first input's parent folder, or the home
    /// folder when no files are listed yet. Changing it only affects
    /// the next Run.
    output_dir: Option<PathBuf>,
    /// Receiver for the native folder picker (rfd, worker thread).
    folder_rx: Option<Receiver<Option<PathBuf>>>,
    /// M15: the pending folder pick is for the Settings default
    /// output folder (not the per-run folder of a tool page).
    folder_pick_for_settings: bool,
    /// Receiver for the native save dialog (rfd, worker thread).
    save_as_rx: Option<Receiver<Option<PathBuf>>>,
    /// The result a pending Save-as dialog is saving a copy of.
    save_as_for: Option<JobResult>,
    /// The last run failure, shown in the result area with a retry
    /// action (§5.4). `None` when the last run did not fail.
    last_error: Option<String>,
    /// Persisted usage data: favourites, recently used tools, recent
    /// files, dismissed promotions (Layer 5, `crate::storage`).
    usage: storage::Usage,
    /// Test hook (M7): when set, usage data is stored at this path
    /// instead of the real location, so tests stay hermetic.
    usage_path_override: Option<PathBuf>,
    /// M15: persisted application settings (language, default output
    /// folder, update channel — spec/architecture-spec.md §7). Loaded
    /// from disk at startup, saved on every change.
    settings: storage::Settings,
    /// Test hook (M15): when set, settings are stored at this path
    /// instead of the real location, so tests stay hermetic.
    settings_path_override: Option<PathBuf>,
    /// M15: cached Tesseract engine status for the Settings screen
    /// (resolved path + whether `--version` exits 0). Refreshed in
    /// `open_settings` only — the check spawns a child process, so
    /// the screen must never run it once per frame.
    settings_tesseract: Option<(PathBuf, bool)>,
    /// One-line notice shown on the current screen (stubs, refusals).
    notice: String,
    /// Interface language (spike C: English / Arabic / German).
    /// English is the spec default (arch §6.1, ui-spec §8.1).
    language: Language,
    /// Layout measurements from the last Home frame.
    measure: LayoutMeasurements,
    /// Whether the M11d theme has been applied to the context
    /// (once, on the first frame — `set_style` every frame would
    /// request a repaint every frame).
    theme_applied: bool,
    /// Output names whose rows are collapsed in the merged batch
    /// Auto-Rotate table (M11e). A collapsed file shows only its
    /// group header row (with a "(N pages hidden)" note); clicking
    /// the header expands it again. Empty by default — every file
    /// starts expanded so the whole batch is visible at once.
    rotation_collapsed_files: HashSet<String>,
}

impl Default for PdfApp {
    fn default() -> Self {
        // Usage data is loaded from disk at startup (§6): favourites,
        // recently used tools, and recent files survive restarts. A
        // missing or corrupt file loads as empty — never a crash.
        // Only registry-known ids enter the live favourites set.
        let usage = storage::load();
        // M15: settings load the same way (§7). A stored language
        // wins over the English default.
        let settings = storage::load_settings();
        let language = settings
            .language
            .as_deref()
            .and_then(Language::from_flag)
            .unwrap_or(Language::English);
        let favourites: HashSet<&'static str> = usage
            .favourites
            .iter()
            .filter_map(|id| tool_by_id(id).map(|t| t.id))
            .collect();
        Self {
            screen: Screen::Home,
            tool_files: HashMap::new(),
            favourites,
            results: HashMap::new(),
            job: None,
            picker_rx: None,
            picker_tool: None,
            picker_from_home: false,
            home_pending: None,
            meta_rx: None,
            meta_tx: None,
            page_thumbs: HashMap::new(),
            thumb_pages: HashMap::new(),
            thumb_failed: HashMap::new(),
            thumb_status: String::new(),
            palette_open: false,
            palette_query: String::new(),
            palette_selected: 0,
            palette_just_opened: false,
            home_search: String::new(),
            merge_blank_separator: false,
            merge_pages: HashMap::new(),
            merge_rotate: HashMap::new(),
            merge_error: None,
            compress_mode: CompressModeUi::default(),
            compress_quality: pdf_core::CompressQuality::Medium,
            compress_custom_quality: 85,
            compress_max_dpi: 150,
            compress_remove_unused: true,
            compress_keep_metadata: true,
            compress_keep_attachments: true,
            compress_target: 500 * 1024,
            protect_password: String::new(),
            protect_confirm: String::new(),
            protect_owner_password: String::new(),
            protect_current_password: String::new(),
            protect_strength: pdf_core::EncryptionStrength::default(),
            protect_allow_print: true,
            protect_allow_modify: true,
            protect_allow_copy: true,
            protect_allow_annotate: true,
            protect_allow_fill: true,
            protect_allow_accessibility: true,
            protect_allow_assemble: true,
            unlock_password: String::new(),
            ocr_available_languages: Vec::new(),
            ocr_selected_languages: vec!["eng".to_string()],
            pdf_images_dpi: 150.0,
            pdf_images_quality: 85,
            pdf_images_selection_text: String::new(),
            pdf_images_mode: pdf_core::PdfToImagesMode::default(),
            rotate_mode: RotateModeUi::default(),
            rotate_amount: pdf_core::Rotation::Cw90,
            rotate_selection_text: String::new(),
            rotate_scope: pdf_core::RotatePageFilter::All,
            rotate_per_page_angles: Vec::new(),
            images_page_size: pdf_core::ImagesPageSize::default(),
            images_orientation: pdf_core::ImagesOrientation::default(),
            images_margin: pdf_core::ImagesMargin::default(),
            images_fit: pdf_core::ImagesFit::default(),
            images_rotations: HashMap::new(),
            watermark_kind: WatermarkKindUi::default(),
            watermark_text: String::new(),
            watermark_font: "Arial".to_string(),
            watermark_font_size: 48,
            watermark_text_color: "#808080".to_string(),
            watermark_bg_color: String::new(),
            watermark_shadow: false,
            watermark_opacity: 30,
            watermark_transparency: WatermarkTransparencyUi::default(),
            watermark_position: WatermarkPositionUi::default(),
            watermark_rotation: 45,
            watermark_layer_over: false,
            watermark_scope: WatermarkScopeUi::default(),
            watermark_pages_text: String::new(),
            watermark_image_path: None,
            watermark_image_rx: None,
            page_numbers_facing: false,
            page_numbers_cover: false,
            page_numbers_top: false,
            page_numbers_align: StampAlignUi::default(),
            page_numbers_margin: PageNumberMarginUi::default(),
            page_numbers_pages_text: String::new(),
            page_numbers_start_text: "1".to_string(),
            page_numbers_format: PageNumberFormatUi::default(),
            page_numbers_custom: String::new(),
            page_numbers_font: "Arial".to_string(),
            page_numbers_size: StampSizeUi::default(),
            page_numbers_color: "#000000".to_string(),
            page_numbers_bg_color: String::new(),
            page_numbers_shadow: false,
            page_numbers_opacity: 100,
            delete_pages_text: String::new(),
            extract_pages_text: String::new(),
            extract_per_page: false,
            blank_position: BlankPositionUi::default(),
            blank_page_text: "1".to_string(),
            blank_count_text: "1".to_string(),
            blank_size: job::BlankPageSize::default(),
            mix_step_text: "1".to_string(),
            mix_stop_when_exhausted: false,
            crop_top_text: "0".to_string(),
            crop_bottom_text: "0".to_string(),
            crop_left_text: "0".to_string(),
            crop_right_text: "0".to_string(),
            crop_pages_text: String::new(),
            header_text: String::new(),
            footer_text: String::new(),
            header_align: StampAlignUi::default(),
            footer_align: StampAlignUi::default(),
            header_footer_size: StampSizeUi::Small,
            header_footer_color: "#000000".to_string(),
            header_footer_margin_text: "10".to_string(),
            header_footer_pages_text: String::new(),
            header_footer_different_first: false,
            redact_search: String::new(),
            redact_match_case: false,
            redact_find_phone: false,
            redact_find_email: false,
            redact_whole_page: false,
            redact_pages_text: String::new(),
            redact_rect_page_text: "1".to_string(),
            redact_rect_x_text: "10".to_string(),
            redact_rect_y_text: "10".to_string(),
            redact_rect_w_text: "50".to_string(),
            redact_rect_h_text: "20".to_string(),
            redact_rects: Vec::new(),
            redact_preview: Vec::new(),
            redact_preview_ran: false,
            compare_mode: CompareModeUi::default(),
            compare_sensitivity: 50,
            edit_kind: EditKindUi::default(),
            edit_page_text: "1".to_string(),
            edit_x_text: "20".to_string(),
            edit_y_text: "20".to_string(),
            edit_w_text: "50".to_string(),
            edit_h_text: "20".to_string(),
            edit_x2_text: "70".to_string(),
            edit_y2_text: "20".to_string(),
            edit_text: String::new(),
            edit_font: "Helvetica".to_string(),
            edit_size_text: "12".to_string(),
            edit_color: "#000000".to_string(),
            edit_image_path: None,
            edit_image_rx: None,
            edit_items: Vec::new(),
            edit_form_fields: Vec::new(),
            edit_form_values: HashMap::new(),
            sign_kind: SignKindUi::default(),
            sign_name: String::new(),
            sign_font: pdf_core::SignatureFont::default(),
            sign_color: "#000000".to_string(),
            sign_image_path: None,
            sign_image_rx: None,
            sign_page_text: "1".to_string(),
            sign_x_text: "20".to_string(),
            sign_y_text: "20".to_string(),
            sign_width_text: "60".to_string(),
            sign_fields: Vec::new(),
            sign_field_kind: pdf_core::SignFieldKind::Name,
            sign_field_page_text: "1".to_string(),
            sign_field_x_text: "20".to_string(),
            sign_field_y_text: "40".to_string(),
            sign_field_w_text: "60".to_string(),
            sign_field_text: String::new(),
            svg_selection_text: String::new(),
            digisign_cert_path: None,
            digisign_cert_rx: None,
            digisign_password: String::new(),
            digisign_reason: String::new(),
            digisign_location: String::new(),
            digisign_visible: false,
            digisign_invite_emails: String::new(),
            digisign_invite_message: String::new(),
            redact_metadata: false,
            draw_pad: Vec::new(),
            office_status: None,
            office_download: OfficeDownloadState::Idle,
            office_download_rx: None,
            office_download_cancel: None,
            office_update_result: None,
            office_update_rx: None,
            pdf_to_word_ocr: false,
            pdf_to_excel_ocr: false,
            pdf_to_ppt_ocr: false,
            excel_layout_multiple: false,
            pdfa_level: pdf_core::PdfALevel::A2b,
            pdfa_allow_downgrade: false,
            html_source: HtmlSourceUi::default(),
            html_url_text: String::new(),
            html_paste_text: String::new(),
            html_paste_written: String::new(),
            html_temp_input: None,
            html_fetching: false,
            html_fetch_error: None,
            html_fetch_rx: None,
            html_page_size: pdf_core::HtmlPageSize::default(),
            html_orientation: pdf_core::HtmlOrientation::default(),
            html_margin: pdf_core::HtmlMargin::default(),
            html_single_long: true,
            rotate_tesseract_available: None,
            split_mode_ui: SplitModeUi::default(),
            split_ranges: Vec::new(),
            split_range_input: String::new(),
            split_range_error: None,
            split_ranges_touched: false,
            split_merge_ranges: false,
            split_fixed_text: "1".to_string(),
            split_max_size_text: "1".to_string(),
            split_max_size_unit: SplitSizeUnit::Mb,
            split_compress_each: false,
            split_error: None,
            split_unselected: Vec::new(),
            split_state_key: (
                SplitModeUi::default(),
                Vec::new(),
                String::new(),
                String::new(),
                SplitSizeUnit::default(),
                None,
            ),
            organize_entries: Vec::new(),
            organize_selected: None,
            organize_undo: Vec::new(),
            organize_files_key: Vec::new(),
            organize_tool: None,
            output_name: String::new(),
            output_name_edited: false,
            output_dir: None,
            folder_rx: None,
            folder_pick_for_settings: false,
            save_as_rx: None,
            save_as_for: None,
            last_error: None,
            usage,
            usage_path_override: None,
            settings,
            settings_path_override: None,
            settings_tesseract: None,
            notice: String::new(),
            language,
            measure: LayoutMeasurements::default(),
            theme_applied: false,
            rotation_collapsed_files: HashSet::new(),
        }
    }
}

/// A section heading, right-aligned in RTL.
///
/// Mockup `.sec`: a 4 px accent bar in front of a strong 15 px
/// heading. The row is a `ui.horizontal` (sizes to its content —
/// a `with_layout` horizontal row inside a `ScrollArea` swallows
/// the full available height, see `rtl_row`) inside the same
/// `top_down` wrapper the old heading used, so RTL right-alignment
/// is unchanged: in RTL the heading comes first and the bar lands
/// at the far right. The tool-page title is the one 19 px heading
/// (mockup `.toolmain h2`) — see `section_heading_size`.
fn section_heading(ui: &mut egui::Ui, rtl: bool, text: &str) {
    section_heading_size(ui, rtl, text, 15.0);
}

/// [`section_heading`] with an explicit size (tool-page title: 19).
fn section_heading_size(ui: &mut egui::Ui, rtl: bool, text: &str, size: f32) {
    let align = if rtl {
        egui::Align::Max
    } else {
        egui::Align::Min
    };
    ui.with_layout(egui::Layout::top_down(align), |ui| {
        ui.horizontal(|ui| {
            let bar = |ui: &mut egui::Ui| {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(4.0, 18.0), egui::Sense::hover());
                ui.painter().rect_filled(rect, 2.0, ACCENT);
            };
            if rtl {
                ui.heading(egui::RichText::new(text).strong().size(size));
                bar(ui);
            } else {
                bar(ui);
                ui.heading(egui::RichText::new(text).strong().size(size));
            }
        });
    });
}

/// A small option-group heading: uppercase, light accent, with a
/// divider underneath (M11d, mockup Options panel).
fn option_group_heading(ui: &mut egui::Ui, rtl: bool, text: &str, color: egui::Color32) {
    let align = if rtl {
        egui::Align::Max
    } else {
        egui::Align::Min
    };
    ui.with_layout(egui::Layout::top_down(align), |ui| {
        ui.label(
            egui::RichText::new(text.to_uppercase())
                .small()
                .strong()
                .color(color),
        );
    });
    ui.separator();
    ui.add_space(4.0);
}

/// A one-line label, right-aligned in RTL (same reason as
/// [`section_heading`]).
fn aligned_label(ui: &mut egui::Ui, rtl: bool, text: &str) {
    let align = if rtl {
        egui::Align::Max
    } else {
        egui::Align::Min
    };
    ui.with_layout(egui::Layout::top_down(align), |ui| {
        ui.label(text);
    });
}

/// M21 — a small draw pad: drag inside the box to add strokes in
/// 0.0–1.0 coordinates (x across, y down from the top). Used by
/// Sign (draw a signature) and Edit (freehand strokes). The strokes
/// live in the caller's state; the pad only appends to them.
fn draw_pad_widget(ui: &mut egui::Ui, strokes: &mut Vec<Vec<(f32, f32)>>, ink: egui::Color32) {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(280.0, 120.0), egui::Sense::drag());
    if resp.drag_started() {
        strokes.push(Vec::new());
    }
    if resp.dragged() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let p = (
                ((pos.x - rect.min.x) / rect.width()).clamp(0.0, 1.0),
                ((pos.y - rect.min.y) / rect.height()).clamp(0.0, 1.0),
            );
            if let Some(stroke) = strokes.last_mut() {
                if stroke.last().copied() != Some(p) {
                    stroke.push(p);
                }
            }
        }
    }
    let painter = ui.painter();
    painter.rect_stroke(
        rect,
        4.0,
        egui::Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
        egui::StrokeKind::Middle,
    );
    for stroke in strokes.iter() {
        let points: Vec<egui::Pos2> = stroke
            .iter()
            .map(|(x, y)| egui::pos2(rect.min.x + x * rect.width(), rect.min.y + y * rect.height()))
            .collect();
        if points.len() >= 2 {
            painter.add(egui::Shape::line(points, egui::Stroke::new(2.0, ink)));
        }
    }
}

/// M21 — one-line summary of an Edit item for the item list:
/// the kind label plus the page it lands on.
fn edit_item_summary<'a>(
    item: &pdf_core::EditItem,
    at: &'a crate::i18n::AppStrings,
) -> (&'a str, u32) {
    match item {
        pdf_core::EditItem::Text { page, .. } => (at.edit_text_label, *page),
        pdf_core::EditItem::Image { page, .. } => (at.edit_kind_image, *page),
        pdf_core::EditItem::Rect { page, .. } => (at.edit_kind_rect, *page),
        pdf_core::EditItem::Ellipse { page, .. } => (at.edit_kind_ellipse, *page),
        pdf_core::EditItem::Line { page, .. } => (at.edit_kind_line, *page),
        pdf_core::EditItem::Arrow { page, .. } => (at.edit_kind_arrow, *page),
        pdf_core::EditItem::Freehand { page, .. } => (at.edit_kind_freehand, *page),
        pdf_core::EditItem::Highlight { page, .. } => (at.edit_kind_highlight, *page),
        pdf_core::EditItem::WhiteOut { page, .. } => (at.edit_kind_whiteout, *page),
    }
}

/// M21 — the localised label of a Sign field kind.
fn sign_field_kind_label<'a>(
    kind: pdf_core::SignFieldKind,
    at: &'a crate::i18n::AppStrings,
) -> &'a str {
    match kind {
        pdf_core::SignFieldKind::Name => at.sign_field_fullname,
        pdf_core::SignFieldKind::Initials => at.sign_field_initials,
        pdf_core::SignFieldKind::Date => at.sign_field_date,
        pdf_core::SignFieldKind::Text => at.sign_field_text,
    }
}



/// Format a page list compactly for a warning label (M17): runs of
/// consecutive pages collapse to `a-b`, singles stay bare —
/// `[4, 5, 6, 9]` becomes `"4-6, 9"`. Long lists are cut after 12
/// groups with `, ...` so the label never grows without bound.
fn format_page_list(pages: &[u32]) -> String {
    let mut groups: Vec<String> = Vec::new();
    let mut run: Option<(u32, u32)> = None;
    for page in pages {
        match run {
            Some((start, end)) if *page == end + 1 => run = Some((start, *page)),
            Some((start, end)) => {
                groups.push(if start == end {
                    format!("{start}")
                } else {
                    format!("{start}-{end}")
                });
                run = Some((*page, *page));
            }
            None => run = Some((*page, *page)),
        }
    }
    if let Some((start, end)) = run {
        groups.push(if start == end {
            format!("{start}")
        } else {
            format!("{start}-{end}")
        });
    }
    if groups.len() > 12 {
        groups.truncate(12);
        groups.push("...".to_string());
    }
    groups.join(", ")
}

impl PdfApp {
    /// Run `add` in an RTL context: a vertical layout with cross-align
    /// Max, which makes `Layout::prefer_right_to_left()` true, so every
    /// nested `ui.horizontal()` flips to right-to-left on its own
    /// (egui 0.37, `egui::Layout`). In LTR `add` runs directly. The
    /// wrapper is vertical, so it sizes to its content.
    ///
    /// Do NOT wrap an `egui::Grid` in this context: egui 0.37's Grid
    /// states "Grid not yet available for right-to-left layouts"
    /// (`egui-0.37.0/src/grid.rs`, `GridLayout::new`) and a grid inside
    /// the context panics on a NaN width. Grids stay in an LTR context
    /// and mirror by reversing their cell order (see `home_content`).
    fn rtl_context<R>(&mut self, ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
        if self.is_rtl() {
            ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| add(ui))
                .inner
        } else {
            add(ui)
        }
    }

    /// A horizontal row that flips direction in RTL (via
    /// [`Self::rtl_context`]). Sizes to its content, unlike
    /// `with_layout` with a horizontal layout, which inside a
    /// ScrollArea swallows the full available height and pushes
    /// everything below the fold (found the hard way in this spike).
    ///
    /// The row callback gets only `&mut Ui`: app state changes go
    /// through locals collected in the row (the `move_up`-style pattern
    /// already used for file rows), applied after the row returns.
    fn rtl_row<R>(
        &mut self,
        ui: &mut egui::Ui,
        add: impl FnOnce(&mut egui::Ui) -> R,
    ) -> egui::InnerResponse<R> {
        self.rtl_context(ui, |ui| ui.horizontal(add))
    }

    /// Current screen (for tests and the headless smoke path).
    pub fn screen(&self) -> Screen {
        self.screen
    }

    /// Current interface language (spike C).
    pub fn language(&self) -> Language {
        self.language
    }

    /// Whether the current language reads right-to-left.
    pub fn is_rtl(&self) -> bool {
        self.language.is_rtl()
    }

    /// The string table for the current language.
    pub fn t(&self) -> &'static i18n::Strings {
        i18n::strings(self.language)
    }

    /// Build an app in a given language (spike C: `--lang` flag, tests).
    pub fn with_language(language: Language) -> Self {
        Self {
            language,
            ..Self::default()
        }
    }

    /// Switch the interface language, applying immediately to the
    /// current screen (ui-spec §8.1). Spike scaffolding: the real
    /// switcher (§8.1) lists all 12 languages by native name; here the
    /// top-bar button cycles EN → AR → DE.
    ///
    /// M15: the choice is persisted in Settings, so it survives a
    /// restart (boss point 5 — Settings must work).
    pub fn set_language(&mut self, language: Language) {
        self.language = language;
        self.settings.language = Some(language.code().to_string());
        self.save_settings();
    }

    /// M16: the current theme, from persisted settings (Dark when
    /// nothing is stored — the app shipped dark-only until M16).
    pub fn theme(&self) -> Theme {
        Theme::from_name(&self.settings.theme)
    }

    /// M16: the palette for the current theme. Every hand-painted
    /// surface in the UI reads its colours from here, so switching
    /// the theme repaints the whole app.
    pub fn palette(&self) -> &'static Palette {
        self.theme().palette()
    }

    /// M16: switch the theme, applying it at once (the next frame
    /// re-runs [`apply_theme`] because `theme_applied` is cleared)
    /// and remembering it in `settings.json` across restarts.
    pub fn set_theme(&mut self, theme: Theme) {
        self.settings.theme = theme.name().to_string();
        self.save_settings();
        self.theme_applied = false;
    }

    /// M15: open the settings screen.
    pub fn open_settings(&mut self) {
        self.screen = Screen::Settings;
        self.palette_open = false;
        self.notice.clear();
        // Refresh the cached engine status once, here — never per
        // frame (the check spawns a child process).
        let bin = pdf_core::resolve_tesseract_binary();
        let runs = pdf_core::tesseract_runs(&bin);
        self.settings_tesseract = Some((bin, runs));
        // M20: same rule for the LibreOffice engine status shown
        // in the Settings Office section.
        self.refresh_office_status();
    }

    /// M15: persist settings now (to the test override path when one
    /// is set).
    fn save_settings(&self) {
        match &self.settings_path_override {
            Some(path) => storage::save_settings_to(&self.settings, path),
            None => storage::save_settings(&self.settings),
        }
    }

    /// Test hook (M15, tests only): store settings at `path` instead
    /// of the real location, so tests stay hermetic and never touch
    /// the user's real settings file.
    pub fn use_test_settings(&mut self, path: PathBuf) {
        self.settings_path_override = Some(path);
        self.settings = storage::Settings::default();
        self.language = Language::English;
    }

    /// M15: the persisted settings (language, default output folder,
    /// update channel).
    pub fn settings(&self) -> &storage::Settings {
        &self.settings
    }

    /// M15: set the default output folder (Settings screen). Takes
    /// effect on the next Run; a per-run folder picked on a tool page
    /// still wins for that run. Persisted at once.
    pub fn set_default_output_dir(&mut self, dir: Option<PathBuf>) {
        self.settings.default_output_dir = dir;
        self.save_settings();
    }

    /// M15: set the update channel (`"stable"` or `"beta"`).
    /// Persisted at once. Anything else is ignored.
    pub fn set_update_channel(&mut self, channel: &str) {
        if channel == "stable" || channel == "beta" {
            self.settings.update_channel = channel.to_string();
            self.save_settings();
        }
    }

    /// M15: clear the recent-files list (Settings screen). The
    /// favourites and recently-used tools are untouched. Persisted at
    /// once; the notice confirms it in the current language.
    pub fn clear_recent_files(&mut self) {
        self.usage.recent_files.clear();
        self.save_usage();
        self.notice = i18n::app_strings(self.language())
            .settings_recents_cleared
            .to_string();
    }

    /// M15: reset all settings to their defaults (Settings screen)
    /// and apply them at once (language back to English, no default
    /// output folder, stable channel). Persisted at once.
    pub fn reset_settings(&mut self) {
        self.settings = storage::Settings::default();
        self.language = Language::English;
        self.save_settings();
        // M16: the reset restores the Dark theme — re-apply the
        // visuals next frame, or the app would keep showing Light.
        self.theme_applied = false;
        self.notice.clear();
    }

    /// Cycle EN → AR → DE → EN (top-bar button, spike scaffolding).
    pub fn cycle_language(&mut self) {
        self.language = self.language.next();
    }

    /// Cancel-button action (§5.4): stop a running job, else go Home.
    fn cancel_action(&mut self) {
        if self.job.is_some() {
            self.cancel_run();
        } else {
            self.go_home();
        }
    }

    /// Files listed on a tool page.
    pub fn files_for(&self, tool_id: &str) -> &[InputFile] {
        self.tool_files
            .get(tool_id)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Whether a job is currently running.
    pub fn job_running(&self) -> bool {
        self.job.is_some()
    }

    /// Progress of the running job, if any.
    pub fn job_progress(&self) -> Option<f32> {
        self.job.as_ref().map(|j| j.progress)
    }

    /// Successful result for a tool, if its last run completed.
    pub fn result_for(&self, tool_id: &str) -> Option<&JobResult> {
        self.results.get(tool_id)
    }

    /// Layout measurements from the last Home frame.
    pub fn measurements(&self) -> LayoutMeasurements {
        self.measure
    }

    /// Whether any page thumbnail texture has been uploaded for the
    /// current tool page (M15: at least one page of one PDF rendered).
    pub fn thumbnail_ready(&self) -> bool {
        !self.page_thumbs.is_empty()
    }

    /// Human-readable thumbnail state.
    pub fn thumbnail_status(&self) -> &str {
        &self.thumb_status
    }

    /// M15: how many page thumbnails are rendered for `path`.
    pub fn page_thumb_count(&self, path: &Path) -> usize {
        self.page_thumbs
            .keys()
            .filter(|(p, _)| p.as_path() == path)
            .count()
    }

    /// M15: total pages known for `path` (`None` while the metadata
    /// worker has not reported the page count yet).
    pub fn thumb_page_total(&self, path: &Path) -> Option<u32> {
        self.thumb_pages.get(path).copied()
    }

    /// Whether the command palette is open.
    pub fn palette_open(&self) -> bool {
        self.palette_open
    }

    /// Is a tool favourited?
    pub fn is_favourite(&self, tool_id: &str) -> bool {
        self.favourites.contains(tool_id)
    }

    /// The current one-line notice, if any.
    pub fn notice(&self) -> &str {
        &self.notice
    }

    /// The last run failure, if the last run failed (§5.4).
    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// Persisted usage data (favourites, recents, recent files).
    pub fn usage(&self) -> &storage::Usage {
        &self.usage
    }

    /// Save usage data now (to the test override path when one is set).
    fn save_usage(&self) {
        match &self.usage_path_override {
            Some(path) => storage::save_to(&self.usage, path),
            None => storage::save(&self.usage),
        }
    }

    /// Test hook (M7, tests only): direct job output to `dir` instead
    /// of the default folder, so tests write into a temp directory.
    pub fn set_output_dir_for_test(&mut self, dir: PathBuf) {
        self.output_dir = Some(dir);
    }

    /// Test hooks (M9g, tests only): set the M9 options-panel state
    /// the way typing in the panels would, so kittest can drive a
    /// run end to end without simulating keystrokes.
    pub fn set_protect_options_for_test(
        &mut self,
        password: &str,
        confirm: &str,
        owner_password: &str,
        current_password: &str,
        strength: pdf_core::EncryptionStrength,
    ) {
        self.protect_password = password.to_string();
        self.protect_confirm = confirm.to_string();
        self.protect_owner_password = owner_password.to_string();
        self.protect_current_password = current_password.to_string();
        self.protect_strength = strength;
    }

    /// Test hook (M9g): set the Unlock password field.
    pub fn set_unlock_password_for_test(&mut self, password: &str) {
        self.unlock_password = password.to_string();
    }

    /// Test hook (M9g): set the picked OCR languages.
    pub fn set_ocr_languages_for_test(&mut self, languages: Vec<String>) {
        self.ocr_selected_languages = languages;
    }

    /// Test hook (M9g): set the PDF-to-Images resolution and JPEG quality.
    pub fn set_pdf_images_options_for_test(&mut self, dpi: f32, jpeg_quality: u8) {
        self.pdf_images_dpi = dpi;
        self.pdf_images_quality = jpeg_quality;
    }

    /// Test hook (M19): expose `options_ready` so kittest can
    /// assert the Run button is disabled for a given panel state.
    pub fn options_ready_for_test(&self, tool_id: &str) -> Option<String> {
        self.options_ready(tool_id)
    }

    /// Test hook (M9g): set the Rotate mode and manual amount.
    /// `auto = true` picks Auto-Rotate, otherwise Manual.
    pub fn set_rotate_options_for_test(&mut self, auto: bool, amount: pdf_core::Rotation) {
        self.rotate_mode = if auto {
            RotateModeUi::Auto
        } else {
            RotateModeUi::Manual
        };
        self.rotate_amount = amount;
    }

    /// Test hook (Auto-Rotate fix evidence, boss order 2026-12-17
    /// 14:50): put a finished Auto-Rotate result with synthetic
    /// per-page rows (osd / osd-retry / osd-majority / unchanged)
    /// and its notice on the Rotate screen, so a kittest can assert
    /// and screenshot the results table without a real scan whose
    /// OSD confidences would be machine-dependent. The rows are
    /// synthetic; the rendering path is the real one.
    pub fn set_rotation_result_for_test(
        &mut self,
        rows: Vec<pdf_core::PageRotationResult>,
        notice: String,
    ) {
        self.open_tool("T-ORG-09");
        self.notice = notice;
        self.results.insert(
            "T-ORG-09",
            JobResult {
                output_name: "scan-rotated.pdf".to_string(),
                path: PathBuf::from("scan-rotated.pdf"),
                output_size: 0,
                pages: Some(rows.len()),
                rotation_results: Some(rows),
                rotation_by_file: None,
                notes_by_file: None,
                all_paths: vec![PathBuf::from("scan-rotated.pdf")],
            },
        );
    }

    /// Test hook (M9g + M18): set the Compress quality level.
    /// Kept under the M9g name so the M9g kittest still compiles:
    /// `smaller = true` is Low, `false` is Medium.
    pub fn set_compress_smaller_for_test(&mut self, smaller: bool) {
        self.compress_mode = CompressModeUi::Quality;
        self.compress_quality = if smaller {
            pdf_core::CompressQuality::Low
        } else {
            pdf_core::CompressQuality::Medium
        };
    }

    /// Test hook (M18): set the Compress mode and quality directly.
    pub fn set_compress_options_for_test(
        &mut self,
        mode: CompressModeUi,
        quality: pdf_core::CompressQuality,
        max_dpi: u32,
        target: u64,
    ) {
        self.compress_mode = mode;
        self.compress_quality = quality;
        self.compress_max_dpi = max_dpi;
        self.compress_target = target;
    }

    /// Test hook (M18): set the Protect restrictions — which of the
    /// seven actions the output allows, in the order print, modify,
    /// copy, annotate, fill forms, accessibility extraction,
    /// assemble.
    pub fn set_protect_restrictions_for_test(&mut self, allow: [bool; 7]) {
        self.protect_allow_print = allow[0];
        self.protect_allow_modify = allow[1];
        self.protect_allow_copy = allow[2];
        self.protect_allow_annotate = allow[3];
        self.protect_allow_fill = allow[4];
        self.protect_allow_accessibility = allow[5];
        self.protect_allow_assemble = allow[6];
    }

    /// Test hook (M18): set the Merge per-file page selections and
    /// rotations, keyed by file path.
    pub fn set_merge_options_for_test(
        &mut self,
        pages: HashMap<PathBuf, String>,
        rotations: HashMap<PathBuf, u8>,
    ) {
        self.merge_pages = pages;
        self.merge_rotate = rotations;
    }

    /// Test hook (M18): set the Rotate page selection, scope and
    /// per-page angles.
    pub fn set_rotate_selection_for_test(
        &mut self,
        selection: &str,
        scope: pdf_core::RotatePageFilter,
        per_page: Vec<Option<pdf_core::Rotation>>,
    ) {
        self.rotate_mode = RotateModeUi::PerPage;
        self.rotate_selection_text = selection.to_string();
        self.rotate_scope = scope;
        self.rotate_per_page_angles = per_page;
    }

    /// Test hook (M18): set the PDF-to-Images selection and mode.
    pub fn set_pdf_images_selection_for_test(
        &mut self,
        selection: &str,
        mode: pdf_core::PdfToImagesMode,
    ) {
        self.pdf_images_selection_text = selection.to_string();
        self.pdf_images_mode = mode;
    }

    /// Test hook (M19): set the Watermark panel state from engine
    /// options, the way typing in the panel would. The transparency
    /// preset follows the opacity when it names one (100/75/50/25),
    /// otherwise Custom; the rotation for a text watermark defaults
    /// to 45° in the panel, so a text watermark with rotation 0°
    /// keeps 0° here because the options carry it explicitly.
    pub fn set_watermark_options_for_test(&mut self, options: pdf_core::WatermarkOptions) {
        match options.kind {
            pdf_core::WatermarkKind::Text => {
                self.watermark_kind = WatermarkKindUi::Text;
                self.watermark_text = options.text.clone();
            }
            pdf_core::WatermarkKind::Image => {
                self.watermark_kind = WatermarkKindUi::Image;
                self.watermark_image_path = options.image_path.clone();
            }
        }
        self.watermark_font = options.font.clone();
        self.watermark_font_size = options.font_size_pt as u32;
        self.watermark_text_color = options.text_color.clone();
        self.watermark_bg_color = options.bg_color.clone().unwrap_or_default();
        self.watermark_shadow = options.shadow;
        self.watermark_opacity = (options.opacity * 100.0).round() as u8;
        self.watermark_transparency = match self.watermark_opacity {
            100 => WatermarkTransparencyUi::None,
            75 => WatermarkTransparencyUi::P75,
            50 => WatermarkTransparencyUi::P50,
            25 => WatermarkTransparencyUi::P25,
            _ => WatermarkTransparencyUi::Custom,
        };
        self.watermark_position = match options.position {
            pdf_core::WatermarkPosition::TopLeft => WatermarkPositionUi::TopLeft,
            pdf_core::WatermarkPosition::TopCenter => WatermarkPositionUi::TopCenter,
            pdf_core::WatermarkPosition::TopRight => WatermarkPositionUi::TopRight,
            pdf_core::WatermarkPosition::MiddleLeft => WatermarkPositionUi::MiddleLeft,
            pdf_core::WatermarkPosition::Center => WatermarkPositionUi::Center,
            pdf_core::WatermarkPosition::MiddleRight => WatermarkPositionUi::MiddleRight,
            pdf_core::WatermarkPosition::BottomLeft => WatermarkPositionUi::BottomLeft,
            pdf_core::WatermarkPosition::BottomCenter => WatermarkPositionUi::BottomCenter,
            pdf_core::WatermarkPosition::BottomRight => WatermarkPositionUi::BottomRight,
            pdf_core::WatermarkPosition::Mosaic => WatermarkPositionUi::Mosaic,
        };
        self.watermark_rotation = options.rotation_deg;
        self.watermark_layer_over = matches!(options.layer, pdf_core::WatermarkLayer::Over);
        match &options.scope {
            pdf_core::WatermarkScope::All => {
                self.watermark_scope = WatermarkScopeUi::All;
                self.watermark_pages_text = String::new();
            }
            pdf_core::WatermarkScope::Pages(selection) => {
                self.watermark_scope = WatermarkScopeUi::Pages;
                self.watermark_pages_text = format_page_selection(selection);
            }
            pdf_core::WatermarkScope::FirstOnly => {
                self.watermark_scope = WatermarkScopeUi::FirstOnly;
                self.watermark_pages_text = String::new();
            }
            pdf_core::WatermarkScope::AllButFirst => {
                self.watermark_scope = WatermarkScopeUi::AllButFirst;
                self.watermark_pages_text = String::new();
            }
        }
    }


    /// Test hook (M21): set the Redact panel state from engine
    /// options, the way typing in the panel would. The page range
    /// follows the selection (empty = all pages); whole-page is on
    /// when the options name at least one whole page.
    pub fn set_redact_options_for_test(&mut self, options: pdf_core::RedactOptions) {
        self.redact_search = options.search_text;
        self.redact_match_case = options.match_case;
        self.redact_find_phone = options.find_phone;
        self.redact_find_email = options.find_email;
        self.redact_rects = options.rects;
        self.redact_whole_page = !options.whole_pages.is_empty();
        self.redact_pages_text = format_page_selection(&options.selection);
        self.redact_metadata = options.redact_metadata;
    }

    /// Test hook (M21): set the Compare panel state from engine
    /// options.
    pub fn set_compare_options_for_test(&mut self, options: pdf_core::CompareOptions) {
        self.compare_mode = match options.mode {
            pdf_core::CompareMode::SideBySide => CompareModeUi::SideBySide,
            pdf_core::CompareMode::Overlay => CompareModeUi::Overlay,
        };
        self.compare_sensitivity = options.sensitivity;
    }

    /// Test hook (M21): set the Edit panel state from engine
    /// options — the item list and the form values.
    pub fn set_edit_options_for_test(&mut self, options: pdf_core::EditOptions) {
        self.edit_items = options.items;
        self.edit_form_fields = options
            .form_values
            .iter()
            .map(|(n, _)| n.clone())
            .collect();
        self.edit_form_values = options.form_values.into_iter().collect();
    }

    /// Test hook (M21): set the Sign panel state from engine
    /// options — kind, name, font, colour, image, pad strokes,
    /// placement and fields.
    pub fn set_sign_options_for_test(&mut self, options: pdf_core::SignOptions) {
        if let Some(placement) = options.signature {
            self.sign_page_text = placement.page.to_string();
            self.sign_x_text = placement.x_mm.to_string();
            self.sign_y_text = placement.y_mm.to_string();
            self.sign_width_text = placement.width_mm.to_string();
            self.sign_color = format!(
                "#{:02X}{:02X}{:02X}",
                (placement.color.0.clamp(0.0, 1.0) * 255.0).round() as u8,
                (placement.color.1.clamp(0.0, 1.0) * 255.0).round() as u8,
                (placement.color.2.clamp(0.0, 1.0) * 255.0).round() as u8,
            );
            match placement.kind {
                pdf_core::SignatureKind::Typed { text, font } => {
                    self.sign_kind = SignKindUi::Type;
                    self.sign_name = text;
                    self.sign_font = font;
                }
                pdf_core::SignatureKind::Drawn { strokes } => {
                    self.sign_kind = SignKindUi::Draw;
                    self.draw_pad = strokes;
                }
                pdf_core::SignatureKind::Image { path } => {
                    self.sign_kind = SignKindUi::Upload;
                    self.sign_image_path = Some(path);
                }
            }
        }
        self.sign_fields = options.fields;
    }

    /// Test hook (M22): set the PDF to SVG panel state — the
    /// page selection text (empty = all pages).
    pub fn set_svg_selection_for_test(&mut self, text: &str) {
        self.svg_selection_text = text.to_string();
    }

    /// Test hook (M22): set the Digital Signature panel state —
    /// certificate path, password, reason, location and whether a
    /// visible mark is drawn (placed with the Sign panel's
    /// placement fields, see `set_sign_options_for_test`).
    pub fn set_digisign_options_for_test(
        &mut self,
        cert_path: std::path::PathBuf,
        password: &str,
        reason: &str,
        location: &str,
        visible: bool,
    ) {
        self.digisign_cert_path = Some(cert_path);
        self.digisign_password = password.to_string();
        self.digisign_reason = reason.to_string();
        self.digisign_location = location.to_string();
        self.digisign_visible = visible;
    }

    /// Test hook (M22): the Sign panel's current placement
    /// (page, x mm, y mm, width mm) — the kittest drag asserts the
    /// drag wrote the fields back.
    pub fn sign_placement_for_test(&self) -> (u32, f32, f32, f32) {
        (
            self.sign_page_text.trim().parse().unwrap_or(1).max(1),
            self.sign_x_text.trim().parse().unwrap_or(20.0),
            self.sign_y_text.trim().parse().unwrap_or(20.0),
            self.sign_width_text.trim().parse::<f32>().unwrap_or(60.0),
        )
    }

    /// Test hook (M22): set the Sign panel's invite fields — the
    /// comma-separated invitee e-mails and the message. Empty
    /// e-mails means no invitation (no second output).
    pub fn set_sign_invite_for_test(&mut self, emails: &str, message: &str) {
        self.digisign_invite_emails = emails.to_string();
        self.digisign_invite_message = message.to_string();
    }

    /// Test hook (M21): set the Scan page size (the Images-to-PDF
    /// panel state Scan shares).
    pub fn set_scan_options_for_test(&mut self, page_size: pdf_core::ImagesPageSize) {
        self.images_page_size = page_size;
    }

    /// Test hook (M19): set the Page Numbers panel state from engine
    /// options.
    pub fn set_page_numbers_options_for_test(&mut self, options: pdf_core::PageNumberOptions) {
        self.page_numbers_facing =
            matches!(options.mode, pdf_core::PageNumberMode::Facing);
        self.page_numbers_cover = options.cover_first;
        self.page_numbers_top =
            matches!(options.valign, pdf_core::StampVAlign::Top);
        self.page_numbers_align = match options.halign {
            pdf_core::StampHAlign::Left => StampAlignUi::Left,
            pdf_core::StampHAlign::Center => StampAlignUi::Center,
            pdf_core::StampHAlign::Right => StampAlignUi::Right,
        };
        self.page_numbers_margin = match options.margin {
            pdf_core::NumberMargin::Small => PageNumberMarginUi::Small,
            pdf_core::NumberMargin::Recommended => PageNumberMarginUi::Recommended,
            pdf_core::NumberMargin::Big => PageNumberMarginUi::Big,
        };
        self.page_numbers_pages_text = format_page_selection(&options.selection);
        self.page_numbers_start_text = options.start.to_string();
        match options.format {
            pdf_core::NumberFormat::Digits => {
                self.page_numbers_format = PageNumberFormatUi::Digits;
                self.page_numbers_custom = String::new();
            }
            pdf_core::NumberFormat::PageN => {
                self.page_numbers_format = PageNumberFormatUi::PageN;
                self.page_numbers_custom = String::new();
            }
            pdf_core::NumberFormat::PageNOfP => {
                self.page_numbers_format = PageNumberFormatUi::PageNOfP;
                self.page_numbers_custom = String::new();
            }
            pdf_core::NumberFormat::Custom => {
                self.page_numbers_format = PageNumberFormatUi::Custom;
                self.page_numbers_custom = options.custom_text.clone();
            }
        }
        self.page_numbers_font = options.font.clone();
        self.page_numbers_size = match options.font_size {
            pdf_core::StampFontSize::Small => StampSizeUi::Small,
            pdf_core::StampFontSize::Medium => StampSizeUi::Medium,
            pdf_core::StampFontSize::Large => StampSizeUi::Large,
        };
        self.page_numbers_color = options.text_color.clone();
        self.page_numbers_bg_color = options.bg_color.clone().unwrap_or_default();
        self.page_numbers_shadow = options.shadow;
        self.page_numbers_opacity = (options.opacity * 100.0).round() as u8;
    }

    /// Test hook (M19): set the Delete Pages selection text.
    pub fn set_delete_pages_for_test(&mut self, text: &str) {
        self.delete_pages_text = text.to_string();
    }

    /// Test hook (M19): set the Extract Pages selection text and the
    /// one-file-per-page toggle.
    pub fn set_extract_pages_for_test(&mut self, text: &str, per_page: bool) {
        self.extract_pages_text = text.to_string();
        self.extract_per_page = per_page;
    }

    /// Test hook (M19): set the Crop panel state from engine options.
    pub fn set_crop_options_for_test(&mut self, options: pdf_core::CropOptions) {
        self.crop_top_text = trim_margin_text(options.margins_mm.top);
        self.crop_bottom_text = trim_margin_text(options.margins_mm.bottom);
        self.crop_left_text = trim_margin_text(options.margins_mm.left);
        self.crop_right_text = trim_margin_text(options.margins_mm.right);
        self.crop_pages_text = format_page_selection(&options.selection);
    }

    /// Test hook (M19): set the Header & Footer panel state from
    /// engine options.
    pub fn set_header_footer_options_for_test(&mut self, options: pdf_core::HeaderFooterOptions) {
        self.header_text = options.header.clone();
        self.footer_text = options.footer.clone();
        self.header_align = match options.header_align {
            pdf_core::StampHAlign::Left => StampAlignUi::Left,
            pdf_core::StampHAlign::Center => StampAlignUi::Center,
            pdf_core::StampHAlign::Right => StampAlignUi::Right,
        };
        self.footer_align = match options.footer_align {
            pdf_core::StampHAlign::Left => StampAlignUi::Left,
            pdf_core::StampHAlign::Center => StampAlignUi::Center,
            pdf_core::StampHAlign::Right => StampAlignUi::Right,
        };
        self.header_footer_size = match options.font_size {
            pdf_core::StampFontSize::Small => StampSizeUi::Small,
            pdf_core::StampFontSize::Medium => StampSizeUi::Medium,
            pdf_core::StampFontSize::Large => StampSizeUi::Large,
        };
        self.header_footer_color = options.color.clone();
        self.header_footer_margin_text = trim_margin_text(options.margin_mm);
        self.header_footer_pages_text = format_page_selection(&options.selection);
        self.header_footer_different_first = options.different_first;
    }

    /// Test hook (M20): set the PDF/A panel state.
    pub fn set_pdfa_options_for_test(&mut self, level: pdf_core::PdfALevel, allow_downgrade: bool) {
        self.pdfa_level = level;
        self.pdfa_allow_downgrade = allow_downgrade;
    }

    /// Test hook (M20): set the PDF-to-Office OCR toggle for one tool.
    pub fn set_office_ocr_for_test(&mut self, tool_id: &str, ocr: bool) {
        match tool_id {
            "T-CFP-07" => self.pdf_to_word_ocr = ocr,
            "T-CFP-08" => self.pdf_to_excel_ocr = ocr,
            "T-CFP-16" => self.pdf_to_ppt_ocr = ocr,
            _ => {}
        }
    }

    /// Test hook (M20): set the PDF-to-Excel layout (false = one sheet).
    pub fn set_excel_layout_for_test(&mut self, multiple: bool) {
        self.excel_layout_multiple = multiple;
    }

    /// Test hook (M20): set the HTML-to-PDF page options.
    pub fn set_html_options_for_test(&mut self, options: pdf_core::HtmlToPdfOptions) {
        self.html_page_size = options.page_size;
        self.html_orientation = options.orientation;
        self.html_margin = options.margin;
        self.html_single_long = options.single_long_page;
    }

    /// Test hook (M20): set the HTML source tab ("url" / "paste" /
    /// anything else = file) and its text.
    pub fn set_html_source_for_test(&mut self, source: &str, text: &str) {
        match source {
            "url" => {
                self.html_source = HtmlSourceUi::Url;
                self.html_url_text = text.to_string();
            }
            "paste" => {
                self.html_source = HtmlSourceUi::Paste;
                self.html_paste_text = text.to_string();
            }
            _ => {
                self.html_source = HtmlSourceUi::File;
            }
        }
    }

    /// Test hook (M20): set the cached LibreOffice status directly
    /// (the real `open_tool` refresh runs `soffice --version`).
    pub fn set_office_status_for_test(&mut self, status: pdf_core::OfficeStatus) {
        self.office_status = Some(status);
    }

    /// Watermark (M19): resolve the panel state to engine options.
    /// `Err` carries the localised reason shown in the panel and on
    /// the Run button — empty text with Text kind, no image with
    /// Image kind, or a colour that is not `#RRGGBB`.
    fn resolve_watermark(&self) -> Result<pdf_core::WatermarkOptions, String> {
        let at = crate::i18n::app_strings(self.language());
        let kind = match self.watermark_kind {
            WatermarkKindUi::Text => {
                if self.watermark_text.trim().is_empty() {
                    return Err(at.watermark_need_text.to_string());
                }
                pdf_core::WatermarkKind::Text
            }
            WatermarkKindUi::Image => {
                if self.watermark_image_path.is_none() {
                    return Err(at.watermark_need_image.to_string());
                }
                pdf_core::WatermarkKind::Image
            }
        };
        if pdf_core::parse_hex_color(&self.watermark_text_color).is_none() {
            return Err(at.bad_color.to_string());
        }
        let bg_color = if self.watermark_bg_color.trim().is_empty() {
            None
        } else if pdf_core::parse_hex_color(&self.watermark_bg_color).is_some() {
            Some(self.watermark_bg_color.trim().to_string())
        } else {
            return Err(at.bad_color.to_string());
        };
        let scope = match self.watermark_scope {
            WatermarkScopeUi::All => pdf_core::WatermarkScope::All,
            WatermarkScopeUi::Pages => {
                pdf_core::WatermarkScope::Pages(parse_pages_field(&self.watermark_pages_text)?)
            }
            WatermarkScopeUi::FirstOnly => pdf_core::WatermarkScope::FirstOnly,
            WatermarkScopeUi::AllButFirst => pdf_core::WatermarkScope::AllButFirst,
        };
        Ok(pdf_core::WatermarkOptions {
            kind,
            text: self.watermark_text.clone(),
            image_path: self.watermark_image_path.clone(),
            font: self.watermark_font.clone(),
            font_size_pt: self.watermark_font_size as f32,
            text_color: self.watermark_text_color.trim().to_string(),
            bg_color,
            shadow: self.watermark_shadow,
            opacity: (self.watermark_opacity as f32 / 100.0).clamp(0.1, 1.0),
            position: match self.watermark_position {
                WatermarkPositionUi::TopLeft => pdf_core::WatermarkPosition::TopLeft,
                WatermarkPositionUi::TopCenter => pdf_core::WatermarkPosition::TopCenter,
                WatermarkPositionUi::TopRight => pdf_core::WatermarkPosition::TopRight,
                WatermarkPositionUi::MiddleLeft => pdf_core::WatermarkPosition::MiddleLeft,
                WatermarkPositionUi::Center => pdf_core::WatermarkPosition::Center,
                WatermarkPositionUi::MiddleRight => pdf_core::WatermarkPosition::MiddleRight,
                WatermarkPositionUi::BottomLeft => pdf_core::WatermarkPosition::BottomLeft,
                WatermarkPositionUi::BottomCenter => pdf_core::WatermarkPosition::BottomCenter,
                WatermarkPositionUi::BottomRight => pdf_core::WatermarkPosition::BottomRight,
                WatermarkPositionUi::Mosaic => pdf_core::WatermarkPosition::Mosaic,
            },
            rotation_deg: self.watermark_rotation,
            layer: if self.watermark_layer_over {
                pdf_core::WatermarkLayer::Over
            } else {
                pdf_core::WatermarkLayer::Under
            },
            scope,
            image_width_pct: 50.0,
        })
    }


    /// Redact (M21): resolve the panel state to engine options.
    /// `Err` carries the localised reason: a bad page range, an
    /// unreadable first input (for whole-page), or nothing to
    /// redact at all. The whole-page list is resolved against the
    /// real page count here, so the runner never redacts a page
    /// that does not exist.
    fn resolve_redact(&self) -> Result<pdf_core::RedactOptions, String> {
        let at = crate::i18n::app_strings(self.language());
        let selection = if self.redact_pages_text.trim().is_empty() {
            pdf_core::PageSelection::All
        } else {
            parse_pages_field(&self.redact_pages_text)?
        };
        let whole_pages = if self.redact_whole_page {
            match self.files_for("T-SEC-11").first() {
                Some(first) => match pdf_core::open_and_validate(&first.path) {
                    Ok(info) => selection
                        .resolve(info.page_count as u32, &first.path)
                        .map_err(|e| job::map_error_in(&e, self.language()))?,
                    Err(e) => return Err(job::map_error_in(&e, self.language())),
                },
                None => Vec::new(),
            }
        } else {
            Vec::new()
        };
        let options = pdf_core::RedactOptions {
            search_text: self.redact_search.trim().to_string(),
            match_case: self.redact_match_case,
            find_phone: self.redact_find_phone,
            find_email: self.redact_find_email,
            rects: self.redact_rects.clone(),
            whole_pages,
            selection,
            redact_metadata: self.redact_metadata,
        };
        let has_work = !options.search_text.is_empty()
            || options.find_phone
            || options.find_email
            || !options.rects.is_empty()
            || !options.whole_pages.is_empty()
            || options.redact_metadata;
        if !has_work {
            return Err(at.redact_need_work.to_string());
        }
        Ok(options)
    }

    /// Compare (M21): resolve the panel state to engine options.
    /// No validation needed — the controls only offer valid values.
    fn resolve_compare(&self) -> pdf_core::CompareOptions {
        pdf_core::CompareOptions {
            mode: match self.compare_mode {
                CompareModeUi::SideBySide => pdf_core::CompareMode::SideBySide,
                CompareModeUi::Overlay => pdf_core::CompareMode::Overlay,
            },
            sensitivity: self.compare_sensitivity,
        }
    }

    /// Edit (M21): resolve the panel state to engine options.
    /// `Err` carries the localised reason: nothing to add yet (no
    /// items and no form values). Empty form values are dropped, so
    /// a field the user left blank does not count as work.
    fn resolve_edit(&self) -> Result<pdf_core::EditOptions, String> {
        let at = crate::i18n::app_strings(self.language());
        let form_values: Vec<(String, String)> = self
            .edit_form_fields
            .iter()
            .filter_map(|name| {
                self.edit_form_values
                    .get(name)
                    .map(|v| (name.clone(), v.clone()))
            })
            .filter(|(_, v)| !v.trim().is_empty())
            .collect();
        let options = pdf_core::EditOptions {
            items: self.edit_items.clone(),
            form_values,
        };
        if options.items.is_empty() && options.form_values.is_empty() {
            return Err(at.edit_need_work.to_string());
        }
        Ok(options)
    }

    /// Edit (M21): build the item the panel form currently
    /// describes. Numbers that do not parse fall back to the
    /// panel defaults (page 1, 20 mm, 50 x 20 mm, 12 pt) — only a
    /// missing text / image / drawing is an error, and a bad colour
    /// is reported with the localised colour message. Freehand is
    /// NOT built here: one pad stroke becomes one item, so the Add
    /// button builds those directly (see `add_edit_freehand`).
    fn resolve_edit_item(&self) -> Result<pdf_core::EditItem, String> {
        let at = crate::i18n::app_strings(self.language());
        let page: u32 = self.edit_page_text.trim().parse().unwrap_or(1).max(1);
        let x_mm: f32 = self.edit_x_text.trim().parse().unwrap_or(20.0);
        let y_mm: f32 = self.edit_y_text.trim().parse().unwrap_or(20.0);
        let w_mm: f32 = self.edit_w_text.trim().parse::<f32>().unwrap_or(50.0).max(0.0);
        let h_mm: f32 = self.edit_h_text.trim().parse::<f32>().unwrap_or(20.0).max(0.0);
        let color = pdf_core::parse_hex_color_m21(&self.edit_color)
            .ok_or_else(|| at.bad_color.to_string())?;
        match self.edit_kind {
            EditKindUi::Text => {
                if self.edit_text.trim().is_empty() {
                    return Err(at.edit_need_work.to_string());
                }
                Ok(pdf_core::EditItem::Text {
                    page,
                    x_mm,
                    y_mm,
                    text: self.edit_text.clone(),
                    font: self.edit_font.clone(),
                    size_pt: self.edit_size_text.trim().parse::<f32>().unwrap_or(12.0).max(1.0),
                    color,
                })
            }
            EditKindUi::Image => {
                let Some(path) = self.edit_image_path.clone() else {
                    return Err(at.edit_need_work.to_string());
                };
                Ok(pdf_core::EditItem::Image {
                    page,
                    x_mm,
                    y_mm,
                    w_mm,
                    h_mm,
                    path,
                })
            }
            EditKindUi::Rect => Ok(pdf_core::EditItem::Rect {
                page,
                x_mm,
                y_mm,
                w_mm,
                h_mm,
                color,
                fill: false,
                width_pt: 1.5,
            }),
            EditKindUi::Ellipse => Ok(pdf_core::EditItem::Ellipse {
                page,
                x_mm,
                y_mm,
                w_mm,
                h_mm,
                color,
                fill: false,
                width_pt: 1.5,
            }),
            EditKindUi::Line | EditKindUi::Arrow => {
                let x2_mm: f32 = self.edit_x2_text.trim().parse().unwrap_or(70.0);
                let y2_mm: f32 = self.edit_y2_text.trim().parse().unwrap_or(20.0);
                if self.edit_kind == EditKindUi::Line {
                    Ok(pdf_core::EditItem::Line {
                        page,
                        x1_mm: x_mm,
                        y1_mm: y_mm,
                        x2_mm,
                        y2_mm,
                        color,
                        width_pt: 1.5,
                    })
                } else {
                    Ok(pdf_core::EditItem::Arrow {
                        page,
                        x1_mm: x_mm,
                        y1_mm: y_mm,
                        x2_mm,
                        y2_mm,
                        color,
                        width_pt: 1.5,
                    })
                }
            }
            EditKindUi::Freehand => Err(at.edit_need_work.to_string()),
            EditKindUi::Highlight => Ok(pdf_core::EditItem::Highlight {
                page,
                x_mm,
                y_mm,
                w_mm,
                h_mm,
                color,
            }),
            EditKindUi::WhiteOut => Ok(pdf_core::EditItem::WhiteOut {
                page,
                x_mm,
                y_mm,
                w_mm,
                h_mm,
            }),
        }
    }

    /// Edit (M21): turn the pad strokes into one Freehand item per
    /// stroke, in millimetres on `page`. Returns `false` when there
    /// is nothing to add (no strokes, or the first input's page
    /// size cannot be read) — the caller reports that as "nothing
    /// to add" instead of adding an empty item.
    fn add_edit_freehand(&mut self, page: u32) -> bool {
        let Some(first) = self.files_for("T-EDT-01").first().cloned() else {
            return false;
        };
        let Ok((w_pt, h_pt)) = pdf_core::page_size_pt(&first.path, page) else {
            return false;
        };
        let w_mm = w_pt / pdf_core::MM_TO_PT;
        let h_mm = h_pt / pdf_core::MM_TO_PT;
        let color = match pdf_core::parse_hex_color_m21(&self.edit_color) {
            Some(c) => c,
            None => return false,
        };
        let mut added = false;
        for stroke in self.draw_pad.clone() {
            let points: Vec<(f32, f32)> = stroke
                .iter()
                .map(|(x, y)| (x * w_mm, y * h_mm))
                .collect();
            if points.len() >= 2 {
                self.edit_items.push(pdf_core::EditItem::Freehand {
                    page,
                    points_mm: points,
                    color,
                    width_pt: 1.5,
                });
                added = true;
            }
        }
        if added {
            self.draw_pad.clear();
        }
        added
    }

    /// Sign (M21): resolve the panel state to engine options.
    /// `Err` carries the localised reason: a bad colour, or nothing
    /// to place yet (no signature and no fields). A typed signature
    /// with an empty name, a draw with no strokes, or an upload
    /// with no image counts as "no signature" — the fields alone
    /// can still carry the run.
    fn resolve_sign(&self) -> Result<pdf_core::SignOptions, String> {
        let at = crate::i18n::app_strings(self.language());
        let color = pdf_core::parse_hex_color_m21(&self.sign_color)
            .ok_or_else(|| at.bad_color.to_string())?;
        let page: u32 = self.sign_page_text.trim().parse().unwrap_or(1).max(1);
        let x_mm: f32 = self.sign_x_text.trim().parse().unwrap_or(20.0);
        let y_mm: f32 = self.sign_y_text.trim().parse().unwrap_or(20.0);
        let width_mm: f32 = self.sign_width_text.trim().parse::<f32>().unwrap_or(60.0).max(1.0);
        let signature = match self.sign_kind {
            SignKindUi::Type => {
                if self.sign_name.trim().is_empty() {
                    None
                } else {
                    Some(pdf_core::SignaturePlacement {
                        page,
                        x_mm,
                        y_mm,
                        width_mm,
                        kind: pdf_core::SignatureKind::Typed {
                            text: self.sign_name.trim().to_string(),
                            font: self.sign_font,
                        },
                        color,
                    })
                }
            }
            SignKindUi::Draw => {
                let strokes: Vec<Vec<(f32, f32)>> = self
                    .draw_pad
                    .iter()
                    .filter(|s| s.len() >= 2)
                    .cloned()
                    .collect();
                if strokes.is_empty() {
                    None
                } else {
                    Some(pdf_core::SignaturePlacement {
                        page,
                        x_mm,
                        y_mm,
                        width_mm,
                        kind: pdf_core::SignatureKind::Drawn { strokes },
                        color,
                    })
                }
            }
            SignKindUi::Upload => match &self.sign_image_path {
                Some(path) => Some(pdf_core::SignaturePlacement {
                    page,
                    x_mm,
                    y_mm,
                    width_mm,
                    kind: pdf_core::SignatureKind::Image { path: path.clone() },
                    color,
                }),
                None => None,
            },
        };
        let options = pdf_core::SignOptions {
            signature,
            fields: self.sign_fields.clone(),
        };
        if options.signature.is_none() && options.fields.is_empty() {
            return Err(at.sign_need_work.to_string());
        }
        Ok(options)
    }

    /// PDF to SVG (M22): resolve the panel state to engine
    /// options. An empty selection means all pages; a bad selection
    /// string is the localised parse error.
    fn resolve_svg(&self) -> Result<pdf_core::PdfToSvgOptions, String> {
        let selection = if self.svg_selection_text.trim().is_empty() {
            pdf_core::PageSelection::All
        } else {
            parse_pages_field(&self.svg_selection_text)?
        };
        Ok(pdf_core::PdfToSvgOptions { selection })
    }

    /// Digital Signature (M22): resolve the panel state to engine
    /// options. No certificate chosen yet is the localised reason
    /// (the runner refuses the same way). The password is passed
    /// through only for the run — it is never stored or logged.
    /// The visible mark reuses the Sign panel's placement fields
    /// (page / X / Y / width), so the user places it exactly like
    /// a visible signature.
    fn resolve_digital_sign(&self) -> Result<pdf_core::DigitalSignOptions, String> {
        let lang = self.language();
        let Some(cert_path) = self.digisign_cert_path.clone() else {
            return Err(i18n::job_strings(lang).digisign_needs_cert.to_string());
        };
        let visible = if self.digisign_visible {
            let page: u32 = self.sign_page_text.trim().parse().unwrap_or(1).max(1);
            let x_mm: f32 = self.sign_x_text.trim().parse().unwrap_or(20.0);
            let y_mm: f32 = self.sign_y_text.trim().parse().unwrap_or(20.0);
            let width_mm: f32 = self
                .sign_width_text
                .trim()
                .parse::<f32>()
                .unwrap_or(60.0)
                .max(1.0);
            Some(pdf_core::VisibleSignature {
                page,
                x_mm,
                y_mm,
                width_mm,
            })
        } else {
            None
        };
        Ok(pdf_core::DigitalSignOptions {
            cert_path,
            cert_password: if self.digisign_password.is_empty() {
                None
            } else {
                Some(self.digisign_password.clone())
            },
            reason: self.digisign_reason.trim().to_string(),
            location: self.digisign_location.trim().to_string(),
            visible,
        })
    }

    /// Sign invite (M22): the invitee list for the local
    /// sign-request file. `None` means no invitation — the Sign
    /// run produces only the signed PDF.
    fn resolve_sign_invite(&self) -> Option<pdf_core::SignRequest> {
        let invitees: Vec<String> = self
            .digisign_invite_emails
            .split(',')
            .map(|e| e.trim().to_string())
            .filter(|e| !e.is_empty())
            .collect();
        if invitees.is_empty() {
            None
        } else {
            Some(pdf_core::SignRequest {
                invitees,
                message: self.digisign_invite_message.trim().to_string(),
            })
        }
    }

    /// Redact (M21): run the preview matcher on the first input
    /// and store the matches for the panel. A failed resolve (no
    /// work yet, bad pages, unreadable input) leaves the preview
    /// empty — the panel shows the empty hint instead.
    fn refresh_redact_preview(&mut self) {
        self.redact_preview_ran = true;
        self.redact_preview = Vec::new();
        let Ok(options) = self.resolve_redact() else {
            return;
        };
        let Some(first) = self.files_for("T-SEC-11").first().cloned() else {
            return;
        };
        if let Ok(matches) = pdf_core::find_redact_matches(&first.path, &options) {
            self.redact_preview = matches;
        }
    }

    /// Edit (M21): detect the first input's AcroForm text fields
    /// for the fill-in section. A file with no form leaves the
    /// list empty — the panel shows the Detect button again.
    fn refresh_edit_form_fields(&mut self) {
        let Some(first) = self.files_for("T-EDT-01").first().cloned() else {
            return;
        };
        if let Ok(fields) = pdf_core::list_form_fields(&first.path) {
            self.edit_form_fields = fields;
            for name in &self.edit_form_fields {
                self.edit_form_values.entry(name.clone()).or_default();
            }
        }
    }

    /// Page Numbers (M19): resolve the panel state to engine
    /// options. `Err` carries the localised reason: an empty custom
    /// format, a start number that is not a whole number, or a
    /// colour that is not `#RRGGBB`.
    fn resolve_page_numbers(&self) -> Result<pdf_core::PageNumberOptions, String> {
        let at = crate::i18n::app_strings(self.language());
        let format = match self.page_numbers_format {
            PageNumberFormatUi::Digits => pdf_core::NumberFormat::Digits,
            PageNumberFormatUi::PageN => pdf_core::NumberFormat::PageN,
            PageNumberFormatUi::PageNOfP => pdf_core::NumberFormat::PageNOfP,
            PageNumberFormatUi::Custom => {
                if self.page_numbers_custom.trim().is_empty() {
                    return Err(at.pagenum_need_custom.to_string());
                }
                pdf_core::NumberFormat::Custom
            }
        };
        let start: u32 = match self.page_numbers_start_text.trim().parse() {
            Ok(n) => n,
            Err(_) => return Err(at.pagenum_bad_start.to_string()),
        };
        if pdf_core::parse_hex_color(&self.page_numbers_color).is_none() {
            return Err(at.bad_color.to_string());
        }
        let bg_color = if self.page_numbers_bg_color.trim().is_empty() {
            None
        } else if pdf_core::parse_hex_color(&self.page_numbers_bg_color).is_some() {
            Some(self.page_numbers_bg_color.trim().to_string())
        } else {
            return Err(at.bad_color.to_string());
        };
        Ok(pdf_core::PageNumberOptions {
            mode: if self.page_numbers_facing {
                pdf_core::PageNumberMode::Facing
            } else {
                pdf_core::PageNumberMode::Single
            },
            cover_first: self.page_numbers_cover,
            valign: if self.page_numbers_top {
                pdf_core::StampVAlign::Top
            } else {
                pdf_core::StampVAlign::Bottom
            },
            halign: match self.page_numbers_align {
                StampAlignUi::Left => pdf_core::StampHAlign::Left,
                StampAlignUi::Center => pdf_core::StampHAlign::Center,
                StampAlignUi::Right => pdf_core::StampHAlign::Right,
            },
            margin: match self.page_numbers_margin {
                PageNumberMarginUi::Small => pdf_core::NumberMargin::Small,
                PageNumberMarginUi::Recommended => pdf_core::NumberMargin::Recommended,
                PageNumberMarginUi::Big => pdf_core::NumberMargin::Big,
            },
            selection: parse_pages_field(&self.page_numbers_pages_text)?,
            start,
            format,
            custom_text: self.page_numbers_custom.clone(),
            font: self.page_numbers_font.clone(),
            font_size: match self.page_numbers_size {
                StampSizeUi::Small => pdf_core::StampFontSize::Small,
                StampSizeUi::Medium => pdf_core::StampFontSize::Medium,
                StampSizeUi::Large => pdf_core::StampFontSize::Large,
            },
            text_color: self.page_numbers_color.trim().to_string(),
            bg_color,
            shadow: self.page_numbers_shadow,
            opacity: (self.page_numbers_opacity as f32 / 100.0).clamp(0.1, 1.0),
        })
    }

    /// Delete Pages (M19): resolve the typed range. Empty means
    /// nothing chosen yet; a parse error carries the engine's plain
    /// message, as the Split/Merge panels do.
    fn resolve_delete_selection(&self) -> Result<pdf_core::PageSelection, String> {
        let at = crate::i18n::app_strings(self.language());
        if self.delete_pages_text.trim().is_empty() {
            return Err(at.delete_no_pages.to_string());
        }
        pdf_core::PageSelection::parse(&self.delete_pages_text)
    }

    /// Extract Pages (M19): resolve the typed range, as above.
    fn resolve_extract_selection(&self) -> Result<pdf_core::PageSelection, String> {
        let at = crate::i18n::app_strings(self.language());
        if self.extract_pages_text.trim().is_empty() {
            return Err(at.extract_no_pages.to_string());
        }
        pdf_core::PageSelection::parse(&self.extract_pages_text)
    }

    /// Add Blank Page (M26): resolve the panel state to runner
    /// options. The count must be a whole number in
    /// 1..=MAX_BLANK_PAGES; a Before/After page must be a whole
    /// number from 1, and within the document when its page count
    /// is already known (the runner re-checks against the real
    /// file either way).
    fn resolve_blank_page(&self) -> Result<job::BlankPageOptions, String> {
        let at = crate::i18n::app_strings(self.language());
        let count: u32 = match self.blank_count_text.trim().parse() {
            Ok(n) if (1..=job::MAX_BLANK_PAGES).contains(&n) => n,
            _ => return Err(at.blank_bad_count.to_string()),
        };
        let page = |text: &str| -> Result<u32, String> {
            match text.trim().parse::<u32>() {
                Ok(n) if n >= 1 => match self.split_page_count("T-ORG-07") {
                    Some(total) if n > total => Err(at.blank_bad_page.to_string()),
                    _ => Ok(n),
                },
                _ => Err(at.blank_bad_page.to_string()),
            }
        };
        let position = match self.blank_position {
            BlankPositionUi::Start => job::BlankPagePosition::Start,
            BlankPositionUi::Before => {
                job::BlankPagePosition::Before(page(&self.blank_page_text)?)
            }
            BlankPositionUi::After => job::BlankPagePosition::After(page(&self.blank_page_text)?),
            BlankPositionUi::End => job::BlankPagePosition::End,
        };
        Ok(job::BlankPageOptions {
            position,
            count,
            size: self.blank_size,
        })
    }

    /// Alternate & Mix (M26): resolve the panel state to runner
    /// options. The step must be a whole number in
    /// 1..=MAX_MIX_STEP; a step larger than a file's page count is
    /// allowed (that file contributes all its pages in its first
    /// turn, per the spec edge case).
    fn resolve_alternate_mix(&self) -> Result<job::AlternateMixOptions, String> {
        let at = crate::i18n::app_strings(self.language());
        let step: u32 = match self.mix_step_text.trim().parse() {
            Ok(n) if (1..=job::MAX_MIX_STEP).contains(&n) => n,
            _ => return Err(at.mix_bad_step.to_string()),
        };
        Ok(job::AlternateMixOptions {
            step,
            stop_when_exhausted: self.mix_stop_when_exhausted,
        })
    }

    /// Crop (M19): resolve the four margins and the page range.
    /// Margins must be numbers 0 or larger; a negative or
    /// non-numeric margin is rejected with the localised reason.
    fn resolve_crop(&self) -> Result<pdf_core::CropOptions, String> {
        let at = crate::i18n::app_strings(self.language());
        let parse_margin = |text: &str| -> Result<f32, String> {
            match text.trim().parse::<f32>() {
                Ok(n) if n.is_finite() && n >= 0.0 => Ok(n),
                _ => Err(at.crop_bad_margin.to_string()),
            }
        };
        Ok(pdf_core::CropOptions {
            margins_mm: pdf_core::CropMarginsMm {
                top: parse_margin(&self.crop_top_text)?,
                bottom: parse_margin(&self.crop_bottom_text)?,
                left: parse_margin(&self.crop_left_text)?,
                right: parse_margin(&self.crop_right_text)?,
            },
            selection: parse_pages_field(&self.crop_pages_text)?,
        })
    }

    /// Header & Footer (M19): resolve the panel state to engine
    /// options. Both texts empty is rejected; the margin must be a
    /// number 0 or larger; the colour must be `#RRGGBB`.
    fn resolve_header_footer(&self) -> Result<pdf_core::HeaderFooterOptions, String> {
        let at = crate::i18n::app_strings(self.language());
        if self.header_text.trim().is_empty() && self.footer_text.trim().is_empty() {
            return Err(at.header_footer_need_text.to_string());
        }
        let margin_mm = match self.header_footer_margin_text.trim().parse::<f32>() {
            Ok(n) if n.is_finite() && n >= 0.0 => n,
            _ => return Err(at.header_footer_bad_margin.to_string()),
        };
        if pdf_core::parse_hex_color(&self.header_footer_color).is_none() {
            return Err(at.bad_color.to_string());
        }
        Ok(pdf_core::HeaderFooterOptions {
            header: self.header_text.clone(),
            footer: self.footer_text.clone(),
            header_align: match self.header_align {
                StampAlignUi::Left => pdf_core::StampHAlign::Left,
                StampAlignUi::Center => pdf_core::StampHAlign::Center,
                StampAlignUi::Right => pdf_core::StampHAlign::Right,
            },
            footer_align: match self.footer_align {
                StampAlignUi::Left => pdf_core::StampHAlign::Left,
                StampAlignUi::Center => pdf_core::StampHAlign::Center,
                StampAlignUi::Right => pdf_core::StampHAlign::Right,
            },
            font_size: match self.header_footer_size {
                StampSizeUi::Small => pdf_core::StampFontSize::Small,
                StampSizeUi::Medium => pdf_core::StampFontSize::Medium,
                StampSizeUi::Large => pdf_core::StampFontSize::Large,
            },
            color: self.header_footer_color.trim().to_string(),
            margin_mm,
            selection: parse_pages_field(&self.header_footer_pages_text)?,
            different_first: self.header_footer_different_first,
        })
    }

    /// Watermark (M19): open the native image picker for the stamp
    /// image. The result lands in `watermark_image_path` via
    /// `poll_channels`.
    fn open_watermark_image_picker(&mut self) {
        if self.watermark_image_rx.is_some() {
            return; // A picker is already open.
        }
        self.watermark_image_rx = Some(dialogs::pick_image_file_async());
    }

    /// Edit (M21): open the native image picker for an image item.
    fn open_edit_image_picker(&mut self) {
        if self.edit_image_rx.is_some() {
            return; // A picker is already open.
        }
        self.edit_image_rx = Some(dialogs::pick_image_file_async());
    }

    /// Sign (M21): open the native image picker for an uploaded
    /// signature image.
    fn open_sign_image_picker(&mut self) {
        if self.sign_image_rx.is_some() {
            return; // A picker is already open.
        }
        self.sign_image_rx = Some(dialogs::pick_image_file_async());
    }

    /// Digital Signature (M22): open the native certificate
    /// picker (.pfx / .p12 / .pem) on a worker thread.
    fn open_digisign_cert_picker(&mut self) {
        if self.digisign_cert_rx.is_some() {
            return; // A picker is already open.
        }
        self.digisign_cert_rx = Some(dialogs::pick_cert_file_async());
    }

    /// Split (M17): the first input's known page count, from the
    /// metadata worker (`thumb_pages`), if it has arrived.
    fn split_page_count(&self, tool_id: &str) -> Option<u32> {
        self.files_for(tool_id)
            .first()
            .and_then(|f| self.thumb_pages.get(&f.path).copied())
    }

    /// Split (M17): resolve the panel state to the engine mode.
    /// Callers must have checked `split_error` first (via
    /// `refresh_split_state` / `options_ready` / `start_run`) — an
    /// invalid fixed count falls back to 1 and an invalid size to 0
    /// here rather than panicking.
    fn resolve_split_mode(&self) -> pdf_core::SplitMode {
        match self.split_mode_ui {
            SplitModeUi::Ranges => {
                if self.split_merge_ranges {
                    pdf_core::SplitMode::RangesMerged(self.split_ranges.clone())
                } else {
                    pdf_core::SplitMode::Ranges(self.split_ranges.clone())
                }
            }
            SplitModeUi::Fixed => {
                pdf_core::SplitMode::FixedCount(self.split_fixed_text.trim().parse().unwrap_or(1))
            }
            SplitModeUi::EveryPage => pdf_core::SplitMode::EveryPage,
            SplitModeUi::MaxSize => {
                let value: f64 = self.split_max_size_text.trim().parse().unwrap_or(0.0);
                pdf_core::SplitMode::MaxSizeBytes(self.split_max_size_unit.bytes(value))
            }
        }
    }

    /// Split (M17): refresh the cached validation (`split_error`)
    /// and unselected-pages warning (`split_unselected`) for the
    /// current panel state. Only recomputes when the mode, ranges,
    /// numbers, unit or first file's page count changed — the check
    /// reads the file, so it must never run once per frame. Called
    /// from `show_tool_page` (before the Run button is drawn) and
    /// from `start_run` (second line of defence for direct callers).
    /// Merge (T-ORG-01, M18): validate the per-file page selections
    /// typed in the panel. A bad selection (not a page number, a
    /// reversed range, a page past the end of its file) sets
    /// `merge_error`, shown in the panel and blocking the run; a
    /// valid state clears it. Bounds are checked against the known
    /// page count (`thumb_pages`) when it has arrived; before that,
    /// only the syntax is checked and the runner re-checks bounds
    /// (its `resolve` fails the run with the same error).
    fn refresh_merge_state(&mut self, tool_id: &str) {
        let files = self.files_for(tool_id);
        for file in files {
            let text = self
                .merge_pages
                .get(&file.path)
                .cloned()
                .unwrap_or_default();
            match pdf_core::PageSelection::parse(&text) {
                Ok(selection) => {
                    if let Some(count) = self.thumb_pages.get(&file.path).copied() {
                        if let Err(e) = selection.resolve(count, &file.path) {
                            self.merge_error = Some(format!("{e}"));
                            return;
                        }
                    }
                }
                Err(e) => {
                    self.merge_error = Some(e);
                    return;
                }
            }
        }
        self.merge_error = None;
    }

    /// Merge (T-ORG-01, M18): resolve the panel state to the
    /// per-file selections and rotations the runner takes. Callers
    /// must have checked `merge_error` first — a bad selection
    /// falls back to All here rather than panicking.
    fn resolve_merge_state(&self, tool_id: &str) -> (Vec<pdf_core::PageSelection>, Vec<u8>) {
        let files = self.files_for(tool_id);
        let ranges = files
            .iter()
            .map(|f| {
                self.merge_pages
                    .get(&f.path)
                    .and_then(|t| pdf_core::PageSelection::parse(t).ok())
                    .unwrap_or(pdf_core::PageSelection::All)
            })
            .collect();
        let rotations = files
            .iter()
            .map(|f| self.merge_rotate.get(&f.path).copied().unwrap_or(0))
            .collect();
        (ranges, rotations)
    }

    /// Rotate (T-ORG-09, M18): size the per-page angle list to the
    /// first input's known page count, keeping angles the user
    /// already set. Before the page count arrives the list stays
    /// empty (the panel shows no grid yet); the run then turns
    /// nothing, which `start_run` only reaches after the count is
    /// known in practice (the metadata worker fills it on upload).
    fn sync_rotate_per_page(&mut self, tool_id: &str) {
        let Some(count) = self.split_page_count(tool_id) else {
            return;
        };
        self.rotate_per_page_angles
            .resize(count as usize, None);
    }

    /// Merge (T-ORG-01, M18): sort the current tool page's files
    /// A–Z by file name (case-insensitive), keeping the panel order
    /// and the run order the same.
    fn sort_merge_files_az(&mut self, tool_id: &str) {
        if let Some(files) = self.tool_files.get_mut(tool_id) {
            files.sort_by(|a, b| {
                let an = a
                    .path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                let bn = b
                    .path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                an.cmp(&bn)
            });
        }
    }

    fn refresh_split_state(&mut self, tool_id: &str) {
        let lang = self.language();
        let at = i18n::app_strings(lang);
        let page_count = self.split_page_count(tool_id);
        // Spec default (§T-ORG-02): one range covering all pages,
        // applied once the page count is known and the user has not
        // defined ranges of their own.
        if self.split_mode_ui == SplitModeUi::Ranges
            && self.split_ranges.is_empty()
            && !self.split_ranges_touched
        {
            if let Some(n) = page_count {
                self.split_ranges = vec![(1, n)];
                self.split_ranges_touched = true;
            }
        }
        let key = (
            self.split_mode_ui,
            self.split_ranges.clone(),
            self.split_fixed_text.clone(),
            self.split_max_size_text.clone(),
            self.split_max_size_unit,
            page_count,
        );
        if key == self.split_state_key {
            return;
        }
        self.split_state_key = key;
        match self.split_mode_ui {
            SplitModeUi::Ranges => {
                if self.split_ranges.is_empty() {
                    self.split_error = Some(at.split_no_ranges.to_string());
                    self.split_unselected.clear();
                } else if let Some(path) = self.files_for(tool_id).first().map(|f| f.path.clone()) {
                    let mode = pdf_core::SplitMode::Ranges(self.split_ranges.clone());
                    match pdf_core::split_plan(&path, &mode) {
                        Ok(_) => {
                            self.split_error = None;
                            self.split_unselected =
                                pdf_core::split_unselected_pages(&path, &mode).unwrap_or_default();
                        }
                        Err(e) => {
                            self.split_error = Some(format!("{e}"));
                            self.split_unselected.clear();
                        }
                    }
                } else {
                    self.split_error = None;
                    self.split_unselected.clear();
                }
            }
            SplitModeUi::Fixed => {
                let n: Option<usize> = self.split_fixed_text.trim().parse().ok();
                if n.is_none_or(|n| n == 0) {
                    self.split_error = Some(at.split_invalid_fixed.to_string());
                } else {
                    self.split_error = None;
                }
                self.split_unselected.clear();
            }
            SplitModeUi::EveryPage => {
                self.split_error = None;
                self.split_unselected.clear();
            }
            SplitModeUi::MaxSize => {
                let value: Option<f64> = self.split_max_size_text.trim().parse().ok();
                let bytes = value
                    .map(|v| self.split_max_size_unit.bytes(v))
                    .unwrap_or(0);
                if value.is_none_or(|v| v <= 0.0 || !v.is_finite()) || bytes == 0 {
                    self.split_error = Some(at.split_invalid_max_size.to_string());
                } else {
                    self.split_error = None;
                }
                self.split_unselected.clear();
            }
        }
    }

    /// Split (M17): parse the range input field and append its
    /// ranges to the list. Bounds and overlap are checked against
    /// the whole candidate list through the engine planner when a
    /// file is present (so the message names the offending ranges);
    /// with no file yet only the overlap check is possible. A
    /// failure leaves the list unchanged and reports the reason in
    /// `split_range_error`, shown under the input field.
    pub fn split_add_range(&mut self, tool_id: &str) {
        let input = self.split_range_input.trim().to_string();
        match pdf_core::PageSelection::parse(&input) {
            Err(message) => {
                self.split_range_error = Some(message);
            }
            Ok(pdf_core::PageSelection::All) => {
                self.split_range_error = Some(
                    i18n::app_strings(self.language())
                        .split_no_ranges
                        .to_string(),
                );
            }
            Ok(pdf_core::PageSelection::Ranges(new_ranges)) => {
                let mut candidate = self.split_ranges.clone();
                candidate.extend(new_ranges);
                let mut accepted = true;
                if let Some(path) = self.files_for(tool_id).first().map(|f| f.path.clone()) {
                    if let Err(e) =
                        pdf_core::split_plan(&path, &pdf_core::SplitMode::Ranges(candidate.clone()))
                    {
                        self.split_range_error = Some(format!("{e}"));
                        accepted = false;
                    }
                } else {
                    for (i, (start, end)) in candidate.iter().enumerate() {
                        for (other_start, other_end) in candidate.iter().take(i) {
                            if start <= other_end && other_start <= end {
                                self.split_range_error = Some(format!(
                                    "ranges {other_start}-{other_end} and {start}-{end} overlap"
                                ));
                                accepted = false;
                            }
                        }
                    }
                }
                if accepted {
                    self.split_ranges = candidate;
                    self.split_ranges_touched = true;
                    self.split_range_input.clear();
                    self.split_range_error = None;
                }
            }
        }
    }

    /// Split (M17): remove one range from the list (the per-range
    /// "x" control). Removing the last range leaves the list empty,
    /// which disables the run until a range is added again.
    pub fn split_remove_range(&mut self, index: usize) {
        if index < self.split_ranges.len() {
            self.split_ranges.remove(index);
            self.split_ranges_touched = true;
        }
    }

    /// Test hook (M17): set the Split panel state the way typing in
    /// the panel would, so kittest can drive a run end to end.
    pub fn set_split_options_for_test(
        &mut self,
        mode: SplitModeUi,
        ranges: Vec<(u32, u32)>,
        merge_ranges: bool,
        fixed_text: &str,
        max_size_text: &str,
        max_size_unit: SplitSizeUnit,
        compress_each: bool,
    ) {
        self.split_mode_ui = mode;
        self.split_ranges = ranges;
        self.split_ranges_touched = true;
        self.split_merge_ranges = merge_ranges;
        self.split_fixed_text = fixed_text.to_string();
        self.split_max_size_text = max_size_text.to_string();
        self.split_max_size_unit = max_size_unit;
        self.split_compress_each = compress_each;
        self.split_range_input.clear();
        self.split_range_error = None;
    }

    /// Test hook (M17): the current Split range list.
    pub fn split_ranges_for_test(&self) -> &[(u32, u32)] {
        &self.split_ranges
    }

    /// Test hook (M17): the current unselected-pages warning.
    pub fn split_unselected_for_test(&self) -> &[u32] {
        &self.split_unselected
    }

    /// Organize editor (M17): the identity working list for `files`
    /// — every page of every file, in order, unchanged. A file that
    /// cannot be opened contributes no pages here; the runner still
    /// fails the run naming it.
    fn organize_identity_entries(files: &[PathBuf]) -> Vec<OrganizeEditorEntry> {
        let mut entries = Vec::new();
        for path in files {
            if let Ok(info) = pdf_core::open_and_validate(path) {
                for page in 1..=info.page_count {
                    entries.push(OrganizeEditorEntry::Page {
                        path: path.clone(),
                        page: page as u32,
                        turns: 0,
                    });
                }
            }
        }
        entries
    }

    /// Organize editor (M17): reconcile the working list with the
    /// current files of `tool_id`. A different tool page (or the
    /// first open) rebuilds the identity list; otherwise new files
    /// append their pages at the end (spec T-ORG-03 rule 7) and
    /// removed files drop their entries, while blanks and edits to
    /// surviving pages are kept. Cheap when nothing changed.
    pub fn sync_organize_editor(&mut self, tool_id: &'static str) {
        let files: Vec<PathBuf> = self
            .files_for(tool_id)
            .iter()
            .map(|f| f.path.clone())
            .collect();
        if self.organize_tool != Some(tool_id) {
            self.organize_tool = Some(tool_id);
            self.organize_files_key = files.clone();
            self.organize_entries = Self::organize_identity_entries(&files);
            self.organize_selected = None;
            self.organize_undo.clear();
            return;
        }
        if self.organize_files_key == files {
            return;
        }
        self.organize_entries.retain(|entry| match entry {
            OrganizeEditorEntry::Page { path, .. } => files.contains(path),
            OrganizeEditorEntry::Blank { .. } => true,
        });
        for path in &files {
            if !self.organize_files_key.contains(path) {
                self.organize_entries
                    .extend(Self::organize_identity_entries(std::slice::from_ref(path)));
            }
        }
        self.clamp_organize_selection();
        self.organize_files_key = files;
    }

    /// Push a snapshot for undo (spec T-ORG-03 rule 8: every
    /// operation can be undone, step by step, until the run starts).
    /// The stack is capped so a long session cannot grow it without
    /// bound.
    fn push_organize_undo(&mut self) {
        self.organize_undo.push(self.organize_entries.clone());
        if self.organize_undo.len() > 50 {
            self.organize_undo.remove(0);
        }
    }

    /// Keep the selection pointing at a live entry (after a delete
    /// or an undo that shortened the list).
    fn clamp_organize_selection(&mut self) {
        if let Some(selected) = self.organize_selected {
            if self.organize_entries.is_empty() || selected >= self.organize_entries.len() {
                self.organize_selected = None;
            }
        }
    }

    /// Rotate one entry 90° clockwise per click (M17). Rotations
    /// accumulate in quarter-turn steps (spec T-ORG-03 rule 5).
    /// Blank entries have no source page to rotate and ignore it.
    pub fn organize_rotate_entry(&mut self, index: usize) {
        if !matches!(
            self.organize_entries.get(index),
            Some(OrganizeEditorEntry::Page { .. })
        ) {
            return;
        }
        self.push_organize_undo();
        if let Some(OrganizeEditorEntry::Page { turns, .. }) = self.organize_entries.get_mut(index)
        {
            *turns = (*turns + 1).rem_euclid(4);
        }
    }

    /// Duplicate one entry: the copy lands immediately after the
    /// original (spec T-ORG-03 rule 4, T-ORG-04 rule 3).
    pub fn organize_duplicate_entry(&mut self, index: usize) {
        let Some(entry) = self.organize_entries.get(index).cloned() else {
            return;
        };
        self.push_organize_undo();
        self.organize_entries.insert(index + 1, entry);
    }

    /// Delete one entry from the working list. Deleting the last
    /// entry disables the run (spec T-ORG-03 rule 10) — see
    /// `options_ready`.
    pub fn organize_delete_entry(&mut self, index: usize) {
        if index >= self.organize_entries.len() {
            return;
        }
        self.push_organize_undo();
        self.organize_entries.remove(index);
        self.clamp_organize_selection();
    }

    /// Move one entry to final index `to` (its position in the
    /// list after the move). The ^/v buttons call this with
    /// `to = index - 1` / `index + 1`; a drag-and-drop onto a cell
    /// calls it with that cell's index. The selection follows the
    /// moved entry, and entries between the two positions shift by
    /// one to fill the gap.
    pub fn organize_move_entry(&mut self, from: usize, to: usize) {
        if from >= self.organize_entries.len() || to >= self.organize_entries.len() || from == to {
            return;
        }
        self.push_organize_undo();
        let entry = self.organize_entries.remove(from);
        self.organize_entries.insert(to, entry);
        if let Some(selected) = self.organize_selected {
            self.organize_selected = Some(if selected == from {
                to
            } else if from < selected && selected <= to {
                selected - 1
            } else if to <= selected && selected < from {
                selected + 1
            } else {
                selected
            });
        }
    }

    /// Insert a blank page after `index` (or at the end when
    /// `None`), the size of the page it follows (spec T-ORG-07
    /// vector 1) — or A4 when there is no page to copy. The new
    /// blank page becomes the selection.
    pub fn organize_insert_blank_after(&mut self, index: Option<usize>) {
        let size: (f32, f32) = match index.and_then(|i| self.organize_entries.get(i)) {
            Some(OrganizeEditorEntry::Page { path, page, .. }) => {
                pdf_core::page_size_pt(path, *page).unwrap_or((595.0, 842.0))
            }
            Some(OrganizeEditorEntry::Blank {
                width_pt,
                height_pt,
            }) => (*width_pt, *height_pt),
            None => self
                .organize_entries
                .iter()
                .find_map(|entry| match entry {
                    OrganizeEditorEntry::Page { path, page, .. } => Some((path.clone(), *page)),
                    OrganizeEditorEntry::Blank { .. } => None,
                })
                .and_then(|(path, page)| pdf_core::page_size_pt(&path, page).ok())
                .unwrap_or((595.0, 842.0)),
        };
        let at = index
            .map(|i| i + 1)
            .unwrap_or(self.organize_entries.len())
            .min(self.organize_entries.len());
        self.push_organize_undo();
        self.organize_entries.insert(
            at,
            OrganizeEditorEntry::Blank {
                width_pt: size.0,
                height_pt: size.1,
            },
        );
        self.organize_selected = Some(at);
    }

    /// Undo the last editor operation (spec T-ORG-03 rule 8).
    /// Returns `false` when there is nothing to undo.
    pub fn organize_undo(&mut self) -> bool {
        let Some(previous) = self.organize_undo.pop() else {
            return false;
        };
        self.organize_entries = previous;
        self.clamp_organize_selection();
        true
    }

    /// Restore the identity working list for the current files.
    pub fn organize_reset(&mut self, tool_id: &str) {
        self.push_organize_undo();
        let files: Vec<PathBuf> = self
            .files_for(tool_id)
            .iter()
            .map(|f| f.path.clone())
            .collect();
        self.organize_entries = Self::organize_identity_entries(&files);
        self.organize_selected = None;
    }

    /// Build the engine plan for the current working list, or
    /// `None` when the list is empty (the run stays disabled then —
    /// spec T-ORG-03 rule 10). File indices follow the current file
    /// list, so a file removed mid-session never leaks into a plan.
    pub fn organize_plan(&self, tool_id: &str) -> Option<pdf_core::OrganizePlan> {
        if self.organize_entries.is_empty() {
            return None;
        }
        let files: Vec<PathBuf> = self
            .files_for(tool_id)
            .iter()
            .map(|f| f.path.clone())
            .collect();
        let mut main = Vec::with_capacity(self.organize_entries.len());
        for entry in &self.organize_entries {
            match entry {
                OrganizeEditorEntry::Page { path, page, turns } => {
                    let file = files.iter().position(|p| p == path)?;
                    main.push(pdf_core::OrganizeEntry::rotated_page(file, *page, *turns));
                }
                OrganizeEditorEntry::Blank {
                    width_pt,
                    height_pt,
                } => {
                    main.push(pdf_core::OrganizeEntry::Blank {
                        width_pt: *width_pt,
                        height_pt: *height_pt,
                    });
                }
            }
        }
        Some(pdf_core::OrganizePlan {
            main,
            extracts: Vec::new(),
        })
    }

    /// Test hook (M17): the current editor working list.
    pub fn organize_entries_for_test(&self) -> &[OrganizeEditorEntry] {
        &self.organize_entries
    }

    /// Test hook (M17): the selected editor entry, if any.
    pub fn organize_selected_for_test(&self) -> Option<usize> {
        self.organize_selected
    }

    /// Test hook (M7, tests only): store usage data at `path` instead
    /// of the real location, and reset in-memory usage to empty, so
    /// tests are hermetic and never touch the user's real usage file.
    pub fn use_test_usage(&mut self, path: PathBuf) {
        self.usage_path_override = Some(path);
        self.usage = storage::Usage::default();
        self.favourites.clear();
    }

    /// Remove the file at `index` from a tool page (the file-row "x"
    /// control, and tests). The output name is re-derived when the
    /// first file changes.
    pub fn remove_file(&mut self, tool_id: &str, index: usize) {
        if let Some(list) = self.tool_files.get_mut(tool_id) {
            if index < list.len() {
                let path = list.remove(index).path;
                // M15: drop the removed file's thumbnails too, so a
                // re-added file renders fresh and stale previews
                // never show.
                self.page_thumbs.retain(|(p, _), _| *p != path);
                self.thumb_pages.remove(&path);
                self.thumb_failed.remove(&path);
                self.refresh_thumb_status();
            }
        }
        self.refresh_output_name(tool_id);
    }

    /// The folder a run on `tool_id` writes to: the folder picked on
    /// the tool page, else the Settings default output folder (M15),
    /// else the first input's parent folder, else the home folder.
    fn effective_output_dir(&self, tool_id: &str) -> PathBuf {
        if let Some(dir) = &self.output_dir {
            return dir.clone();
        }
        if let Some(dir) = &self.settings.default_output_dir {
            return dir.clone();
        }
        if let Some(first) = self.files_for(tool_id).first() {
            if let Some(parent) = first.path.parent() {
                if !parent.as_os_str().is_empty() {
                    return parent.to_path_buf();
                }
            }
        }
        storage::home_dir().unwrap_or_else(|| PathBuf::from("."))
    }

    /// Re-fill the output-name field from the first input file (§5.3),
    /// unless the user has typed a custom name — a user-edited name is
    /// never overwritten. Called whenever the file list changes.
    fn refresh_output_name(&mut self, tool_id: &str) {
        if self.output_name_edited {
            return;
        }
        match self.files_for(tool_id).first() {
            Some(first) => {
                let first_path = first.path.clone();
                self.output_name = job::default_output_name(tool_id, &first_path);
            }
            None => self.output_name.clear(),
        }
    }

    /// "Continue with" actions for a result (§5.5): the 2–3 most
    /// likely next tools for that output. The per-tool defaults come
    /// first; other tools are derived from the registry — only tools
    /// whose `input_types` accept the output's extension are offered.
    /// Tools the registry does not know yet (a sibling is still adding
    /// them) are skipped, never offered broken.
    /// The "Continue with" actions for a finished run (§5.5): the
    /// next tools the output file can go to without re-uploading.
    /// M18: every suggestion is an implemented tool (the old generic
    /// fallback could offer not-built tools such as the Word editor),
    /// and the per-tool mappings name the sensible next step for
    /// each tool instead of any tool that merely accepts the file
    /// extension.
    fn continue_with_actions(&self, tool_id: &str, result: &JobResult) -> Vec<ContinueAction> {
        let mut out: Vec<ContinueAction> = Vec::new();
        let push_tool = |out: &mut Vec<ContinueAction>, id: &'static str| {
            if tool_by_id(id).is_some()
                && job::is_implemented(id)
                && !out
                    .iter()
                    .any(|a| matches!(a, ContinueAction::Tool(t) if *t == id))
            {
                out.push(ContinueAction::Tool(id));
            }
        };
        match tool_id {
            // After Merge: Compress, Protect, Split (§5.5 default).
            "T-ORG-01" => {
                push_tool(&mut out, "T-CMP-01");
                push_tool(&mut out, "T-SEC-01");
                push_tool(&mut out, "T-ORG-02");
            }
            // After Compress: Protect and Save (§5.5 default).
            "T-CMP-01" => {
                push_tool(&mut out, "T-SEC-01");
                out.push(ContinueAction::SaveAs);
            }
            // M23: after a target-size Compress variant: same
            // finishing steps as after Compress.
            "T-CMP-02" | "T-CMP-03" | "T-CMP-04" | "T-CMP-05" | "T-CMP-06" | "T-CMP-07" => {
                push_tool(&mut out, "T-SEC-01");
                out.push(ContinueAction::SaveAs);
            }
            // After Rotate: the merged file is ready for the same
            // finishing steps as after Merge.
            "T-ORG-09" => {
                push_tool(&mut out, "T-CMP-01");
                push_tool(&mut out, "T-SEC-01");
                push_tool(&mut out, "T-ORG-02");
            }
            // After Split: each part can be compressed, protected,
            // or merged back.
            "T-ORG-02" => {
                push_tool(&mut out, "T-CMP-01");
                push_tool(&mut out, "T-SEC-01");
                push_tool(&mut out, "T-ORG-01");
            }
            // After Organize: same finishing steps as after Merge.
            "T-ORG-03" | "T-ORG-04" => {
                push_tool(&mut out, "T-CMP-01");
                push_tool(&mut out, "T-SEC-01");
                push_tool(&mut out, "T-ORG-02");
            }
            // After Watermark / Page Numbers: the stamped file is
            // ready for the same finishing steps as after Merge.
            "T-EDT-04" | "T-ORG-25" => {
                push_tool(&mut out, "T-SEC-01");
                push_tool(&mut out, "T-CMP-01");
            }
            // After Delete / Extract / Crop / Header & Footer: the
            // trimmed file can be compressed, protected, or merged.
            "T-ORG-06" | "T-ORG-05" | "T-EDT-03" | "T-EDT-06" | "T-ORG-07" | "T-ORG-08" | "T-ORG-11" => {
                push_tool(&mut out, "T-CMP-01");
                push_tool(&mut out, "T-SEC-01");
                push_tool(&mut out, "T-ORG-01");
            }
            // After Protect: only Unlock — a locked file cannot be
            // fed to the other tools without unlocking first.
            "T-SEC-01" => {
                push_tool(&mut out, "T-SEC-02");
            }
            // After Unlock: the file is a plain PDF again.
            "T-SEC-02" => {
                push_tool(&mut out, "T-CMP-01");
                push_tool(&mut out, "T-SEC-01");
                push_tool(&mut out, "T-ORG-02");
            }
            // After PDF to Images: back to PDF (the round trip),
            // plus Save for the images themselves.
            "T-CFP-01" => {
                push_tool(&mut out, "T-C2P-11");
                out.push(ContinueAction::SaveAs);
            }
            // After Images to PDF: the new PDF is ready for the
            // usual finishing steps, plus Rotate.
            "T-C2P-04" | "T-C2P-11" => {
                push_tool(&mut out, "T-CMP-01");
                push_tool(&mut out, "T-SEC-01");
                push_tool(&mut out, "T-ORG-02");
                push_tool(&mut out, "T-ORG-09");
            }
            // After PDF to Text: only Save — a text file has no
            // PDF tool to continue to.
            "T-CFP-06" => {
                out.push(ContinueAction::SaveAs);
            }
            // After OCR: the searchable PDF is ready for the usual
            // finishing steps.
            "T-OCR-01" => {
                push_tool(&mut out, "T-CMP-01");
                push_tool(&mut out, "T-SEC-01");
                push_tool(&mut out, "T-ORG-02");
            }
            // After Redact: the redacted file can be protected or
            // compressed.
            "T-SEC-11" => {
                push_tool(&mut out, "T-SEC-01");
                push_tool(&mut out, "T-CMP-01");
            }
            // After Digital Signature: the signed file can be
            // protected or compressed.
            "T-SEC-08" => {
                push_tool(&mut out, "T-SEC-01");
                push_tool(&mut out, "T-CMP-01");
            }
            // After Validate Signature: only Save — the report is a
            // read-only artefact.
            "T-SEC-09" => {
                out.push(ContinueAction::SaveAs);
            }
            // After Repair: the recovered file is ready for the usual
            // finishing steps.
            "T-CMP-13" => {
                push_tool(&mut out, "T-CMP-01");
                push_tool(&mut out, "T-SEC-01");
                push_tool(&mut out, "T-ORG-02");
            }
            // After Compare: only Save — the overlay and the report
            // are read-only artefacts.
            "T-VEW-02" => {
                out.push(ContinueAction::SaveAs);
            }
            // After Scan: the new PDF is ready for the usual
            // finishing steps, plus Rotate.
            "T-C2P-35" => {
                push_tool(&mut out, "T-CMP-01");
                push_tool(&mut out, "T-SEC-01");
                push_tool(&mut out, "T-ORG-02");
                push_tool(&mut out, "T-ORG-09");
            }
            // After Edit / Sign: the finished file can be protected
            // or compressed.
            "T-EDT-01" | "T-EDT-07" => {
                push_tool(&mut out, "T-SEC-01");
                push_tool(&mut out, "T-CMP-01");
            }
            // M20: no explicit arms for the Office / PDF/A / HTML
            // tools — the default arm below suggests the round trip
            // by output extension (a .docx suggests Word to PDF, a
            // .pdf suggests Compress / Protect / Split), which is
            // exactly the finishing step each of them wants.
            _ => {
                if let Some(ext) = result
                    .path
                    .extension()
                    .map(|e| e.to_string_lossy().to_lowercase())
                {
                    for tool in TOOLS.iter() {
                        if tool.id == tool_id {
                            continue;
                        }
                        if tool.input_types.iter().any(|t| *t == ext) {
                            push_tool(&mut out, tool.id);
                            if out.len() >= 3 {
                                break;
                            }
                        }
                    }
                }
            }
        }
        out
    }

    /// Open a tool page. Called by cards, chips, palette, and "Continue with".
    pub fn open_tool(&mut self, tool_id: &'static str) {
        if tool_by_id(tool_id).is_none() {
            return;
        }
        self.screen = Screen::Tool(tool_id);
        self.palette_open = false;
        self.notice.clear();
        self.last_error = None;
        // A fresh page starts with no custom name: the field is empty
        // until files are added, then it is pre-filled from the first
        // input (§5.3). A name the user typed on the previous page
        // must not leak onto this one.
        self.output_name.clear();
        self.output_name_edited = false;
        // The thumbnail cache is keyed by file path, so it survives
        // a page change: the same file on another tool page reuses
        // its rendered thumbnails instead of rendering again.
        // Passwords never leak across tool pages (M9g): clear the
        // Protect/Unlock fields whenever the page changes.
        self.protect_password.clear();
        self.protect_confirm.clear();
        self.protect_owner_password.clear();
        self.protect_current_password.clear();
        self.unlock_password.clear();
        // The OCR panel offers exactly the languages with installed
        // data; refresh the list when the page opens (cheap:
        // `tesseract --list-langs`, ~50 ms). An empty list means
        // tesseract is not installed — the panel says so.
        if tool_id == "T-OCR-01" {
            self.ocr_available_languages =
                pdf_core::available_languages(std::path::Path::new("tesseract"));
            if !self.ocr_available_languages.is_empty()
                && !self
                    .ocr_selected_languages
                    .iter()
                    .any(|l| self.ocr_available_languages.contains(l))
            {
                self.ocr_selected_languages = vec![self.ocr_available_languages[0].clone()];
            }
        }
        // M11c A3: refresh the cached Tesseract check when the
        // Rotate page opens (cheap: `tesseract --version`, ~10 ms).
        // The cached value drives the options-panel warning and
        // disables Run while Auto-Rotate is picked; `start_run`
        // re-checks live as the second line of defence.
        if tool_id == "T-ORG-09" {
            self.rotate_tesseract_available = Some(pdf_core::tesseract_runs(
                &pdf_core::resolve_tesseract_binary(),
            ));
        }
        // M20: refresh the cached LibreOffice status when an Office
        // tool opens (`soffice --version`, ~1 s on first launch —
        // never per frame). Leaving the HTML page drops its temp
        // input file (pasted / downloaded page).
        if matches!(
            tool_id,
            "T-CFP-07" | "T-CFP-08" | "T-CFP-16" | "T-C2P-01" | "T-C2P-02" | "T-C2P-03"
                | "T-CMP-08" | "T-C2P-34"
        ) {
            self.refresh_office_status();
        }
        if tool_id != "T-C2P-34" {
            self.clear_html_temp_input();
        }
    }

    /// M20 — refresh the cached LibreOffice status (spawns
    /// `soffice --version` when a binary is found; callers are
    /// `open_tool` / `open_settings`, never per-frame code).
    fn refresh_office_status(&mut self) {
        self.office_status = Some(pdf_core::office_status());
    }

    /// M20 — whether the cached engine status says the engine is
    /// ready. `None` (never checked) counts as not ready.
    fn office_ready(&self) -> bool {
        matches!(
            self.office_status,
            Some(pdf_core::OfficeStatus::Ready { .. })
        )
    }

    /// M20 — delete the HTML temp input file (pasted / downloaded
    /// page) and drop it from the HTML tool's file list.
    fn clear_html_temp_input(&mut self) {
        if let Some(path) = self.html_temp_input.take() {
            let _ = std::fs::remove_file(&path);
            if let Some(list) = self.tool_files.get_mut("T-C2P-34") {
                list.retain(|f| f.path != path);
            }
        }
        self.html_paste_written.clear();
    }

    /// M20 — keep the HTML tool's input file in sync with the
    /// Paste tab: when the pasted text is non-empty and differs
    /// from what was last written, write it to a temp file and
    /// list it as the tool's input. Called from `show_tool_page`
    /// before the panel draws, so the action bar's file count
    /// already sees it.
    fn sync_html_input(&mut self, tool_id: &str) {
        if tool_id != "T-C2P-34" || self.html_source != HtmlSourceUi::Paste {
            return;
        }
        let text = self.html_paste_text.trim().to_string();
        if text.is_empty() {
            self.clear_html_temp_input();
            return;
        }
        if self.html_paste_written == text && self.html_temp_input.is_some() {
            return;
        }
        match pdf_core::write_pasted_html(&text) {
            Ok(path) => {
                self.clear_html_temp_input();
                let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                self.tool_files
                    .entry("T-C2P-34")
                    .or_default()
                    .push(InputFile {
                        name: "pasted.html".to_string(),
                        path: path.clone(),
                        size_bytes: size,
                        pages: None,
                    });
                self.html_temp_input = Some(path);
                self.html_paste_written = text;
            }
            Err(e) => {
                self.notice = job::map_error(&e);
            }
        }
    }

    /// M20 — start the first-use LibreOffice download on a worker
    /// thread: the pinned MSI, verified by size + SHA-256.
    /// Progress arrives on `office_download_rx`, polled once per
    /// frame in `poll_channels`; on success the installer runs on
    /// Windows (quiet `msiexec`, may need administrator rights)
    /// and the cached engine status refreshes. On other systems
    /// the file is only downloaded — the user runs the installer
    /// by hand (the VM test machine already has LibreOffice from
    /// apt, so the engine is Ready there without a download).
    fn start_office_download(&mut self) {
        if matches!(
            self.office_download,
            OfficeDownloadState::Downloading { .. } | OfficeDownloadState::Installing
        ) {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel::<OfficeWorkerMsg>();
        self.office_download_rx = Some(rx);
        let cancel = Arc::new(AtomicBool::new(false));
        self.office_download_cancel = Some(Arc::clone(&cancel));
        self.office_download = OfficeDownloadState::Downloading {
            received: 0,
            total: Some(pdf_core::PINNED_LIBREOFFICE_WINDOWS_SIZE_BYTES),
        };
        std::thread::spawn(move || {
            let dest = std::env::temp_dir()
                .join("pdf-all-in-one-247-libreoffice")
                .join(pdf_core::PINNED_LIBREOFFICE_WINDOWS_FILE_NAME);
            let mut progress = |received: u64, total: Option<u64>| {
                let _ = tx.send(OfficeWorkerMsg::DownloadProgress(received, total));
            };
            let result = pdf_core::download_file(
                pdf_core::PINNED_LIBREOFFICE_WINDOWS_URL,
                &dest,
                Some(pdf_core::PINNED_LIBREOFFICE_WINDOWS_SHA256),
                Some(pdf_core::PINNED_LIBREOFFICE_WINDOWS_SIZE_BYTES),
                &mut progress,
                &cancel,
            );
            match result {
                Ok(_) => {
                    #[cfg(target_os = "windows")]
                    {
                        let _ = tx.send(OfficeWorkerMsg::DownloadInstalling);
                        match pdf_core::install_office_msi(&dest, &cancel) {
                            Ok(()) => {
                                let _ = tx.send(OfficeWorkerMsg::DownloadDone(dest));
                            }
                            Err(e) => {
                                let _ = tx.send(OfficeWorkerMsg::DownloadFailed(
                                    job::map_error(&e),
                                ));
                            }
                        }
                    }
                    #[cfg(not(target_os = "windows"))]
                    {
                        let _ = tx.send(OfficeWorkerMsg::DownloadDone(dest));
                    }
                }
                Err(e) => {
                    let _ = tx.send(OfficeWorkerMsg::DownloadFailed(job::map_error(&e)));
                }
            }
        });
    }

    /// M20 — start the "Check for updates" worker: fetch the
    /// stable release list and report the newest stable version
    /// (no silent update — the panel only reports it).
    fn start_office_update_check(&mut self) {
        if self.office_update_rx.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel::<OfficeWorkerMsg>();
        self.office_update_rx = Some(rx);
        self.office_update_result = None;
        std::thread::spawn(move || {
            let cancel = Arc::new(AtomicBool::new(false));
            let message = match pdf_core::latest_stable_version(&cancel) {
                Ok(version) => version,
                Err(pdf_core::Error::DownloadFailed { detail }) => detail,
                Err(e) => job::map_error(&e),
            };
            let _ = tx.send(OfficeWorkerMsg::UpdateResult(message));
        });
    }

    /// M20 — start downloading the HTML page the user typed, on a
    /// worker thread. On success the downloaded file becomes the
    /// HTML tool's input (polled in `poll_channels`); on failure
    /// the panel shows the reason and the user can retry.
    fn start_html_fetch(&mut self) {
        let url = self.html_url_text.trim().to_string();
        if url.is_empty() || self.html_fetching {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel::<OfficeWorkerMsg>();
        self.html_fetch_rx = Some(rx);
        self.html_fetching = true;
        self.html_fetch_error = None;
        std::thread::spawn(move || {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let dir = std::env::temp_dir()
                .join(format!("pdf-all-in-one-247-html-{}-{nanos}", std::process::id()));
            let _ = std::fs::create_dir_all(&dir);
            let dest = dir.join("page.html");
            let cancel = Arc::new(AtomicBool::new(false));
            let mut sink = |_: u64, _: Option<u64>| {};
            match pdf_core::download_file(&url, &dest, None, None, &mut sink, &cancel) {
                Ok(_) => {
                    let _ = tx.send(OfficeWorkerMsg::HtmlFetched(dest));
                }
                Err(e) => {
                    let _ = tx.send(OfficeWorkerMsg::DownloadFailed(job::map_error(&e)));
                }
            }
        });
    }

    /// M20 — the shared LibreOffice engine panel shown at the top
    /// of every Office tool page and in Settings: Ready shows the
    /// installed version; Missing shows the download (pinned
    /// version + size + licences), progress while downloading, and
    /// Retry after a failure. The panel never downloads on its
    /// own — only the Download button starts it. The update check
    /// only reports the newest stable version; it never upgrades
    /// silently.
    fn show_office_engine_panel(
        &mut self,
        ui: &mut egui::Ui,
        rtl: bool,
        t: &'static i18n::Strings,
    ) {
        let lang = self.language();
        let at = i18n::app_strings(lang);
        option_group_heading(
            ui,
            rtl,
            at.office_engine_heading,
            category_color("Convert to PDF"),
        );
        match &self.office_status {
            Some(pdf_core::OfficeStatus::Ready { version, .. }) => {
                aligned_label(
                    ui,
                    rtl,
                    &at.office_engine_ready.replace("{}", version),
                );
            }
            _ => {
                aligned_label(ui, rtl, at.office_engine_missing);
            }
        }
        match &self.office_download {
            OfficeDownloadState::Idle => {
                let size = format_size(pdf_core::PINNED_LIBREOFFICE_WINDOWS_SIZE_BYTES);
                aligned_label(ui, rtl, &at.office_download_size.replace("{}", &size));
                aligned_label(ui, rtl, at.office_licence_note);
                if ui.button(at.office_download_button).clicked() {
                    self.start_office_download();
                }
                if cfg!(target_os = "windows") {
                    aligned_label(ui, rtl, at.office_install_note);
                }
            }
            OfficeDownloadState::Downloading { received, total } => {
                let progress = match total {
                    Some(t) if *t > 0 => (*received as f32 / *t as f32).clamp(0.0, 1.0),
                    _ => 0.0,
                };
                let text = match total {
                    Some(t) => format!("{} / {}", format_size(*received), format_size(*t)),
                    None => format_size(*received),
                };
                aligned_label(ui, rtl, &at.office_downloading.replace("{}", &text));
                ui.add(
                    egui::ProgressBar::new(progress)
                        .show_percentage()
                        .animate(true),
                );
                if ui.button(t.cancel).clicked() {
                    if let Some(cancel) = &self.office_download_cancel {
                        cancel.store(true, std::sync::atomic::Ordering::SeqCst);
                    }
                }
            }
            OfficeDownloadState::Installing => {
                aligned_label(ui, rtl, at.office_download_done);
            }
            OfficeDownloadState::Done => {
                aligned_label(ui, rtl, at.office_licence_note);
            }
            OfficeDownloadState::Failed(message) => {
                aligned_label(
                    ui,
                    rtl,
                    &at.office_download_failed.replace("{}", message),
                );
                if ui.button(at.office_download_retry).clicked() {
                    self.start_office_download();
                }
            }
        }
        ui.add_space(4.0);
        let checking = self.office_update_rx.is_some();
        if ui
            .add_enabled(!checking, egui::Button::new(at.office_update_check))
            .clicked()
        {
            self.start_office_update_check();
        }
        if let Some(result) = &self.office_update_result {
            if result == pdf_core::PINNED_LIBREOFFICE_VERSION {
                aligned_label(
                    ui,
                    rtl,
                    &at.office_update_latest
                        .replace("{}", pdf_core::PINNED_LIBREOFFICE_VERSION),
                );
            } else if result
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_digit())
            {
                aligned_label(ui, rtl, &at.office_update_available.replace("{}", result));
            } else {
                aligned_label(ui, rtl, result);
            }
        }
    }

    /// M20 — poll the LibreOffice download / update-check / HTML
    /// fetch channels (non-blocking). Called once per frame from
    /// `poll_channels`.
    fn poll_office_channels(&mut self) {
        if let Some(rx) = &self.office_download_rx {
            loop {
                match rx.try_recv() {
                    Ok(OfficeWorkerMsg::DownloadProgress(received, total)) => {
                        self.office_download =
                            OfficeDownloadState::Downloading { received, total };
                    }
                    Ok(OfficeWorkerMsg::DownloadInstalling) => {
                        self.office_download = OfficeDownloadState::Installing;
                    }
                    Ok(OfficeWorkerMsg::DownloadDone(_path)) => {
                        self.office_download = OfficeDownloadState::Done;
                        self.office_download_rx = None;
                        self.office_download_cancel = None;
                        self.refresh_office_status();
                        break;
                    }
                    Ok(OfficeWorkerMsg::DownloadFailed(message)) => {
                        self.office_download = OfficeDownloadState::Failed(message);
                        self.office_download_rx = None;
                        self.office_download_cancel = None;
                        break;
                    }
                    Ok(_) => {}
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        if matches!(
                            self.office_download,
                            OfficeDownloadState::Downloading { .. }
                                | OfficeDownloadState::Installing
                        ) {
                            self.office_download = OfficeDownloadState::Failed(
                                "The download stopped unexpectedly. Try again.".to_string(),
                            );
                        }
                        self.office_download_rx = None;
                        self.office_download_cancel = None;
                        break;
                    }
                }
            }
        }
        if let Some(rx) = &self.office_update_rx {
            loop {
                match rx.try_recv() {
                    Ok(OfficeWorkerMsg::UpdateResult(message)) => {
                        self.office_update_result = Some(message);
                        self.office_update_rx = None;
                        break;
                    }
                    Ok(_) => {}
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        self.office_update_rx = None;
                        break;
                    }
                }
            }
        }
        if let Some(rx) = &self.html_fetch_rx {
            loop {
                match rx.try_recv() {
                    Ok(OfficeWorkerMsg::HtmlFetched(path)) => {
                        self.html_fetching = false;
                        self.html_fetch_error = None;
                        self.html_fetch_rx = None;
                        self.clear_html_temp_input();
                        let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                        self.tool_files
                            .entry("T-C2P-34")
                            .or_default()
                            .push(InputFile {
                                name: "page.html".to_string(),
                                path: path.clone(),
                                size_bytes: size,
                                pages: None,
                            });
                        self.html_temp_input = Some(path);
                        break;
                    }
                    Ok(OfficeWorkerMsg::DownloadFailed(message)) => {
                        self.html_fetching = false;
                        self.html_fetch_error = Some(message);
                        self.html_fetch_rx = None;
                        break;
                    }
                    Ok(_) => {}
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        self.html_fetching = false;
                        self.html_fetch_rx = None;
                        break;
                    }
                }
            }
        }
    }

    /// Back to Home (ui-spec §5.1). The job, if running, keeps running in
    /// the background only in the sense that its thread finishes; the UI
    /// drops its handle — cancelling first is the honest path, so a Run
    /// in progress blocks leaving via this button and must be cancelled.
    pub fn go_home(&mut self) {
        if self.job.is_some() {
            self.notice = i18n::app_strings(self.language())
                .job_still_running
                .to_string();
            return;
        }
        self.screen = Screen::Home;
        self.notice.clear();
    }

    /// Toggle a favourite (ui-spec §6.1). Immediate, no confirmation.
    /// The change is persisted at once.
    pub fn toggle_favourite(&mut self, tool_id: &'static str) {
        if !self.favourites.remove(tool_id) {
            self.favourites.insert(tool_id);
        }
        self.usage.toggle_favourite(tool_id);
        self.save_usage();
    }

    /// Start the job for the current tool page, on the real runner.
    /// Returns `false` when the Run must not start (no job running,
    /// minimum not met, a job is already running, or the tool is not
    /// built yet) — the button is disabled in those states too, so
    /// this is a second line of defence, not the only one. A tool
    /// that is not built yet sets a notice and never starts a job.
    pub fn start_run(&mut self) -> bool {
        let Screen::Tool(tool_id) = self.screen else {
            return false;
        };
        if self.job.is_some() {
            return false; // A second press must not start a second Run (§5.4).
        }
        let Some(tool) = tool_by_id(tool_id) else {
            return false;
        };
        if !job::is_implemented(tool_id) {
            // The notice names the tool in the interface language.
            let tool_name = i18n::tool_display(self.language(), tool_id)
                .map(|(n, _)| n.to_string())
                .unwrap_or_else(|| tool.name.to_string());
            self.notice = i18n::tool_not_built_m9(self.language(), &tool_name);
            return false;
        }
        let files = self.files_for(tool_id);
        if files.len() < tool.min_files {
            return false;
        }
        let inputs: Vec<PathBuf> = files.iter().map(|f| f.path.clone()).collect();
        let output_dir = self.effective_output_dir(tool_id);
        let output_name = if self.output_name.trim().is_empty() {
            match inputs.first() {
                Some(first) => job::default_output_name(tool_id, first),
                None => return false,
            }
        } else {
            self.output_name.trim().to_string()
        };
        // M9g: the options panels feed the runner now. Passwords
        // move into the request and are cleared from the UI state
        // immediately (security.md cross-cutting rules 1–3); the
        // runner refuses Protect/Unlock without one, and Run is
        // already disabled until the password state is valid (see
        // `options_ready`) — these checks are the second line of
        // defence for callers that bypass the button.
        if tool_id == "T-SEC-01" {
            if self.protect_password.is_empty() {
                self.notice = i18n::job_strings(self.language())
                    .enter_protect_password
                    .to_string();
                return false;
            }
            if self.protect_password != self.protect_confirm {
                self.notice = i18n::app_strings(self.language())
                    .passwords_do_not_match
                    .to_string();
                return false;
            }
        }
        if tool_id == "T-SEC-02" && self.unlock_password.is_empty() {
            self.notice = i18n::job_strings(self.language())
                .enter_unlock_password
                .to_string();
            return false;
        }
        // M11c A3 (second line of defence — the button is already
        // disabled by `options_ready`, but direct callers bypass
        // it): Auto-Rotate must not start without Tesseract. The
        // live check runs once per Run press, never per frame.
        if tool_id == "T-ORG-09" && self.rotate_mode == RotateModeUi::Auto {
            if let Some(message) = pdf_core::auto_rotate_preflight() {
                self.notice = message;
                return false;
            }
        }
        // M18 (second line of defence — the button is already
        // disabled by `options_ready`, but direct callers bypass
        // it): Merge must have valid per-file page selections, and
        // Rotate in per-page mode needs its angle list sized to the
        // first file's page count.
        let (merge_ranges, merge_rotations) = if tool_id == "T-ORG-01" {
            self.refresh_merge_state(tool_id);
            match &self.merge_error {
                Some(reason) => {
                    self.notice = reason.clone();
                    return false;
                }
                None => self.resolve_merge_state(tool_id),
            }
        } else {
            (Vec::new(), Vec::new())
        };
        if tool_id == "T-ORG-09" && self.rotate_mode == RotateModeUi::PerPage {
            self.sync_rotate_per_page(tool_id);
        }
        // M17 (second line of defence — the button is already
        // disabled by `options_ready`, but direct callers bypass
        // it): Split must have a valid panel state, and Organize
        // must have a non-empty working list.
        if tool_id == "T-ORG-02" {
            self.refresh_split_state(tool_id);
            if let Some(reason) = &self.split_error {
                self.notice = reason.clone();
                return false;
            }
        }
        if matches!(tool_id, "T-ORG-03" | "T-ORG-04") {
            self.sync_organize_editor(tool_id);
            if self.organize_entries.is_empty() {
                self.notice = i18n::app_strings(self.language())
                    .organize_all_deleted
                    .to_string();
                return false;
            }
        }
        // M19 (second line of defence — the button is already
        // disabled by `options_ready`, but direct callers bypass
        // it): the six new tools refuse to start with an invalid
        // panel state. Crop also runs `crop_check` against the
        // first input, which is the page-size-aware zero-crop block
        // (a crop that leaves no width or height on any selected
        // page); Delete resolves the selection against the real
        // page count, which refuses a range past the end of the
        // file and deleting every page.
        if tool_id == "T-EDT-04" {
            if let Err(reason) = self.resolve_watermark() {
                self.notice = reason;
                return false;
            }
        }
        if tool_id == "T-ORG-25" {
            if let Err(reason) = self.resolve_page_numbers() {
                self.notice = reason;
                return false;
            }
        }
        if tool_id == "T-ORG-06" {
            match self.resolve_delete_selection() {
                Err(reason) => {
                    self.notice = reason;
                    return false;
                }
                Ok(selection) => match inputs.first() {
                    Some(first) => match pdf_core::open_and_validate(first) {
                        Ok(doc) => {
                            let count = doc.page_count as u32;
                            match selection.resolve(count, first) {
                                Ok(pages) => {
                                    let selected: std::collections::HashSet<u32> =
                                        pages.into_iter().collect();
                                    if (count as usize) <= selected.len() {
                                        self.notice = i18n::app_strings(self.language())
                                            .delete_all_pages
                                            .to_string();
                                        return false;
                                    }
                                }
                                Err(err) => {
                                    self.notice = err.to_string();
                                    return false;
                                }
                            }
                        }
                        Err(err) => {
                            self.notice = err.to_string();
                            return false;
                        }
                    },
                    None => return false,
                },
            }
        }
        if tool_id == "T-ORG-05" {
            if let Err(reason) = self.resolve_extract_selection() {
                self.notice = reason;
                return false;
            }
        }
        if tool_id == "T-EDT-03" {
            match self.resolve_crop() {
                Err(reason) => {
                    self.notice = reason;
                    return false;
                }
                Ok(options) => {
                    if let Some(first) = inputs.first() {
                        if let Err(err) = pdf_core::crop_check(first, &options) {
                            self.notice = err.to_string();
                            return false;
                        }
                    }
                }
            }
        }
        if tool_id == "T-EDT-06" {
            if let Err(reason) = self.resolve_header_footer() {
                self.notice = reason;
                return false;
            }
        }
        // M26 (second line of defence, as above): Add Blank Page
        // and Alternate & Mix refuse to start with an invalid panel
        // state (bad position page, count or step).
        if tool_id == "T-ORG-07" {
            if let Err(reason) = self.resolve_blank_page() {
                self.notice = reason;
                return false;
            }
        }
        if tool_id == "T-ORG-11" {
            if let Err(reason) = self.resolve_alternate_mix() {
                self.notice = reason;
                return false;
            }
        }
        let protect = if tool_id == "T-SEC-01" {
            Some(job::ProtectRequest {
                password: std::mem::take(&mut self.protect_password),
                owner_password: if self.protect_owner_password.is_empty() {
                    None
                } else {
                    Some(std::mem::take(&mut self.protect_owner_password))
                },
                strength: self.protect_strength,
                restrictions: pdf_core::ProtectRestrictions {
                    allow_print: self.protect_allow_print,
                    allow_modify: self.protect_allow_modify,
                    allow_copy: self.protect_allow_copy,
                    allow_annotate: self.protect_allow_annotate,
                    allow_fill_forms: self.protect_allow_fill,
                    allow_accessibility: self.protect_allow_accessibility,
                    allow_assemble: self.protect_allow_assemble,
                },
                current_password: if self.protect_current_password.is_empty() {
                    None
                } else {
                    Some(std::mem::take(&mut self.protect_current_password))
                },
            })
        } else {
            None
        };
        // The confirmation is not part of the request — clear it
        // with the password.
        self.protect_confirm.clear();
        let unlock_password = if tool_id == "T-SEC-02" {
            Some(std::mem::take(&mut self.unlock_password))
        } else {
            None
        };
        let ocr = if tool_id == "T-OCR-01" {
            let languages = if self.ocr_selected_languages.is_empty() {
                vec!["eng".to_string()]
            } else {
                self.ocr_selected_languages.clone()
            };
            Some(pdf_core::OcrOptions {
                languages,
                ..Default::default()
            })
        } else {
            None
        };
        // M21 (second line of defence — the button is already
        // disabled by `options_ready`, but direct callers bypass
        // it): Redact / Edit / Sign refuse to start with nothing
        // to do.
        if tool_id == "T-SEC-11" {
            if let Err(reason) = self.resolve_redact() {
                self.notice = reason;
                return false;
            }
        }
        if tool_id == "T-EDT-01" {
            if let Err(reason) = self.resolve_edit() {
                self.notice = reason;
                return false;
            }
        }
        if tool_id == "T-EDT-07" {
            if let Err(reason) = self.resolve_sign() {
                self.notice = reason;
                return false;
            }
        }
        if tool_id == "T-SEC-08" {
            if let Err(reason) = self.resolve_digital_sign() {
                self.notice = reason;
                return false;
            }
        }
        // M22 (second line of defence — same as above): PDF to SVG
        // refuses to start with an unparseable page selection.
        if tool_id == "T-CFP-06" {
            if let Err(reason) = self.resolve_svg() {
                self.notice = reason;
                return false;
            }
        }
        let req = JobRequest {
            tool_id,
            inputs,
            output_dir,
            output_name,
            blank_separator: self.merge_blank_separator,
            // M17: the Split panel feeds the runner now (ranges /
            // fixed / every page / max size, plus the per-part
            // compress toggle); the Organize editor feeds the plan.
            // Before M17 both ran on their defaults (a full copy).
            // M18: the Merge panel feeds per-file page selections
            // and rotations (validated by `refresh_merge_state`).
            merge_ranges: merge_ranges.clone(),
            merge_rotations: merge_rotations.clone(),
            split_mode: if tool_id == "T-ORG-02" {
                Some(self.resolve_split_mode())
            } else {
                None
            },
            split_compress: tool_id == "T-ORG-02" && self.split_compress_each,
            rotate: if tool_id == "T-ORG-09" {
                Some(match self.rotate_mode {
                    RotateModeUi::Auto => job::RotateRequest::Auto,
                    RotateModeUi::Manual => job::RotateRequest::Manual {
                        amount: self.rotate_amount,
                        selection: pdf_core::PageSelection::parse(&self.rotate_selection_text)
                            .unwrap_or(pdf_core::PageSelection::All),
                        filter: self.rotate_scope,
                    },
                    RotateModeUi::PerPage => job::RotateRequest::PerPage {
                        angles: self
                            .rotate_per_page_angles
                            .iter()
                            .enumerate()
                            .filter_map(|(i, angle)| {
                                angle.map(|a| (i as u32 + 1, a))
                            })
                            .collect(),
                    },
                })
            } else {
                None
            },
            organize: if matches!(tool_id, "T-ORG-03" | "T-ORG-04") {
                self.organize_plan(tool_id)
            } else {
                None
            },
            // M9g: the PDF-to-Images panel supplies resolution (and
            // JPEG quality for JPG); PDF to Text has no panel and
            // runs on all pages. M18: T-CFP-01 also supplies the
            // page selection and the mode (render vs extract).
            pdf_to_images: if matches!(
                tool_id,
                "T-CFP-01" | "T-CFP-02" | "T-CFP-03" | "T-CFP-04" | "T-CFP-05"
            ) {
                Some(pdf_core::PdfToImagesOptions {
                    dpi: self.pdf_images_dpi,
                    jpeg_quality: self.pdf_images_quality,
                    selection: if tool_id == "T-CFP-01" {
                        pdf_core::PageSelection::parse(&self.pdf_images_selection_text)
                            .unwrap_or(pdf_core::PageSelection::All)
                    } else {
                        pdf_core::PageSelection::All
                    },
                    mode: self.pdf_images_mode,
                })
            } else {
                None
            },
            pdf_to_text_selection: None,
            // M18: the Compress panel supplies the full option set —
            // quality level (or custom quality) plus max DPI and the
            // object/metadata/attachment toggles — or a target size.
            compress: if tool_id == "T-CMP-01" {
                Some(pdf_core::CompressOptions {
                    quality: self.compress_quality,
                    max_dpi: self.compress_max_dpi,
                    remove_unused_objects: self.compress_remove_unused,
                    keep_metadata: self.compress_keep_metadata,
                    keep_attachments: self.compress_keep_attachments,
                })
            } else {
                None
            },
            compress_target: if tool_id == "T-CMP-01"
                && self.compress_mode == CompressModeUi::Target
            {
                Some(self.compress_target)
            } else if matches!(
                tool_id,
                "T-CMP-02" | "T-CMP-03" | "T-CMP-04" | "T-CMP-05" | "T-CMP-06" | "T-CMP-07"
            ) {
                // M23: a target-size variant always runs its fixed
                // target (the runner also derives it from the tool
                // id as a second line of defence).
                pdf_core::target_size_for_tool(tool_id)
            } else {
                None
            },
            // M18: the Images-to-PDF panel supplies page size,
            // orientation, margins, fit and per-file rotations.
            images_to_pdf: if matches!(tool_id, "T-C2P-04" | "T-C2P-11" | "T-C2P-35") {
                let rotations = self
                    .files_for(tool_id)
                    .iter()
                    .map(|f| self.images_rotations.get(&f.path).copied().unwrap_or(0))
                    .collect();
                Some(pdf_core::ImagesToPdfOptions {
                    page_size: self.images_page_size,
                    orientation: self.images_orientation,
                    margin: self.images_margin,
                    fit: self.images_fit,
                    rotations,
                })
            } else {
                None
            },
            protect,
            unlock_password,
            ocr,
            // M19: the six new tools feed the runner from their
            // panels; the resolvers above already validated the
            // state, so `.ok()` here cannot fail in practice.
            watermark: if tool_id == "T-EDT-04" {
                self.resolve_watermark().ok()
            } else {
                None
            },
            page_numbers: if tool_id == "T-ORG-25" {
                self.resolve_page_numbers().ok()
            } else {
                None
            },
            delete_selection: if tool_id == "T-ORG-06" {
                self.resolve_delete_selection().ok()
            } else {
                None
            },
            extract: if tool_id == "T-ORG-05" {
                self.resolve_extract_selection()
                    .ok()
                    .map(|selection| job::ExtractRequest {
                        selection,
                        per_page: self.extract_per_page,
                    })
            } else {
                None
            },
            crop: if tool_id == "T-EDT-03" {
                self.resolve_crop().ok()
            } else {
                None
            },
            header_footer: if tool_id == "T-EDT-06" {
                self.resolve_header_footer().ok()
            } else {
                None
            },
            // M20: the Office panels feed the runner.
            pdf_ocr_for_office: match tool_id {
                "T-CFP-07" => self.pdf_to_word_ocr,
                "T-CFP-08" => self.pdf_to_excel_ocr,
                "T-CFP-16" => self.pdf_to_ppt_ocr,
                _ => false,
            },
            excel_layout: if tool_id == "T-CFP-08" {
                Some(if self.excel_layout_multiple {
                    pdf_core::ExcelLayout::MultipleSheets
                } else {
                    pdf_core::ExcelLayout::OneSheet
                })
            } else {
                None
            },
            pdfa: if tool_id == "T-CMP-08" {
                Some(pdf_core::PdfAOptions {
                    level: self.pdfa_level,
                    allow_downgrade: self.pdfa_allow_downgrade,
                })
            } else {
                None
            },
            html_options: if tool_id == "T-C2P-34" {
                Some(pdf_core::HtmlToPdfOptions {
                    page_size: self.html_page_size,
                    orientation: self.html_orientation,
                    margin: self.html_margin,
                    single_long_page: self.html_single_long,
                })
            } else {
                None
            },
            // M21: Redact / Compare / Edit / Sign feed the runner
            // from their panels; the resolvers above already
            // validated the state, so `.ok()` here cannot fail in
            // practice. Scan shares the Images-to-PDF panel state
            // (see the `images_to_pdf` arm above).
            redact: if tool_id == "T-SEC-11" {
                self.resolve_redact().ok()
            } else {
                None
            },
            compare: if tool_id == "T-VEW-02" {
                Some(self.resolve_compare())
            } else {
                None
            },
            edit: if tool_id == "T-EDT-01" {
                self.resolve_edit().ok()
            } else {
                None
            },
            sign: if tool_id == "T-EDT-07" {
                self.resolve_sign().ok()
            } else {
                None
            },
            // M22: the Sign panel's invite fields feed the second
            // output of the Sign run; PDF to SVG and Digital
            // Signature feed their own runners.
            sign_invite: if tool_id == "T-EDT-07" {
                self.resolve_sign_invite()
            } else {
                None
            },
            svg: if tool_id == "T-CFP-06" {
                self.resolve_svg().ok()
            } else {
                None
            },
            digital_sign: if tool_id == "T-SEC-08" {
                self.resolve_digital_sign().ok()
            } else {
                None
            },
            // M26: Add Blank Page and Alternate & Mix feed the
            // runner from their panels; the resolvers above already
            // validated the state, so `.ok()` here cannot fail in
            // practice. Reverse Pages has no options beyond the
            // output name.
            blank_page: if tool_id == "T-ORG-07" {
                self.resolve_blank_page().ok()
            } else {
                None
            },
            alternate_mix: if tool_id == "T-ORG-11" {
                self.resolve_alternate_mix().ok()
            } else {
                None
            },
        };
        self.job = Some(RunningJob {
            tool_id,
            handle: job::start_job_in(req, self.language()),
            progress: 0.0,
        });
        self.last_error = None;
        self.notice.clear();
        true
    }

    /// Whether the current options-panel state allows a run for
    /// `tool_id` (M9g): `None` means ready, `Some(reason)` is the
    /// plain-language reason Run stays disabled. Only the password
    /// tools and (M11c A3) Auto-Rotate without Tesseract can block
    /// here — every other panel always has a valid state (its
    /// controls only offer valid values).
    ///
    /// M11c A3 adds one more blocker: Auto-Rotate without Tesseract.
    /// The check reads the value cached in `open_tool`, never a
    /// live process spawn — this runs every frame.
    ///
    /// M17 adds two more blockers: Split with an invalid panel
    /// state (no ranges, a bad fixed count, a bad max size — the
    /// cached `split_error`, refreshed in `show_tool_page` before
    /// this is read) and Organize with an empty working list (spec
    /// T-ORG-03 rule 10).
    ///
    /// M19 adds six more blockers, one per new tool: Watermark with
    /// empty text / no image, Page Numbers with an empty custom
    /// format or a bad start number, Delete with no pages chosen or
    /// every page chosen, Extract with no pages chosen, Crop with a
    /// bad margin, Header & Footer with both texts empty or a bad
    /// margin — each resolver returns the localised reason.
    fn options_ready(&self, tool_id: &str) -> Option<String> {
        // The reason is shown beside the Run button, so it is in the
        // interface language (M11f). The Tesseract message repeats
        // the pdf-core const's wording from the string table.
        let lang = self.language();
        match tool_id {
            "T-SEC-01" => {
                if self.protect_password.is_empty() {
                    Some(i18n::job_strings(lang).enter_protect_password.to_string())
                } else if self.protect_password != self.protect_confirm {
                    Some(i18n::app_strings(lang).passwords_do_not_match.to_string())
                } else {
                    None
                }
            }
            "T-SEC-02" => {
                if self.unlock_password.is_empty() {
                    Some(i18n::job_strings(lang).enter_unlock_password.to_string())
                } else {
                    None
                }
            }
            "T-ORG-09" => {
                if self.rotate_mode == RotateModeUi::Auto
                    && self.rotate_tesseract_available == Some(false)
                {
                    Some(i18n::app_strings(lang).tesseract_missing.to_string())
                } else {
                    None
                }
            }
            "T-ORG-02" => self.split_error.clone(),
            "T-ORG-03" | "T-ORG-04" => {
                if self.organize_entries.is_empty() {
                    Some(i18n::app_strings(lang).organize_all_deleted.to_string())
                } else {
                    None
                }
            }
            // M19: the resolver already returns the localised reason.
            "T-EDT-04" => self.resolve_watermark().err(),
            "T-ORG-25" => self.resolve_page_numbers().err(),
            "T-ORG-06" => match self.resolve_delete_selection() {
                Err(reason) => Some(reason),
                Ok(selection) => {
                    // Deleting every page leaves an empty document —
                    // block it once the page count is known. A
                    // selection past the end of the file is left to
                    // the engine, which refuses it at run time.
                    let count = self.split_page_count(tool_id);
                    let path = self.files_for(tool_id).first().map(|f| f.path.clone());
                    match (count, path) {
                        (Some(count), Some(path)) => match selection.resolve(count, &path) {
                            Ok(pages) => {
                                let selected: std::collections::HashSet<u32> =
                                    pages.into_iter().collect();
                                if (count as usize) <= selected.len() {
                                    Some(
                                        i18n::app_strings(lang)
                                            .delete_all_pages
                                            .to_string(),
                                    )
                                } else {
                                    None
                                }
                            }
                            Err(_) => None,
                        },
                        _ => None,
                    }
                }
            },
            "T-ORG-05" => self.resolve_extract_selection().err(),
            // M26: a bad position page / blank count / mix step
            // keeps Run disabled with the localised reason.
            "T-ORG-07" => self.resolve_blank_page().err(),
            "T-ORG-11" => self.resolve_alternate_mix().err(),
            "T-EDT-03" => self.resolve_crop().err(),
            "T-EDT-06" => self.resolve_header_footer().err(),
            // M21: Redact / Edit / Sign refuse to start with
            // nothing to do; Compare, Repair and Scan never block.
            "T-SEC-11" => self.resolve_redact().err(),
            "T-EDT-01" => self.resolve_edit().err(),
            "T-EDT-07" => self.resolve_sign().err(),
            // M22: Digital Signature needs a certificate; PDF to
            // SVG needs a parseable page selection. Validate
            // Signature never blocks.
            "T-SEC-08" => self.resolve_digital_sign().err(),
            "T-CFP-06" => self.resolve_svg().err(),
            "T-SEC-09" => None,
            "T-VEW-02" | "T-CMP-13" | "T-C2P-35" => None,
            // M20: Office tools that need LibreOffice stay blocked
            // until the cached engine status says Ready (the panel
            // shows the download). PDF to Excel and PDF/A run
            // without the engine, so they never block here.
            "T-CFP-07" | "T-CFP-16" | "T-C2P-01" | "T-C2P-02" | "T-C2P-03" => {
                if self.office_ready() {
                    None
                } else {
                    Some(i18n::app_strings(lang).office_not_ready.to_string())
                }
            }
            "T-C2P-34" => {
                if !self.office_ready() {
                    Some(i18n::app_strings(lang).office_not_ready.to_string())
                } else {
                    match self.html_source {
                        HtmlSourceUi::File => None,
                        HtmlSourceUi::Url => {
                            if self.files_for(tool_id).is_empty() {
                                Some(
                                    i18n::app_strings(lang)
                                        .html_need_input
                                        .to_string(),
                                )
                            } else {
                                None
                            }
                        }
                        HtmlSourceUi::Paste => {
                            if self.html_paste_text.trim().is_empty()
                                && self.files_for(tool_id).is_empty()
                            {
                                Some(
                                    i18n::app_strings(lang)
                                        .html_need_input
                                        .to_string(),
                                )
                            } else {
                                None
                            }
                        }
                    }
                }
            }
            _ => None,
        }
    }

    /// M21 adds three more blockers: Redact / Edit / Sign refuse
    /// to start with nothing to do (no search term, finder, rect
    /// or whole page; no item or form value; no signature or
    /// field). Compare, Repair and Scan never block here.
    ///
    /// Cancel the running job. The worker stops at its next step and the
    /// page returns to its ready state (§5.4, §2.1).
    pub fn cancel_run(&mut self) {
        if let Some(running) = &self.job {
            running
                .handle
                .cancel
                .store(true, std::sync::atomic::Ordering::SeqCst);
        }
    }

    /// Poll the job channel (non-blocking) and the picker/metadata
    /// channels. Called once per frame.
    fn poll_channels(&mut self, ctx: &egui::Context) {
        // M20: LibreOffice download / update-check / HTML fetch.
        self.poll_office_channels();
        // Job progress.
        if let Some(running) = &mut self.job {
            let mut finished: Option<JobMsg> = None;
            loop {
                match running.handle.rx.try_recv() {
                    Ok(JobMsg::Progress(p)) => {
                        running.progress = p;
                    }
                    Ok(msg) => {
                        finished = Some(msg);
                        break;
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        finished = Some(JobMsg::Cancelled);
                        break;
                    }
                }
            }
            if let Some(msg) = finished {
                // `tool_id` is `Copy`, so take it out before touching
                // other fields of `self` below.
                let tool_id = running.tool_id;
                match msg {
                    JobMsg::Done { outputs } => {
                        // The result panel headline shows one file (the
                        // first output); every output is recorded in
                        // Recent Files. Split is the only multi-output
                        // tool in M8 — its first part keeps the base name.
                        // M11e: the Auto-Rotate table is no longer the
                        // first file only — `rotation_by_file` collects
                        // every output's rows so the panel renders one
                        // merged table for the whole batch.
                        let rotation_by_file: Option<
                            Vec<(String, Vec<pdf_core::PageRotationResult>)>,
                        > = {
                            let groups: Vec<_> = outputs
                                .iter()
                                .filter_map(|o| {
                                    o.rotation_results
                                        .clone()
                                        .map(|rows| (o.name.clone(), rows))
                                })
                                .collect();
                            if groups.is_empty() {
                                None
                            } else {
                                Some(groups)
                            }
                        };
                        // M11-note: same shape as `rotation_by_file` —
                        // one (output name, note) per output that
                        // carried a note, so a batch run keeps every
                        // file's note instead of only the first file's
                        // (the old panel dropped them all: `JobResult`
                        // had no note field at all).
                        let notes_by_file: Option<Vec<(String, String)>> = {
                            let notes: Vec<_> = outputs
                                .iter()
                                .filter_map(|o| o.note.clone().map(|note| (o.name.clone(), note)))
                                .collect();
                            if notes.is_empty() { None } else { Some(notes) }
                        };
                        if let Some(output) = outputs.first() {
                            self.results.insert(
                                tool_id,
                                JobResult {
                                    output_name: output.name.clone(),
                                    path: output.path.clone(),
                                    output_size: output.size,
                                    pages: output.pages,
                                    // M11c B: the Auto-Rotate rows for
                                    // the results table; None for
                                    // every other tool.
                                    rotation_results: output.rotation_results.clone(),
                                    rotation_by_file,
                                    notes_by_file,
                                    // M18: every output path, so
                                    // "Continue with" can carry the
                                    // whole batch to the next tool.
                                    all_paths: outputs
                                        .iter()
                                        .map(|o| o.path.clone())
                                        .collect(),
                                },
                            );
                            self.notice = i18n::done_notice(self.language(), outputs.len());
                            // M11c A4 + boss order 2026-12-17 14:50:
                            // name every page that could not be
                            // rotated (with the reason: low
                            // confidence + guessed angle + value,
                            // undetermined, or failed) and every
                            // page rotated by majority vote, in the
                            // notice — a plain "Done" (or the old
                            // count-only note) would hide WHICH
                            // pages are still sideways. Entries span
                            // the whole batch, like the merged table
                            // (M11e); the file name is included only
                            // for a multi-file batch. (A missing
                            // engine never reaches here: A3 fails
                            // the job before it starts.)
                            let rotation_files = outputs
                                .iter()
                                .filter(|o| o.rotation_results.is_some())
                                .count();
                            let mut entries: Vec<i18n::RotationNoteEntry> = Vec::new();
                            for output in &outputs {
                                if let Some(rows) = &output.rotation_results {
                                    let file = if rotation_files > 1 {
                                        Some(output.name.clone())
                                    } else {
                                        None
                                    };
                                    for row in rows {
                                        use pdf_core::DetectionMethod as M;
                                        match row.method {
                                            M::Unchanged => match (
                                                row.guessed_rotation,
                                                row.confidence,
                                            ) {
                                                (Some(guessed_angle), Some(confidence)) => {
                                                    entries.push(
                                                        i18n::RotationNoteEntry::SkippedLowConfidence {
                                                            file: file.clone(),
                                                            page: row.page,
                                                            guessed_angle,
                                                            confidence,
                                                        },
                                                    )
                                                }
                                                _ => entries.push(
                                                    i18n::RotationNoteEntry::SkippedUndetermined {
                                                        file: file.clone(),
                                                        page: row.page,
                                                    },
                                                ),
                                            },
                                            M::Failed => entries.push(
                                                i18n::RotationNoteEntry::Failed {
                                                    file: file.clone(),
                                                    page: row.page,
                                                },
                                            ),
                                            M::OsdMajority => entries.push(
                                                i18n::RotationNoteEntry::Majority {
                                                    file: file.clone(),
                                                    page: row.page,
                                                    angle: row.rotation,
                                                    confidence: row.confidence.unwrap_or(0.0),
                                                },
                                            ),
                                            M::TextVote | M::Osd | M::OsdRetry => {}
                                        }
                                    }
                                }
                            }
                            self.notice.push_str(&i18n::rotation_detail_note(
                                self.language(),
                                &entries,
                            ));
                        }
                        // A successful Run is the event that records
                        // the tool in Recently Used and the output in
                        // Recent Files (§5.5, §6.2, §6.4). A failed or
                        // cancelled run records nothing.
                        self.usage.record_successful_run(tool_id);
                        for output in &outputs {
                            self.usage
                                .record_output_file(&output.path, tool_id, output.size);
                        }
                        self.save_usage();
                        self.last_error = None;
                    }
                    JobMsg::Failed { message } => {
                        // §5.4: the button returns to enabled, the
                        // files and options are kept, never cleared.
                        // The message lives in the result area with a
                        // retry action; the old notice must not linger
                        // beside it.
                        self.notice.clear();
                        self.last_error = Some(message);
                    }
                    JobMsg::Cancelled => {
                        self.last_error = None;
                        self.notice = i18n::app_strings(self.language())
                            .cancelled_notice
                            .to_string();
                    }
                    JobMsg::Progress(_) => unreachable!(),
                }
                self.job = None;
            } else {
                // Keep repainting while the job runs so the bar moves.
                ctx.request_repaint();
            }
        }

        // Native folder picker result (output-folder choice).
        if let Some(rx) = &self.folder_rx {
            match rx.try_recv() {
                Ok(Some(dir)) => {
                    if self.folder_pick_for_settings {
                        // M15: Settings default output folder.
                        self.set_default_output_dir(Some(dir));
                    } else {
                        // Changing the folder only affects the next Run.
                        self.output_dir = Some(dir);
                    }
                    self.folder_rx = None;
                    self.folder_pick_for_settings = false;
                }
                Ok(None) => {
                    // User cancelled the dialog — not an error.
                    self.folder_rx = None;
                    self.folder_pick_for_settings = false;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    self.folder_rx = None;
                    self.folder_pick_for_settings = false;
                }
            }
        }

        // Native save-dialog result (Save as): copy the output file
        // to the chosen destination. The original is not moved.
        if let Some(rx) = &self.save_as_rx {
            match rx.try_recv() {
                Ok(Some(dest)) => {
                    let pending = self.save_as_for.take();
                    self.save_as_rx = None;
                    if let Some(result) = pending {
                        match std::fs::copy(&result.path, &dest) {
                            Ok(_) => {
                                let name = dest
                                    .file_name()
                                    .map(|n| n.to_string_lossy().to_string())
                                    .unwrap_or_else(|| dest.display().to_string());
                                self.notice = i18n::save_copy_as(self.language(), &name);
                            }
                            Err(_) => {
                                self.notice = i18n::app_strings(self.language())
                                    .save_copy_failed
                                    .to_string();
                            }
                        }
                    }
                }
                Ok(None) => {
                    // User cancelled the dialog — not an error.
                    self.save_as_rx = None;
                    self.save_as_for = None;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    self.save_as_rx = None;
                    self.save_as_for = None;
                }
            }
        }

        // Native image picker result (Watermark stamp image, M19).
        if let Some(rx) = &self.watermark_image_rx {
            match rx.try_recv() {
                Ok(Some(path)) => {
                    self.watermark_image_path = Some(path);
                    self.watermark_image_rx = None;
                }
                Ok(None) => {
                    // User cancelled the dialog — not an error.
                    self.watermark_image_rx = None;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    self.watermark_image_rx = None;
                }
            }
        }


        // Native image picker result (Edit image item / Sign
        // uploaded signature, M21).
        for (rx_slot, path_slot) in [
            (&mut self.edit_image_rx, &mut self.edit_image_path),
            (&mut self.sign_image_rx, &mut self.sign_image_path),
            (&mut self.digisign_cert_rx, &mut self.digisign_cert_path),
        ] {
            if let Some(rx) = rx_slot.as_ref() {
                match rx.try_recv() {
                    Ok(Some(path)) => {
                        *path_slot = Some(path);
                        *rx_slot = None;
                    }
                    Ok(None) => {
                        // User cancelled the dialog — not an error.
                        *rx_slot = None;
                    }
                    Err(TryRecvError::Empty) => {}
                    Err(TryRecvError::Disconnected) => {
                        *rx_slot = None;
                    }
                }
            }
        }

        // Native file picker result.
        if let Some(rx) = &self.picker_rx {
            match rx.try_recv() {
                Ok(Some(paths)) => {
                    let tool_id = self.picker_tool.take().unwrap_or("T-ORG-01");
                    let from_home = self.picker_from_home;
                    self.picker_rx = None;
                    self.picker_from_home = false;
                    if from_home {
                        // M15 (boss point 4): a Home pick does NOT
                        // silently land on Merge — the files wait for
                        // the user to choose the tool to use next.
                        self.home_pick_completed(paths);
                    } else {
                        self.add_paths(tool_id, paths);
                    }
                }
                Ok(None) => {
                    // User cancelled the dialog — not an error, nothing to do.
                    self.picker_rx = None;
                    self.picker_tool = None;
                    self.picker_from_home = false;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    self.picker_rx = None;
                    self.picker_tool = None;
                    self.picker_from_home = false;
                }
            }
        }

        // Page counts and thumbnails from worker threads.
        if let Some(rx) = &self.meta_rx {
            loop {
                match rx.try_recv() {
                    Ok(MetaMsg::Pages { path, result }) => {
                        if let Ok(pages) = result {
                            self.thumb_pages.insert(path.clone(), pages as u32);
                            for files in self.tool_files.values_mut() {
                                for f in files.iter_mut() {
                                    if f.path == path {
                                        f.pages = Some(pages as u32);
                                    }
                                }
                            }
                        }
                    }
                    Ok(MetaMsg::PageThumb { path, page, result }) => {
                        match result {
                            Ok((w, h, rgba)) => {
                                let image = egui::ColorImage::from_rgba_unmultiplied(
                                    [w as usize, h as usize],
                                    &rgba,
                                );
                                // The texture is uploaded before the
                                // path moves into the map key.
                                let texture = ctx.load_texture(
                                    format!("thumb-{}-{page}", path.display()),
                                    image,
                                    egui::TextureOptions::default(),
                                );
                                self.page_thumbs.insert((path, page), texture);
                            }
                            Err(e) => {
                                self.thumb_failed.entry(path).or_insert(e);
                            }
                        }
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        self.meta_rx = None;
                        break;
                    }
                }
            }
            self.refresh_thumb_status();
        }
    }

    /// Rebuild the thumbnail status line for the current tool page
    /// (M15): "N of M pages" across the page's PDF inputs, naming
    /// the real render path (PDFium). Empty while nothing is known
    /// yet; a render failure names the reason instead.
    fn refresh_thumb_status(&mut self) {
        let tool_id = match self.screen {
            Screen::Tool(id) => id,
            _ => {
                self.thumb_status.clear();
                return;
            }
        };
        let mut done = 0usize;
        let mut total = 0usize;
        for file in self.files_for(tool_id) {
            if file.path.extension().is_some_and(|e| e == "pdf") {
                done += self.page_thumb_count(&file.path);
                total += self.thumb_pages.get(&file.path).copied().unwrap_or(0) as usize;
            }
        }
        let lang = self.language();
        if total == 0 {
            if let Some(first) = self
                .files_for(tool_id)
                .iter()
                .find(|f| f.path.extension().is_some_and(|e| e == "pdf"))
            {
                if let Some(err) = self.thumb_failed.get(&first.path) {
                    self.thumb_status = i18n::thumbs_unavailable(lang, err);
                    return;
                }
            }
            self.thumb_status.clear();
        } else {
            self.thumb_status = i18n::thumbs_rendered(lang, done, total);
        }
    }

    /// Add real files chosen in the picker, dropped onto the window, or
    /// dropped onto a drop zone. Never clears existing files (§5.2).
    /// Refuses files of a type the tool cannot use, naming the file and
    /// the accepted types, at add time — never silently at Run time.
    pub fn add_paths(&mut self, tool_id: &'static str, paths: Vec<PathBuf>) {
        let Some(tool) = tool_by_id(tool_id) else {
            return;
        };
        let accepted = accepted_extensions(tool_id);
        // The language is captured before the `files` borrow below:
        // the notices inside the loop cannot borrow `self` while
        // `files` is borrowed.
        let lang = self.language();
        let files = self.tool_files.entry(tool_id).or_default();
        // Metadata (page count / thumbnail) is requested after the loop:
        // the borrow of `files` above must end before `&mut self` is used.
        let mut to_request: Vec<(PathBuf, bool)> = Vec::new();
        // M12 fix: a rejection notice must survive the end of this fn
        // (see the clear below) — track whether anything was refused.
        let mut rejected = false;
        for path in paths {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| path.display().to_string());
            let ext = path
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if !accepted.iter().any(|a| *a == ext) {
                self.notice = i18n::cannot_use_here(lang, &name, &accepted.join(", "));
                rejected = true;
                continue;
            }
            if let Some(max) = tool.max_files {
                if files.len() >= max {
                    self.notice = i18n::only_n_files(lang, max);
                    rejected = true;
                    continue;
                }
            }
            let size_bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            // M15: every PDF gets thumbnails for ALL its pages, not
            // just the first file's first page.
            let is_pdf = ext == "pdf";
            files.push(InputFile {
                name,
                path: path.clone(),
                size_bytes,
                pages: None,
            });
            to_request.push((path, is_pdf));
        }
        for (path, with_thumb) in to_request {
            self.request_metadata(path, with_thumb);
        }
        // The output name follows the first input (§5.3), unless the
        // user typed a custom name.
        self.refresh_output_name(tool_id);
        // M12 fix: the old unconditional clear erased the rejection
        // notice set in the loop above, so the user never saw why
        // their files were refused (C6 M12 FAIL: "0 files added" with
        // no explanation). Only clear a stale notice when this add
        // fully succeeded; keep the refusal notice otherwise.
        if !rejected {
            self.notice.clear();
        }
    }

    /// Ask worker threads for a file's page count (through `pdf-core`),
    /// and for a PDF also a thumbnail bitmap per page (also through
    /// `pdf-core` — the UI never decodes a PDF itself, §2.6).
    ///
    /// M15 (boss point 1): thumbnails cover EVERY page, not just the
    /// first — the worker first counts the pages, then renders each
    /// one at [`THUMB_DPI`] and reports it as a `PageThumb` message,
    /// so previews appear progressively while the UI stays responsive.
    fn request_metadata(&mut self, path: PathBuf, with_thumb: bool) {
        if self.meta_tx.is_none() {
            let (tx, rx) = channel::<MetaMsg>();
            self.meta_tx = Some(tx);
            self.meta_rx = Some(rx);
        }
        let Some(tx) = self.meta_tx.clone() else {
            return;
        };
        let is_pdf = path.extension().is_some_and(|e| e == "pdf");
        let render_thumbs = with_thumb && is_pdf;
        thread::spawn(move || {
            let pages = pdf_core::render::page_count(&path).map_err(|e| e.to_string());
            let _ = tx.send(MetaMsg::Pages {
                path: path.clone(),
                result: pages,
            });
            if render_thumbs {
                // M16: one load for all pages (render_all_pages_rgba)
                // instead of one load per page — the callback keeps
                // the progressive UI (each thumbnail appears as soon
                // as it renders). A mid-batch failure is reported
                // once, for the first page that did not render.
                let delivered = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
                let delivered_in_cb = delivered.clone();
                let batch = pdf_core::render::render_all_pages_rgba(
                    &path,
                    THUMB_DPI,
                    |page, bm| {
                        delivered_in_cb.store(page + 1, std::sync::atomic::Ordering::SeqCst);
                        let _ = tx.send(MetaMsg::PageThumb {
                            path: path.clone(),
                            page,
                            result: Ok((bm.width, bm.height, bm.rgba)),
                        });
                    },
                );
                if let Err(e) = batch {
                    let _ = tx.send(MetaMsg::PageThumb {
                        path: path.clone(),
                        page: delivered.load(std::sync::atomic::Ordering::SeqCst),
                        result: Err(e.to_string()),
                    });
                }
            }
        });
    }

    /// Open the native file picker (rfd async, worker thread) for a tool.
    fn open_picker(&mut self, tool_id: &'static str) {
        if self.picker_rx.is_some() {
            return; // A picker is already open.
        }
        // M12 fix: the picker filter follows the tool (image tools
        // show an "Image files" filter instead of "PDF files").
        self.picker_rx = Some(dialogs::pick_files_async_in(
            self.language(),
            accepted_extensions(tool_id),
        ));
        self.picker_tool = Some(tool_id);
        self.picker_from_home = false;
    }

    /// M15 (boss point 4): open the picker from the Home drop zone.
    /// The filter accepts PDFs and images (the chooser afterwards
    /// offers only the tools that can use the picked file type), and
    /// the result waits in `home_pending` until the user picks the
    /// tool to use next — it never silently lands on Merge.
    fn open_picker_from_home(&mut self) {
        if self.picker_rx.is_some() {
            return; // A picker is already open.
        }
        self.picker_rx = Some(dialogs::pick_files_async_in(
            self.language(),
            vec![
                "pdf", "jpg", "jpeg", "png", "webp", "bmp", "tiff", "heic", "gif",
            ],
        ));
        self.picker_tool = None;
        self.picker_from_home = true;
    }

    /// M15: a Home pick completed — hold the files for the tool
    /// chooser instead of adding them anywhere. Files no tool can
    /// use are refused with the usual notice and never held.
    pub fn home_pick_completed(&mut self, paths: Vec<PathBuf>) {
        let usable: Vec<PathBuf> = paths
            .into_iter()
            .filter(|p| {
                let ext = p
                    .extension()
                    .map(|e| e.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                registry::TOOLS
                    .iter()
                    .any(|t| t.input_types.contains(&ext.as_str()))
            })
            .collect();
        if usable.is_empty() {
            self.notice = i18n::cannot_use_here(
                self.language(),
                "file",
                &"pdf, jpg, png",
            );
            self.home_pending = None;
        } else {
            self.home_pending = Some(usable);
            self.notice.clear();
        }
    }

    /// M15: files picked on Home, waiting for the tool choice (`None`
    /// = no pick waiting).
    pub fn home_pending_files(&self) -> Option<&[PathBuf]> {
        self.home_pending.as_deref()
    }

    /// M15: tools the Home chooser offers for the pending pick —
    /// every tool that accepts at least one pending file's type, in
    /// registry order. Empty when no pick is waiting.
    pub fn home_chooser_tools(&self) -> Vec<&'static registry::Tool> {
        let Some(pending) = &self.home_pending else {
            return Vec::new();
        };
        let exts: Vec<String> = pending
            .iter()
            .map(|p| {
                p.extension()
                    .map(|e| e.to_string_lossy().to_lowercase())
                    .unwrap_or_default()
            })
            .collect();
        registry::TOOLS
            .iter()
            .filter(|t| {
                exts.iter()
                    .any(|e| t.input_types.contains(&e.as_str()))
            })
            .collect()
    }

    /// M15: carry the pending Home pick into `tool_id` and open that
    /// tool page with the files already added. Returns `false` when
    /// there is no pending pick or the tool cannot use the files.
    pub fn choose_tool_for_home_pick(&mut self, tool_id: &'static str) -> bool {
        let Some(pending) = self.home_pending.take() else {
            return false;
        };
        let accepted = accepted_extensions(tool_id);
        let usable: Vec<PathBuf> = pending
            .into_iter()
            .filter(|p| {
                let ext = p
                    .extension()
                    .map(|e| e.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                accepted.iter().any(|a| *a == ext)
            })
            .collect();
        if usable.is_empty() {
            return false;
        }
        self.open_tool(tool_id);
        self.add_paths(tool_id, usable);
        true
    }

    /// M15: dismiss a pending Home pick without choosing a tool.
    pub fn cancel_home_pick(&mut self) {
        self.home_pending = None;
        self.notice.clear();
    }

    /// Open the native folder picker (rfd async, worker thread) for the
    /// output-folder choice. Changing the folder only affects the next Run.
    fn open_folder_picker(&mut self) {
        if self.folder_rx.is_some() {
            return; // A picker is already open.
        }
        self.folder_rx = Some(dialogs::pick_folder_async());
        self.folder_pick_for_settings = false;
    }

    /// M15: open the folder picker for the Settings default output
    /// folder (the result lands in Settings, not in a tool page).
    fn open_settings_folder_picker(&mut self) {
        if self.folder_rx.is_some() {
            return; // A picker is already open.
        }
        self.folder_rx = Some(dialogs::pick_folder_async());
        self.folder_pick_for_settings = true;
    }

    /// Start a Save-as flow for a result: open the native save dialog
    /// pre-filled with the output name; the file is copied (not moved)
    /// when the user picks a destination.
    fn start_save_as(&mut self, result: &JobResult) {
        if self.save_as_rx.is_some() {
            return; // A save dialog is already open.
        }
        self.save_as_for = Some(result.clone());
        self.save_as_rx = Some(dialogs::save_file_async(&result.output_name));
    }

    /// Accept files dropped onto the window from the OS (§2.1).
    fn accept_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        if dropped.is_empty() {
            return;
        }
        // A drop on Home opens the first tool that can take the file is
        // NOT what the spec wants: a drop opens the "what do you want to
        // do" sheet (§7.3). The sheet is not built in this prototype, so
        // a Home drop opens Merge for PDFs (recorded as a gap) and files
        // dropped on a tool page go straight onto that page.
        match self.screen {
            Screen::Home => {
                let pdfs: Vec<PathBuf> = dropped
                    .iter()
                    .filter(|p| {
                        p.extension()
                            .map(|e| e.to_string_lossy().to_lowercase() == "pdf")
                            .unwrap_or(false)
                    })
                    .cloned()
                    .collect();
                if !pdfs.is_empty() {
                    self.open_tool("T-ORG-01");
                    self.add_paths("T-ORG-01", pdfs);
                    self.notice = i18n::app_strings(self.language())
                        .dropped_pdfs_notice
                        .to_string();
                }
            }
            Screen::Tool(tool_id) => {
                self.add_paths(tool_id, dropped);
            }
            // A drop on Settings does nothing: files belong on a
            // tool page, and the Settings screen has no file list.
            Screen::Settings => {}
        }
    }

    // ------------------------------------------------------------------
    // Rendering
    // ------------------------------------------------------------------

    fn show_top_bar(&mut self, ui: &mut egui::Ui) {
        // Spike C: the top bar mirrors in RTL (ui-spec §8.3) — the app
        // mark moves to the right, settings + language to the left.
        // egui does not mirror a row automatically; the row is built in
        // a `right_to_left` layout so the first-added widget lands
        // rightmost. The search field's text is right-aligned in RTL
        // via `TextEdit::horizontal_align`.
        let t = self.t();
        let rtl = self.is_rtl();
        // Mockup `.topbar`: 48 px tall. M14: band fill #232323 +
        // 1 px #333333 divider on the bottom edge (y=47).
        let top_resp = egui::Panel::top("top_bar")
            .exact_size(48.0)
            .frame(egui::Frame::side_top_panel(ui.style()).fill(self.palette().band))
            .show(ui, |ui| {
            ui.with_layout(
                if rtl {
                    egui::Layout::right_to_left(egui::Align::Center)
                } else {
                    egui::Layout::left_to_right(egui::Align::Center)
                },
                |ui| {
                    // M11d: logo mark — a 26 px accent box with a white
                    // "P" — next to the app name. The name stays Latin
                    // in every language (ui-spec §8.3).
                    let (mark_rect, _) =
                        ui.allocate_exact_size(egui::vec2(26.0, 26.0), egui::Sense::hover());
                    ui.painter().rect_filled(mark_rect, 7.0, ACCENT);
                    ui.painter().text(
                        mark_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "P",
                        egui::FontId::proportional(13.0),
                        egui::Color32::WHITE,
                    );
                    ui.heading("PDF All in One 247");
                    // Centre: search field, the most prominent element (§4.1).
                    // Clicking it — or typing in it — opens the palette (§3.1).
                    // M11d: 36 px tall; the accent border while focused
                    // comes from the theme (`selection.stroke`, see
                    // `apply_theme`).
                    //
                    // M12 (mockup `.search`): the field carries a
                    // 1.5 px accent border. In practice the theme's
                    // focus border never shows: a click on this field
                    // opens the palette at once, so the TextEdit
                    // never holds keyboard focus. The border is
                    // therefore painted here, always, to match the
                    // mockup — where the search is the one blue
                    // element in the top bar.
                    let search_width = (ui.available_width() - 170.0).max(200.0);
                    let resp = ui.add_sized(
                        [search_width, 36.0],
                        egui::TextEdit::singleline(&mut self.home_search)
                            .hint_text(t.search_hint)
                            .align(if rtl {
                                egui::Align2::RIGHT_CENTER
                            } else {
                                egui::Align2::LEFT_CENTER
                            }),
                    );
                    ui.painter().rect_stroke(
                        resp.rect,
                        8.0,
                        egui::Stroke::new(1.5, ACCENT),
                        egui::StrokeKind::Middle,
                    );
                    if resp.clicked() {
                        self.open_palette(self.home_search.clone());
                    } else if resp.changed() {
                        self.open_palette(self.home_search.clone());
                    }
                    self.measure.search_rect = Some(resp.rect);
                    // Right (left in RTL): settings + language (§4.1).
                    // M15: Settings is a real screen now (boss point
                    // 5) — the button opens it; the language button
                    // cycles EN → AR → DE (spike scaffolding).
                    if ui.button(t.settings).clicked() {
                        self.open_settings();
                    }
                    let lang_label = self.language().button_label();
                    if ui.button(lang_label).clicked() {
                        self.cycle_language();
                    }
                },
            );
        });
        paint_band_divider(ui.painter(), top_resp.response.rect, BandEdge::Bottom, self.palette().band_border);
    }

    fn open_palette(&mut self, query: String) {
        self.palette_open = true;
        self.palette_query = query;
        self.palette_selected = 0;
        self.palette_just_opened = true;
    }

    fn close_palette(&mut self) {
        self.palette_open = false;
        self.palette_query.clear();
    }

    /// Palette rows plus the flat tool list keyboard navigation walks.
    /// Empty query: grouped Favourites / Recently used / Most Popular
    /// (§3.6), with empty groups omitted entirely. Query typed:
    /// grouped search (§3.2–§3.3) over the stored usage lists —
    /// format direction groups, then the plain ranked list, then
    /// category groups. Headings are rows for display only: they
    /// never enter the flat tool list, so Up/Down/Enter walk tools
    /// and the first tool stays selected by default (§3.2).
    fn palette_rows(&self) -> (Vec<PaletteRow>, Vec<&'static registry::Tool>) {
        let favs: Vec<&str> = self.usage.favourites.iter().map(String::as_str).collect();
        let used = self.usage.recently_used_ids();
        let query = self.palette_query.trim();
        if query.is_empty() {
            // M11f: the group headings come back in the interface
            // language (`empty_query_groups_in`).
            let groups = empty_query_groups_in(&favs, &used, self.language());
            let mut rows = Vec::new();
            let mut tools = Vec::new();
            for (label, group_tools) in groups {
                rows.push(PaletteRow::Heading(label));
                for tool in group_tools {
                    rows.push(PaletteRow::Tool(tool));
                    tools.push(tool);
                }
            }
            (rows, tools)
        } else {
            // M11f: search groups + direction/category headings in
            // the interface language (`search_tools_grouped_in`).
            let groups = search_tools_grouped_in(query, 8, &used, &favs, self.language());
            let mut rows = Vec::new();
            let mut tools = Vec::new();
            for group in groups {
                if !group.heading.is_empty() {
                    rows.push(PaletteRow::Heading(group.heading));
                }
                for tool in group.tools {
                    rows.push(PaletteRow::Tool(tool));
                    tools.push(tool);
                }
            }
            (rows, tools)
        }
    }

    /// "Did you mean" suggestions for a zero-match query (§3.6):
    /// the registry's suggestion band — tools within Damerau-
    /// Levenshtein distance 2 of the query, i.e. one typo beyond the
    /// search's own one-typo tolerance. Empty when nothing is close
    /// enough — then no heading is shown either.
    fn palette_suggestions(&self) -> Vec<&'static registry::Tool> {
        if self.palette_query.trim().is_empty() {
            return Vec::new();
        }
        registry::suggest_tools(&self.palette_query, 3)
    }

    fn show_palette(&mut self, ctx: &egui::Context) {
        if !self.palette_open {
            return;
        }
        let mut close = false;
        let mut open_tool: Option<&'static str> = None;
        let (rows, tools) = self.palette_rows();
        let tool_count = tools.len();
        let suggestions = if tool_count == 0 {
            self.palette_suggestions()
        } else {
            Vec::new()
        };
        // M11f: every palette string comes from the table.
        let t = i18n::app_strings(self.language());
        let lang = self.language();

        egui::Window::new("command_palette")
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 64.0))
            .default_width(560.0)
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.vertical(|ui| {
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.palette_query)
                            .hint_text(t.palette_hint),
                    );
                    if self.palette_just_opened {
                        resp.request_focus();
                        self.palette_just_opened = false;
                    }
                    ui.separator();
                    if tool_count == 0 {
                        ui.label(i18n::no_tool_matches(lang, &self.palette_query));
                        if !suggestions.is_empty() {
                            ui.add_space(6.0);
                            ui.label(egui::RichText::new(t.did_you_mean).strong());
                            for tool in &suggestions {
                                let label = palette_row_label(lang, tool);
                                if ui.selectable_label(false, label).clicked() {
                                    open_tool = Some(tool.id);
                                }
                            }
                        }
                        // KNOWN GAP (M7, ui-spec §3.6): the
                        // format-not-supported statement is not built —
                        // the palette cannot yet tell the user that a
                        // typed format has no conversion tool. See the
                        // M7 report.
                        if ui.button(t.browse_all_tools).clicked() {
                            self.screen = Screen::Home;
                            close = true;
                        }
                    } else {
                        let mut tool_idx = 0usize;
                        for row in &rows {
                            match row {
                                PaletteRow::Heading(label) => {
                                    // M11d: small caps, accent colour.
                                    ui.add_space(4.0);
                                    ui.label(
                                        egui::RichText::new(label.to_uppercase())
                                            .small()
                                            .strong()
                                            .color(self.palette().accent_text),
                                    );
                                }
                                PaletteRow::Tool(tool) => {
                                    let selected = tool_idx == self.palette_selected;
                                    let label = palette_row_label(lang, tool);
                                    // M11d: the selected row gets a faint
                                    // accent fill. A `selectable_label`
                                    // would paint the solid selection
                                    // colour instead, so the row is a
                                    // clickable label inside a frame.
                                    let resp = if selected {
                                        egui::Frame::new()
                                            .fill(accent_faint())
                                            .corner_radius(4.0)
                                            .inner_margin(egui::Margin::ZERO)
                                            .show(ui, |ui| {
                                                ui.add(
                                                    egui::Label::new(label)
                                                        .sense(egui::Sense::click()),
                                                )
                                            })
                                            .inner
                                    } else {
                                        ui.add(egui::Label::new(label).sense(egui::Sense::click()))
                                    };
                                    if resp.clicked() {
                                        open_tool = Some(tool.id);
                                    }
                                    tool_idx += 1;
                                }
                            }
                        }
                    }
                });
            });

        // Keyboard navigation (§3.2): Up/Down move, Enter opens, Esc closes.
        ctx.input(|i| {
            if i.key_pressed(egui::Key::ArrowDown) && tool_count > 0 {
                self.palette_selected = (self.palette_selected + 1).min(tool_count - 1);
            }
            if i.key_pressed(egui::Key::ArrowUp) {
                self.palette_selected = self.palette_selected.saturating_sub(1);
            }
            if i.key_pressed(egui::Key::Enter) && tool_count > 0 {
                open_tool = Some(tools[self.palette_selected.min(tool_count - 1)].id);
            }
            if i.key_pressed(egui::Key::Escape) {
                close = true;
            }
        });

        if let Some(id) = open_tool {
            self.open_tool(id);
        } else if close {
            self.close_palette();
        }
    }

    /// Status bar (M11d, mockup): 26 px at the bottom edge — Ready
    /// state, tool count / current tool, offline note, language.
    /// The green dot is painted: ● (U+25CF) is not in the bundled
    /// font. Mirrors in RTL (dot + Ready + middle, language at the
    /// far end).
    fn show_status_bar(&mut self, ui: &mut egui::Ui) {
        let rtl = self.is_rtl();
        let lang = self.language();
        let t = i18n::app_strings(lang);
        let lang_label = self.language().button_label();
        let (middle, _tool) = match self.screen {
            Screen::Home => (i18n::status_home(lang, registry::TOOLS.len()), None),
            Screen::Settings => (
                i18n::app_strings(lang).settings_heading.to_string(),
                None,
            ),
            Screen::Tool(tool_id) => {
                // The tool name is localised (M11f).
                let tool_name = i18n::tool_display(lang, tool_id)
                    .map(|(n, _)| n.to_string())
                    .unwrap_or_else(|| {
                        tool_by_id(tool_id)
                            .map(|t| t.name)
                            .unwrap_or(tool_id)
                            .to_string()
                    });
                (
                    i18n::status_tool(lang, &tool_name, self.files_for(tool_id).len()),
                    Some(tool_id),
                )
            }
        };
        // M14: band fill #232323 + 1 px #333333 divider on the top
        // edge (y=479).
        let resp = egui::Panel::bottom("status_bar")
            .exact_size(26.0)
            .frame(egui::Frame::side_top_panel(ui.style()).fill(self.palette().band))
            .show(ui, |ui| {
                let layout = if rtl {
                    egui::Layout::right_to_left(egui::Align::Center)
                } else {
                    egui::Layout::left_to_right(egui::Align::Center)
                };
                ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 26.0), layout, |ui| {
                    let (dot_rect, _) =
                        ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                    ui.painter().circle_filled(dot_rect.center(), 4.0, SUCCESS);
                    ui.label(egui::RichText::new(t.ready).strong().color(SUCCESS));
                    ui.label(
                        egui::RichText::new(middle)
                            .small()
                            .color(ui.visuals().weak_text_color()),
                    );
                    // Language at the far end (mirrored in RTL).
                    let inner = if rtl {
                        egui::Layout::left_to_right(egui::Align::Center)
                    } else {
                        egui::Layout::right_to_left(egui::Align::Center)
                    };
                    ui.with_layout(inner, |ui| {
                        ui.label(
                            egui::RichText::new(lang_label)
                                .small()
                                .color(ui.visuals().weak_text_color()),
                        );
                    });
                });
            });
        paint_band_divider(ui.painter(), resp.response.rect, BandEdge::Top, self.palette().band_border);
        self.measure.status_bar_rect = Some(resp.response.rect);
    }

    /// Settings screen (M15, boss point 5 — spec/architecture-spec.md
    /// §7). Every control here works and applies at once: the
    /// language switches immediately and is remembered, the default
    /// output folder is used by the next Run, the update channel is
    /// stored, recent files can be cleared, and Reset restores the
    /// defaults. All of it is persisted in `settings.json`.
    fn show_settings(&mut self, ui: &mut egui::Ui) {
        let t = self.t();
        let rtl = self.is_rtl();
        let lang = self.language();
        let at = i18n::app_strings(lang);
        egui::CentralPanel::default()
            .frame(
                egui::Frame::central_panel(ui.style()).inner_margin(egui::Margin {
                    left: 14,
                    right: 14,
                    top: 12,
                    bottom: 8,
                }),
            )
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let mut go_home = false;
                    self.rtl_row(ui, |ui| {
                        if ui.button(t.back_home).clicked() {
                            go_home = true;
                        }
                    });
                    if go_home {
                        self.go_home();
                    }
                    section_heading_size(ui, rtl, at.settings_heading, 19.0);
                    ui.separator();

                    // Language: the current language's button is
                    // disabled; picking another applies at once and
                    // is remembered across restarts.
                    aligned_label(ui, rtl, at.settings_language);
                    let mut new_lang: Option<Language> = None;
                    ui.horizontal(|ui| {
                        for l in [Language::English, Language::Arabic, Language::German] {
                            if ui
                                .add_enabled(l != lang, egui::Button::new(l.native_name()))
                                .clicked()
                            {
                                new_lang = Some(l);
                            }
                        }
                    });
                    if let Some(l) = new_lang {
                        self.set_language(l);
                    }
                    ui.add_space(8.0);

                    // Default output folder: the next Run writes
                    // there unless a tool page picks another folder
                    // for that run.
                    aligned_label(ui, rtl, at.settings_output_folder);
                    let folder_label = self
                        .settings
                        .default_output_dir
                        .as_ref()
                        .map(|d| d.display().to_string())
                        .unwrap_or_else(|| at.settings_output_folder_default.to_string());
                    ui.label(folder_label);
                    ui.horizontal(|ui| {
                        if ui.button(at.choose_folder).clicked() {
                            self.open_settings_folder_picker();
                        }
                        if self.settings.default_output_dir.is_some()
                            && ui.button(at.settings_use_input_folder).clicked()
                        {
                            // Clearing the default restores the §5.3
                            // behaviour (the input file's folder).
                            self.set_default_output_dir(None);
                        }
                    });
                    ui.add_space(8.0);

                    // Update channel.
                    aligned_label(ui, rtl, at.settings_update_channel);
                    let channel = self.settings.update_channel.clone();
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(
                                channel != "stable",
                                egui::Button::new(at.settings_channel_stable),
                            )
                            .clicked()
                        {
                            self.set_update_channel("stable");
                        }
                        if ui
                            .add_enabled(
                                channel != "beta",
                                egui::Button::new(at.settings_channel_beta),
                            )
                            .clicked()
                        {
                            self.set_update_channel("beta");
                        }
                    });
                    ui.add_space(8.0);

                    // Theme (M16, boss decision 8/12 20:07): Dark is
                    // the M14 mockup palette; Light is the new light
                    // palette (light-grey window, white cards, same
                    // accent). Applies at once and is remembered in
                    // settings.json across restarts.
                    aligned_label(ui, rtl, at.settings_theme);
                    let theme = self.theme();
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(
                                theme != Theme::Dark,
                                egui::Button::new(at.settings_theme_dark),
                            )
                            .clicked()
                        {
                            self.set_theme(Theme::Dark);
                        }
                        if ui
                            .add_enabled(
                                theme != Theme::Light,
                                egui::Button::new(at.settings_theme_light),
                            )
                            .clicked()
                        {
                            self.set_theme(Theme::Light);
                        }
                    });
                    ui.add_space(8.0);

                    // Tesseract engine status (read-only, cached on
                    // open): where the bundled engine was found, or
                    // that it is missing.
                    aligned_label(ui, rtl, at.settings_tesseract);
                    match &self.settings_tesseract {
                        Some((bin, true)) => {
                            ui.label(i18n::settings_tesseract_found(
                                lang,
                                &bin.display().to_string(),
                            ));
                        }
                        _ => {
                            ui.label(at.settings_tesseract_missing);
                        }
                    }
                    ui.add_space(8.0);

                    // M20: Office engine (LibreOffice) — the same
                    // panel as on the Office tool pages: installed
                    // version, or the first-use download + update
                    // check. The pinned version is recorded in the
                    // CHANGELOG (§M20) and in the About licences.
                    self.show_office_engine_panel(ui, rtl, t);
                    ui.add_space(8.0);

                    // Recent files + reset.
                    ui.horizontal(|ui| {
                        if ui.button(at.settings_clear_recents).clicked() {
                            self.clear_recent_files();
                        }
                        if ui.button(at.settings_reset).clicked() {
                            self.reset_settings();
                        }
                    });
                    if !self.notice.is_empty() {
                        ui.add_space(8.0);
                        ui.label(&self.notice);
                    }
                });
            });
    }

    fn show_home(&mut self, ui: &mut egui::Ui) {
        // Spike C: Home renders from the language table; in RTL the
        // Most Popular grid is mirrored by reversing the card order
        // inside each row (egui's Grid has no RTL mode), headings are
        // right-aligned (see `section_heading`), and horizontal rows
        // flip via `rtl_row` / `rtl_context` (see those methods).
        //
        // M12: the Home content is capped at CONTENT_MAX_WIDTH and
        // centred, so a maximised window no longer stretches the
        // cards to ~610 px wide with empty interiors.
        //
        // M12 (mockup `.drop` / `.screen` margins): 14 px side
        // margins, 12 px top margin (egui's CentralPanel default
        // is 8 px all round).
        egui::CentralPanel::default()
            .frame(
                egui::Frame::central_panel(ui.style()).inner_margin(egui::Margin {
                    left: 14,
                    right: 14,
                    top: 12,
                    bottom: 8,
                }),
            )
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let avail = ui.available_width();
                    let width = avail.min(CONTENT_MAX_WIDTH);
                    let margin = (avail - width) / 2.0;
                    ui.horizontal(|ui| {
                        if margin > 0.0 {
                            ui.add_space(margin);
                        }
                        ui.vertical(|ui| {
                            ui.set_width(width);
                            self.home_content(ui);
                        });
                    });
                });
            });
    }

    /// Home screen content (extracted for readability; the RTL
    /// mirroring lives per-row — see `rtl_row` / `rtl_context`).
    ///
    /// NOTE: the Most Popular `Grid` runs in an LTR context on purpose:
    /// egui 0.37's Grid does not support right-to-left layouts
    /// (see `rtl_context`). It mirrors by reversing the card order
    /// inside each row instead.
    fn home_content(&mut self, ui: &mut egui::Ui) {
        let t = self.t();
        let rtl = self.is_rtl();
        let lang = self.language();
        let at = i18n::app_strings(lang);
        ui.set_width(ui.available_width());

        // Hero drop zone (§4.2): mockup `.drop` — 120 px tall,
        // 2 px dashed accent border, faint accent fill, 17 px
        // heading, 13 px #a8a8a8 sub-line, accent Browse button.
        //
        // The zone is reserved with `allocate_exact_size`: the old
        // code used `allocate_ui_with_layout`, whose response rect
        // follows the *content* (~90 px), so the "120 px" in the
        // M11d comment never rendered. Clicking the zone opens the
        // system file browser; dropping files has the same effect.
        // Centred, so it needs no mirroring.
        let (zone_rect, zone_resp) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), 120.0),
            egui::Sense::click(),
        );
        ui.painter().rect_filled(zone_rect, 10.0, drop_fill());
        paint_dashed_rounded_rect(
            ui.painter(),
            zone_rect,
            10.0,
            egui::Stroke::new(2.0, ACCENT),
        );
        let mut zone_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(zone_rect)
                .layout(egui::Layout::top_down(egui::Align::Center)),
        );
        zone_ui.add_space(14.0);
        zone_ui.label(egui::RichText::new(t.drop_heading).size(17.0));
        zone_ui.label(
            egui::RichText::new(t.drop_sub)
                .size(13.0)
                .color(self.palette().card_desc),
        );
        zone_ui.add_space(4.0);
        let mut browse_clicked = false;
        if zone_ui
            .add(
                egui::Button::new(
                    egui::RichText::new(t.browse_files)
                        .strong()
                        .color(egui::Color32::WHITE),
                )
                .fill(ACCENT)
                .min_size(egui::vec2(0.0, 32.0)),
            )
            .clicked()
        {
            browse_clicked = true;
        }
        self.measure.drop_zone_rect = Some(zone_rect);
        if zone_resp.clicked() || browse_clicked {
            // M15 (boss point 4): the Home pick opens the tool
            // chooser afterwards — the files are never silently
            // dropped onto Merge.
            self.open_picker_from_home();
        }
        ui.add_space(10.0);

        // M15: the Home tool chooser — after a Home pick, the user
        // picks the tool to use next, and the file is carried over
        // into it. The panel sits above the task chips so it is
        // visible without scrolling.
        if let Some(pending) = self.home_pending.clone() {
            let first_name = pending
                .first()
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            let more = pending.len().saturating_sub(1);
            let heading = if more == 0 {
                i18n::choose_tool_heading(lang, &first_name)
            } else {
                format!(
                    "{} (+{} more)",
                    i18n::choose_tool_heading(lang, &first_name),
                    more
                )
            };
            section_heading(ui, rtl, &heading);
            aligned_label(ui, rtl, at.choose_tool_sub);
            let tools = self.home_chooser_tools();
            let mut chosen: Option<&'static str> = None;
            let mut cancel_pick = false;
            ui.horizontal_wrapped(|ui| {
                for tool in tools {
                    let (name, _) = i18n::tool_display(lang, tool.id)
                        .map(|(n, o)| (n.to_string(), o.to_string()))
                        .unwrap_or_else(|| (tool.name.to_string(), tool.one_line.to_string()));
                    if ui.button(name).clicked() {
                        chosen = Some(tool.id);
                    }
                }
                if ui.button(t.cancel).clicked() {
                    cancel_pick = true;
                }
            });
            if let Some(tool_id) = chosen {
                self.choose_tool_for_home_pick(tool_id);
            } else if cancel_pick {
                self.cancel_home_pick();
            }
            ui.add_space(10.0);
        }

        // "I want to…" task chips (§4.3): task language, fixed six.
        // In RTL the row flips (§8.3) so the first chip sits
        // rightmost; the logical order is unchanged.
        //
        // M7 FIX (spike C): the six German labels are long, and
        // a single horizontal row overflowed the 1280 px
        // viewport. The row now wraps onto further lines
        // instead of clipping.
        //
        // M11d: 32 px tall, 6 px gaps, each chip with a dot in its
        // tool's category colour. The dot is • (U+2022) — the one
        // symbol-like glyph the bundled font actually has.
        let mut open_chip: Option<&'static str> = None;
        let chips_layout = if rtl {
            egui::Layout::right_to_left(egui::Align::TOP).with_main_wrap(true)
        } else {
            egui::Layout::left_to_right(egui::Align::TOP).with_main_wrap(true)
        };
        let chips_resp = ui.scope(|ui| {
            ui.style_mut().spacing.item_spacing = egui::vec2(6.0, 6.0);
            ui.with_layout(chips_layout, |ui| {
                for (label, tool_id) in t.chips {
                    let dot_color = tool_by_id(tool_id)
                        .map(|t| category_color(t.category))
                        .unwrap_or(ACCENT);
                    let mut job = LayoutJob::default();
                    job.append(
                        "• ",
                        0.0,
                        TextFormat {
                            font_id: egui::FontId::proportional(14.0),
                            color: dot_color,
                            ..Default::default()
                        },
                    );
                    job.append(
                        label,
                        0.0,
                        TextFormat {
                            font_id: egui::FontId::proportional(14.0),
                            color: ui.visuals().text_color(),
                            ..Default::default()
                        },
                    );
                    if ui
                        .add(egui::Button::new(job).min_size(egui::vec2(0.0, 32.0)))
                        .clicked()
                    {
                        open_chip = Some(tool_id);
                    }
                }
            })
        });
        if let Some(tool_id) = open_chip {
            self.open_tool(tool_id);
        }
        self.measure.chips_rect = Some(chips_resp.response.rect);
        // Mockup: 14 px between the chips and the next section
        // heading (`.sec` margin-top 14 px).
        ui.add_space(14.0);

        // Most Popular six, fixed order (§4.5). No favourites row
        // and no recents row while they are empty (§4.8).
        section_heading(ui, rtl, t.popular_heading);
        let mut first_rect: Option<egui::Rect> = None;
        // Mirror the grid in RTL: within each row of three, the
        // first logical card goes in the rightmost column.
        let order: [usize; 6] = if rtl {
            [2, 1, 0, 5, 4, 3]
        } else {
            [0, 1, 2, 3, 4, 5]
        };
        // Most Popular: two rows of three cards (§4.5). In RTL
        // the row order reverses, so the first card sits in the
        // right-hand column. The card width is computed ONCE
        // from the grid's Ui: inside a grid cell
        // `available_width()` returns the previous frame's
        // column width, so computing it per cell feeds a
        // feedback loop and the columns land uneven (spike C:
        // Arabic Merge card stuck at x 525..819, width 294,
        // stable across frames).
        //
        // M7 FIX (spike C): long labels (German) wrap instead
        // of clipping the third column, and the cards are tall
        // enough for the wrapped lines.
        //
        // M11d: 84 px cards (was 108 px), 8 px gaps, a 40 px
        // category-colour icon box and a favourite star. The
        // star is painted (★ is tofu in the bundled font); a
        // click on it toggles the favourite instead of opening
        // the tool. The card rect is recorded for the
        // above-the-fold check (§4.9) exactly as before.
        let card_w = (ui.available_width() - 16.0) / 3.0;
        egui::Grid::new("most_popular")
            .num_columns(3)
            .spacing([8.0, 8.0])
            .show(ui, |ui| {
                for (pos, &i) in order.iter().enumerate() {
                    let tool_id = MOST_POPULAR[i];
                    let tool = tool_by_id(tool_id).expect("Most Popular id must exist");
                    let (name, one_line) =
                        i18n::tool_display(lang, tool_id).unwrap_or((tool.name, tool.one_line));
                    let starred = self.favourites.contains(tool_id);
                    let (resp, star_rect) = tool_card(
                        ui,
                        tool,
                        name,
                        one_line,
                        egui::vec2(card_w, 84.0),
                        40.0,
                        Some(starred),
                        rtl,
                        self.palette(),
                    );
                    if i == 0 {
                        first_rect = Some(resp.rect);
                    }
                    if resp.clicked() {
                        let star_clicked = resp
                            .interact_pointer_pos()
                            .zip(star_rect)
                            .is_some_and(|(pos, star)| star.contains(pos));
                        if star_clicked {
                            self.toggle_favourite(tool_id);
                        } else {
                            self.open_tool(tool.id);
                        }
                    }
                    if (pos + 1) % 3 == 0 {
                        ui.end_row();
                    }
                }
            });
        self.measure.popular_first_rect = first_rect;
        self.measure.viewport_height = ui.ctx().viewport_rect().height();
        // Mockup: 14 px between the grid and the next section
        // heading (`.sec` margin-top 14 px).
        ui.add_space(14.0);

        // Recently used tools (§6.2): shown only after the user
        // has used at least 2 tools. With 0 or 1 used tools the
        // row is omitted entirely.
        let used_tools: Vec<&'static str> = self
            .usage
            .recently_used
            .iter()
            .take(storage::MAX_RECENTLY_USED)
            .filter_map(|r| tool_by_id(&r.tool_id).map(|t| t.id))
            .collect();
        if used_tools.len() >= 2 {
            // M11f: the heading comes from the registry table, and
            // the buttons show the localised tool names.
            section_heading(ui, rtl, i18n::registry_strings(lang).heading_recently_used);
            let mut open_used: Option<&'static str> = None;
            self.rtl_row(ui, |ui| {
                for id in &used_tools {
                    let tool = tool_by_id(id).expect("recently used id must exist");
                    let name = i18n::tool_display(lang, id)
                        .map(|(n, _)| n)
                        .unwrap_or(tool.name);
                    if ui.button(name).clicked() {
                        open_used = Some(tool.id);
                    }
                }
            });
            if let Some(tool_id) = open_used {
                self.open_tool(tool_id);
            }
            ui.add_space(8.0);
        }

        // Browse by category (§4.6): six sections, collapsible,
        // first one expanded on first opening.
        //
        // The CollapsingHeader row mirrors via the RTL context:
        // its header is a `ui.horizontal`, which flips inside
        // the context (see `rtl_context`). The cards inside are
        // a 3-column grid (M11d, was one long text button per
        // row): 64 px cards with a 32 px icon box, name and
        // one-line. The grid itself stays in an LTR context
        // (egui's Grid has no RTL mode) and mirrors by reversing
        // the card order inside each row of three, like Most
        // Popular. The header shows the category count.
        //
        // M11f: the card names and one-lines are localised too
        // (via `i18n::tool_display`), like the Most Popular cards
        // above — the spike's English-only Browse cards are gone.
        section_heading(ui, rtl, t.browse_heading);
        // Mockup `.sec` margin-bottom 8 px before the first
        // category header.
        ui.add_space(8.0);
        let mut browse_rendered = 0usize;
        for (i, category) in CATEGORIES.iter().enumerate() {
            // Mockup `.cathead` margin-top 12 px between categories
            // (8 px here — the grid's own 8 px row gap covers the
            // rest).
            if i > 0 {
                ui.add_space(8.0);
            }
            let tools: Vec<&registry::Tool> =
                TOOLS.iter().filter(|t| t.category == *category).collect();
            let heading = format!("{} ({})", t.categories[i], tools.len());
            let mut open_cat: Option<&'static str> = None;
            // M11d: the header carries the category colour (a
            // coloured • — the one symbol glyph the bundled font
            // has) plus the tool count.
            let mut header_job = LayoutJob::default();
            header_job.append(
                "• ",
                0.0,
                TextFormat {
                    font_id: egui::FontId::proportional(14.0),
                    color: category_color(category),
                    ..Default::default()
                },
            );
            header_job.append(
                &heading,
                0.0,
                TextFormat {
                    font_id: egui::FontId::proportional(14.0),
                    color: ui.visuals().text_color(),
                    ..Default::default()
                },
            );
            // M16: hoisted before `rtl_context` (which takes
            // `&mut self`): the palette is `Copy`, so the closure
            // below uses this value instead of calling
            // `self.palette()` inside the `&mut self` borrow.
            let pal = self.palette();
            self.rtl_context(ui, |ui| {
                egui::CollapsingHeader::new(header_job)
                    .default_open(i == 0)
                    .show(ui, |ui| {
                        let card_w = (ui.available_width() - 16.0) / 3.0;
                        // Mirror in RTL: reverse the card order
                        // inside each row of three.
                        let mut display: Vec<&registry::Tool> = Vec::with_capacity(tools.len());
                        for chunk in tools.chunks(3) {
                            if rtl {
                                display.extend(chunk.iter().rev());
                            } else {
                                display.extend(chunk.iter());
                            }
                        }
                        egui::Grid::new(*category)
                            .num_columns(3)
                            .spacing([8.0, 8.0])
                            .show(ui, |ui| {
                                for (pos, tool) in display.iter().enumerate() {
                                    let (name, one_line) = i18n::tool_display(lang, tool.id)
                                        .unwrap_or((tool.name, tool.one_line));
                                    let (resp, _) = tool_card(
                                        ui,
                                        tool,
                                        name,
                                        one_line,
                                        egui::vec2(card_w, 64.0),
                                        32.0,
                                        None,
                                        rtl,
                                        pal,
                                    );
                                    browse_rendered += 1;
                                    if resp.clicked() {
                                        open_cat = Some(tool.id);
                                    }
                                    if (pos + 1) % 3 == 0 {
                                        ui.end_row();
                                    }
                                }
                            });
                    });
            });
            if let Some(tool_id) = open_cat {
                self.open_tool(tool_id);
            }
        }
        self.measure.browse_cards_rendered = browse_rendered;

        // Recent Files (§4.7) at the bottom of Home: the last 6
        // output files, each with its name, the tool that
        // produced it, and when it was produced. Clicking a
        // file opens it with the OS default app. A file that
        // has been moved or deleted is shown greyed out with a
        // plain statement that it has moved, and its Open
        // action is disabled — it is not removed silently.
        // The section is omitted entirely while empty (§4.8).
        // (The per-row Repeat action of §4.7 is not M7 scope.)
        let recent: Vec<(String, String, u64, PathBuf, u64, bool)> = self
            .usage
            .recent_files_display()
            .iter()
            .map(|e| {
                // M11f: the tool name is localised.
                let tool_name = i18n::tool_display(lang, &e.tool_id)
                    .map(|(n, _)| n.to_string())
                    .unwrap_or_else(|| {
                        tool_by_id(&e.tool_id)
                            .map(|t| t.name.to_string())
                            .unwrap_or_else(|| e.tool_id.clone())
                    });
                let name = Path::new(&e.path)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| e.path.clone());
                let exists = Path::new(&e.path).exists();
                (
                    name,
                    tool_name,
                    e.size,
                    PathBuf::from(&e.path),
                    e.produced_unix,
                    exists,
                )
            })
            .collect();
        if !recent.is_empty() {
            section_heading(ui, rtl, i18n::app_strings(lang).recent_files_heading);
            let mut open_recent: Option<PathBuf> = None;
            let mut first_row: Option<egui::Rect> = None;
            for (name, tool_name, size, path, produced, exists) in &recent {
                // M12 (mockup `.frow`): a 36 px row — file name
                // semibold, meta grey "tool · size · time", and a
                // green dot + "Ready" at the far end — instead of
                // the old pill button that only showed
                // "name — tool — time". The row is one manual
                // interact region (labels don't steal clicks);
                // it flips in RTL. A moved file is greyed out,
                // its status reads the moved note in grey instead
                // of green "Ready", and clicking does nothing.
                let (row_rect, row_resp) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 36.0),
                    egui::Sense::click(),
                );
                if first_row.is_none() {
                    first_row = Some(row_rect);
                }
                ui.painter().line_segment(
                    [row_rect.left_bottom(), row_rect.right_bottom()],
                    egui::Stroke::new(1.0, self.palette().row_divider),
                );
                let text_color = if *exists {
                    ui.visuals().text_color()
                } else {
                    self.palette().meta_grey
                };
                let row_layout = if rtl {
                    egui::Layout::right_to_left(egui::Align::Center)
                } else {
                    egui::Layout::left_to_right(egui::Align::Center)
                };
                let mut row_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(row_rect.shrink2(egui::vec2(10.0, 0.0)))
                        .layout(row_layout),
                );
                row_ui.label(
                    egui::RichText::new(name.as_str())
                        .strong()
                        .size(13.0)
                        .color(text_color),
                );
                let mut meta = format!(
                    "{} · {} · {}",
                    tool_name,
                    format_size(*size),
                    i18n::relative_time_in(lang, *produced),
                );
                if !exists {
                    meta.push_str(&format!("  —  {}", i18n::moved_note(lang)));
                }
                row_ui.label(egui::RichText::new(meta).size(12.0).color(self.palette().meta_grey));
                // Status at the far end (mirrored in RTL): a
                // painted green dot + "Ready" — ● (U+25CF) is
                // not in the bundled font, so the dot is painted
                // like the status bar's (see `show_status_bar`).
                let status_layout = if rtl {
                    egui::Layout::left_to_right(egui::Align::Center)
                } else {
                    egui::Layout::right_to_left(egui::Align::Center)
                };
                row_ui.with_layout(status_layout, |ui| {
                    if *exists {
                        ui.label(
                            egui::RichText::new(i18n::app_strings(lang).ready)
                                .strong()
                                .size(12.0)
                                .color(SUCCESS),
                        );
                        let (dot_rect, _) =
                            ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                        ui.painter().circle_filled(dot_rect.center(), 4.0, SUCCESS);
                    } else {
                        ui.label(
                            egui::RichText::new(i18n::moved_note(lang))
                                .size(12.0)
                                .color(self.palette().meta_grey),
                        );
                    }
                });
                if row_resp.clicked() && *exists {
                    open_recent = Some(path.clone());
                }
            }
            self.measure.recent_first_rect = first_row;
            if let Some(path) = open_recent {
                if let Err(_) = dialogs::open_with_default(&path) {
                    self.notice = i18n::app_strings(lang).could_not_open_file.to_string();
                }
            }
            ui.add_space(8.0);
        }

        // Favourites (§4.4) are not a Home row in M7: they
        // appear in the empty-query palette (§3.6) instead.
        if !self.notice.is_empty() {
            ui.separator();
            ui.label(&self.notice);
        }
    }

    fn show_tool_page(&mut self, ui: &mut egui::Ui, tool_id: &'static str) {
        let tool = tool_by_id(tool_id).expect("open tool must exist");
        // M11f: all strings on this page come from the language
        // tables (`t` is the spike table, `at` the M11f app table);
        // layout flips in RTL (see below per area).
        let t = self.t();
        let rtl = self.is_rtl();
        let lang = self.language();
        let at = i18n::app_strings(lang);
        let (tool_name, _tool_one_line) = i18n::tool_display(lang, tool_id)
            .map(|(n, o)| (n.to_string(), o.to_string()))
            .unwrap_or_else(|| (tool.name.to_string(), tool.one_line.to_string()));
        let run_label = i18n::run_label(lang, tool_id).unwrap_or(tool.run_label);
        // M17: refresh the Split validation and sync the Organize
        // editor BEFORE the panel draws and the action bar reads
        // `options_ready` — both are cached, so this is cheap when
        // nothing changed. M18: same for the Merge validation and
        // the Rotate per-page angle list.
        if tool_id == "T-ORG-02" {
            self.refresh_split_state(tool_id);
        } else if tool_id == "T-ORG-01" {
            self.refresh_merge_state(tool_id);
        } else if tool_id == "T-ORG-09" && self.rotate_mode == RotateModeUi::PerPage {
            self.sync_rotate_per_page(tool_id);
        } else if matches!(tool_id, "T-ORG-03" | "T-ORG-04") {
            self.sync_organize_editor(tool_id);
        }
        // M20: keep the HTML Paste tab's temp input in sync before
        // the panel draws and the action bar reads the file count.
        if tool_id == "T-C2P-34" {
            self.sync_html_input(tool_id);
        }

        // Options panel, ~300 px (§5.3). In RTL it sits on the LEFT
        // (ui-spec §8.3: "the position of the primary action button"
        // and the panel flip with the layout). egui has no automatic
        // mirroring — the side is chosen explicitly here.
        let panel_side: &'static str = if rtl { "left" } else { "right" };
        let panel = if rtl {
            egui::Panel::left("options_panel")
        } else {
            egui::Panel::right("options_panel")
        };
        // M14: Options fill #222222 + 1 px #333333 divider on the
        // inner edge (left when LTR, right when RTL).
        let panel_resp = panel
            .default_size(320.0)
            .frame(egui::Frame::side_top_panel(ui.style()).fill(self.palette().options_fill))
            .show(ui, |ui| {
            section_heading(ui, rtl, t.options_heading);
            ui.separator();
            match tool_id {
                "T-ORG-01" => {
                    // M11d: option groups get a coloured title
                    // (the tool's category colour) + divider.
                    option_group_heading(ui, rtl, &tool_name, category_color(tool.category));
                    // SPIKE C LIMIT: egui's Checkbox always draws the
                    // box to the LEFT of its label text, even in RTL.
                    // The box should sit to the right of the Arabic
                    // label. Recorded as manual work in
                    // docs/spike-c-egui-rtl.md.
                    //
                    // M8: the blank separator is honoured by the
                    // runner now (`merge_pdfs_with_options`), so the
                    // checkbox is enabled. (In M7 it was disabled
                    // with a reason because the M7 merge engine had
                    // no blank-page parameter.)
                    ui.checkbox(&mut self.merge_blank_separator, t.merge_blank);
                    aligned_label(ui, rtl, t.merge_blank_expl);
                    // M18: sort A–Z, then one row per file with its
                    // page selection and extra rotation. The file
                    // list is cloned first: the rows mutate
                    // `merge_pages` / `merge_rotate` while drawing.
                    ui.add_space(8.0);
                    if ui.button(at.merge_sort_az).clicked() {
                        self.sort_merge_files_az(tool_id);
                    }
                    ui.add_space(4.0);
                    aligned_label(ui, rtl, at.merge_pages_heading);
                    aligned_label(ui, rtl, at.merge_pages_hint);
                    let merge_files: Vec<PathBuf> = self
                        .files_for(tool_id)
                        .iter()
                        .map(|f| f.path.clone())
                        .collect();
                    for path in merge_files {
                        let name = path
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_default();
                        ui.horizontal(|ui| {
                            ui.label(&name);
                            ui.add(
                                egui::TextEdit::singleline(
                                    self.merge_pages.entry(path.clone()).or_default(),
                                )
                                .desired_width(90.0),
                            );
                            let rotation = self.merge_rotate.entry(path.clone()).or_insert(0);
                            if ui.button(format!("{}°", *rotation * 90)).clicked() {
                                *rotation = (*rotation + 1) % 4;
                            }
                        });
                    }
                    if let Some(err) = self.merge_error.clone() {
                        ui.add_space(4.0);
                        aligned_label(ui, rtl, &err);
                    }
                }
                "T-CMP-01" => {
                    option_group_heading(ui, rtl, &tool_name, category_color(tool.category));
                    // M18: compress by quality level, or shrink
                    // towards a target size (T-CMP-02..07).
                    ui.radio_value(&mut self.compress_mode, CompressModeUi::Quality, at.compress_mode_quality);
                    ui.radio_value(&mut self.compress_mode, CompressModeUi::Target, at.compress_mode_target);
                    if self.compress_mode == CompressModeUi::Quality {
                        ui.add_space(4.0);
                        ui.radio_value(
                            &mut self.compress_quality,
                            pdf_core::CompressQuality::High,
                            at.compress_high,
                        );
                        ui.radio_value(
                            &mut self.compress_quality,
                            pdf_core::CompressQuality::Medium,
                            at.compress_medium,
                        );
                        ui.radio_value(
                            &mut self.compress_quality,
                            pdf_core::CompressQuality::Low,
                            at.compress_low,
                        );
                        let custom_selected =
                            matches!(self.compress_quality, pdf_core::CompressQuality::Custom(_));
                        if ui.radio(custom_selected, at.compress_custom).clicked() {
                            self.compress_quality =
                                pdf_core::CompressQuality::Custom(self.compress_custom_quality);
                        }
                        if custom_selected {
                            aligned_label(ui, rtl, at.compress_quality_label);
                            if ui
                                .add(
                                    egui::Slider::new(&mut self.compress_custom_quality, 10..=100)
                                        .suffix(at.percent_suffix),
                                )
                                .changed()
                            {
                                self.compress_quality =
                                    pdf_core::CompressQuality::Custom(self.compress_custom_quality);
                            }
                        }
                        ui.add_space(4.0);
                        aligned_label(ui, rtl, at.compress_dpi_label);
                        ui.add(
                            egui::Slider::new(&mut self.compress_max_dpi, 72..=300)
                                .suffix(at.dpi_suffix)
                                .step_by(1.0),
                        );
                        ui.checkbox(&mut self.compress_remove_unused, at.compress_remove_unused);
                        ui.checkbox(&mut self.compress_keep_metadata, at.compress_keep_metadata);
                        ui.checkbox(
                            &mut self.compress_keep_attachments,
                            at.compress_keep_attachments,
                        );
                    } else {
                        ui.add_space(4.0);
                        aligned_label(ui, rtl, at.compress_target_label);
                        for (bytes, label) in [
                            (100 * 1024u64, "100 KB"),
                            (200 * 1024, "200 KB"),
                            (500 * 1024, "500 KB"),
                            (1024 * 1024, "1 MB"),
                            (2 * 1024 * 1024, "2 MB"),
                        ] {
                            ui.radio_value(&mut self.compress_target, bytes, label);
                        }
                    }
                }
                "T-ORG-09" => {
                    option_group_heading(ui, rtl, &tool_name, category_color(tool.category));
                    // M18: one quarter-turn for the selected pages,
                    // a different quarter-turn per page, or the
                    // Auto-Rotate detection pipeline.
                    ui.radio_value(&mut self.rotate_mode, RotateModeUi::Manual, at.rotate_manual);
                    ui.radio_value(&mut self.rotate_mode, RotateModeUi::PerPage, at.rotate_per_page);
                    ui.radio_value(&mut self.rotate_mode, RotateModeUi::Auto, at.rotate_auto);
                    if self.rotate_mode == RotateModeUi::Auto {
                        // M15 (boss point 3): the flow is scan-first
                        // (every page's angle is detected up front),
                        // then one save applies all rotations — say so
                        // on the page, so the batch flow is visible.
                        aligned_label(ui, rtl, at.rotate_auto_expl);
                    }
                    if self.rotate_mode == RotateModeUi::Manual {
                        ui.add_space(4.0);
                        aligned_label(ui, rtl, at.rotate_pages_label);
                        ui.add(egui::TextEdit::singleline(&mut self.rotate_selection_text));
                        aligned_label(ui, rtl, at.rotate_scope_label);
                        ui.radio_value(
                            &mut self.rotate_scope,
                            pdf_core::RotatePageFilter::All,
                            at.rotate_scope_all,
                        );
                        ui.radio_value(
                            &mut self.rotate_scope,
                            pdf_core::RotatePageFilter::PortraitOnly,
                            at.rotate_scope_portrait,
                        );
                        ui.radio_value(
                            &mut self.rotate_scope,
                            pdf_core::RotatePageFilter::LandscapeOnly,
                            at.rotate_scope_landscape,
                        );
                    }
                    // The manual angle is the angle the per-page
                    // bulk setters apply, so its radios show in
                    // both Manual and PerPage modes.
                    if matches!(
                        self.rotate_mode,
                        RotateModeUi::Manual | RotateModeUi::PerPage
                    ) {
                        ui.add_space(4.0);
                        ui.radio_value(
                            &mut self.rotate_amount,
                            pdf_core::Rotation::Cw90,
                            at.rotate_cw90,
                        );
                        ui.radio_value(
                            &mut self.rotate_amount,
                            pdf_core::Rotation::Ccw90,
                            at.rotate_ccw90,
                        );
                        ui.radio_value(
                            &mut self.rotate_amount,
                            pdf_core::Rotation::HalfTurn,
                            at.rotate_180,
                        );
                    }
                    if self.rotate_mode == RotateModeUi::PerPage {
                        // Bulk setters: one click applies the manual
                        // angle above to all pages, or only the
                        // portrait / landscape ones (orientations are
                        // read on click, not every frame).
                        ui.add_space(4.0);
                        let first_path = self
                            .files_for(tool_id)
                            .first()
                            .map(|f| f.path.clone());
                        if ui.button(at.rotate_set_all).clicked() {
                            for slot in self.rotate_per_page_angles.iter_mut() {
                                *slot = Some(self.rotate_amount);
                            }
                        }
                        if let Some(first_path) = first_path {
                            if ui.button(at.rotate_set_portrait).clicked() {
                                let orientations = pdf_core::page_orientations(&first_path)
                                    .unwrap_or_default();
                                for (i, o) in orientations.iter().enumerate() {
                                    if *o == pdf_core::PageOrientation::Portrait {
                                        if let Some(slot) =
                                            self.rotate_per_page_angles.get_mut(i)
                                        {
                                            *slot = Some(self.rotate_amount);
                                        }
                                    }
                                }
                            }
                            if ui.button(at.rotate_set_landscape).clicked() {
                                let orientations = pdf_core::page_orientations(&first_path)
                                    .unwrap_or_default();
                                for (i, o) in orientations.iter().enumerate() {
                                    if *o == pdf_core::PageOrientation::Landscape {
                                        if let Some(slot) =
                                            self.rotate_per_page_angles.get_mut(i)
                                        {
                                            *slot = Some(self.rotate_amount);
                                        }
                                    }
                                }
                            }
                        }
                        // One button per page: — → 90° → 180° → 270° → —.
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            for (i, slot) in
                                self.rotate_per_page_angles.iter_mut().enumerate()
                            {
                                let label = match slot {
                                    None => format!("{}: —", i + 1),
                                    Some(pdf_core::Rotation::Cw90) => format!("{}: 90°", i + 1),
                                    Some(pdf_core::Rotation::HalfTurn) => {
                                        format!("{}: 180°", i + 1)
                                    }
                                    Some(pdf_core::Rotation::Ccw90) => {
                                        format!("{}: 270°", i + 1)
                                    }
                                };
                                if ui.button(label).clicked() {
                                    *slot = match slot {
                                        None => Some(pdf_core::Rotation::Cw90),
                                        Some(pdf_core::Rotation::Cw90) => {
                                            Some(pdf_core::Rotation::HalfTurn)
                                        }
                                        Some(pdf_core::Rotation::HalfTurn) => {
                                            Some(pdf_core::Rotation::Ccw90)
                                        }
                                        Some(pdf_core::Rotation::Ccw90) => None,
                                    };
                                }
                            }
                        });
                    }
                    // M11c A3: Auto-Rotate needs Tesseract — say so
                    // on the page itself, next to the picked mode
                    // (same pattern as the OCR panel). Manual turns
                    // need no engine and never show this.
                    if self.rotate_mode == RotateModeUi::Auto
                        && self.rotate_tesseract_available == Some(false)
                    {
                        ui.add_space(4.0);
                        aligned_label(ui, rtl, at.tesseract_missing);
                    }
                }
                "T-CFP-01" | "T-CFP-02" | "T-CFP-03" | "T-CFP-04" | "T-CFP-05" => {
                    option_group_heading(ui, rtl, &tool_name, category_color(tool.category));
                    // M9g: render resolution for every image format;
                    // JPEG quality for JPG only.
                    aligned_label(ui, rtl, at.resolution_label);
                    ui.add(
                        egui::Slider::new(&mut self.pdf_images_dpi, 36.0..=600.0)
                            .suffix(at.dpi_suffix)
                            .step_by(1.0),
                    );
                    if tool_id == "T-CFP-01" {
                        // M18: page selection, render-vs-extract
                        // mode, and quality presets (Normal 60 /
                        // Recommended 85 / High 95 — the slider
                        // below stays as the fine control).
                        aligned_label(ui, rtl, at.rotate_pages_label);
                        ui.add(egui::TextEdit::singleline(
                            &mut self.pdf_images_selection_text,
                        ));
                        aligned_label(ui, rtl, at.pdf_images_mode_label);
                        ui.radio_value(
                            &mut self.pdf_images_mode,
                            pdf_core::PdfToImagesMode::RenderPages,
                            at.pdf_images_mode_render,
                        );
                        ui.radio_value(
                            &mut self.pdf_images_mode,
                            pdf_core::PdfToImagesMode::ExtractImages,
                            at.pdf_images_mode_extract,
                        );
                        aligned_label(ui, rtl, at.pdf_images_quality_preset_label);
                        ui.horizontal(|ui| {
                            for (quality, label) in [
                                (60u8, at.pdf_images_quality_normal),
                                (85u8, at.pdf_images_quality_recommended),
                                (95u8, at.pdf_images_quality_high),
                            ] {
                                if ui
                                    .selectable_label(self.pdf_images_quality == quality, label)
                                    .clicked()
                                {
                                    self.pdf_images_quality = quality;
                                }
                            }
                        });
                        aligned_label(ui, rtl, at.jpeg_quality_label);
                        ui.add(
                            egui::Slider::new(&mut self.pdf_images_quality, 10..=100)
                                .suffix(at.percent_suffix),
                        );
                    }
                }
                // M22 — PDF to SVG: one vector SVG per page. No
                // raster options: shapes and text come from the
                // content stream, embedded images stay raster.
                "T-CFP-06" => {
                    option_group_heading(ui, rtl, &tool_name, category_color(tool.category));
                    aligned_label(ui, rtl, at.pages_heading);
                    ui.text_edit_singleline(&mut self.svg_selection_text);
                }
                "T-SEC-01" => {
                    option_group_heading(ui, rtl, &tool_name, category_color(tool.category));
                    // M9g: the password gates the run — Run stays
                    // disabled until it is set and confirmed (see
                    // `options_ready`). Password fields never show
                    // their contents.
                    aligned_label(ui, rtl, at.new_password);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.protect_password).password(true),
                        );
                    aligned_label(ui, rtl, at.confirm_password);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.protect_confirm).password(true),
                        );
                    if !self.protect_confirm.is_empty()
                        && self.protect_password != self.protect_confirm
                    {
                        aligned_label(ui, rtl, at.passwords_do_not_match);
                    }
                    aligned_label(ui, rtl, at.permissions_password);
                    ui.add(
                            egui::TextEdit::singleline(&mut self.protect_owner_password)
                                .password(true),
                    );
                    aligned_label(ui, rtl, at.current_password_if_protected);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.protect_current_password)
                            .password(true),
                    );
                    ui.radio_value(
                        &mut self.protect_strength,
                        pdf_core::EncryptionStrength::Aes256,
                        at.aes256_recommended,
                    );
                    ui.radio_value(
                        &mut self.protect_strength,
                        pdf_core::EncryptionStrength::Aes128,
                        at.aes128,
                    );
                    // M18: the seven restrictions — unchecked means
                    // that action is forbidden in the locked file
                    // (verified by the engine, which reads the /P
                    // value back after saving).
                    ui.add_space(8.0);
                    aligned_label(ui, rtl, at.protect_restrictions_heading);
                    ui.checkbox(&mut self.protect_allow_print, at.protect_allow_print);
                    ui.checkbox(&mut self.protect_allow_modify, at.protect_allow_modify);
                    ui.checkbox(&mut self.protect_allow_copy, at.protect_allow_copy);
                    ui.checkbox(&mut self.protect_allow_annotate, at.protect_allow_annotate);
                    ui.checkbox(&mut self.protect_allow_fill, at.protect_allow_fill);
                    ui.checkbox(
                        &mut self.protect_allow_accessibility,
                        at.protect_allow_accessibility,
                    );
                    ui.checkbox(&mut self.protect_allow_assemble, at.protect_allow_assemble);
                }
                "T-SEC-02" => {
                    option_group_heading(ui, rtl, &tool_name, category_color(tool.category));
                    // M9g: the password gates the run (see
                    // `options_ready`).
                    aligned_label(ui, rtl, at.current_password);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.unlock_password).password(true),
                        );
                }
                // M22 — Digital Signature (X.509): the user supplies
                // the certificate; the app never creates one. The
                // password is a masked field, held only in memory.
                // The visible mark reuses the Sign panel's placement
                // (page / X / Y / width) — place it there first.
                "T-SEC-08" => {
                    option_group_heading(ui, rtl, &tool_name, category_color(tool.category));
                    aligned_label(ui, rtl, at.digisign_note);
                    ui.add_space(4.0);
                    aligned_label(ui, rtl, at.digisign_cert_label);
                    match &self.digisign_cert_path {
                        Some(path) => {
                            ui.label(
                                path.file_name()
                                    .map(|n| n.to_string_lossy().to_string())
                                    .unwrap_or_else(|| path.display().to_string()),
                            );
                        }
                        None => {
                            aligned_label(ui, rtl, at.watermark_no_image);
                        }
                    }
                    if ui.button(at.digisign_choose_cert).clicked() {
                        self.open_digisign_cert_picker();
                    }
                    aligned_label(ui, rtl, at.digisign_password_label);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.digisign_password).password(true),
                    );
                    aligned_label(ui, rtl, at.digisign_reason_label);
                    ui.text_edit_singleline(&mut self.digisign_reason);
                    aligned_label(ui, rtl, at.digisign_location_label);
                    ui.text_edit_singleline(&mut self.digisign_location);
                    ui.checkbox(&mut self.digisign_visible, at.digisign_visible_label);
                    ui.add_space(8.0);
                    aligned_label(ui, rtl, at.digisign_invite_heading);
                    aligned_label(ui, rtl, at.digisign_invite_emails_label);
                    ui.text_edit_singleline(&mut self.digisign_invite_emails);
                    aligned_label(ui, rtl, at.digisign_invite_message_label);
                    ui.text_edit_singleline(&mut self.digisign_invite_message);
                    aligned_label(ui, rtl, at.digisign_invite_note);
                }
                // M22 — Validate Signature: no options. The run
                // checks every signature and writes a report.
                "T-SEC-09" => {
                    option_group_heading(ui, rtl, &tool_name, category_color(tool.category));
                    aligned_label(ui, rtl, at.validate_note);
                }
                "T-OCR-01" => {
                    option_group_heading(ui, rtl, &tool_name, category_color(tool.category));
                    // M9g: only languages with installed data are
                    // offered (the list is refreshed in `open_tool`).
                    // At least one must stay picked; unpicking the
                    // last one re-picks English when available.
                    if self.ocr_available_languages.is_empty() {
                        aligned_label(ui, rtl, at.tesseract_not_installed);
                    } else {
                        aligned_label(ui, rtl, at.document_languages);
                        let mut changed = false;
                        for lang in self.ocr_available_languages.clone() {
                            let mut picked = self.ocr_selected_languages.contains(&lang);
                            if ui.checkbox(&mut picked, &lang).changed() {
                                changed = true;
                                if picked {
                                    self.ocr_selected_languages.push(lang);
                                } else {
                                    self.ocr_selected_languages.retain(|l| l != &lang);
                                }
                            }
                        }
                        if changed && self.ocr_selected_languages.is_empty() {
                            if self.ocr_available_languages.contains(&"eng".to_string()) {
                                self.ocr_selected_languages = vec!["eng".to_string()];
                            } else {
                                self.ocr_selected_languages =
                                    vec![self.ocr_available_languages[0].clone()];
                            }
                        }
                    }
                }
                    "T-ORG-02" => {
                        option_group_heading(ui, rtl, &tool_name, category_color(tool.category));
                        // M17: the Split panel — range / fixed / every
                        // page / max size, plus the per-part compress
                        // toggle. The ranges list is the definition of
                        // the result: pages in no range appear in no
                        // output, and the panel warns about them (a
                        // deliberate change from spec §T-ORG-02 behavior
                        // 6, which says the tool does not warn).
                        ui.radio_value(
                            &mut self.split_mode_ui,
                            SplitModeUi::Ranges,
                            at.split_mode_ranges,
                        );
                        if self.split_mode_ui == SplitModeUi::Ranges {
                            aligned_label(ui, rtl, at.split_range_label);
                            let mut add_range = false;
                            ui.horizontal(|ui| {
                                if ui
                                    .text_edit_singleline(&mut self.split_range_input)
                                    .changed()
                                {
                                    // Typing a new range clears the last
                                    // add error.
                                    self.split_range_error = None;
                                }
                                if ui.button(at.split_range_add).clicked() {
                                    add_range = true;
                                }
                            });
                            if add_range {
                                self.split_add_range(tool_id);
                            }
                            let mut remove_range: Option<usize> = None;
                            for (i, (start, end)) in self.split_ranges.clone().iter().enumerate() {
                                ui.horizontal(|ui| {
                                    let label = if start == end {
                                        format!("{start}")
                                    } else {
                                        format!("{start}-{end}")
                                    };
                                    ui.label(label);
                                    if ui.button("x").clicked() {
                                        remove_range = Some(i);
                                    }
                                });
                            }
                            if let Some(i) = remove_range {
                                self.split_remove_range(i);
                            }
                            if let Some(err) = self.split_range_error.clone() {
                                aligned_label(ui, rtl, &err);
                            }
                            if !self.split_unselected.is_empty() {
                                let list = format_page_list(&self.split_unselected);
                                aligned_label(ui, rtl, &i18n::split_unselected(lang, &list));
                            }
                            ui.checkbox(&mut self.split_merge_ranges, at.split_merge_ranges);
                        }
                        ui.radio_value(
                            &mut self.split_mode_ui,
                            SplitModeUi::Fixed,
                            at.split_mode_fixed,
                        );
                        if self.split_mode_ui == SplitModeUi::Fixed {
                            aligned_label(ui, rtl, at.split_fixed_label);
                            ui.text_edit_singleline(&mut self.split_fixed_text);
                        }
                        ui.radio_value(
                            &mut self.split_mode_ui,
                            SplitModeUi::EveryPage,
                            at.split_mode_every,
                        );
                        ui.radio_value(
                            &mut self.split_mode_ui,
                            SplitModeUi::MaxSize,
                            at.split_mode_max_size,
                        );
                        if self.split_mode_ui == SplitModeUi::MaxSize {
                            aligned_label(ui, rtl, at.split_max_size_label);
                            ui.horizontal(|ui| {
                                ui.text_edit_singleline(&mut self.split_max_size_text);
                                egui::ComboBox::from_id_salt("split_max_size_unit")
                                    .selected_text(self.split_max_size_unit.label())
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(
                                            &mut self.split_max_size_unit,
                                            SplitSizeUnit::Kb,
                                            "KB",
                                        );
                                        ui.selectable_value(
                                            &mut self.split_max_size_unit,
                                            SplitSizeUnit::Mb,
                                            "MB",
                                        );
                                    });
                            });
                        }
                        ui.checkbox(&mut self.split_compress_each, at.split_compress);
                        if let Some(err) = self.split_error.clone() {
                            aligned_label(ui, rtl, &err);
                        }
                    }
                "T-C2P-04" | "T-C2P-11" | "T-C2P-35" => {
                    option_group_heading(ui, rtl, &tool_name, category_color(tool.category));
                    // M18: page size, orientation, margins and fit
                    // for the pages the images land on, plus one
                    // rotation per input file (reorder with the
                    // ^/v buttons on the file list — `order_matters`
                    // covers these tools since M18).
                    aligned_label(ui, rtl, at.images_page_size_label);
                    ui.radio_value(
                        &mut self.images_page_size,
                        pdf_core::ImagesPageSize::Fit,
                        at.images_size_fit,
                    );
                    ui.radio_value(
                        &mut self.images_page_size,
                        pdf_core::ImagesPageSize::A4,
                        at.images_size_a4,
                    );
                    ui.radio_value(
                        &mut self.images_page_size,
                        pdf_core::ImagesPageSize::Letter,
                        at.images_size_letter,
                    );
                    aligned_label(ui, rtl, at.images_orientation_label);
                    ui.radio_value(
                        &mut self.images_orientation,
                        pdf_core::ImagesOrientation::Portrait,
                        at.images_portrait,
                    );
                    ui.radio_value(
                        &mut self.images_orientation,
                        pdf_core::ImagesOrientation::Landscape,
                        at.images_landscape,
                    );
                    aligned_label(ui, rtl, at.images_margin_label);
                    ui.radio_value(
                        &mut self.images_margin,
                        pdf_core::ImagesMargin::None,
                        at.images_margin_none,
                    );
                    ui.radio_value(
                        &mut self.images_margin,
                        pdf_core::ImagesMargin::Small,
                        at.images_margin_small,
                    );
                    ui.radio_value(
                        &mut self.images_margin,
                        pdf_core::ImagesMargin::Big,
                        at.images_margin_big,
                    );
                    aligned_label(ui, rtl, at.images_fit_label);
                    ui.radio_value(
                        &mut self.images_fit,
                        pdf_core::ImagesFit::Fit,
                        at.images_fit_fit,
                    );
                    ui.radio_value(
                        &mut self.images_fit,
                        pdf_core::ImagesFit::Fill,
                        at.images_fit_fill,
                    );
                    ui.add_space(4.0);
                    aligned_label(ui, rtl, at.images_rotation_heading);
                    let image_files: Vec<PathBuf> = self
                        .files_for(tool_id)
                        .iter()
                        .map(|f| f.path.clone())
                        .collect();
                    for path in image_files {
                        let name = path
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_default();
                        ui.horizontal(|ui| {
                            ui.label(&name);
                            let rotation = self.images_rotations.entry(path.clone()).or_insert(0);
                            if ui.button(format!("{}°", *rotation * 90)).clicked() {
                                *rotation = (*rotation + 1) % 4;
                            }
                        });
                    }
                    // M21: Scan to PDF shares this panel — the only
                    // difference is the honest hardware note: scans
                    // come from image files here, no WIA/TWAIN
                    // scanner is connected in this version.
                    if tool_id == "T-C2P-35" {
                        ui.add_space(4.0);
                        aligned_label(ui, rtl, at.scan_note);
                    }
                }
                "T-EDT-04" => {
                    option_group_heading(ui, rtl, &tool_name, category_color(tool.category));
                    // M19: Watermark (T-EDT-04) — 13 options. The
                    // transparency preset IS the opacity (25% is the
                    // faintest); moving the slider switches the preset
                    // to Custom. Colour presets show their hex value,
                    // which is language-neutral.
                    ui.radio_value(
                        &mut self.watermark_kind,
                        WatermarkKindUi::Text,
                        at.watermark_kind_text,
                    );
                    ui.radio_value(
                        &mut self.watermark_kind,
                        WatermarkKindUi::Image,
                        at.watermark_kind_image,
                    );
                    if self.watermark_kind == WatermarkKindUi::Text {
                        aligned_label(ui, rtl, at.watermark_text_label);
                        ui.text_edit_singleline(&mut self.watermark_text);
                    } else {
                        aligned_label(ui, rtl, at.watermark_image_label);
                        match &self.watermark_image_path {
                            Some(path) => {
                                ui.label(
                                    path.file_name()
                                        .map(|n| n.to_string_lossy().to_string())
                                        .unwrap_or_else(|| path.display().to_string()),
                                );
                            }
                            None => {
                                aligned_label(ui, rtl, at.watermark_no_image);
                            }
                        }
                        if ui.button(at.watermark_choose_image).clicked() {
                            self.open_watermark_image_picker();
                        }
                    }
                    ui.add_space(4.0);
                    aligned_label(ui, rtl, at.font_label);
                    egui::ComboBox::from_id_salt("watermark_font")
                        .selected_text(self.watermark_font.clone())
                        .show_ui(ui, |ui| {
                            for name in ["Arial", "Times New Roman", "Courier", "Verdana", "Impact"] {
                                ui.selectable_value(
                                    &mut self.watermark_font,
                                    name.to_string(),
                                    name,
                                );
                            }
                        });
                    aligned_label(ui, rtl, at.font_size_label);
                    ui.add(egui::Slider::new(&mut self.watermark_font_size, 12..=120).text("pt"));
                    aligned_label(ui, rtl, at.text_color_label);
                    ui.horizontal_wrapped(|ui| {
                        ui.text_edit_singleline(&mut self.watermark_text_color);
                        for hex in ["#000000", "#808080", "#C00000", "#2563EB", "#15803D", "#FFFFFF"] {
                            if ui.button(hex).clicked() {
                                self.watermark_text_color = hex.to_string();
                            }
                        }
                    });
                    aligned_label(ui, rtl, at.bg_color_label);
                    ui.horizontal_wrapped(|ui| {
                        ui.text_edit_singleline(&mut self.watermark_bg_color);
                        if ui.button(at.bg_none).clicked() {
                            self.watermark_bg_color.clear();
                        }
                        for hex in ["#FFFFFF", "#FFFFCC", "#F5F5F5", "#E8F0FE"] {
                            if ui.button(hex).clicked() {
                                self.watermark_bg_color = hex.to_string();
                            }
                        }
                    });
                    ui.checkbox(&mut self.watermark_shadow, at.text_shadow);
                    ui.add_space(4.0);
                    aligned_label(ui, rtl, at.watermark_transparency_label);
                    let wm_trans_label = match self.watermark_transparency {
                        WatermarkTransparencyUi::None => at.watermark_transparency_none.to_string(),
                        WatermarkTransparencyUi::P75 => "75%".to_string(),
                        WatermarkTransparencyUi::P50 => "50%".to_string(),
                        WatermarkTransparencyUi::P25 => "25%".to_string(),
                        WatermarkTransparencyUi::Custom => {
                            at.watermark_transparency_custom.to_string()
                        }
                    };
                    egui::ComboBox::from_id_salt("watermark_transparency")
                        .selected_text(wm_trans_label)
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_value(
                                    &mut self.watermark_transparency,
                                    WatermarkTransparencyUi::None,
                                    at.watermark_transparency_none,
                                )
                                .clicked()
                            {
                                self.watermark_opacity = 100;
                            }
                            if ui
                                .selectable_value(
                                    &mut self.watermark_transparency,
                                    WatermarkTransparencyUi::P75,
                                    "75%",
                                )
                                .clicked()
                            {
                                self.watermark_opacity = 75;
                            }
                            if ui
                                .selectable_value(
                                    &mut self.watermark_transparency,
                                    WatermarkTransparencyUi::P50,
                                    "50%",
                                )
                                .clicked()
                            {
                                self.watermark_opacity = 50;
                            }
                            if ui
                                .selectable_value(
                                    &mut self.watermark_transparency,
                                    WatermarkTransparencyUi::P25,
                                    "25%",
                                )
                                .clicked()
                            {
                                self.watermark_opacity = 25;
                            }
                            ui.selectable_value(
                                &mut self.watermark_transparency,
                                WatermarkTransparencyUi::Custom,
                                at.watermark_transparency_custom,
                            );
                        });
                    aligned_label(ui, rtl, at.opacity_label);
                    if ui
                        .add(egui::Slider::new(&mut self.watermark_opacity, 10..=100).suffix("%"))
                        .changed()
                    {
                        self.watermark_transparency = WatermarkTransparencyUi::Custom;
                    }
                    ui.add_space(4.0);
                    aligned_label(ui, rtl, at.watermark_position_label);
                    let wm_pos_label = match self.watermark_position {
                        WatermarkPositionUi::TopLeft => {
                            format!("{} {}", at.pos_top, at.pos_left)
                        }
                        WatermarkPositionUi::TopCenter => {
                            format!("{} {}", at.pos_top, at.pos_center)
                        }
                        WatermarkPositionUi::TopRight => {
                            format!("{} {}", at.pos_top, at.pos_right)
                        }
                        WatermarkPositionUi::MiddleLeft => at.pos_left.to_string(),
                        WatermarkPositionUi::Center => at.pos_center.to_string(),
                        WatermarkPositionUi::MiddleRight => at.pos_right.to_string(),
                        WatermarkPositionUi::BottomLeft => {
                            format!("{} {}", at.pos_bottom, at.pos_left)
                        }
                        WatermarkPositionUi::BottomCenter => {
                            format!("{} {}", at.pos_bottom, at.pos_center)
                        }
                        WatermarkPositionUi::BottomRight => {
                            format!("{} {}", at.pos_bottom, at.pos_right)
                        }
                        WatermarkPositionUi::Mosaic => {
                            at.watermark_position_mosaic.to_string()
                        }
                    };
                    egui::ComboBox::from_id_salt("watermark_position")
                        .selected_text(wm_pos_label)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.watermark_position,
                                WatermarkPositionUi::TopLeft,
                                format!("{} {}", at.pos_top, at.pos_left),
                            );
                            ui.selectable_value(
                                &mut self.watermark_position,
                                WatermarkPositionUi::TopCenter,
                                format!("{} {}", at.pos_top, at.pos_center),
                            );
                            ui.selectable_value(
                                &mut self.watermark_position,
                                WatermarkPositionUi::TopRight,
                                format!("{} {}", at.pos_top, at.pos_right),
                            );
                            ui.selectable_value(
                                &mut self.watermark_position,
                                WatermarkPositionUi::MiddleLeft,
                                at.pos_left,
                            );
                            ui.selectable_value(
                                &mut self.watermark_position,
                                WatermarkPositionUi::Center,
                                at.pos_center,
                            );
                            ui.selectable_value(
                                &mut self.watermark_position,
                                WatermarkPositionUi::MiddleRight,
                                at.pos_right,
                            );
                            ui.selectable_value(
                                &mut self.watermark_position,
                                WatermarkPositionUi::BottomLeft,
                                format!("{} {}", at.pos_bottom, at.pos_left),
                            );
                            ui.selectable_value(
                                &mut self.watermark_position,
                                WatermarkPositionUi::BottomCenter,
                                format!("{} {}", at.pos_bottom, at.pos_center),
                            );
                            ui.selectable_value(
                                &mut self.watermark_position,
                                WatermarkPositionUi::BottomRight,
                                format!("{} {}", at.pos_bottom, at.pos_right),
                            );
                            ui.selectable_value(
                                &mut self.watermark_position,
                                WatermarkPositionUi::Mosaic,
                                at.watermark_position_mosaic,
                            );
                        });
                    aligned_label(ui, rtl, at.watermark_rotation_label);
                    ui.horizontal_wrapped(|ui| {
                        for deg in [0u16, 45, 90, 180, 270] {
                            ui.radio_value(
                                &mut self.watermark_rotation,
                                deg,
                                format!("{}°", deg),
                            );
                        }
                    });
                    aligned_label(ui, rtl, at.watermark_layer_label);
                    ui.radio_value(
                        &mut self.watermark_layer_over,
                        true,
                        at.watermark_layer_over,
                    );
                    ui.radio_value(
                        &mut self.watermark_layer_over,
                        false,
                        at.watermark_layer_under,
                    );
                    ui.add_space(4.0);
                    ui.radio_value(
                        &mut self.watermark_scope,
                        WatermarkScopeUi::All,
                        at.watermark_scope_all,
                    );
                    ui.radio_value(
                        &mut self.watermark_scope,
                        WatermarkScopeUi::Pages,
                        at.watermark_scope_pages,
                    );
                    if self.watermark_scope == WatermarkScopeUi::Pages {
                        ui.text_edit_singleline(&mut self.watermark_pages_text);
                    }
                    ui.radio_value(
                        &mut self.watermark_scope,
                        WatermarkScopeUi::FirstOnly,
                        at.watermark_scope_first,
                    );
                    ui.radio_value(
                        &mut self.watermark_scope,
                        WatermarkScopeUi::AllButFirst,
                        at.watermark_scope_all_but_first,
                    );
                    if let Some(err) = self.resolve_watermark().err() {
                        ui.add_space(4.0);
                        aligned_label(ui, rtl, &err);
                    }
                }
                "T-ORG-25" => {
                    option_group_heading(ui, rtl, &tool_name, category_color(tool.category));
                    // M19: Page Numbers (T-ORG-25) — 14 options.
                    aligned_label(ui, rtl, at.pagenum_mode_label);
                    ui.radio_value(&mut self.page_numbers_facing, false, at.pagenum_single);
                    ui.radio_value(&mut self.page_numbers_facing, true, at.pagenum_facing);
                    ui.checkbox(&mut self.page_numbers_cover, at.pagenum_cover);
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.radio_value(&mut self.page_numbers_top, true, at.pos_top);
                        ui.radio_value(&mut self.page_numbers_top, false, at.pos_bottom);
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.radio_value(
                            &mut self.page_numbers_align,
                            StampAlignUi::Left,
                            at.pos_left,
                        );
                        ui.radio_value(
                            &mut self.page_numbers_align,
                            StampAlignUi::Center,
                            at.pos_center,
                        );
                        ui.radio_value(
                            &mut self.page_numbers_align,
                            StampAlignUi::Right,
                            at.pos_right,
                        );
                    });
                    aligned_label(ui, rtl, at.pagenum_margin_label);
                    ui.radio_value(
                        &mut self.page_numbers_margin,
                        PageNumberMarginUi::Small,
                        at.pagenum_margin_small,
                    );
                    ui.radio_value(
                        &mut self.page_numbers_margin,
                        PageNumberMarginUi::Recommended,
                        at.pagenum_margin_recommended,
                    );
                    ui.radio_value(
                        &mut self.page_numbers_margin,
                        PageNumberMarginUi::Big,
                        at.pagenum_margin_big,
                    );
                    aligned_label(ui, rtl, at.pages_optional_label);
                    ui.text_edit_singleline(&mut self.page_numbers_pages_text);
                    aligned_label(ui, rtl, at.pagenum_start_label);
                    ui.text_edit_singleline(&mut self.page_numbers_start_text);
                    aligned_label(ui, rtl, at.pagenum_format_label);
                    ui.radio_value(
                        &mut self.page_numbers_format,
                        PageNumberFormatUi::Digits,
                        at.pagenum_format_digits,
                    );
                    ui.radio_value(
                        &mut self.page_numbers_format,
                        PageNumberFormatUi::PageN,
                        at.pagenum_format_page_n,
                    );
                    ui.radio_value(
                        &mut self.page_numbers_format,
                        PageNumberFormatUi::PageNOfP,
                        at.pagenum_format_page_n_of_p,
                    );
                    ui.radio_value(
                        &mut self.page_numbers_format,
                        PageNumberFormatUi::Custom,
                        at.pagenum_format_custom,
                    );
                    if self.page_numbers_format == PageNumberFormatUi::Custom {
                        aligned_label(ui, rtl, at.pagenum_custom_label);
                        ui.text_edit_singleline(&mut self.page_numbers_custom);
                    }
                    ui.add_space(4.0);
                    aligned_label(ui, rtl, at.font_label);
                    egui::ComboBox::from_id_salt("pagenum_font")
                        .selected_text(self.page_numbers_font.clone())
                        .show_ui(ui, |ui| {
                            for name in ["Arial", "Times New Roman", "Courier", "Verdana", "Impact"] {
                                ui.selectable_value(
                                    &mut self.page_numbers_font,
                                    name.to_string(),
                                    name,
                                );
                            }
                        });
                    aligned_label(ui, rtl, at.font_size_label);
                    ui.horizontal_wrapped(|ui| {
                        ui.radio_value(
                            &mut self.page_numbers_size,
                            StampSizeUi::Small,
                            at.size_small,
                        );
                        ui.radio_value(
                            &mut self.page_numbers_size,
                            StampSizeUi::Medium,
                            at.size_medium,
                        );
                        ui.radio_value(
                            &mut self.page_numbers_size,
                            StampSizeUi::Large,
                            at.size_large,
                        );
                    });
                    aligned_label(ui, rtl, at.text_color_label);
                    ui.horizontal_wrapped(|ui| {
                        ui.text_edit_singleline(&mut self.page_numbers_color);
                        for hex in ["#000000", "#808080", "#C00000", "#2563EB", "#15803D", "#FFFFFF"] {
                            if ui.button(hex).clicked() {
                                self.page_numbers_color = hex.to_string();
                            }
                        }
                    });
                    aligned_label(ui, rtl, at.bg_color_label);
                    ui.horizontal_wrapped(|ui| {
                        ui.text_edit_singleline(&mut self.page_numbers_bg_color);
                        if ui.button(at.bg_none).clicked() {
                            self.page_numbers_bg_color.clear();
                        }
                        for hex in ["#FFFFFF", "#FFFFCC", "#F5F5F5", "#E8F0FE"] {
                            if ui.button(hex).clicked() {
                                self.page_numbers_bg_color = hex.to_string();
                            }
                        }
                    });
                    ui.checkbox(&mut self.page_numbers_shadow, at.text_shadow);
                    aligned_label(ui, rtl, at.opacity_label);
                    ui.add(egui::Slider::new(&mut self.page_numbers_opacity, 10..=100).suffix("%"));
                    if let Some(err) = self.resolve_page_numbers().err() {
                        ui.add_space(4.0);
                        aligned_label(ui, rtl, &err);
                    }
                }
                "T-ORG-06" => {
                    option_group_heading(ui, rtl, &tool_name, category_color(tool.category));
                    // M19: Delete Pages (T-ORG-06) — one range field.
                    // The run stays disabled until a page is chosen,
                    // and deleting every page is refused (see
                    // `options_ready`).
                    aligned_label(ui, rtl, at.pages_required_label);
                    ui.text_edit_singleline(&mut self.delete_pages_text);
                    if let Some(err) = self.options_ready(tool_id) {
                        ui.add_space(4.0);
                        aligned_label(ui, rtl, &err);
                    }
                }
                "T-ORG-05" => {
                    option_group_heading(ui, rtl, &tool_name, category_color(tool.category));
                    // M19: Extract Pages (T-ORG-05) — one range field
                    // plus one file vs one file per page. Overlapping
                    // ranges yield each page once (engine dedupes).
                    aligned_label(ui, rtl, at.pages_required_label);
                    ui.text_edit_singleline(&mut self.extract_pages_text);
                    aligned_label(ui, rtl, at.extract_mode_label);
                    ui.radio_value(
                        &mut self.extract_per_page,
                        false,
                        at.extract_mode_one,
                    );
                    ui.radio_value(
                        &mut self.extract_per_page,
                        true,
                        at.extract_mode_per_page,
                    );
                    if let Some(err) = self.resolve_extract_selection().err() {
                        ui.add_space(4.0);
                        aligned_label(ui, rtl, &err);
                    }
                }
                "T-ORG-07" => {
                    option_group_heading(ui, rtl, &tool_name, category_color(tool.category));
                    // M26: Add Blank Page (T-ORG-07) — position,
                    // count and size. Defaults are the spec
                    // defaults (at the end, one page, neighbouring
                    // size), so Run works immediately.
                    aligned_label(ui, rtl, at.blank_position_label);
                    ui.radio_value(&mut self.blank_position, BlankPositionUi::Start, at.blank_pos_start);
                    ui.radio_value(&mut self.blank_position, BlankPositionUi::Before, at.blank_pos_before);
                    ui.radio_value(&mut self.blank_position, BlankPositionUi::After, at.blank_pos_after);
                    ui.radio_value(&mut self.blank_position, BlankPositionUi::End, at.blank_pos_end);
                    if matches!(
                        self.blank_position,
                        BlankPositionUi::Before | BlankPositionUi::After
                    ) {
                        ui.text_edit_singleline(&mut self.blank_page_text);
                    }
                    aligned_label(ui, rtl, at.blank_count_label);
                    ui.text_edit_singleline(&mut self.blank_count_text);
                    aligned_label(ui, rtl, at.blank_size_label);
                    ui.radio_value(
                        &mut self.blank_size,
                        job::BlankPageSize::Neighbour,
                        at.blank_size_neighbour,
                    );
                    ui.radio_value(&mut self.blank_size, job::BlankPageSize::A4, at.images_size_a4);
                    ui.radio_value(
                        &mut self.blank_size,
                        job::BlankPageSize::Letter,
                        at.images_size_letter,
                    );
                    if let Some(err) = self.resolve_blank_page().err() {
                        ui.add_space(4.0);
                        aligned_label(ui, rtl, &err);
                    }
                }
                "T-ORG-11" => {
                    option_group_heading(ui, rtl, &tool_name, category_color(tool.category));
                    // M26: Alternate & Mix (T-ORG-11) — interleave
                    // step and what happens when a file runs out.
                    // Defaults are the spec defaults (step 1,
                    // continue), so Run works immediately.
                    aligned_label(ui, rtl, at.mix_step_label);
                    ui.text_edit_singleline(&mut self.mix_step_text);
                    aligned_label(ui, rtl, at.mix_exhausted_label);
                    ui.radio_value(&mut self.mix_stop_when_exhausted, false, at.mix_continue);
                    ui.radio_value(&mut self.mix_stop_when_exhausted, true, at.mix_stop);
                    if let Some(err) = self.resolve_alternate_mix().err() {
                        ui.add_space(4.0);
                        aligned_label(ui, rtl, &err);
                    }
                }
                "T-EDT-03" => {
                    option_group_heading(ui, rtl, &tool_name, category_color(tool.category));
                    // M19: Crop (T-EDT-03) — margins in millimetres,
                    // the same crop for every selected page. The
                    // CropBox is set; the MediaBox and the content
                    // outside the kept region stay in the file.
                    aligned_label(ui, rtl, at.crop_top_label);
                    ui.text_edit_singleline(&mut self.crop_top_text);
                    aligned_label(ui, rtl, at.crop_bottom_label);
                    ui.text_edit_singleline(&mut self.crop_bottom_text);
                    aligned_label(ui, rtl, at.crop_left_label);
                    ui.text_edit_singleline(&mut self.crop_left_text);
                    aligned_label(ui, rtl, at.crop_right_label);
                    ui.text_edit_singleline(&mut self.crop_right_text);
                    aligned_label(ui, rtl, at.pages_optional_label);
                    ui.text_edit_singleline(&mut self.crop_pages_text);
                    aligned_label(ui, rtl, at.crop_same_note);
                    if let Some(err) = self.resolve_crop().err() {
                        ui.add_space(4.0);
                        aligned_label(ui, rtl, &err);
                    }
                }
                "T-EDT-06" => {
                    option_group_heading(ui, rtl, &tool_name, category_color(tool.category));
                    // M19: Header & Footer (T-EDT-06) — at least one
                    // of the two texts is required. `{n}` is the page
                    // number, `{p}` the total page count.
                    aligned_label(ui, rtl, at.header_label);
                    ui.text_edit_singleline(&mut self.header_text);
                    aligned_label(ui, rtl, at.footer_label);
                    ui.text_edit_singleline(&mut self.footer_text);
                    aligned_label(ui, rtl, at.header_pos_label);
                    ui.horizontal_wrapped(|ui| {
                        ui.radio_value(&mut self.header_align, StampAlignUi::Left, at.pos_left);
                        ui.radio_value(
                            &mut self.header_align,
                            StampAlignUi::Center,
                            at.pos_center,
                        );
                        ui.radio_value(&mut self.header_align, StampAlignUi::Right, at.pos_right);
                    });
                    aligned_label(ui, rtl, at.footer_pos_label);
                    ui.horizontal_wrapped(|ui| {
                        ui.radio_value(&mut self.footer_align, StampAlignUi::Left, at.pos_left);
                        ui.radio_value(
                            &mut self.footer_align,
                            StampAlignUi::Center,
                            at.pos_center,
                        );
                        ui.radio_value(&mut self.footer_align, StampAlignUi::Right, at.pos_right);
                    });
                    aligned_label(ui, rtl, at.font_size_label);
                    ui.horizontal_wrapped(|ui| {
                        ui.radio_value(
                            &mut self.header_footer_size,
                            StampSizeUi::Small,
                            at.size_small,
                        );
                        ui.radio_value(
                            &mut self.header_footer_size,
                            StampSizeUi::Medium,
                            at.size_medium,
                        );
                        ui.radio_value(
                            &mut self.header_footer_size,
                            StampSizeUi::Large,
                            at.size_large,
                        );
                    });
                    aligned_label(ui, rtl, at.text_color_label);
                    ui.horizontal_wrapped(|ui| {
                        ui.text_edit_singleline(&mut self.header_footer_color);
                        for hex in ["#000000", "#808080", "#C00000", "#2563EB", "#15803D", "#FFFFFF"] {
                            if ui.button(hex).clicked() {
                                self.header_footer_color = hex.to_string();
                            }
                        }
                    });
                    aligned_label(ui, rtl, at.header_footer_margin_label);
                    ui.text_edit_singleline(&mut self.header_footer_margin_text);
                    aligned_label(ui, rtl, at.pages_optional_label);
                    ui.text_edit_singleline(&mut self.header_footer_pages_text);
                    ui.checkbox(
                        &mut self.header_footer_different_first,
                        at.header_footer_different_first,
                    );
                    if let Some(err) = self.resolve_header_footer().err() {
                        ui.add_space(4.0);
                        aligned_label(ui, rtl, &err);
                    }
                }
                // M20: the Office tools share the engine panel; the
                // OCR toggle is wired to the runner (never
                // display-only — the Split lesson from M17).
                "T-CFP-07" => {
                    option_group_heading(ui, rtl, &tool_name, category_color(tool.category));
                    self.show_office_engine_panel(ui, rtl, t);
                    ui.add_space(8.0);
                    ui.checkbox(&mut self.pdf_to_word_ocr, at.office_ocr_label);
                }
                "T-CFP-08" => {
                    option_group_heading(ui, rtl, &tool_name, category_color(tool.category));
                    self.show_office_engine_panel(ui, rtl, t);
                    ui.add_space(8.0);
                    ui.checkbox(&mut self.pdf_to_excel_ocr, at.office_ocr_label);
                    ui.add_space(4.0);
                    aligned_label(ui, rtl, at.excel_layout_label);
                    ui.radio_value(
                        &mut self.excel_layout_multiple,
                        false,
                        at.excel_layout_one,
                    );
                    ui.radio_value(
                        &mut self.excel_layout_multiple,
                        true,
                        at.excel_layout_multiple,
                    );
                }
                "T-CFP-16" => {
                    option_group_heading(ui, rtl, &tool_name, category_color(tool.category));
                    self.show_office_engine_panel(ui, rtl, t);
                    ui.add_space(8.0);
                    ui.checkbox(&mut self.pdf_to_ppt_ocr, at.office_ocr_label);
                }
                "T-C2P-01" | "T-C2P-02" | "T-C2P-03" => {
                    option_group_heading(ui, rtl, &tool_name, category_color(tool.category));
                    self.show_office_engine_panel(ui, rtl, t);
                }
                // M20: PDF/A — all eight levels plus the downgrade
                // toggle. Pure Rust, so no engine panel here.
                "T-CMP-08" => {
                    option_group_heading(ui, rtl, &tool_name, category_color(tool.category));
                    aligned_label(ui, rtl, at.pdfa_level_label);
                    for level in pdf_core::PdfALevel::all() {
                        ui.radio_value(&mut self.pdfa_level, level, level.label());
                    }
                    ui.checkbox(&mut self.pdfa_allow_downgrade, at.pdfa_allow_downgrade);
                }
                // M20: HTML to PDF — URL / file / paste, plus paper
                // size, orientation, margins and single-long-page.
                // The File tab uses the page's normal file picker;
                // the URL tab downloads to a temp file first, the
                // Paste tab writes the text to one (see
                // `sync_html_input`).
                "T-C2P-34" => {
                    option_group_heading(ui, rtl, &tool_name, category_color(tool.category));
                    self.show_office_engine_panel(ui, rtl, t);
                    ui.add_space(8.0);
                    aligned_label(ui, rtl, at.html_source_label);
                    ui.radio_value(
                        &mut self.html_source,
                        HtmlSourceUi::File,
                        at.html_source_file,
                    );
                    ui.radio_value(
                        &mut self.html_source,
                        HtmlSourceUi::Url,
                        at.html_source_url,
                    );
                    ui.radio_value(
                        &mut self.html_source,
                        HtmlSourceUi::Paste,
                        at.html_source_paste,
                    );
                    match self.html_source {
                        HtmlSourceUi::File => {}
                        HtmlSourceUi::Url => {
                            ui.add_space(4.0);
                            aligned_label(ui, rtl, at.html_url_label);
                            ui.text_edit_singleline(&mut self.html_url_text);
                            let fetching = self.html_fetching;
                            if ui
                                .add_enabled(
                                    !fetching,
                                    egui::Button::new(at.html_fetch_button),
                                )
                                .clicked()
                            {
                                self.start_html_fetch();
                            }
                            if fetching {
                                ui.add(egui::ProgressBar::new(0.0).animate(true));
                            }
                            if let Some(err) = &self.html_fetch_error {
                                aligned_label(
                                    ui,
                                    rtl,
                                    &at.html_bad_url.replace("{}", err),
                                );
                            }
                        }
                        HtmlSourceUi::Paste => {
                            ui.add_space(4.0);
                            aligned_label(ui, rtl, at.html_paste_label);
                            ui.text_edit_multiline(&mut self.html_paste_text);
                        }
                    }
                    ui.add_space(8.0);
                    aligned_label(ui, rtl, at.html_page_size_label);
                    ui.horizontal(|ui| {
                        for size in [
                            pdf_core::HtmlPageSize::A3,
                            pdf_core::HtmlPageSize::A4,
                            pdf_core::HtmlPageSize::A5,
                            pdf_core::HtmlPageSize::Letter,
                        ] {
                            ui.radio_value(&mut self.html_page_size, size, size.label());
                        }
                    });
                    aligned_label(ui, rtl, at.html_orientation_label);
                    ui.radio_value(
                        &mut self.html_orientation,
                        pdf_core::HtmlOrientation::Portrait,
                        at.html_orientation_portrait,
                    );
                    ui.radio_value(
                        &mut self.html_orientation,
                        pdf_core::HtmlOrientation::Landscape,
                        at.html_orientation_landscape,
                    );
                    aligned_label(ui, rtl, at.html_margin_label);
                    ui.radio_value(
                        &mut self.html_margin,
                        pdf_core::HtmlMargin::None,
                        at.html_margin_none,
                    );
                    ui.radio_value(
                        &mut self.html_margin,
                        pdf_core::HtmlMargin::Small,
                        at.html_margin_small,
                    );
                    ui.radio_value(
                        &mut self.html_margin,
                        pdf_core::HtmlMargin::Big,
                        at.html_margin_big,
                    );
                    ui.checkbox(&mut self.html_single_long, at.html_single_long);
                }
                // M21: Redact — search text, phone/email quick
                // finders, whole-page, hand-drawn rectangles (mm
                // from the page top-left, converted to points on
                // Add), and a preview of what will be removed.
                // The run scrubs the text out of the content
                // streams — it does not just paint over it.
                "T-SEC-11" => {
                    option_group_heading(ui, rtl, &tool_name, category_color(tool.category));
                    aligned_label(ui, rtl, at.redact_search_label);
                    ui.text_edit_singleline(&mut self.redact_search);
                    ui.checkbox(&mut self.redact_match_case, at.redact_match_case);
                    ui.checkbox(&mut self.redact_find_phone, at.redact_find_phone);
                    ui.checkbox(&mut self.redact_find_email, at.redact_find_email);
                    ui.checkbox(&mut self.redact_whole_page, at.redact_whole_page);
                    // M22: also remove document metadata (Info dict
                    // + XMP) when the run redacts.
                    ui.checkbox(&mut self.redact_metadata, at.redact_metadata_label);
                    aligned_label(ui, rtl, at.pages_heading);
                    ui.text_edit_singleline(&mut self.redact_pages_text);
                    ui.add_space(8.0);
                    aligned_label(ui, rtl, at.redact_rect_heading);
                    aligned_label(ui, rtl, at.pos_page);
                    ui.text_edit_singleline(&mut self.redact_rect_page_text);
                    aligned_label(ui, rtl, at.pos_x);
                    ui.text_edit_singleline(&mut self.redact_rect_x_text);
                    aligned_label(ui, rtl, at.pos_y);
                    ui.text_edit_singleline(&mut self.redact_rect_y_text);
                    aligned_label(ui, rtl, at.pos_w);
                    ui.text_edit_singleline(&mut self.redact_rect_w_text);
                    aligned_label(ui, rtl, at.pos_h);
                    ui.text_edit_singleline(&mut self.redact_rect_h_text);
                    if ui.button(at.redact_add_rect).clicked() {
                        let page: u32 =
                            self.redact_rect_page_text.trim().parse().unwrap_or(1).max(1);
                        let x: f32 =
                            self.redact_rect_x_text.trim().parse::<f32>().unwrap_or(10.0);
                        let y: f32 =
                            self.redact_rect_y_text.trim().parse::<f32>().unwrap_or(10.0);
                        let w: f32 =
                            self.redact_rect_w_text.trim().parse::<f32>().unwrap_or(50.0);
                        let h: f32 =
                            self.redact_rect_h_text.trim().parse::<f32>().unwrap_or(20.0);
                        if w > 0.0 && h > 0.0 {
                            if let Some(first) = self.files_for(tool_id).first().cloned() {
                                if let Ok((_, h_pt)) =
                                    pdf_core::page_size_pt(&first.path, page)
                                {
                                    let mm = pdf_core::MM_TO_PT;
                                    self.redact_rects.push(pdf_core::RedactRect {
                                        page,
                                        x0: x * mm,
                                        y0: h_pt - (y + h) * mm,
                                        x1: (x + w) * mm,
                                        y1: h_pt - y * mm,
                                    });
                                }
                            }
                        }
                    }
                    let mut remove_rect: Option<usize> = None;
                    for (i, rect) in self.redact_rects.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(format!(
                                "p. {}: {:.0}–{:.0} × {:.0}–{:.0} pt",
                                rect.page, rect.x0, rect.x1, rect.y0, rect.y1
                            ));
                            if ui.button("x").clicked() {
                                remove_rect = Some(i);
                            }
                        });
                    }
                    if let Some(i) = remove_rect {
                        self.redact_rects.remove(i);
                    }
                    ui.add_space(4.0);
                    if ui.button(at.redact_preview_button).clicked() {
                        self.refresh_redact_preview();
                    }
                    if self.redact_preview_ran {
                        if self.redact_preview.is_empty() {
                            aligned_label(ui, rtl, at.redact_preview_empty);
                        } else {
                            for m in self.redact_preview.iter().take(20) {
                                if m.text.is_empty() {
                                    ui.label(format!(
                                        "p. {} — {:.0}×{:.0} pt",
                                        m.page,
                                        m.rect[2] - m.rect[0],
                                        m.rect[3] - m.rect[1]
                                    ));
                                } else {
                                    ui.label(format!("p. {} — {}", m.page, m.text));
                                }
                            }
                        }
                    }
                }
                // M21: Compare — view mode and sensitivity. The
                // first file is the old version, the second the new
                // one (reorder with the ^/v buttons on the file
                // list — `order_matters` covers this tool).
                "T-VEW-02" => {
                    option_group_heading(ui, rtl, &tool_name, category_color(tool.category));
                    aligned_label(ui, rtl, at.compare_mode_label);
                    ui.radio_value(
                        &mut self.compare_mode,
                        CompareModeUi::SideBySide,
                        at.compare_side_by_side,
                    );
                    ui.radio_value(
                        &mut self.compare_mode,
                        CompareModeUi::Overlay,
                        at.compare_overlay,
                    );
                    aligned_label(ui, rtl, at.compare_sensitivity);
                    ui.add(egui::Slider::new(&mut self.compare_sensitivity, 0..=100));
                }
                // M21: Repair has no options — it recovers what it
                // can from the damaged file.
                "T-CMP-13" => {
                    option_group_heading(ui, rtl, &tool_name, category_color(tool.category));
                    aligned_label(ui, rtl, at.repair_no_options_note);
                }
                // M21: Edit — add/annotate only, the original text
                // is never rewritten. Items stack in z-order (later
                // items draw over earlier ones); the list shows them
                // in that order.
                "T-EDT-01" => {
                    option_group_heading(ui, rtl, &tool_name, category_color(tool.category));
                    aligned_label(ui, rtl, at.edit_note);
                    ui.add_space(4.0);
                    aligned_label(ui, rtl, at.edit_add_heading);
                    aligned_label(ui, rtl, at.edit_kind_label);
                    ui.radio_value(&mut self.edit_kind, EditKindUi::Text, at.edit_text_label);
                    ui.radio_value(&mut self.edit_kind, EditKindUi::Image, at.edit_kind_image);
                    ui.radio_value(&mut self.edit_kind, EditKindUi::Rect, at.edit_kind_rect);
                    ui.radio_value(
                        &mut self.edit_kind,
                        EditKindUi::Ellipse,
                        at.edit_kind_ellipse,
                    );
                    ui.radio_value(&mut self.edit_kind, EditKindUi::Line, at.edit_kind_line);
                    ui.radio_value(&mut self.edit_kind, EditKindUi::Arrow, at.edit_kind_arrow);
                    ui.radio_value(
                        &mut self.edit_kind,
                        EditKindUi::Freehand,
                        at.edit_kind_freehand,
                    );
                    ui.radio_value(
                        &mut self.edit_kind,
                        EditKindUi::Highlight,
                        at.edit_kind_highlight,
                    );
                    ui.radio_value(
                        &mut self.edit_kind,
                        EditKindUi::WhiteOut,
                        at.edit_kind_whiteout,
                    );
                    aligned_label(ui, rtl, at.pos_page);
                    ui.text_edit_singleline(&mut self.edit_page_text);
                    aligned_label(ui, rtl, at.pos_x);
                    ui.text_edit_singleline(&mut self.edit_x_text);
                    aligned_label(ui, rtl, at.pos_y);
                    ui.text_edit_singleline(&mut self.edit_y_text);
                    match self.edit_kind {
                        EditKindUi::Text => {
                            aligned_label(ui, rtl, at.edit_text_label);
                            ui.text_edit_singleline(&mut self.edit_text);
                            aligned_label(ui, rtl, at.edit_font_label);
                            egui::ComboBox::from_id_salt("edit_font")
                                .selected_text(self.edit_font.clone())
                                .show_ui(ui, |ui| {
                                    for name in [
                                        "Arial",
                                        "Times New Roman",
                                        "Courier",
                                        "Verdana",
                                        "Impact",
                                    ] {
                                        ui.selectable_value(
                                            &mut self.edit_font,
                                            name.to_string(),
                                            name,
                                        );
                                    }
                                });
                            aligned_label(ui, rtl, at.edit_size_label);
                            ui.text_edit_singleline(&mut self.edit_size_text);
                            aligned_label(ui, rtl, at.edit_color_label);
                            ui.horizontal_wrapped(|ui| {
                                ui.text_edit_singleline(&mut self.edit_color);
                                for hex in [
                                    "#000000", "#808080", "#C00000", "#2563EB", "#15803D",
                                    "#FFFFFF",
                                ] {
                                    if ui.button(hex).clicked() {
                                        self.edit_color = hex.to_string();
                                    }
                                }
                            });
                        }
                        EditKindUi::Image => {
                            aligned_label(ui, rtl, at.pos_w);
                            ui.text_edit_singleline(&mut self.edit_w_text);
                            aligned_label(ui, rtl, at.pos_h);
                            ui.text_edit_singleline(&mut self.edit_h_text);
                            match &self.edit_image_path {
                                Some(path) => {
                                    ui.label(
                                        path.file_name()
                                            .map(|n| n.to_string_lossy().to_string())
                                            .unwrap_or_else(|| path.display().to_string()),
                                    );
                                }
                                None => {
                                    aligned_label(ui, rtl, at.watermark_no_image);
                                }
                            }
                            if ui.button(at.watermark_choose_image).clicked() {
                                self.open_edit_image_picker();
                            }
                        }
                        EditKindUi::Rect | EditKindUi::Ellipse | EditKindUi::Highlight => {
                            aligned_label(ui, rtl, at.pos_w);
                            ui.text_edit_singleline(&mut self.edit_w_text);
                            aligned_label(ui, rtl, at.pos_h);
                            ui.text_edit_singleline(&mut self.edit_h_text);
                            if self.edit_kind != EditKindUi::WhiteOut {
                                aligned_label(ui, rtl, at.edit_color_label);
                                ui.horizontal_wrapped(|ui| {
                                    ui.text_edit_singleline(&mut self.edit_color);
                                    for hex in [
                                        "#000000", "#808080", "#C00000", "#2563EB", "#15803D",
                                        "#FFFFFF",
                                    ] {
                                        if ui.button(hex).clicked() {
                                            self.edit_color = hex.to_string();
                                        }
                                    }
                                });
                            }
                        }
                        EditKindUi::WhiteOut => {
                            aligned_label(ui, rtl, at.pos_w);
                            ui.text_edit_singleline(&mut self.edit_w_text);
                            aligned_label(ui, rtl, at.pos_h);
                            ui.text_edit_singleline(&mut self.edit_h_text);
                        }
                        EditKindUi::Line | EditKindUi::Arrow => {
                            aligned_label(ui, rtl, at.pos_x);
                            ui.text_edit_singleline(&mut self.edit_x2_text);
                            aligned_label(ui, rtl, at.pos_y);
                            ui.text_edit_singleline(&mut self.edit_y2_text);
                            aligned_label(ui, rtl, at.edit_color_label);
                            ui.horizontal_wrapped(|ui| {
                                ui.text_edit_singleline(&mut self.edit_color);
                                for hex in [
                                    "#000000", "#808080", "#C00000", "#2563EB", "#15803D",
                                    "#FFFFFF",
                                ] {
                                    if ui.button(hex).clicked() {
                                        self.edit_color = hex.to_string();
                                    }
                                }
                            });
                        }
                        EditKindUi::Freehand => {
                            let ink = pdf_core::parse_hex_color_m21(&self.edit_color)
                                .map(|(r, g, b)| {
                                    egui::Color32::from_rgb(
                                        (r * 255.0) as u8,
                                        (g * 255.0) as u8,
                                        (b * 255.0) as u8,
                                    )
                                })
                                .unwrap_or(egui::Color32::BLACK);
                            draw_pad_widget(ui, &mut self.draw_pad, ink);
                            aligned_label(ui, rtl, at.edit_color_label);
                            ui.text_edit_singleline(&mut self.edit_color);
                        }
                    }
                    if ui.button(at.edit_add_item).clicked() {
                        if self.edit_kind == EditKindUi::Freehand {
                            let page: u32 =
                                self.edit_page_text.trim().parse().unwrap_or(1).max(1);
                            if !self.add_edit_freehand(page) {
                                self.notice =
                                    i18n::app_strings(lang).edit_need_work.to_string();
                            }
                        } else {
                            match self.resolve_edit_item() {
                                Ok(item) => self.edit_items.push(item),
                                Err(reason) => self.notice = reason,
                            }
                        }
                    }
                    let mut remove_item: Option<usize> = None;
                    for (i, item) in self.edit_items.iter().enumerate() {
                        let (kind_label, page) = edit_item_summary(item, at);
                        ui.horizontal(|ui| {
                            ui.label(format!("{} · p. {}", kind_label, page));
                            if ui.button("x").clicked() {
                                remove_item = Some(i);
                            }
                        });
                    }
                    if let Some(i) = remove_item {
                        self.edit_items.remove(i);
                    }
                    if ui.button(at.edit_clear_all).clicked() {
                        self.edit_items.clear();
                    }
                    ui.add_space(8.0);
                    aligned_label(ui, rtl, at.edit_form_heading);
                    if ui.button(at.edit_detect_fields).clicked() {
                        self.refresh_edit_form_fields();
                    }
                    let edit_field_names = self.edit_form_fields.clone();
                    for name in edit_field_names {
                        ui.horizontal(|ui| {
                            ui.label(&name);
                            let value = self
                                .edit_form_values
                                .entry(name.clone())
                                .or_default();
                            ui.text_edit_singleline(value);
                        });
                    }
                }
                // M21: Sign — a visible signature only, never a
                // cryptographic digital signature. Type / Draw /
                // Upload, plus Name/Initials/Date/Text fields placed
                // on the pages.
                "T-EDT-07" => {
                    option_group_heading(ui, rtl, &tool_name, category_color(tool.category));
                    aligned_label(ui, rtl, at.sign_note);
                    ui.add_space(4.0);
                    aligned_label(ui, rtl, at.sign_kind_label);
                    ui.radio_value(&mut self.sign_kind, SignKindUi::Type, at.sign_type);
                    ui.radio_value(&mut self.sign_kind, SignKindUi::Draw, at.sign_draw);
                    ui.radio_value(&mut self.sign_kind, SignKindUi::Upload, at.sign_upload);
                    match self.sign_kind {
                        SignKindUi::Type => {
                            aligned_label(ui, rtl, at.sign_name_label);
                            ui.text_edit_singleline(&mut self.sign_name);
                            aligned_label(ui, rtl, at.sign_font_label);
                            egui::ComboBox::from_id_salt("sign_font")
                                .selected_text(self.sign_font.pdf_name())
                                .show_ui(ui, |ui| {
                                    for font in [
                                        pdf_core::SignatureFont::Script,
                                        pdf_core::SignatureFont::Cursive,
                                        pdf_core::SignatureFont::Print,
                                    ] {
                                        ui.selectable_value(
                                            &mut self.sign_font,
                                            font,
                                            font.pdf_name(),
                                        );
                                    }
                                });
                        }
                        SignKindUi::Draw => {
                            let ink = pdf_core::parse_hex_color_m21(&self.sign_color)
                                .map(|(r, g, b)| {
                                    egui::Color32::from_rgb(
                                        (r * 255.0) as u8,
                                        (g * 255.0) as u8,
                                        (b * 255.0) as u8,
                                    )
                                })
                                .unwrap_or(egui::Color32::BLACK);
                            draw_pad_widget(ui, &mut self.draw_pad, ink);
                            if ui.button(at.sign_clear_pad).clicked() {
                                self.draw_pad.clear();
                            }
                        }
                        SignKindUi::Upload => {
                            match &self.sign_image_path {
                                Some(path) => {
                                    ui.label(
                                        path.file_name()
                                            .map(|n| n.to_string_lossy().to_string())
                                            .unwrap_or_else(|| path.display().to_string()),
                                    );
                                }
                                None => {
                                    aligned_label(ui, rtl, at.watermark_no_image);
                                }
                            }
                            if ui.button(at.watermark_choose_image).clicked() {
                                self.open_sign_image_picker();
                            }
                        }
                    }
                    aligned_label(ui, rtl, at.sign_color_label);
                    ui.horizontal_wrapped(|ui| {
                        ui.text_edit_singleline(&mut self.sign_color);
                        for hex in ["#000000", "#0000FF", "#C00000"] {
                            if ui.button(hex).clicked() {
                                self.sign_color = hex.to_string();
                            }
                        }
                    });
                    aligned_label(ui, rtl, at.pos_page);
                    ui.text_edit_singleline(&mut self.sign_page_text);
                    aligned_label(ui, rtl, at.pos_x);
                    ui.text_edit_singleline(&mut self.sign_x_text);
                    aligned_label(ui, rtl, at.pos_y);
                    ui.text_edit_singleline(&mut self.sign_y_text);
                    aligned_label(ui, rtl, at.pos_w);
                    ui.text_edit_singleline(&mut self.sign_width_text);
                    // M22: drag the signature on the page preview.
                    // The preview is the thumbnail of the chosen
                    // page; dragging the outlined box moves the
                    // signature and writes the X/Y fields back (mm,
                    // top-left origin, clamped inside the page).
                    ui.add_space(8.0);
                    aligned_label(ui, rtl, at.sign_drag_heading);
                    aligned_label(ui, rtl, at.sign_drag_note);
                    if let Some(first) = self.files_for("T-EDT-07").first().cloned() {
                        let page: u32 =
                            self.sign_page_text.trim().parse().unwrap_or(1).max(1);
                        if let Some(tex) =
                            self.page_thumbs.get(&(first.path.clone(), page - 1))
                        {
                            let size = tex.size_vec2();
                            let width = 300.0f32;
                            let height = size.y * (width / size.x);
                            let (rect, resp) = ui.allocate_exact_size(
                                egui::vec2(width, height),
                                egui::Sense::drag(),
                            );
                            self.measure.sign_drag_preview_rect = Some(rect);
                            ui.painter().image(
                                tex.id(),
                                rect,
                                egui::Rect::from_min_max(
                                    egui::pos2(0.0, 0.0),
                                    egui::pos2(1.0, 1.0),
                                ),
                                egui::Color32::WHITE,
                            );
                            let (w_pt, h_pt) =
                                pdf_core::page_size_pt(&first.path, page)
                                    .unwrap_or((612.0, 792.0));
                            let page_w_mm = w_pt / pdf_core::MM_TO_PT;
                            let page_h_mm = h_pt / pdf_core::MM_TO_PT;
                            let x_mm: f32 =
                                self.sign_x_text.trim().parse().unwrap_or(20.0);
                            let y_mm: f32 =
                                self.sign_y_text.trim().parse().unwrap_or(20.0);
                            let width_mm: f32 = self
                                .sign_width_text
                                .trim()
                                .parse::<f32>()
                                .unwrap_or(60.0)
                                .max(1.0);
                            let height_mm = width_mm / 4.0;
                            let px_per_mm = width / page_w_mm;
                            let sig_rect = egui::Rect::from_min_size(
                                rect.min
                                    + egui::vec2(x_mm * px_per_mm, y_mm * px_per_mm),
                                egui::vec2(
                                    width_mm * px_per_mm,
                                    height_mm * px_per_mm,
                                ),
                            );
                            ui.painter().rect_stroke(
                                sig_rect,
                                0.0,
                                egui::Stroke::new(2.0, self.palette().accent_text),
                                egui::StrokeKind::Middle,
                            );
                            if resp.dragged() {
                                let delta = resp.drag_delta();
                                let (nx, ny, _, _) = pdf_core::clamp_signature_rect(
                                    page_w_mm,
                                    page_h_mm,
                                    x_mm + delta.x / px_per_mm,
                                    y_mm + delta.y / px_per_mm,
                                    width_mm,
                                    height_mm,
                                );
                                self.sign_x_text = format!("{nx:.1}");
                                self.sign_y_text = format!("{ny:.1}");
                            }
                        }
                    }
                    ui.add_space(8.0);
                    aligned_label(ui, rtl, at.sign_fields_heading);
                    egui::ComboBox::from_id_salt("sign_field_kind")
                        .selected_text(sign_field_kind_label(self.sign_field_kind, at))
                        .show_ui(ui, |ui| {
                            for kind in [
                                pdf_core::SignFieldKind::Name,
                                pdf_core::SignFieldKind::Initials,
                                pdf_core::SignFieldKind::Date,
                                pdf_core::SignFieldKind::Text,
                            ] {
                                ui.selectable_value(
                                    &mut self.sign_field_kind,
                                    kind,
                                    sign_field_kind_label(kind, at),
                                );
                            }
                        });
                    aligned_label(ui, rtl, at.pos_page);
                    ui.text_edit_singleline(&mut self.sign_field_page_text);
                    aligned_label(ui, rtl, at.pos_x);
                    ui.text_edit_singleline(&mut self.sign_field_x_text);
                    aligned_label(ui, rtl, at.pos_y);
                    ui.text_edit_singleline(&mut self.sign_field_y_text);
                    aligned_label(ui, rtl, at.pos_w);
                    ui.text_edit_singleline(&mut self.sign_field_w_text);
                    aligned_label(ui, rtl, at.edit_text_label);
                    ui.text_edit_singleline(&mut self.sign_field_text);
                    if ui.button(at.sign_add_field).clicked() {
                        let page: u32 = self
                            .sign_field_page_text
                            .trim()
                            .parse()
                            .unwrap_or(1)
                            .max(1);
                        let x_mm: f32 = self
                            .sign_field_x_text
                            .trim()
                            .parse::<f32>()
                            .unwrap_or(20.0);
                        let y_mm: f32 = self
                            .sign_field_y_text
                            .trim()
                            .parse::<f32>()
                            .unwrap_or(40.0);
                        let width_mm: f32 = self
                            .sign_field_w_text
                            .trim()
                            .parse::<f32>()
                            .unwrap_or(60.0)
                            .max(1.0);
                        self.sign_fields.push(pdf_core::SignField {
                            kind: self.sign_field_kind,
                            page,
                            x_mm,
                            y_mm,
                            width_mm,
                            text: self.sign_field_text.clone(),
                        });
                    }
                    let mut remove_field: Option<usize> = None;
                    for (i, field) in self.sign_fields.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(format!(
                                "{} · p. {}",
                                sign_field_kind_label(field.kind, at),
                                field.page
                            ));
                            if ui.button("x").clicked() {
                                remove_field = Some(i);
                            }
                        });
                    }
                    if let Some(i) = remove_field {
                        self.sign_fields.remove(i);
                    }
                }
                _ => {
                    aligned_label(ui, rtl, t.no_options);
                }
            }
            ui.add_space(8.0);
            option_group_heading(ui, rtl, at.output_heading, self.palette().accent_text);
            aligned_label(ui, rtl, t.output_name_label);
            // Typing here marks the name as user-edited: the automatic
            // pre-fill must never overwrite it afterwards (§5.3).
            if ui.text_edit_singleline(&mut self.output_name).changed() {
                self.output_name_edited = true;
            }
            // Output folder (§5.3): the current folder, with a button
            // to choose another. Changing it only affects the next Run.
            // (The localised `output_folder_label` claims the folder
            // is the input's folder, which stops being true once the
            // user picks another — so this heading is the plain
            // "Output folder:" label from the M11f table, not that
            // sentence.)
            aligned_label(ui, rtl, at.output_folder_heading);
            ui.label(self.effective_output_dir(tool_id).display().to_string());
            {
                let align = if rtl {
                    egui::Align::Max
                } else {
                    egui::Align::Min
                };
                ui.with_layout(egui::Layout::top_down(align), |ui| {
                    if ui.button(at.choose_folder).clicked() {
                        self.open_folder_picker();
                    }
                });
            }
            ui.add_space(8.0);
            if !self.thumb_status.is_empty() {
                ui.separator();
                ui.label(&self.thumb_status);
            }
        });
        // M14: divider on the panel's inner edge — LTR the panel is
        // on the right so its inner edge is its left edge (x=480);
        // RTL it is on the left so the inner edge is its right edge.
        paint_band_divider(
            ui.painter(),
            panel_resp.response.rect,
            if rtl { BandEdge::Right } else { BandEdge::Left },
            self.palette().band_border,
        );
        self.measure.options_panel_rect = Some(panel_resp.response.rect);
        self.measure.options_panel_side = Some(panel_side);

        // Primary action bar, sticky (§5.4). LTR: Run bottom-right
        // (§5.4). RTL: Run bottom-LEFT (ui-spec §8.3) and Cancel
        // bottom-right. The two orders are built explicitly — egui
        // does not mirror a row automatically.
        let files_count = self.files_for(tool_id).len();
        let min = tool.min_files;
        let options_reason = self.options_ready(tool_id);
        let ready = files_count >= min && self.job.is_none() && options_reason.is_none();
        let reason = if self.job.is_some() {
            i18n::working_text(lang, (self.job_progress().unwrap_or(0.0) * 100.0) as u32)
        } else if files_count < min {
            i18n::run_disabled_reason(lang, min - files_count, &tool_name, min)
        } else if let Some(reason) = &options_reason {
            reason.clone()
        } else {
            String::new()
        };
        // M14: band fill #232323 + 1 px #333333 divider on the top
        // edge (y=434).
        let action_resp = egui::Panel::bottom("action_bar")
            .frame(egui::Frame::side_top_panel(ui.style()).fill(self.palette().band))
            .show(ui, |ui| {
            if rtl {
                ui.horizontal(|ui| {
                    // Disabled until the minimum input is met, with the
                    // reason stated beside it (§5.4). A second press while
                    // running cannot start a second job: the button is
                    // disabled and `start_run` refuses when a job exists.
                    //
                    // M11d: accent fill, white bold label, at least
                    // 190×40 px (mockup action bar).
                    let run_btn = ui.add_enabled(
                        ready,
                        egui::Button::new(
                            // Mockup `.run`: 15 px, weight 800.
                            egui::RichText::new(run_label)
                                .strong()
                                .size(15.0)
                                .color(egui::Color32::WHITE),
                        )
                        .fill(ACCENT)
                        .min_size(egui::vec2(190.0, 40.0)),
                    );
                    if run_btn.clicked() {
                        self.start_run();
                    }
                    self.measure.run_button_rect = Some(run_btn.rect);
                    if self.job.is_some() {
                        ui.add(
                            egui::ProgressBar::new(self.job_progress().unwrap_or(0.0))
                                .show_percentage()
                                .animate(true),
                        );
                    }
                    ui.label(&reason);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // Mockup `.cancel`: 40 px tall like Run.
                        if ui
                            .add(egui::Button::new(t.cancel).min_size(egui::vec2(0.0, 40.0)))
                            .clicked()
                        {
                            self.cancel_action();
                        }
                    });
                });
            } else {
                ui.horizontal(|ui| {
                    // Mockup `.cancel`: 40 px tall like Run.
                    if ui
                        .add(egui::Button::new(t.cancel).min_size(egui::vec2(0.0, 40.0)))
                        .clicked()
                    {
                        self.cancel_action();
                    }
                    if self.job.is_some() {
                        ui.add(
                            egui::ProgressBar::new(self.job_progress().unwrap_or(0.0))
                                .show_percentage()
                                .animate(true),
                        );
                    }
                    ui.label(&reason);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // Disabled until the minimum input is met, with the
                        // reason stated beside it (§5.4). A second press while
                        // running cannot start a second job: the button is
                        // disabled and `start_run` refuses when a job exists.
                        //
                        // M11d: accent fill, white bold label, at least
                        // 190×40 px (mockup action bar).
                        let run_btn = ui.add_enabled(
                            ready,
                            egui::Button::new(
                                // Mockup `.run`: 15 px, weight 800.
                                egui::RichText::new(run_label)
                                    .strong()
                                    .size(15.0)
                                    .color(egui::Color32::WHITE),
                            )
                            .fill(ACCENT)
                            .min_size(egui::vec2(190.0, 40.0)),
                        );
                        if run_btn.clicked() {
                            self.start_run();
                        }
                        self.measure.run_button_rect = Some(run_btn.rect);
                    });
                });
            }
        });
        paint_band_divider(
            ui.painter(),
            action_resp.response.rect,
            BandEdge::Top,
            self.palette().band_border,
        );

        // M12 (mockup `.toolmain` padding 12 px 14 px): same side/top
        // margins as the Home central panel.
        egui::CentralPanel::default()
            .frame(
                egui::Frame::central_panel(ui.style()).inner_margin(egui::Margin {
                    left: 14,
                    right: 14,
                    top: 12,
                    bottom: 8,
                }),
            )
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    self.tool_central(ui, tool_id);
                });
            });
    }

    /// M17 page editor for T-ORG-03/04: the working page list as a
    /// thumbnail grid with per-page Rotate / Duplicate / Delete and
    /// ^/v move buttons, drag-and-drop reorder, and an Insert-blank /
    /// Undo / Reset toolbar. The plain view-only grid below is used
    /// by every other tool.
    ///
    /// The drag source is the thumbnail image only: the page-number
    /// button and the action buttons sit outside it, so they stay
    /// clickable (a drag sense never reports clicks, and its
    /// interact rect would cover anything inside it). A drag also
    /// selects the dragged page, so Insert-blank lands after it.
    fn show_organize_editor(&mut self, ui: &mut egui::Ui, tool_id: &'static str) {
        let lang = self.language();
        let at = i18n::app_strings(lang);
        let rtl = self.is_rtl();
        self.sync_organize_editor(tool_id);
        ui.add_space(8.0);
        section_heading(ui, rtl, at.organize_editor_heading);
        aligned_label(ui, rtl, at.organize_editor_expl);
        let mut insert_blank = false;
        let mut undo = false;
        let mut reset = false;
        ui.horizontal(|ui| {
            if ui.button(at.organize_insert_blank).clicked() {
                insert_blank = true;
            }
            if ui
                .add_enabled(
                    !self.organize_undo.is_empty(),
                    egui::Button::new(at.organize_undo),
                )
                .clicked()
            {
                undo = true;
            }
            if ui.button(at.organize_reset).clicked() {
                reset = true;
            }
        });
        if insert_blank {
            self.organize_insert_blank_after(self.organize_selected);
        }
        if undo {
            self.organize_undo();
        }
        if reset {
            self.organize_reset(tool_id);
        }
        if self.organize_entries.is_empty() {
            aligned_label(ui, rtl, at.organize_all_deleted);
            return;
        }
        let total = self.organize_entries.len();
        let gap = 6.0;
        let cols = ((ui.available_width() + gap) / (THUMB_DISPLAY_WIDTH + gap))
            .floor()
            .max(1.0) as usize;
        // Borrow the thumbnail cache + entries immutably for the grid
        // body; actions are collected and applied after the grid.
        let thumbs = &self.page_thumbs;
        let entries = &self.organize_entries;
        let selected = self.organize_selected;
        let palette = *self.palette();
        let mut actions: Vec<OrgAction> = Vec::new();
        let mut drops: Vec<(usize, usize)> = Vec::new();
        egui::Grid::new(format!("org_editor_{tool_id}"))
            .num_columns(cols)
            .spacing([gap, 8.0])
            .show(ui, |ui| {
                for (i, entry) in entries.iter().enumerate() {
                    let frame = if selected == Some(i) {
                        egui::Frame::new()
                            .fill(palette.panel)
                            .stroke(egui::Stroke::new(2.0, ACCENT))
                            .corner_radius(8.0)
                            .inner_margin(egui::Margin::same(4))
                    } else {
                        egui::Frame::new()
                            .fill(palette.panel)
                            .stroke(egui::Stroke::new(1.0, palette.border))
                            .corner_radius(8.0)
                            .inner_margin(egui::Margin::same(4))
                    };
                    let (_, dropped) = ui.dnd_drop_zone(frame, |ui| {
                        ui.vertical(|ui| {
                            let drag = ui.dnd_drag_source(
                                egui::Id::unique(("org-drag", tool_id, i)),
                                i,
                                |ui| {
                                    ui.vertical(|ui| match entry {
                                        OrganizeEditorEntry::Page { path, page, .. } => {
                                            if let Some(tex) = thumbs.get(&(path.clone(), page - 1))
                                            {
                                                let size = tex.size_vec2();
                                                let width = THUMB_DISPLAY_WIDTH;
                                                let height = size.y * (width / size.x);
                                                ui.image((tex.id(), egui::vec2(width, height)));
                                            } else {
                                                // Still rendering:
                                                // hold the cell's
                                                // place so the grid
                                                // does not shift.
                                                let _ = ui.allocate_exact_size(
                                                    egui::vec2(THUMB_DISPLAY_WIDTH, 170.0),
                                                    egui::Sense::hover(),
                                                );
                                            }
                                        }
                                        OrganizeEditorEntry::Blank { .. } => {
                                            let (rect, _) = ui.allocate_exact_size(
                                                egui::vec2(THUMB_DISPLAY_WIDTH, 170.0),
                                                egui::Sense::hover(),
                                            );
                                            ui.painter().rect_stroke(
                                                rect,
                                                3.0,
                                                egui::Stroke::new(1.0, palette.border),
                                                egui::StrokeKind::Middle,
                                            );
                                        }
                                    })
                                },
                            );
                            if drag.response.drag_started() {
                                actions.push(OrgAction::Select(i));
                            }
                            // The page-number button selects the
                            // entry (for Insert-blank); rotations
                            // accumulate in the label.
                            let label = match entry {
                                OrganizeEditorEntry::Page { page, turns, .. } => {
                                    let mut label = i18n::page_thumb_label(lang, *page);
                                    if *turns != 0 {
                                        label.push_str(&format!(" ({}°)", turns * 90));
                                    }
                                    label
                                }
                                OrganizeEditorEntry::Blank { .. } => {
                                    at.organize_blank_label.to_string()
                                }
                            };
                            if ui.button(label).clicked() {
                                actions.push(OrgAction::Select(i));
                            }
                            ui.horizontal(|ui| {
                                if matches!(entry, OrganizeEditorEntry::Page { .. }) {
                                    if ui.button(at.organize_rotate).clicked() {
                                        actions.push(OrgAction::Rotate(i));
                                    }
                                    if ui.button(at.organize_duplicate).clicked() {
                                        actions.push(OrgAction::Duplicate(i));
                                    }
                                }
                                if ui.button(at.organize_delete).clicked() {
                                    actions.push(OrgAction::Delete(i));
                                }
                                if ui.add_enabled(i > 0, egui::Button::new("^")).clicked() {
                                    actions.push(OrgAction::MoveUp(i));
                                }
                                if ui
                                    .add_enabled(i + 1 < total, egui::Button::new("v"))
                                    .clicked()
                                {
                                    actions.push(OrgAction::MoveDown(i));
                                }
                            });
                        })
                    });
                    if let Some(src) = dropped {
                        drops.push((*src, i));
                    }
                    if (i + 1) % cols == 0 {
                        ui.end_row();
                    }
                }
            });
        for (from, to) in drops {
            self.organize_move_entry(from, to);
        }
        for action in actions {
            match action {
                OrgAction::Select(i) => {
                    self.organize_selected = Some(i);
                }
                OrgAction::Rotate(i) => self.organize_rotate_entry(i),
                OrgAction::Duplicate(i) => self.organize_duplicate_entry(i),
                OrgAction::Delete(i) => self.organize_delete_entry(i),
                OrgAction::MoveUp(i) => {
                    if i > 0 {
                        self.organize_move_entry(i, i - 1);
                    }
                }
                OrgAction::MoveDown(i) => {
                    if i + 1 < self.organize_entries.len() {
                        self.organize_move_entry(i, i + 1);
                    }
                }
            }
        }
        if !self.thumb_status.is_empty() {
            ui.label(&self.thumb_status);
        }
    }

    /// Tool page central content (extracted so the RTL context wrapper
    /// in [`Self::show_tool_page`] can own the layout direction).
    fn tool_central(&mut self, ui: &mut egui::Ui, tool_id: &'static str) {
        let tool = tool_by_id(tool_id).expect("open tool must exist");
        let t = self.t();
        let rtl = self.is_rtl();
        let lang = self.language();
        let at = i18n::app_strings(lang);
        let (tool_name, tool_one_line) = i18n::tool_display(lang, tool_id)
            .map(|(n, o)| (n.to_string(), o.to_string()))
            .unwrap_or_else(|| (tool.name.to_string(), tool.one_line.to_string()));
        // Header (§5.1): back link, name, one line, star, hint.
        // In RTL the row flips (see `rtl_row`), so the back
        // link (with its mirrored ">" arrow, ui-spec §8.3)
        // sits on the right.
        let starred = self.is_favourite(tool_id);
        let mut go_home = false;
        let mut toggle_fav = false;
        self.rtl_row(ui, |ui| {
            if ui.button(t.back_home).clicked() {
                go_home = true;
            }
            if ui
                .button(if starred {
                    t.favourite_starred
                } else {
                    t.favourite
                })
                .clicked()
            {
                toggle_fav = true;
            }
            ui.label(t.search_hint_short);
        });
        if go_home {
            self.go_home();
        }
        if toggle_fav {
            self.toggle_favourite(tool_id);
        }
        section_heading_size(ui, rtl, &tool_name, 19.0);
        aligned_label(ui, rtl, &tool_one_line);
        ui.separator();

        // Step 1 — Add files (§5.2). Mockup `.drop2`: an 84 px
        // box with a 2 px dashed GREY (#3d3d3d) border, the label
        // and the default Browse button in one centred row.
        // Reserved with `allocate_exact_size` (see the Home drop
        // zone note: `allocate_ui_with_layout`'s response rect
        // follows the content, not the requested size).
        section_heading(ui, rtl, t.step1_heading);
        let (zone_rect, zone_resp) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 84.0), egui::Sense::click());
        paint_dashed_rounded_rect(
            ui.painter(),
            zone_rect,
            9.0,
            egui::Stroke::new(2.0, self.palette().drop2_border),
        );
        let mut zone_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(zone_rect)
                .layout(egui::Layout::top_down(egui::Align::Center)),
        );
        let browse_clicked = zone_ui
            .centered_and_justified(|ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(t.tool_drop_label)
                            .color(self.palette().card_desc),
                    );
                    ui.button(t.browse_files).clicked()
                })
                .inner
            })
            .inner;
        if zone_resp.clicked() || browse_clicked {
            self.open_picker(tool_id);
        }

        let files = self.files_for(tool_id).to_vec();
        aligned_label(
            ui,
            rtl,
            &i18n::files_status(lang, files.len(), tool.min_files),
        );
        let order_matters = matches!(tool_id, "T-ORG-01" | "T-C2P-04" | "T-C2P-11" | "T-C2P-35" | "T-VEW-02"); // Merge is the defining case (§5.2); Images to PDF since M18 (reorder the pages); Scan since M21 (reorder the pages); Compare since M21 (first file is the old version, second the new one).
        let mut move_up: Option<usize> = None;
        let mut move_down: Option<usize> = None;
        let mut remove: Option<usize> = None;
        for (i, file) in files.iter().enumerate() {
            // M11d: file rows are 40 px frames on the panel colour:
            // a white "PDF" badge, name + size/pages, and (for
            // Merge) reorder + remove controls. The row flips in
            // RTL. The controls stay ASCII (^/v/x): ↑/↓/✕ are tofu
            // in the bundled font (see the M11d note at the top).
            // Mockup `.file`: #262626 fill, 1 px #333 border —
            // the approved PANEL/BORDER (an earlier M12 draft
            // used an invented lighter frame — reverted).
            let row_layout = if rtl {
                egui::Layout::right_to_left(egui::Align::Center)
            } else {
                egui::Layout::left_to_right(egui::Align::Center)
            };
            egui::Frame::new()
                .fill(self.palette().panel)
                .stroke(egui::Stroke::new(1.0, self.palette().border))
                .corner_radius(8.0)
                .inner_margin(egui::Margin::symmetric(10, 0))
                .show(ui, |ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(ui.available_width(), 40.0),
                        row_layout,
                        |ui| {
                            // "PDF" badge: white box, red letters.
                            // M16: a 1 px palette-border outline, so
                            // the white box stays visible on a white
                            // row in the light theme (the row fill is
                            // #FFFFFF there, the badge #FFFFFF too).
                            let (badge, _) = ui
                                .allocate_exact_size(egui::vec2(26.0, 32.0), egui::Sense::hover());
                            ui.painter().rect_filled(badge, 3.0, egui::Color32::WHITE);
                            ui.painter().rect_stroke(
                                badge,
                                3.0,
                                egui::Stroke::new(1.0, self.palette().border),
                                egui::StrokeKind::Middle,
                            );
                            ui.painter().text(
                                badge.center(),
                                egui::Align2::CENTER_CENTER,
                                "PDF",
                                egui::FontId::proportional(8.0),
                                egui::Color32::from_rgb(0xC0, 0x39, 0x2B),
                            );
                            // In RTL the row flips (see `rtl_row`):
                            // the file name sits rightmost, the
                            // remove/reorder controls to its left.
                            // The row text itself is one mixed
                            // string — see the bidi note in
                            // docs/spike-c-egui-rtl.md: egui lays the
                            // runs out in logical order, it does not
                            // reorder them.
                            ui.label(i18n::file_row(
                                lang,
                                i + 1,
                                &file.name,
                                &format_size(file.size_bytes),
                                file.pages,
                            ));
                            if order_matters {
                                if ui.add_enabled(i > 0, egui::Button::new("^")).clicked() {
                                    move_up = Some(i);
                                }
                                if ui
                                    .add_enabled(i + 1 < files.len(), egui::Button::new("v"))
                                    .clicked()
                                {
                                    move_down = Some(i);
                                }
                            }
                            if ui.button("x").clicked() {
                                remove = Some(i);
                            }
                        },
                    );
                });
        }
        if let Some(i) = move_up {
            if let Some(list) = self.tool_files.get_mut(tool_id) {
                list.swap(i, i - 1);
            }
        }
        if let Some(i) = move_down {
            if let Some(list) = self.tool_files.get_mut(tool_id) {
                list.swap(i, i + 1);
            }
        }
        if let Some(i) = remove {
            self.remove_file(tool_id, i);
        }
        if move_up.is_some() || move_down.is_some() {
            // Reordering can change the first file, so the
            // output name follows it (§5.3).
            self.refresh_output_name(tool_id);
        }
        {
            let align = if rtl {
                egui::Align::Max
            } else {
                egui::Align::Min
            };
            ui.with_layout(egui::Layout::top_down(align), |ui| {
                if ui.button(t.add_more_files).clicked() {
                    self.open_picker(tool_id);
                }
            });
        }

        // Page thumbnails (M15, boss point 1): EVERY page of every
        // PDF on this page, iLovePDF-style — a grid of small previews
        // with the page number under each, grouped under the file
        // name. Previews arrive progressively from the worker threads
        // (see `request_metadata`); a page whose render is still in
        // flight simply has no cell yet. The old single "first page"
        // preview is gone: the boss asked for all pages.
        //
        // M17: Multi Tool / Duplicate & Organize show the editable
        // grid instead (reorder / delete / duplicate / rotate /
        // insert blank); every other tool keeps this view-only grid.
        //
        // M16 (boss decision 8/12 20:09 — thumbnails were 72 px in
        // ONE row): the cells are 132 px now
        // ([`THUMB_DISPLAY_WIDTH`]) and the grid wraps to as many
        // rows as the file needs. Wrapping is a real `Grid` with a
        // column count computed from the available width — NOT
        // `horizontal_wrapped`: a `ui.vertical` cell goes through
        // `scope_dyn`, which advances the cursor past the cell
        // WITHOUT the wrap check (`next_space` is never called for
        // a scope), so a wrapped row never wrapped, however wide
        // its cells got (measured 8/12: 4 cells at 132 px sat in
        // one row to x=566, past the 480 px central edge).
        let pdf_files: Vec<&InputFile> = files
            .iter()
            .filter(|f| f.path.extension().is_some_and(|e| e == "pdf"))
            .collect();
        if matches!(tool_id, "T-ORG-03" | "T-ORG-04") {
            self.show_organize_editor(ui, tool_id);
        } else if !pdf_files.is_empty() {
            ui.add_space(8.0);
            section_heading(ui, rtl, at.pages_heading);
            for (file_idx, file) in pdf_files.iter().enumerate() {
                aligned_label(ui, rtl, &file.name);
                let total = self.thumb_pages.get(&file.path).copied().unwrap_or(0);
                let gap = 6.0;
                let cols = ((ui.available_width() + gap) / (THUMB_DISPLAY_WIDTH + gap))
                    .floor()
                    .max(1.0) as usize;
                // The grid id is per ENTRY (index), not per file name:
                // the same file can be added twice (a merge needs 2
                // files, and the kittest_m7 retry re-adds the good
                // file), and two grids with the same id make egui
                // paint its "🔥 Id clash" debug text — which panics
                // in tests whose font lacks the emoji glyph.
                egui::Grid::new(format!("page_thumbs_{file_idx}_{}", file.name))
                    .num_columns(cols)
                    .spacing([gap, 8.0])
                    .show(ui, |ui| {
                        for page in 0..total {
                            if let Some(tex) = self.page_thumbs.get(&(file.path.clone(), page)) {
                                let size = tex.size_vec2();
                                let width = THUMB_DISPLAY_WIDTH;
                                let height = size.y * (width / size.x);
                                ui.vertical(|ui| {
                                    ui.image((tex.id(), egui::vec2(width, height)));
                                    ui.label(i18n::page_thumb_label(lang, page + 1));
                                });
                            }
                            if (page + 1) as usize % cols == 0 {
                                ui.end_row();
                            }
                        }
                    });
            }
            if !self.thumb_status.is_empty() {
                ui.label(&self.thumb_status);
            }
        }

        if !self.notice.is_empty() {
            ui.separator();
            ui.label(&self.notice);
        }

        // Failure area (§5.4): the error in plain words, with
        // a retry action. The button is enabled again, and the
        // files and options are kept — a failed Run never
        // clears the page.
        if let Some(err) = self.last_error.clone() {
            ui.separator();
            aligned_label(ui, rtl, &err);
            let mut retry = false;
            {
                let align = if rtl {
                    egui::Align::Max
                } else {
                    egui::Align::Min
                };
                ui.with_layout(egui::Layout::top_down(align), |ui| {
                    if ui.button(at.try_again).clicked() {
                        retry = true;
                    }
                });
            }
            if retry {
                self.start_run();
            }
        }

        // Result panel (§5.5): in place, same page.
        if let Some(result) = self.results.get(tool_id).cloned() {
            ui.separator();
            // M11d: the result panel is a green-bordered frame on a
            // faint green fill (mockup). The check mark is painted:
            // ✓ (U+2713) is tofu in the bundled font.
            egui::Frame::new()
                .fill(egui::Color32::from_rgba_unmultiplied(0x22, 0xC5, 0x5E, 25))
                .stroke(egui::Stroke::new(1.0, self.palette().success_border))
                .corner_radius(9.0)
                .inner_margin(egui::Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    // Heading with a painted check in front of it
                    // (right-aligned in RTL, like `section_heading`).
                    let heading = egui::RichText::new(t.result_heading)
                        .strong()
                        .color(self.palette().success_text);
                    if rtl {
                        ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
                            ui.horizontal(|ui| {
                                ui.heading(heading);
                                let (check_rect, _) = ui.allocate_exact_size(
                                    egui::vec2(18.0, 18.0),
                                    egui::Sense::hover(),
                                );
                                paint_check(ui.painter(), check_rect, SUCCESS);
                            });
                        });
                    } else {
                        ui.horizontal(|ui| {
                            let (check_rect, _) = ui
                                .allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                            paint_check(ui.painter(), check_rect, SUCCESS);
                            ui.heading(heading);
                        });
                    }
                    // M11f: the result line is one localised
                    // sentence (name — size — pages).
                    let result_line = i18n::result_line(
                        lang,
                        &result.output_name,
                        &format_size(result.output_size),
                        result.pages,
                    );
                    aligned_label(ui, rtl, &result_line);
                    // M11c B: the per-page Auto-Rotate table (C5b). Only
                    // Auto-Rotate runs carry rows; every other tool has
                    // None, so the table never appears there. Confidence
                    // shows "—" when there is none (U-20 still open — no
                    // number is invented for text-vote / failed pages or
                    // OSD refusals); weak and majority pages show their
                    // best (still low) confidence, and the method column
                    // marks osd-retry / osd-majority pages (boss order
                    // 2026-12-17 14:50).
                    //
                    // M11e: a batch run renders ONE merged table with a
                    // File column (Page | File | Final angle |
                    // Confidence | Method) — one row per page of every
                    // file, grouped under a per-file header row. The
                    // header (marker + file name) is clickable and
                    // collapses that file's rows, so the batch stays
                    // scannable while each file's detail stays one
                    // click away. A single-file run keeps the old
                    // 4-column table exactly as before.
                    let merged = result
                        .rotation_by_file
                        .as_ref()
                        .filter(|groups| groups.len() > 1);
                    if let Some(groups) = merged {
                        ui.add_space(8.0);
                        aligned_label(ui, rtl, at.rotation_results_heading);
                        let mut toggle: Option<String> = None;
                        egui::Grid::new("rotation_results_merged")
                            .num_columns(5)
                            .striped(true)
                            .show(ui, |ui| {
                                ui.label(at.col_page);
                                ui.label(at.col_file);
                                ui.label(at.col_final_angle);
                                ui.label(at.col_confidence);
                                ui.label(at.col_method);
                                ui.end_row();
                                for (file_name, rows) in groups {
                                    let collapsed = self
                                        .rotation_collapsed_files
                                        .contains(file_name);
                                    // ASCII markers only: the geometric
                                    // glyphs are tofu in the bundled
                                    // font (M11d font note).
                                    let marker = if collapsed { ">" } else { "v" };
                                    if ui.button(marker).clicked() {
                                        toggle = Some(file_name.clone());
                                    }
                                    let header = if collapsed {
                                        i18n::pages_hidden(lang, file_name, rows.len())
                                    } else {
                                        file_name.clone()
                                    };
                                    if ui.button(header).clicked() {
                                        toggle = Some(file_name.clone());
                                    }
                                    ui.label("");
                                    ui.label("");
                                    ui.label("");
                                    ui.end_row();
                                    if collapsed {
                                        continue;
                                    }
                                    for row in rows {
                                        ui.label(row.page.to_string());
                                        ui.label(file_name.clone());
                                        ui.label(format!("{}°", row.rotation));
                                        ui.label(match row.confidence {
                                            Some(c) => format!("{c:.2}"),
                                            None => "—".to_string(),
                                        });
                                        ui.label(rotation_method_label(lang, row.method));
                                        ui.end_row();
                                    }
                                }
                            });
                        if let Some(name) = toggle {
                            if !self.rotation_collapsed_files.remove(&name) {
                                self.rotation_collapsed_files.insert(name);
                            }
                        }
                    } else if let Some(rows) = &result.rotation_results {
                        ui.add_space(8.0);
                        aligned_label(ui, rtl, at.rotation_results_heading);
                        egui::Grid::new("rotation_results")
                            .num_columns(4)
                            .striped(true)
                            .show(ui, |ui| {
                                ui.label(at.col_page);
                                ui.label(at.col_final_angle);
                                ui.label(at.col_confidence);
                                ui.label(at.col_method);
                                ui.end_row();
                                for row in rows {
                                    ui.label(row.page.to_string());
                                    ui.label(format!("{}°", row.rotation));
                                    ui.label(match row.confidence {
                                        Some(c) => format!("{c:.2}"),
                                        None => "—".to_string(),
                                    });
                                    ui.label(rotation_method_label(lang, row.method));
                                    ui.end_row();
                                }
                            });
                    }
                    // M11-note: per-file result notes. The strings
                    // are already localised by the job (M11f), so
                    // the panel displays them as-is. A single-file
                    // run shows its note on its own; a batch run
                    // prefixes each note with its file name, so no
                    // file's note is lost — the same rule as the
                    // merged table (M11e). No note, no extra space.
                    if let Some(notes) = &result.notes_by_file {
                        ui.add_space(8.0);
                        for (file_name, note) in notes {
                            let text = if notes.len() > 1 {
                                format!("{file_name}: {note}")
                            } else {
                                note.clone()
                            };
                            aligned_label(ui, rtl, &text);
                        }
                    }
                    // The three result actions are real in M7. Open
                    // hands the file to the OS default app (the
                    // in-app viewer is not built yet — PROVISIONAL).
                    // Every action tolerates failure with a plain
                    // notice, never a panic or a crash.
                    let mut result_action: Option<u8> = None;
                    self.rtl_row(ui, |ui| {
                        if ui.button(t.open).clicked() {
                            result_action = Some(0);
                        }
                        if ui.button(t.show_in_folder).clicked() {
                            result_action = Some(1);
                        }
                        if ui.button(t.save_as).clicked() {
                            result_action = Some(2);
                        }
                    });
                    match result_action {
                        Some(0) => {
                            if dialogs::open_with_default(&result.path).is_err() {
                                self.notice = at.could_not_open_file.to_string();
                            }
                        }
                        Some(1) => {
                            if dialogs::show_in_folder(&result.path).is_err() {
                                self.notice = at.could_not_open_folder.to_string();
                            }
                        }
                        Some(2) => {
                            self.start_save_as(&result);
                        }
                        _ => {}
                    }
                    aligned_label(ui, rtl, t.continue_with);
                    let actions = self.continue_with_actions(tool_id, &result);
                    let mut chosen: Option<ContinueAction> = None;
                    self.rtl_row(ui, |ui| {
                        for action in &actions {
                            // M11f: the next-tool buttons show the
                            // localised tool names.
                            let label = match action {
                                ContinueAction::Tool(next_id) => i18n::tool_display(lang, next_id)
                                    .map(|(n, _)| n.to_string())
                                    .unwrap_or_else(|| {
                                        tool_by_id(next_id)
                                            .map(|t| t.name.to_string())
                                            .unwrap_or_else(|| next_id.to_string())
                                    }),
                                // Save is the Save-as action, not a tool.
                                ContinueAction::SaveAs => t.save_as.to_string(),
                            };
                            if ui.button(label).clicked() {
                                chosen = Some(*action);
                            }
                        }
                    });
                    match chosen {
                        Some(ContinueAction::Tool(next_id)) => {
                            // Open the next tool with the output file
                            // already added as its input (§5.5): the
                            // user does not re-upload. M18: carry
                            // every output when the next tool takes
                            // multiple files (Split → Merge), only
                            // the first output when it takes one.
                            let carry_all = tool_by_id(next_id)
                                .map(|t| t.max_files.is_none_or(|m| m > 1))
                                .unwrap_or(false);
                            let output_paths = if carry_all {
                                result.all_paths.clone()
                            } else {
                                vec![result.path.clone()]
                            };
                            self.open_tool(next_id);
                            self.add_paths(next_id, output_paths);
                        }
                        Some(ContinueAction::SaveAs) => {
                            self.start_save_as(&result);
                        }
                        None => {}
                    }
                });
        }
    }
}

impl eframe::App for PdfApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // M11d: apply the approved theme once, on the first frame.
        // `set_style` every frame would request a repaint every
        // frame; once is enough (the style lives on the context).
        if !self.theme_applied {
            apply_theme(&ctx, self.theme());
            self.theme_applied = true;
        }
        // Global shortcuts: Ctrl+K / Cmd+K opens the palette from anywhere
        // (§3.1). "/" opens it from Home only.
        let command_k = ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::K));
        if command_k && !self.palette_open {
            self.open_palette(String::new());
        }
        if !self.palette_open
            && self.screen == Screen::Home
            && ctx.input(|i| i.key_pressed(egui::Key::Slash))
        {
            self.open_palette(String::new());
        }
        if self.palette_open && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.close_palette();
        }

        self.poll_channels(&ctx);
        self.accept_dropped_files(&ctx);

        self.show_top_bar(ui);
        // M11d: status bar (26 px) on every screen, created before
        // the central panel so it reserves the bottom edge; the
        // tool page's action bar is created later and sits above it
        // (mockup order: action bar, then status bar).
        self.show_status_bar(ui);
        match self.screen {
            Screen::Home => self.show_home(ui),
            Screen::Tool(tool_id) => self.show_tool_page(ui, tool_id),
            Screen::Settings => self.show_settings(ui),
        }
        self.show_palette(&ctx);
    }
}

/// File extensions a tool accepts, for the add-time refusal (§5.2).
/// Read from the registry (`Tool.input_types`): every tool declares
/// its own accepted types there, so a new image tool cannot silently
/// fall back to PDF-only. (C6 M12 FAIL: "Images to PDF" T-C2P-11
/// rejected every image because this fn only matched T-C2P-04.)
fn accepted_extensions(tool_id: &str) -> Vec<&'static str> {
    match tool_by_id(tool_id) {
        Some(tool) => tool.input_types.to_vec(),
        None => vec!["pdf"],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// M17: the unselected-pages warning collapses runs and caps
    /// the list, and the max-size unit converts like the panel.
    #[test]
    fn m17_format_page_list_and_size_unit() {
        assert_eq!(format_page_list(&[]), "");
        assert_eq!(format_page_list(&[4, 5, 6, 9]), "4-6, 9");
        assert_eq!(format_page_list(&[1, 3, 5]), "1, 3, 5");
        assert_eq!(format_page_list(&[2]), "2");
        let many: Vec<u32> = (1..=40).step_by(3).collect();
        let listed = format_page_list(&many);
        assert!(listed.ends_with(", ..."), "long lists truncate: {listed}");
        assert_eq!(SplitSizeUnit::Kb.bytes(1.0), 1024);
        assert_eq!(SplitSizeUnit::Kb.bytes(1.5), 1536);
        assert_eq!(SplitSizeUnit::Mb.bytes(1.0), 1024 * 1024);
        assert_eq!(SplitSizeUnit::Mb.bytes(2.5), 2_621_440);
        assert_eq!(SplitSizeUnit::Kb.bytes(0.0), 0);
        assert_eq!(SplitSizeUnit::Kb.bytes(-3.0), 0);
        assert_eq!(SplitSizeUnit::Mb.bytes(f64::NAN), 0);
        assert_eq!(SplitSizeUnit::Mb.bytes(f64::INFINITY), 0);
        assert_eq!(SplitSizeUnit::Kb.label(), "KB");
        assert_eq!(SplitSizeUnit::Mb.label(), "MB");
    }

    /// M17: moving an editor entry uses final-index semantics and
    /// the selection follows the moved entry (or shifts with it).
    #[test]
    fn m17_organize_move_entry_follows_selection() {
        let mut app = PdfApp::default();
        let path = PathBuf::from("a.pdf");
        app.organize_entries = (1..=4)
            .map(|page| OrganizeEditorEntry::Page {
                path: path.clone(),
                page,
                turns: 0,
            })
            .collect();
        // Move the last page to the front; it ends at index 0 and
        // stays selected.
        app.organize_selected = Some(3);
        app.organize_move_entry(3, 0);
        let pages: Vec<u32> = app
            .organize_entries
            .iter()
            .map(|e| match e {
                OrganizeEditorEntry::Page { page, .. } => *page,
                OrganizeEditorEntry::Blank { .. } => 0,
            })
            .collect();
        assert_eq!(pages, vec![4, 1, 2, 3]);
        assert_eq!(app.organize_selected, Some(0));
        // Move the front page to the end; the entry after it shifts
        // left and keeps its selection.
        app.organize_selected = Some(1);
        app.organize_move_entry(0, 3);
        let pages: Vec<u32> = app
            .organize_entries
            .iter()
            .map(|e| match e {
                OrganizeEditorEntry::Page { page, .. } => *page,
                OrganizeEditorEntry::Blank { .. } => 0,
            })
            .collect();
        assert_eq!(pages, vec![1, 2, 3, 4]);
        assert_eq!(app.organize_selected, Some(0));
        // Out-of-range and no-op moves change nothing.
        app.organize_move_entry(9, 0);
        app.organize_move_entry(1, 1);
        assert_eq!(app.organize_entries.len(), 4);
        assert_eq!(app.organize_selected, Some(0));
    }

    /// M12 fix (C6 FAIL): the accepted extensions come from the
    /// registry, so "Images to PDF" (T-C2P-11) accepts images
    /// instead of silently falling back to PDF-only.
    #[test]
    fn accepted_extensions_come_from_registry() {
        let images = accepted_extensions("T-C2P-11");
        for ext in ["jpg", "jpeg", "png", "webp", "bmp", "tiff", "heic", "gif"] {
            assert!(images.contains(&ext), "T-C2P-11 must accept {ext}");
        }
        assert!(!images.contains(&"pdf"), "T-C2P-11 must not accept pdf");
        assert_eq!(
            accepted_extensions("T-C2P-04"),
            vec!["jpg", "jpeg", "png", "webp", "bmp", "tiff", "heic"]
        );
        assert_eq!(accepted_extensions("T-ORG-01"), vec!["pdf"]);
        assert_eq!(accepted_extensions("T-NOPE-00"), vec!["pdf"]);
    }
}
