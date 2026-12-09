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

//! egui_kittest tests for M7 (spec/ui-spec.md §9.3, hermetic §9.3):
//! the real Merge job runner end to end — real output files in a temp
//! directory, cancellation leaving no output, plain-language failure
//! for a corrupt input, the not-built-yet notice for other tools, and
//! the visible " (2)" collision suffix.
//!
//! The tests drive the UI through the app's public methods and run
//! jobs against temp-directory copies of the fixtures, never the
//! fixtures in place. Needs PDFIUM_LIB pointing at a libpdfium.so for
//! the thumbnail / page-count paths (see kittest_flow.rs); the merge
//! itself runs through `pdf-core` and does not need PDFium.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui_kittest::{Harness, kittest::Queryable};
use pdf_all_in_one_247::app::{PdfApp, Screen};
use pdf_all_in_one_247::i18n::Language;
use tempfile::TempDir;

/// Step the harness until `cond` holds or the timeout expires.
/// Jobs run on a real worker thread in real time, so sleep between steps.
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
    // Accessibility check off, as in kittest_flow.rs: the prototype's
    // small text buttons and bare text fields have no accessible names
    // yet (spec §9.2 gap, recorded in docs/spike-e-egui-proto.md).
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

/// Open Merge on a fresh app whose output folder and usage file both
/// live in `dir`, and add `files` to it.
fn merge_with_files(harness: &mut Harness<'_, PdfApp>, dir: &TempDir, files: Vec<PathBuf>) {
    harness.step();
    let app = harness.state_mut();
    app.use_test_usage(dir.path().join("usage.json"));
    app.set_output_dir_for_test(dir.path().to_path_buf());
    app.open_tool("T-ORG-01");
    app.add_paths("T-ORG-01", files);
    harness.step();
}

#[test]
fn merge_end_to_end_real_output() {
    let dir = TempDir::new().expect("tempdir");
    let a = copy_fixture(&dir, "spike-b-base-2page.pdf");
    let b = copy_fixture(&dir, "spike-b-base-3page.pdf");
    let mut harness = harness_1280x800();
    merge_with_files(&mut harness, &dir, vec![a, b]);
    assert_eq!(harness.state().files_for("T-ORG-01").len(), 2);
    // The output name is pre-filled from the first input (§5.3).
    assert!(
        harness.state().result_for("T-ORG-01").is_none(),
        "no result before the run"
    );

    assert!(harness.state_mut().start_run(), "merge run must start");
    let done = step_until(&mut harness, Duration::from_secs(60), |app| {
        app.result_for("T-ORG-01").is_some()
    });
    assert!(done, "merge did not finish within 60 s");
    assert!(!harness.state().job_running());

    let result = harness.state().result_for("T-ORG-01").unwrap().clone();
    assert_eq!(result.output_name, "spike-b-base-2page-merged.pdf");
    assert!(
        result.path.exists(),
        "output file must exist: {}",
        result.path.display()
    );
    assert_eq!(result.path.parent().unwrap(), dir.path());
    assert!(result.output_size > 0);
    assert_eq!(result.pages, Some(5));
    // The output re-validates as a real 5-page PDF.
    let info = pdf_core::open_and_validate(&result.path).expect("merged output must validate");
    assert_eq!(info.page_count, 5);

    // The result panel shows the output name and its size.
    harness.step();
    assert!(
        harness
            .query_by_label_contains("spike-b-base-2page-merged.pdf")
            .is_some(),
        "result panel must show the output name"
    );
    // The heading text also appears inside the status notice, so the
    // query matches more than one node — assert at least one exists.
    assert!(
        harness
            .query_all_by_label_contains("Done — your file is ready")
            .count()
            >= 1,
        "result panel heading not found"
    );
    // "Continue with" offers tools that can take the PDF (§5.5).
    assert!(
        harness.query_by_label_contains("Compress PDF").is_some(),
        "Continue with must offer Compress after Merge"
    );
    assert!(
        harness.query_by_label_contains("Split PDF").is_some(),
        "Continue with must offer Split after Merge"
    );

    // A successful run records the tool and the output (§6.2, §6.4).
    assert!(
        harness
            .state()
            .usage()
            .recently_used_ids()
            .contains(&"T-ORG-01"),
        "successful Merge must enter Recently Used"
    );
    assert_eq!(
        harness.state().usage().recent_files_display().len(),
        1,
        "successful Merge must record one recent file"
    );
}

