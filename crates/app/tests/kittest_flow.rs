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

//! egui_kittest flow test (spike E, spec/ui-spec.md §9.3 T1 shape).
//!
//! Home → open the Merge tool page by clicking its Most Popular card →
//! add two real fixture PDFs → run the real Merge job → assert the
//! result panel appears with a real output file. Also checks the
//! 1280×800 above-the-fold requirement (§4.9) from the layout
//! measurements the app records, and the command palette (Ctrl+K,
//! filter, Enter, Escape) in a second test.
//!
//! The tests run headless: no display, no window, no GPU. `cargo test`
//! is the proof. Jobs run on a real worker thread in real time, so the
//! tests step the harness while sleeping between steps. Jobs run
//! against temp-directory copies of the fixtures, never the fixtures
//! in place, and usage data goes to a temp file (hermetic, §9.3).

use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui_kittest::{Harness, kittest::Queryable};
use pdf_all_in_one_247::app::{PdfApp, Screen};
use tempfile::TempDir;

/// Step the harness until `cond` holds or the timeout expires.
/// The fake job needs real time, so sleep between steps.
fn step_until(
    harness: &mut Harness<'_, PdfApp>,
    timeout: Duration,
    cond: impl Fn(&PdfApp) -> bool,
) -> bool {
    let start = Instant::now();
    while start.elapsed() < timeout {
        harness.step();
        if cond(harness.state()) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    cond(harness.state())
}

fn harness_1280x800() -> Harness<'static, PdfApp> {
    // Accessibility check off: the prototype's small text buttons
    // ("x", "^"/"v") and bare text fields have no accessible names yet.
    // That is a spec §9.2 gap, recorded in docs/spike-e-egui-proto.md —
    // not something to hide by turning the check off silently.
    Harness::builder()
        .with_size([1280.0, 800.0])
        .with_accessibility_check(false)
        .build_eframe(|_cc| PdfApp::default())
}

/// Copy a repo fixture into the temp dir and return its new path.
fn copy_fixture(dir: &TempDir, name: &str) -> PathBuf {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name);
    assert!(src.exists(), "fixture missing: {}", src.display());
    let dest = dir.path().join(name);
    std::fs::copy(&src, &dest).expect("copy fixture");
    dest
}

/// Point a fresh app at a temp usage file and a temp output folder, so
/// the test is hermetic (never the real usage file, never the repo
/// fixtures directory as an output folder).
fn use_temp_state(harness: &mut Harness<'_, PdfApp>, dir: &TempDir) {
    let app = harness.state_mut();
    app.use_test_usage(dir.path().join("usage.json"));
    app.set_output_dir_for_test(dir.path().to_path_buf());
}

#[test]
fn home_above_the_fold_at_1280x800() {
    let dir = TempDir::new().expect("tempdir");
    let mut harness = harness_1280x800();
    use_temp_state(&mut harness, &dir);
    harness.step();
    harness.step();
    let m = harness.state().measurements();
    let viewport = m.viewport_height;
    assert!(
        viewport > 790.0 && viewport < 810.0,
        "viewport height should be ~800, got {}",
        viewport
    );
    for (name, rect) in [
        ("search field", m.search_rect),
        ("drop zone", m.drop_zone_rect),
        ("task chips", m.chips_rect),
        ("first Most Popular card (Merge)", m.popular_first_rect),
    ] {
        let rect = rect.expect("measurement should be recorded");
        assert!(
            rect.max.y <= viewport,
            "{} bottom ({}) is below the fold (viewport {})",
            name,
            rect.max.y,
            viewport
        );
    }
}

