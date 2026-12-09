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

//! egui_kittest tests for M17 (boss order 9/12/2026 12:57):
//! Split (T-ORG-02) options panel — ranges / fixed / every page /
//! max size / compress-while-splitting / unselected-pages warning —
//! and the shared page editor for Multi Tool (T-ORG-03) and
//! Duplicate & Organize (T-ORG-04): rotate, delete, duplicate,
//! insert blank, reorder, undo, run disabled when all pages are
//! deleted. The engine-level proofs (range parsing, max-size packing
//! with real output sizes, merged ranges) live in
//! `crates/pdf-core/tests/split_m17.rs`; these tests drive the panel
//! and editor end to end through the real runner.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui_kittest::{Harness, kittest::Queryable};
use pdf_all_in_one_247::app::{
    OrganizeEditorEntry, PdfApp, SplitModeUi, SplitSizeUnit,
};
use tempfile::TempDir;

const EVIDENCE_DIR: &str = "workspace/your_files/PDF-M11-test-evidence/M17";

fn evidence_dir() -> PathBuf {
    let home = std::env::var("HOME").expect("HOME must be set");
    let dir = PathBuf::from(home).join(EVIDENCE_DIR);
    std::fs::create_dir_all(&dir).expect("create evidence dir");
    dir
}

fn harness_800x500() -> Harness<'static, PdfApp> {
    Harness::builder()
        .with_size([800.0, 500.0])
        .with_accessibility_check(false)
        .build_eframe(|cc| {
            cc.egui_ctx
                .set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
            let _report = pdf_all_in_one_247::i18n::install_spike_fonts(&cc.egui_ctx);
            PdfApp::default()
        })
}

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

fn copy_fixture(dir: &TempDir, name: &str) -> PathBuf {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name);
    assert!(src.exists(), "fixture missing: {}", src.display());
    let dest = dir.path().join(name);
    std::fs::copy(&src, &dest).expect("copy fixture");
    dest
}

fn save_shot(harness: &mut Harness<'_, PdfApp>, name: &str) {
    let image = harness.render().expect("kittest render must succeed");
    let path = evidence_dir().join(name);
    image.save(&path).expect("screenshot save must succeed");
    eprintln!("M17 evidence screenshot saved: {}", path.display());
}

/// Scroll the tool page down so the panel / editor below the fold
/// at 800x500 is visible in the evidence screenshots (M16 shape).
fn scroll_down(harness: &mut Harness<'_, PdfApp>, steps: usize) {
    for _ in 0..steps {
        harness.event(egui::Event::PointerMoved(egui::pos2(300.0, 250.0)));
        harness.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -300.0),
            modifiers: egui::Modifiers::default(),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
        });
        harness.step();
    }
}

fn page_count(path: &PathBuf) -> usize {
    pdf_core::open_and_validate(path)
        .expect("output must open")
        .page_count
}

fn wait_for_result(harness: &mut Harness<'_, PdfApp>, tool_id: &str) {
    let done = step_until(harness, Duration::from_secs(60), |app| {
        app.result_for(tool_id).is_some()
    });
    assert!(done, "result panel did not appear within 60 s");
    assert!(!harness.state().job_running());
}

/// M17 Split: ranges [(1,2),(3,3)] on the 3-page fixture write two
/// parts with 2 and 1 pages; the panel shows the ranges and no
/// unselected-pages warning.
#[test]
fn split_ranges_run_writes_two_parts() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-3page.pdf");
    let mut harness = harness_800x500();
    harness.step();
    {
        let app = harness.state_mut();
        app.use_test_settings(dir.path().join("settings.json"));
        app.use_test_usage(dir.path().join("usage.json"));
        app.set_output_dir_for_test(dir.path().to_path_buf());
        app.open_tool("T-ORG-02");
        app.add_paths("T-ORG-02", vec![pdf.clone()]);
    }
    let got_pages = step_until(&mut harness, Duration::from_secs(10), |app| {
        app.files_for("T-ORG-02")
            .first()
            .map(|f| f.pages.is_some())
            .unwrap_or(false)
    });
    assert!(got_pages, "page count did not arrive within 10 s");
    harness.state_mut().set_split_options_for_test(
        SplitModeUi::Ranges,
        vec![(1, 2), (3, 3)],
        false,
        "1",
        "1",
        SplitSizeUnit::Mb,
        false,
    );
    harness.step();
    harness.step();
    assert!(
        harness.state().split_unselected_for_test().is_empty(),
        "all pages selected, nothing unselected"
    );
    assert_eq!(harness.state().split_ranges_for_test(), &[(1, 2), (3, 3)]);
    save_shot(&mut harness, "m17-split-panel.png");

    assert!(harness.state_mut().start_run(), "ranges run must start");
    wait_for_result(&mut harness, "T-ORG-02");
    let part0 = dir.path().join("spike-b-base-3page-split.pdf");
    let part1 = dir.path().join("spike-b-base-3page-split (2).pdf");
    assert!(part0.exists(), "first part missing: {}", part0.display());
    assert!(part1.exists(), "second part missing: {}", part1.display());
    assert_eq!(page_count(&part0), 2);
    assert_eq!(page_count(&part1), 1);
}

