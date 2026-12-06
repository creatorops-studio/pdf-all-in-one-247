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

// On Windows release builds the app is a GUI app, not a console app:
// without this a console window flashes next to the GUI on launch.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! PDF All in One 247 — application entry point.
//!
//! Layer 1 (UI shell, egui/eframe) + Layer 2 (tool orchestration) live
//! in this crate. The shell is the egui prototype of spike E
//! (docs/spike-e-egui-proto.md), with the M7 real job runner:
//! Home, command palette, one per-tool page pattern, a real async job
//! runner (Layer 2) that runs Merge end to end through `pdf-core`, an
//! rfd file picker, and a real PDFium thumbnail through `pdf-core`.
//!
//! `--headless` runs a smoke check without opening a window (registry
//! loads, no window is created) and exits 0. The real headless UI proof
//! is the `egui_kittest` test suite (`cargo test`).

use pdf_all_in_one_247::app::PdfApp;
use pdf_all_in_one_247::i18n::{self, Language};
use pdf_all_in_one_247::registry;

fn main() {
    let headless = std::env::args().any(|a| a == "--headless");
    if headless {
        println!(
            "PDF All in One 247 v{} — headless smoke: registry holds {} tools, {} in Most Popular, {} task chips.",
            pdf_core::VERSION,
            registry::TOOLS.len(),
            registry::MOST_POPULAR.len(),
            registry::TASK_CHIPS.len()
        );
        println!("Headless smoke OK (no window opened).");
        return;
    }

    // Development aids for screenshots and manual checks: open straight
    // onto a tool page, e.g. `--tool merge`, and pick the interface
    // language, e.g. `--lang ar` (spike C: en / ar / de). Not
    // user-facing features.
    let mut initial_tool: Option<&'static str> = None;
    let mut initial_lang = Language::English;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--lang" {
            match args.next().as_deref().and_then(Language::from_flag) {
                Some(lang) => initial_lang = lang,
                _ => {
                    eprintln!("--lang needs a language (en, ar, de).");
                    std::process::exit(2);
                }
            }
        } else if arg == "--tool" {
            initial_tool = match args.next().as_deref() {
                Some("merge") => Some("T-ORG-01"),
                Some("compress") => Some("T-CMP-01"),
                Some("split") => Some("T-ORG-02"),
                Some("pdf-to-word") => Some("T-CFP-07"),
                Some(other) => {
                    eprintln!(
                        "Unknown --tool {:?} (merge, compress, split, pdf-to-word).",
                        other
                    );
                    std::process::exit(2);
                }
                None => {
                    eprintln!("--tool needs a tool name.");
                    std::process::exit(2);
                }
            };
        }
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("PDF All in One 247")
            // M12 (boss decision 2026-12-06 19:53: half the current
            // size): 800x500, not the literal 640x400 — measured
            // 640x400 hides the C5b table's Method column (see
            // app::DEFAULT_WINDOW_SIZE). Minimum 768x400 so the
            // window cannot be dragged small enough to break the
            // layout; never maximised by default.
            .with_inner_size(pdf_all_in_one_247::app::DEFAULT_WINDOW_SIZE)
            .with_min_inner_size(pdf_all_in_one_247::app::MIN_WINDOW_SIZE),
        ..Default::default()
    };
    if let Err(e) = eframe::run_native(
        "PDF All in One 247",
        options,
        Box::new(move |cc| {
            // Spike C: install the Arabic-capable font (no-op if the
            // file is absent) and set the Tofu policy explicitly
            // (the eframe default is already Tofu; this makes the
            // choice deliberate — a missing glyph must never crash
            // the shipped app).
            cc.egui_ctx
                .set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
            let fonts = i18n::install_spike_fonts(&cc.egui_ctx);
            if initial_lang.is_rtl() && !fonts.arabic_font_found {
                eprintln!(
                    "Warning: Arabic font not found at {} — Arabic text will render as tofu boxes.",
                    fonts.arabic_font_path
                );
            }
            let mut app = PdfApp::with_language(initial_lang);
            if let Some(tool_id) = initial_tool {
                app.open_tool(tool_id);
            }
            Ok(Box::new(app))
        }),
    ) {
        eprintln!("PDF All in One 247 could not start: {}", e);
        std::process::exit(1);
    }
}