#[test]
fn merge_cancel_leaves_no_output() {
    let dir = TempDir::new().expect("tempdir");
    // The 200-page fixture first, so the merge takes long enough for
    // the cancel to land mid-run.
    let big = copy_fixture(&dir, "spike-b-big-200page.pdf");
    let small = copy_fixture(&dir, "spike-b-base-3page.pdf");
    let mut harness = harness_1280x800();
    merge_with_files(&mut harness, &dir, vec![big, small]);
    assert!(harness.state_mut().start_run(), "merge run must start");
    harness.state_mut().cancel_run();

    let stopped = step_until(&mut harness, Duration::from_secs(60), |app| {
        !app.job_running()
    });
    assert!(stopped, "cancel did not stop the job");
    assert!(harness.state().result_for("T-ORG-01").is_none());
    assert!(
        harness.state().notice().contains("Cancelled"),
        "cancel notice missing, got: {}",
        harness.state().notice()
    );
    // No output file and no temporary file left behind (§0.3 rules 7, 10).
    let leftovers: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.contains("merged") || n.starts_with(".pdf-all-in-one-247-"))
        .collect();
    assert!(
        leftovers.is_empty(),
        "cancel left files behind: {:?}",
        leftovers
    );
    // A failed/cancelled run records nothing (§6.2, §6.4).
    assert!(harness.state().usage().recently_used_ids().is_empty());
    assert!(harness.state().usage().recent_files_display().is_empty());

    // The page is back to its ready state: a fresh Run can start and
    // this time finishes (203 pages).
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
fn corrupt_input_fails_plainly() {
    let dir = TempDir::new().expect("tempdir");
    let good = copy_fixture(&dir, "spike-b-base-2page.pdf");
    let bad = copy_fixture(&dir, "spike-b-truncated.pdf");
    let mut harness = harness_1280x800();
    merge_with_files(&mut harness, &dir, vec![good, bad]);
    assert!(harness.state_mut().start_run(), "merge run must start");

    let ended = step_until(&mut harness, Duration::from_secs(60), |app| {
        !app.job_running()
    });
    assert!(ended, "failed run did not end");
    assert!(harness.state().result_for("T-ORG-01").is_none());
    let err = harness
        .state()
        .last_error()
        .expect("failure must be recorded")
        .to_string();
    assert!(
        err.contains("spike-b-truncated.pdf"),
        "error must name the corrupt file, got: {}",
        err
    );
    // The failed Run keeps both files listed (§5.4) and writes nothing.
    assert_eq!(harness.state().files_for("T-ORG-01").len(), 2);
    assert!(
        !dir.path().join("spike-b-base-2page-merged.pdf").exists(),
        "failed run must not leave an output file"
    );
    // A failed run records nothing (§6.2, §6.4).
    assert!(harness.state().usage().recently_used_ids().is_empty());

    // Retry after removing the corrupt file succeeds (§5.4).
    harness.state_mut().remove_file("T-ORG-01", 1);
    harness.step();
    assert_eq!(harness.state().files_for("T-ORG-01").len(), 1);
    // Merge needs 2 files, so re-add the good one as a second copy.
    let good_again = dir.path().join("spike-b-base-2page.pdf");
    harness.state_mut().add_paths("T-ORG-01", vec![good_again]);
    harness.step();
    assert!(harness.state_mut().start_run(), "retry run must start");
    let done = step_until(&mut harness, Duration::from_secs(60), |app| {
        app.result_for("T-ORG-01").is_some()
    });
    assert!(done, "retry run did not finish");
    let result = harness.state().result_for("T-ORG-01").unwrap().clone();
    assert_eq!(result.pages, Some(4));
    assert!(result.path.exists());
}