/// M17 Split: the unselected-pages warning names the missing pages
/// (a deliberate change from spec §T-ORG-02 behavior 6), and a run
/// is refused with no ranges or with overlapping ranges.
#[test]
fn split_unselected_warning_and_invalid_ranges_refuse_run() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-3page.pdf");
    let mut harness = harness_800x500();
    harness.step();
    {
        let app = harness.state_mut();
        app.use_test_settings(dir.path().join("settings.json"));
        app.use_test_usage(dir.path().join("usage.json"));
        app.set_output_dir_for_test(dir.path().to_path_buf());
        app.open_tool("T-ORG-02");
        app.add_paths("T-ORG-02", vec![pdf.clone()]);
    }
    let got_pages = step_until(&mut harness, Duration::from_secs(10), |app| {
        app.files_for("T-ORG-02")
            .first()
            .map(|f| f.pages.is_some())
            .unwrap_or(false)
    });
    assert!(got_pages, "page count did not arrive within 10 s");

    // Only page 1 selected: pages 2-3 are warned about, in the panel.
    harness.state_mut().set_split_options_for_test(
        SplitModeUi::Ranges,
        vec![(1, 1)],
        false,
        "1",
        "1",
        SplitSizeUnit::Mb,
        false,
    );
    harness.step();
    harness.step();
    assert_eq!(harness.state().split_unselected_for_test(), &[2, 3]);
    assert!(
        harness
            .query_by_label_contains("Pages not in any output: 2-3")
            .is_some(),
        "unselected warning must be visible in the panel"
    );
    // The run is still allowed (the warning is a warning, not a block).
    assert!(harness.state_mut().start_run(), "warned run must start");
    wait_for_result(&mut harness, "T-ORG-02");
    let part0 = dir.path().join("spike-b-base-3page-split.pdf");
    assert!(part0.exists(), "warned part missing");
    assert_eq!(page_count(&part0), 1);

    // Empty ranges: no run.
    harness.state_mut().set_split_options_for_test(
        SplitModeUi::Ranges,
        vec![],
        false,
        "1",
        "1",
        SplitSizeUnit::Mb,
        false,
    );
    harness.step();
    harness.step();
    assert!(
        !harness.state_mut().start_run(),
        "run with no ranges must be refused"
    );

    // Overlapping ranges: no run.
    harness.state_mut().set_split_options_for_test(
        SplitModeUi::Ranges,
        vec![(1, 2), (2, 3)],
        false,
        "1",
        "1",
        SplitSizeUnit::Mb,
        false,
    );
    harness.step();
    harness.step();
    assert!(
        !harness.state_mut().start_run(),
        "run with overlapping ranges must be refused"
    );
}