#[test]
fn home_to_merge_run_to_result() {
    let dir = TempDir::new().expect("tempdir");
    let mut harness = harness_1280x800();
    use_temp_state(&mut harness, &dir);
    harness.step();
    assert_eq!(harness.state().screen(), Screen::Home);

    // Click the Merge card in Most Popular. Two nodes contain
    // "Merge PDF" (the card and the category-list button); the card is
    // first in tree order.
    let merge_nodes: Vec<_> = harness.get_all_by_label_contains("Merge PDF").collect();
    assert_eq!(
        merge_nodes.len(),
        2,
        "expected the Most Popular card + the category button, got {}",
        merge_nodes.len()
    );
    merge_nodes[0].click();
    harness.step();
    assert_eq!(harness.state().screen(), Screen::Tool("T-ORG-01"));

    // Run is refused until the minimum input is met (Merge: 2 files).
    assert!(
        !harness.state_mut().start_run(),
        "Run with 0 files must fail"
    );
    let a = copy_fixture(&dir, "spike-b-base-2page.pdf");
    harness.state_mut().add_paths("T-ORG-01", vec![a]);
    harness.step();
    assert!(
        !harness.state_mut().start_run(),
        "Run with 1 file must fail"
    );
    // The second input is the 200-page fixture, so the merge takes
    // long enough for the second-start refusal below to land mid-run.
    let b = copy_fixture(&dir, "spike-b-big-200page.pdf");
    harness.state_mut().add_paths("T-ORG-01", vec![b]);
    harness.step();
    assert_eq!(harness.state().files_for("T-ORG-01").len(), 2);

    // Start the job; a second start while it runs must be refused.
    assert!(
        harness.state_mut().start_run(),
        "Run with 2 files must start"
    );
    assert!(harness.state().job_running());
    assert!(
        !harness.state_mut().start_run(),
        "a second Run while one runs must be refused"
    );

    // Wait for the real Merge job to finish and show the result panel.
    let done = step_until(&mut harness, Duration::from_secs(60), |app| {
        app.result_for("T-ORG-01").is_some()
    });
    assert!(done, "result panel did not appear within 60 s");
    assert!(!harness.state().job_running());
    let result = harness.state().result_for("T-ORG-01").unwrap().clone();
    // The output name is derived from the first input (§5.3).
    assert_eq!(result.output_name, "spike-b-base-2page-merged.pdf");
    assert!(result.output_size > 0);
    assert_eq!(result.pages, Some(202));
    assert!(
        result.path.exists(),
        "output file must exist: {}",
        result.path.display()
    );
    assert_eq!(result.path.parent().unwrap(), dir.path());

    // The result panel is visible: its heading and actions are in the tree.
    harness.step();
    // The heading text also appears inside the status notice, so the
    // query matches more than one node — assert at least one exists.
    assert!(
        harness
            .query_all_by_label_contains("Done — your file is ready")
            .count()
            >= 1,
        "result panel heading not found"
    );
    assert!(
        harness.query_by_label_contains("Show in folder").is_some(),
        "result panel action not found"
    );
}

#[test]
fn cancel_returns_to_ready_state() {
    // Cancel is exercised on Merge (the only tool with a real runner
    // in M7): the 200-page fixture first, so the merge takes long
    // enough for the cancel to land mid-run.
    let dir = TempDir::new().expect("tempdir");
    let mut harness = harness_1280x800();
    use_temp_state(&mut harness, &dir);
    harness.step();
    harness.state_mut().open_tool("T-ORG-01");
    let big = copy_fixture(&dir, "spike-b-big-200page.pdf");
    let small = copy_fixture(&dir, "spike-b-base-3page.pdf");
    harness.state_mut().add_paths("T-ORG-01", vec![big, small]);
    harness.step();
    assert!(harness.state_mut().start_run());
    assert!(harness.state().job_running());
    harness.state_mut().cancel_run();
    let stopped = step_until(&mut harness, Duration::from_secs(60), |app| {
        !app.job_running() && app.result_for("T-ORG-01").is_none()
    });
    assert!(stopped, "cancel did not stop the job");
    // No output file left behind, and the page is ready again: a fresh
    // Run can start and finishes (203 pages).
    assert!(
        !dir.path().join("spike-b-big-200page-merged.pdf").exists(),
        "cancel must not leave an output file"
    );
    assert!(
        harness.state_mut().start_run(),
        "Run after cancel must start"
    );
    let done = step_until(&mut harness, Duration::from_secs(60), |app| {
        app.result_for("T-ORG-01").is_some()
    });
    assert!(done, "re-run after cancel did not finish");
    let result = harness.state().result_for("T-ORG-01").unwrap().clone();
    assert_eq!(result.pages, Some(203));
    assert!(result.path.exists());
}