#[test]
fn split_runs_in_m8() {
    // M8: Split is built now, so the run starts and produces one
    // output (the spec default: a single range covering all pages)
    // with the input's 2 pages.
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-2page.pdf");
    let mut harness = harness_1280x800();
    harness
        .state_mut()
        .use_test_usage(dir.path().join("usage.json"));
    harness
        .state_mut()
        .set_output_dir_for_test(dir.path().to_path_buf());
    harness.step();
    harness.state_mut().open_tool("T-ORG-02");
    harness.state_mut().add_paths("T-ORG-02", vec![pdf]);
    // M21: wait for the Split panel state to become valid first.
    // The default range (1, n) is only applied once the metadata
    // worker reports the page count, so calling start_run after a
    // single step flakes under parallel load (split_error is still
    // "no ranges" when the worker is slow).
    let ready = step_until(&mut harness, Duration::from_secs(30), |app| {
        app.options_ready_for_test("T-ORG-02").is_none()
    });
    assert!(ready, "split panel did not become ready");

    assert!(harness.state_mut().start_run(), "Split must start in M8");
    let done = step_until(&mut harness, Duration::from_secs(60), |app| {
        app.result_for("T-ORG-02").is_some()
    });
    assert!(done, "split run did not finish");
    let result = harness.state().result_for("T-ORG-02").unwrap().clone();
    assert_eq!(result.pages, Some(2));
    assert!(result.path.exists());
}

#[test]
fn not_built_tool_notice() {
    // M22: PDF to SVG (T-CFP-06) is built now, so the run starts
    // and writes a real SVG — the old "not built yet" notice no
    // longer applies to it. (Change Permissions was the example
    // here briefly, but it has no registry entry, so the run
    // refuses before the notice is set; Protect was the example in
    // M9d and shipped in M9e. Every registry tool is built in
    // M22, so no tool is left to demonstrate the notice.)
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-2page.pdf");
    let mut harness = harness_1280x800();
    harness.step();
    harness.state_mut().open_tool("T-CFP-06");
    harness.state_mut().add_paths("T-CFP-06", vec![pdf.clone()]);
    harness.step();

    assert!(
        harness.state_mut().start_run(),
        "PDF to SVG must start in M22"
    );
    let done = step_until(&mut harness, Duration::from_secs(60), |app| {
        app.result_for("T-CFP-06").is_some()
    });
    assert!(done, "svg run did not finish");
    let out = dir.path().join("spike-b-base-2page-1.svg");
    assert!(out.exists(), "svg output missing: {}", out.display());
    assert!(
        std::fs::read_to_string(&out).unwrap().contains("<svg"),
        "output must be a real SVG"
    );
}

#[test]
fn output_naming_collision() {
    let dir = TempDir::new().expect("tempdir");
    let a = copy_fixture(&dir, "spike-b-base-2page.pdf");
    let b = copy_fixture(&dir, "spike-b-base-3page.pdf");
    let mut harness = harness_1280x800();
    merge_with_files(&mut harness, &dir, vec![a, b]);
    assert!(harness.state_mut().start_run(), "first run must start");
    let done = step_until(&mut harness, Duration::from_secs(60), |app| {
        app.result_for("T-ORG-01").is_some()
    });
    assert!(done, "first run did not finish");
    let first = harness.state().result_for("T-ORG-01").unwrap().clone();
    assert!(first.path.exists());
    assert_eq!(first.output_name, "spike-b-base-2page-merged.pdf");

    // Run again with the same inputs and output folder: the second
    // output gets the visible " (2)" suffix, never a silent overwrite.
    assert!(harness.state_mut().start_run(), "second run must start");
    let done2 = step_until(&mut harness, Duration::from_secs(60), |app| {
        app.result_for("T-ORG-01")
            .map(|r| r.output_name.contains(" (2).pdf"))
            .unwrap_or(false)
    });
    assert!(done2, "second run did not finish with a (2) name");
    let second = harness.state().result_for("T-ORG-01").unwrap().clone();
    assert_eq!(second.output_name, "spike-b-base-2page-merged (2).pdf");
    assert!(second.path.exists());
    assert_ne!(first.path, second.path);
    assert!(first.path.exists(), "first output must still exist");
}