/// M17 Split: Fixed (2 pages/file) writes 2 parts, EveryPage writes
/// 3 parts, each with the right page counts.
#[test]
fn split_fixed_and_every_page_runs() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-3page.pdf");

    // Fixed, 2 pages per file.
    let mut harness = harness_800x500();
    harness.step();
    {
        let app = harness.state_mut();
        app.use_test_settings(dir.path().join("settings.json"));
        app.use_test_usage(dir.path().join("usage.json"));
        app.set_output_dir_for_test(dir.path().to_path_buf());
        app.open_tool("T-ORG-02");
        app.add_paths("T-ORG-02", vec![pdf.clone()]);
    }
    assert!(step_until(&mut harness, Duration::from_secs(10), |app| {
        app.files_for("T-ORG-02")
            .first()
            .map(|f| f.pages.is_some())
            .unwrap_or(false)
    }));
    harness.state_mut().set_split_options_for_test(
        SplitModeUi::Fixed,
        vec![],
        false,
        "2",
        "1",
        SplitSizeUnit::Mb,
        false,
    );
    harness.step();
    harness.step();
    assert!(harness.state_mut().start_run(), "fixed run must start");
    wait_for_result(&mut harness, "T-ORG-02");
    let part0 = dir.path().join("spike-b-base-3page-split.pdf");
    let part1 = dir.path().join("spike-b-base-3page-split (2).pdf");
    assert!(part0.exists() && part1.exists(), "fixed parts missing");
    assert_eq!(page_count(&part0), 2);
    assert_eq!(page_count(&part1), 1);

    // EveryPage: 3 parts of 1 page each. A fresh harness (fresh
    // output names would collide with the fixed run's files).
    let dir2 = TempDir::new().expect("tempdir");
    let pdf2 = copy_fixture(&dir2, "spike-b-base-3page.pdf");
    let mut harness = harness_800x500();
    harness.step();
    {
        let app = harness.state_mut();
        app.use_test_settings(dir2.path().join("settings.json"));
        app.use_test_usage(dir2.path().join("usage.json"));
        app.set_output_dir_for_test(dir2.path().to_path_buf());
        app.open_tool("T-ORG-02");
        app.add_paths("T-ORG-02", vec![pdf2.clone()]);
    }
    assert!(step_until(&mut harness, Duration::from_secs(10), |app| {
        app.files_for("T-ORG-02")
            .first()
            .map(|f| f.pages.is_some())
            .unwrap_or(false)
    }));
    harness.state_mut().set_split_options_for_test(
        SplitModeUi::EveryPage,
        vec![],
        false,
        "1",
        "1",
        SplitSizeUnit::Mb,
        false,
    );
    harness.step();
    harness.step();
    assert!(harness.state_mut().start_run(), "every-page run must start");
    wait_for_result(&mut harness, "T-ORG-02");
    for (i, name) in [
        "spike-b-base-3page-split.pdf",
        "spike-b-base-3page-split (2).pdf",
        "spike-b-base-3page-split (3).pdf",
    ]
    .iter()
    .enumerate()
    {
        let path = dir2.path().join(name);
        assert!(path.exists(), "every-page part {i} missing: {}", path.display());
        assert_eq!(page_count(&path), 1, "part {i} must hold 1 page");
    }
}

