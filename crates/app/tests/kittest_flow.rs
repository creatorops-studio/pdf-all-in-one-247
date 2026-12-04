// Copyright 2026 CreatorOps Studio
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! egui_kittest flow test (spike E, spec/ui-spec.md §9.3 T1 shape).
//!
//! Home → open the Merge tool page by clicking its Most Popular card →
//! add two fake file entries → run the fake job → assert the result
//! panel appears. Also checks the 1280×800 above-the-fold requirement
//! (§4.9) from the layout measurements the app records, and the command
//! palette (Ctrl+K, filter, Enter, Escape) in a second test.
//!
//! The tests run headless: no display, no window, no GPU. `cargo test`
//! is the proof. The fake job runs on a real worker thread in real time
//! (~2.5 s), so the tests step the harness while sleeping between steps.

use std::time::{Duration, Instant};

use egui_kittest::{kittest::Queryable, Harness};
use pdf_all_in_one_247::app::{PdfApp, Screen};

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

#[test]
fn home_above_the_fold_at_1280x800() {
    let mut harness = harness_1280x800();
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
    let mut harness = harness_1280x800();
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
    assert!(!harness.state_mut().start_run(), "Run with 0 files must fail");
    harness.state_mut().add_fake_file("T-ORG-01", "a.pdf", 100_000);
    harness.step();
    assert!(!harness.state_mut().start_run(), "Run with 1 file must fail");
    harness.state_mut().add_fake_file("T-ORG-01", "b.pdf", 200_000);
    harness.step();
    assert_eq!(harness.state().files_for("T-ORG-01").len(), 2);

    // Start the job; a second start while it runs must be refused.
    assert!(harness.state_mut().start_run(), "Run with 2 files must start");
    assert!(harness.state().job_running());
    assert!(
        !harness.state_mut().start_run(),
        "a second Run while one runs must be refused"
    );

    // Wait for the fake job (~2.5 s) to finish and show the result panel.
    let done = step_until(&mut harness, Duration::from_secs(10), |app| {
        app.result_for("T-ORG-01").is_some()
    });
    assert!(done, "result panel did not appear within 10 s");
    assert!(!harness.state().job_running());
    let result = harness.state().result_for("T-ORG-01").unwrap();
    assert_eq!(result.output_name, "merged.pdf");
    assert!(result.output_size > 0);

    // The result panel is visible: its heading and actions are in the tree.
    harness.step();
    // The heading text also appears inside the status notice, so the
    // query matches more than one node — assert at least one exists.
    assert!(
        harness.query_all_by_label_contains("Done — your file is ready").count() >= 1,
        "result panel heading not found"
    );
    assert!(
        harness.query_by_label_contains("Show in folder").is_some(),
        "result panel action not found"
    );
}

#[test]
fn cancel_returns_to_ready_state() {
    let mut harness = harness_1280x800();
    harness.step();
    harness.state_mut().open_tool("T-CMP-01");
    harness.state_mut().add_fake_file("T-CMP-01", "doc.pdf", 500_000);
    harness.step();
    assert!(harness.state_mut().start_run());
    assert!(harness.state().job_running());
    harness.state_mut().cancel_run();
    let stopped = step_until(&mut harness, Duration::from_secs(5), |app| {
        !app.job_running() && app.result_for("T-CMP-01").is_none()
    });
    assert!(stopped, "cancel did not stop the job");
    // The page is ready again: a fresh Run can start.
    assert!(harness.state_mut().start_run(), "Run after cancel must start");
    let done = step_until(&mut harness, Duration::from_secs(10), |app| {
        app.result_for("T-CMP-01").is_some()
    });
    assert!(done, "re-run after cancel did not finish");
}

#[test]
fn real_pdf_page_count_and_thumbnail() {
    // Real file through the real path: add fixtures/text-4rot.pdf on the
    // Merge page and wait for the page count (pdf-core) and the thumbnail
    // bitmap (pdf-core -> PDFium) to arrive on worker threads.
    // Needs PDFIUM_LIB pointing at a libpdfium.so (see render_smoke.rs);
    // without it the test asserts the honest failure state instead.
    let pdf = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/text-4rot.pdf");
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
    assert!(harness.state().palette_open(), "Ctrl+K must open the palette");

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