#[test]
fn real_pdf_page_count_and_thumbnail() {
    // Real file through the real path: add fixtures/text-4rot.pdf on the
    // Merge page and wait for the page count (pdf-core) and the thumbnail
    // bitmap (pdf-core -> PDFium) to arrive on worker threads.
    // Needs PDFIUM_LIB pointing at a libpdfium.so (see render_smoke.rs);
    // without it the test asserts the honest failure state instead.
    let pdf =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/text-4rot.pdf");
    assert!(pdf.exists(), "fixture missing: {}", pdf.display());

    let mut harness = harness_1280x800();
    harness.step();
    harness.state_mut().open_tool("T-ORG-01");
    harness.state_mut().add_paths("T-ORG-01", vec![pdf]);
    harness.step();

    let got_pages = step_until(&mut harness, Duration::from_secs(10), |app| {
        app.files_for("T-ORG-01")
            .first()
            .map(|f| f.pages.is_some())
            .unwrap_or(false)
    });
    let pdfium_present = std::env::var("PDFIUM_LIB").is_ok();
    if pdfium_present {
        assert!(got_pages, "page count did not arrive within 10 s");
        let pages = harness.state().files_for("T-ORG-01")[0].pages.unwrap();
        assert!(pages >= 1, "fixture should have at least 1 page");
        let thumb = step_until(&mut harness, Duration::from_secs(10), |app| {
            app.thumbnail_ready()
        });
        assert!(thumb, "thumbnail texture did not arrive within 10 s");
        assert!(
            harness.state().thumbnail_status().contains("PDFium"),
            "thumbnail status should name the real path, got: {}",
            harness.state().thumbnail_status()
        );
    } else {
        assert!(
            !got_pages,
            "page count arrived without PDFIUM_LIB — unexpected"
        );
        assert!(
            !harness.state().thumbnail_ready(),
            "thumbnail arrived without PDFIUM_LIB — unexpected"
        );
    }
}

#[test]
fn command_palette_ctrl_k_filter_enter_escape() {
    let mut harness = harness_1280x800();
    harness.step();

    // Ctrl+K opens the palette over Home; closing returns to Home unchanged.
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::K);
    harness.step();
    harness.step();
    assert!(
        harness.state().palette_open(),
        "Ctrl+K must open the palette"
    );

    // Typing filters: "com" matches Compress (and "Combine PDFs into one"
    // is a chip label, not a palette row — the palette shows tools).
    harness.event(egui::Event::Text("com".into()));
    harness.step();
    // The palette row and the Most Popular card behind it both contain
    // "Compress PDF", so assert presence, not uniqueness.
    assert!(
        harness.query_all_by_label_contains("Compress PDF").count() >= 1,
        "typing 'com' should show Compress PDF in the palette"
    );

    // Enter opens the selected (first) result.
    harness.key_press(egui::Key::Enter);
    harness.step();
    harness.step();
    assert_eq!(harness.state().screen(), Screen::Tool("T-CMP-01"));
    assert!(!harness.state().palette_open());

    // Reopen and Escape: back to the same screen, nothing opened.
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::K);
    harness.step();
    harness.step();
    assert!(harness.state().palette_open());
    harness.key_press(egui::Key::Escape);
    harness.step();
    harness.step();
    assert!(!harness.state().palette_open());
    assert_eq!(harness.state().screen(), Screen::Tool("T-CMP-01"));
}

#[test]
fn command_palette_category_name_shows_group() {
    let mut harness = harness_1280x800();
    harness.step();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::K);
    harness.step();
    harness.step();
    assert!(harness.state().palette_open());

    // Typing a category name shows the category as a group heading
    // with its tools beneath it (§3.2, §3.3 rank 5), after the plain
    // ranked matches: for "organize pages" the plain matches are
    // PDF Multi Tool then Duplicate & Organize, and the category
    // group follows with Merge, Split, Rotate.
    //
    // Home's browse section shows the same names behind the
    // palette, so presence alone proves nothing — the proof is
    // keyboard order: Enter opens the first (plain) result, and
    // three Downs then Enter opens Split PDF, the second tool of
    // the category group. (A flat search would only have the two
    // plain matches, so three Downs would clamp to Duplicate &
    // Organize instead.)
    harness.event(egui::Event::Text("organize pages".into()));
    harness.step();
    assert!(
        harness.query_all_by_label_contains("Organize Pages").count() >= 1,
        "typing 'organize pages' should show the Organize Pages group heading"
    );
    harness.key_press(egui::Key::Enter);
    harness.step();
    harness.step();
    assert_eq!(harness.state().screen(), Screen::Tool("T-ORG-03"));
    assert!(!harness.state().palette_open());

    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::K);
    harness.step();
    harness.step();
    harness.event(egui::Event::Text("organize pages".into()));
    harness.step();
    for _ in 0..3 {
        harness.key_press(egui::Key::ArrowDown);
        harness.step();
    }
    harness.key_press(egui::Key::Enter);
    harness.step();
    harness.step();
    assert_eq!(harness.state().screen(), Screen::Tool("T-ORG-02"));
}