/// M17 Split: a 1 KB max-size run writes parts that each stay under
/// the limit unless they are a single page, matching the engine
/// plan; the compress toggle writes a part no larger than the input.
#[test]
fn split_max_size_and_compress_runs() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-3page.pdf");
    let mut harness = harness_800x500();
    harness.step();
    {
        let app = harness.state_mut();
        app.use_test_settings(dir.path().join("settings.json"));
        app.use_test_usage(dir.path().join("usage.json"));
        app.set_output_dir_for_test(dir.path().to_path_buf());
        app.open_tool("T-ORG-02");
        app.add_paths("T-ORG-02", vec![pdf.clone()]);
    }
    assert!(step_until(&mut harness, Duration::from_secs(10), |app| {
        app.files_for("T-ORG-02")
            .first()
            .map(|f| f.pages.is_some())
            .unwrap_or(false)
    }));
    let plan = pdf_core::split_plan(&pdf, &pdf_core::SplitMode::MaxSizeBytes(1024))
        .expect("max-size plan");
    assert!(plan.len() >= 2, "1 KB limit must split the 3-page file");
    harness.state_mut().set_split_options_for_test(
        SplitModeUi::MaxSize,
        vec![],
        false,
        "1",
        "1",
        SplitSizeUnit::Kb,
        false,
    );
    harness.step();
    harness.step();
    assert!(harness.state_mut().start_run(), "max-size run must start");
    wait_for_result(&mut harness, "T-ORG-02");
    for (i, pages) in plan.iter().enumerate() {
        let name = if i == 0 {
            "spike-b-base-3page-split.pdf".to_string()
        } else {
            format!("spike-b-base-3page-split ({}).pdf", i + 1)
        };
        let path = dir.path().join(&name);
        assert!(path.exists(), "max-size part {i} missing: {}", path.display());
        assert_eq!(page_count(&path), pages.len(), "part {i} page count");
        let size = std::fs::metadata(&path).expect("part metadata").len();
        assert!(
            size <= 1024 || pages.len() == 1,
            "part {i} is {size} B over the 1 KB limit with {} pages",
            pages.len()
        );
    }

    // Compress-while-splitting: one part, no larger than the input.
    let dir2 = TempDir::new().expect("tempdir");
    let pdf2 = copy_fixture(&dir2, "spike-b-base-3page.pdf");
    let input_size = std::fs::metadata(&pdf2).expect("input metadata").len();
    let mut harness = harness_800x500();
    harness.step();
    {
        let app = harness.state_mut();
        app.use_test_settings(dir2.path().join("settings.json"));
        app.use_test_usage(dir2.path().join("usage.json"));
        app.set_output_dir_for_test(dir2.path().to_path_buf());
        app.open_tool("T-ORG-02");
        app.add_paths("T-ORG-02", vec![pdf2.clone()]);
    }
    assert!(step_until(&mut harness, Duration::from_secs(10), |app| {
        app.files_for("T-ORG-02")
            .first()
            .map(|f| f.pages.is_some())
            .unwrap_or(false)
    }));
    harness.state_mut().set_split_options_for_test(
        SplitModeUi::Ranges,
        vec![(1, 3)],
        false,
        "1",
        "1",
        SplitSizeUnit::Mb,
        true,
    );
    harness.step();
    harness.step();
    assert!(harness.state_mut().start_run(), "compress run must start");
    wait_for_result(&mut harness, "T-ORG-02");
    let part = dir2.path().join("spike-b-base-3page-split.pdf");
    assert!(part.exists(), "compressed part missing");
    assert_eq!(page_count(&part), 3);
    let size = std::fs::metadata(&part).expect("part metadata").len();
    assert!(
        size <= input_size,
        "compressed part ({size} B) must not exceed the input ({input_size} B)"
    );
}

/// M17 Organize (T-ORG-03): the editor starts as the identity list
/// (4 pages), duplicate + rotate + move + insert blank compose, and
/// the run writes one file with 6 pages in the edited order.
#[test]
fn organize_editor_run_reorders_rotates_duplicates() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "text-4rot.pdf");
    let mut harness = harness_800x500();
    harness.step();
    {
        let app = harness.state_mut();
        app.use_test_settings(dir.path().join("settings.json"));
        app.use_test_usage(dir.path().join("usage.json"));
        app.set_output_dir_for_test(dir.path().to_path_buf());
        app.open_tool("T-ORG-03");
        app.add_paths("T-ORG-03", vec![pdf.clone()]);
    }
    // Wait for the thumbnails (PDFium) when available, so the
    // evidence screenshot shows the real grid; the editor itself
    // needs no PDFium (identity list comes from lopdf).
    if std::env::var("PDFIUM_LIB").is_ok() {
        assert!(step_until(&mut harness, Duration::from_secs(20), |app| {
            app.page_thumb_count(&pdf) == 4
        }));
    }
    harness.step();
    harness.step();
    assert_eq!(
        harness.state().organize_entries_for_test().len(),
        4,
        "editor must start as the 4-page identity list"
    );
    scroll_down(&mut harness, 2);
    save_shot(&mut harness, "m17-organize-editor.png");

    // Duplicate page 1 (copy lands immediately after the original),
    // rotate the new page 2 once, move the last page to the front,
    // insert a blank page after the front page.
    harness.state_mut().organize_duplicate_entry(0);
    harness.step();
    assert_eq!(harness.state().organize_entries_for_test().len(), 5);
    save_shot(&mut harness, "m17-organize-editor-duplicate.png");
    harness.state_mut().organize_rotate_entry(1);
    harness.state_mut().organize_move_entry(4, 0);
    harness.state_mut().organize_insert_blank_after(Some(0));
    harness.step();
    let entries = harness.state().organize_entries_for_test().to_vec();
    assert_eq!(entries.len(), 6, "4 + duplicate + blank = 6 entries");
    assert!(
        matches!(entries[1], OrganizeEditorEntry::Blank { .. }),
        "blank page must sit after the front page"
    );
    // The rotated duplicate (page 1, 1 turn) is now at index 3:
    // move(4, 0) shifted the duplicated pair right by one, and the
    // blank insert shifted them right again.
    assert!(
        matches!(
            entries[3],
            OrganizeEditorEntry::Page { page: 1, turns: 1, .. }
        ),
        "rotated duplicate must be at index 3, got {entries:?}"
    );

    assert!(harness.state_mut().start_run(), "organize run must start");
    wait_for_result(&mut harness, "T-ORG-03");
    let out = dir.path().join("text-4rot-organized.pdf");
    assert!(out.exists(), "organized output missing: {}", out.display());
    assert_eq!(page_count(&out), 6);
}