#[test]
fn palette_empty_query_groups_after_run() {
    let dir = TempDir::new().expect("tempdir");
    let a = copy_fixture(&dir, "spike-b-base-2page.pdf");
    let b = copy_fixture(&dir, "spike-b-base-3page.pdf");
    let mut harness = harness_1280x800();
    merge_with_files(&mut harness, &dir, vec![a, b]);
    assert!(harness.state_mut().start_run());
    let done = step_until(&mut harness, Duration::from_secs(60), |app| {
        app.result_for("T-ORG-01").is_some()
    });
    assert!(done, "merge did not finish");

    // Back Home, open the palette with nothing typed: the empty-query
    // groups (§3.6) show Recently used (Merge) and Most Popular.
    harness.state_mut().go_home();
    harness.step();
    assert_eq!(harness.state().screen(), Screen::Home);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::K);
    harness.step();
    harness.step();
    assert!(
        harness.state().palette_open(),
        "Ctrl+K must open the palette"
    );
    // M11d: palette group headings render upper-cased (small caps,
    // accent colour), so the queries use the rendered text.
    assert!(
        harness.query_all_by_label_contains("RECENTLY USED").count() >= 1,
        "empty-query palette must show the Recently used group"
    );
    assert!(
        harness.query_all_by_label_contains("Most Popular").count() >= 1,
        "empty-query palette must show the Most Popular group"
    );
}

/// German Home with long strings (spike C defect, M7 fix): the task
/// chips must wrap instead of overflowing the 1280 px viewport, and
/// the first Most Popular card must stay above the fold. This is the
/// M7-runnable form of `german_home_long_strings` in kittest_rtl.rs,
/// which cannot run until that file is updated for the real runner
/// (it still calls the deleted `add_fake_file`).
#[test]
fn german_home_chips_wrap_no_overflow() {
    let mut harness = Harness::builder()
        .with_size([1280.0, 800.0])
        .with_accessibility_check(false)
        .build_eframe(|_cc| PdfApp::with_language(Language::German));
    harness.step();
    harness.step();
    assert_eq!(harness.state().screen(), Screen::Home);
    assert!(!harness.state().is_rtl());
    for needle in [
        "PDF-Dateien zusammenführen",
        "Am beliebtesten",
        "PDF-Dateien hier ablegen",
        "Nach Kategorie durchsuchen",
    ] {
        assert!(
            harness.query_all_by_label_contains(needle).count() >= 1,
            "German home should contain {needle:?}"
        );
    }
    let m = harness.state().measurements();
    let chips = m.chips_rect.expect("chips rect");
    eprintln!(
        "german chips row: x {:.0}..{:.0} (viewport 1280); overflow = {:.0} px",
        chips.min.x,
        chips.max.x,
        (chips.max.x - 1280.0).max(0.0)
    );
    assert!(
        chips.max.x <= 1280.0,
        "German chips row must not overflow the 1280 px viewport, got x ..{:.0}",
        chips.max.x
    );
    let viewport = m.viewport_height;
    let first = m.popular_first_rect.expect("popular first rect");
    assert!(
        first.max.y <= viewport,
        "first Most Popular card bottom ({}) is below the fold (viewport {})",
        first.max.y,
        viewport
    );
    // Save a screenshot to the temp dir for a visual check that the
    // Most Popular cards wrap their long German labels instead of
    // clipping the third column.
    let image = harness.render().expect("kittest render must succeed");
    let shot = std::env::temp_dir().join("kittest-m7-home-de.png");
    image.save(&shot).expect("screenshot save must succeed");
    eprintln!("screenshot saved: {}", shot.display());
}

#[test]
fn palette_typo_still_finds_merge() {
    let mut harness = harness_1280x800();
    harness.step();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::K);
    harness.step();
    harness.step();
    assert!(harness.state().palette_open());

    // One typo ("merg" for "merge") must still surface Merge PDF —
    // either as a direct (fuzzy) result or under "Did you mean" (§3.4,
    // §3.6). The test asserts the outcome, not which of the two
    // search tiers produced it, because that depends on the registry
    // sibling's fuzzy placement.
    harness.event(egui::Event::Text("merg".into()));
    harness.step();
    assert!(
        harness.query_all_by_label_contains("Merge PDF").count() >= 1,
        "typing 'merg' should still surface Merge PDF"
    );
}