/// M17 Organize (T-ORG-03 rule 10): deleting every page disables
/// the run; undo brings the pages back and the run is allowed again.
#[test]
fn organize_delete_all_disables_run_and_undo_restores() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "text-4rot.pdf");
    let mut harness = harness_800x500();
    harness.step();
    {
        let app = harness.state_mut();
        app.use_test_settings(dir.path().join("settings.json"));
        app.use_test_usage(dir.path().join("usage.json"));
        app.set_output_dir_for_test(dir.path().to_path_buf());
        app.open_tool("T-ORG-03");
        app.add_paths("T-ORG-03", vec![pdf.clone()]);
    }
    harness.step();
    harness.step();
    assert_eq!(harness.state().organize_entries_for_test().len(), 4);
    for _ in 0..4 {
        harness.state_mut().organize_delete_entry(0);
    }
    harness.step();
    assert!(harness.state().organize_entries_for_test().is_empty());
    assert!(
        !harness.state_mut().start_run(),
        "run with all pages deleted must be refused"
    );
    // The reason shows in the panel and beside the Run button, so
    // assert presence, not uniqueness.
    assert!(
        harness
            .query_all_by_label_contains("All pages were deleted")
            .count()
            >= 1,
        "the disabled-run reason must be visible in the panel"
    );
    // Undo four times restores the identity list.
    for _ in 0..4 {
        assert!(harness.state_mut().organize_undo(), "undo must succeed");
    }
    harness.step();
    assert_eq!(harness.state().organize_entries_for_test().len(), 4);
    assert!(
        harness.state_mut().start_run(),
        "run must be allowed again after undo"
    );
    harness.state_mut().cancel_run();
}

/// M17 Organize: Duplicate & Organize (T-ORG-04) shares the same
/// editor — identity list, screenshot, and a run that writes the
/// 4-page file unchanged.
#[test]
fn organize_editor_shared_by_duplicate_tool() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "text-4rot.pdf");
    let mut harness = harness_800x500();
    harness.step();
    {
        let app = harness.state_mut();
        app.use_test_settings(dir.path().join("settings.json"));
        app.use_test_usage(dir.path().join("usage.json"));
        app.set_output_dir_for_test(dir.path().to_path_buf());
        app.open_tool("T-ORG-04");
        app.add_paths("T-ORG-04", vec![pdf.clone()]);
    }
    if std::env::var("PDFIUM_LIB").is_ok() {
        assert!(step_until(&mut harness, Duration::from_secs(20), |app| {
            app.page_thumb_count(&pdf) == 4
        }));
    }
    harness.step();
    harness.step();
    assert_eq!(
        harness.state().organize_entries_for_test().len(),
        4,
        "T-ORG-04 editor must start as the 4-page identity list"
    );
    scroll_down(&mut harness, 2);
    save_shot(&mut harness, "m17-organize-editor-duplicate-tool.png");
    assert!(harness.state_mut().start_run(), "T-ORG-04 run must start");
    wait_for_result(&mut harness, "T-ORG-04");
    let out = dir.path().join("text-4rot-organized.pdf");
    assert!(out.exists(), "organized output missing: {}", out.display());
    assert_eq!(page_count(&out), 4);
}
