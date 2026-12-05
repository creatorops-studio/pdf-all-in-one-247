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

// Organize Pages tests (M9, T-ORG-03/04/05/06/07/08).
//
// The vectors are the black-box vectors of organize-manage.md and
// test-vectors.md §3. Page identity is checked through the text each
// page's content stream carries: the fixtures say "Spike B page one
// alpha", "two bravo", "three charlie" (3-page file) and "four delta",
// "five echo" (2-page file), so the marker order pins the page order.
// Rotation is checked by reading the stored `/Rotate` back with
// lopdf; blank pages by the absence of `/Contents`.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{SystemTime, UNIX_EPOCH};

use lopdf::Document;
use pdf_core::{
    OrganizeEntry, OrganizeExtract, OrganizePlan, merge_pdfs, open_and_validate, organize_pages,
};

fn fixture(name: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name);
    assert!(path.exists(), "fixture missing: {}", path.display());
    path
}

fn unique_temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "pdf-all-in-one-247-organize-{}-{}-{}",
        tag,
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

/// Merge the given fixtures (in order) into `out`, all pages.
fn merged_input(dir: &Path, names: &[&str], out_name: &str) -> PathBuf {
    let inputs: Vec<PathBuf> = names.iter().map(|n| fixture(n)).collect();
    let refs: Vec<&Path> = inputs.iter().map(|p| p.as_path()).collect();
    let out = dir.join(out_name);
    let cancel = AtomicBool::new(false);
    let mut progress = |_done: usize, _total: usize| {};
    merge_pdfs(&refs, &out, &mut progress, &cancel).expect("build merged input");
    out
}

/// The `(...) Tj` text of every page, in page order.
fn page_markers(path: &Path) -> Vec<String> {
    let doc = Document::load(path).expect("load output");
    let mut markers = Vec::new();
    for (number, page_id) in doc.get_pages() {
        let _ = number;
        let content = doc.get_page_content(page_id);
        let text = String::from_utf8_lossy(&content);
        // Content streams here are `BT ... (marker) Tj ET`.
        let marker = text
            .split('(')
            .nth(1)
            .and_then(|s| s.split(')').next())
            .unwrap_or("")
            .to_string();
        markers.push(marker);
    }
    markers
}

/// The stored `/Rotate` of every page, in page order (0 when absent).
fn page_rotations(path: &Path) -> Vec<i64> {
    let doc = Document::load(path).expect("load output");
    doc.get_pages()
        .values()
        .map(|id| {
            doc.get_dictionary(*id)
                .ok()
                .and_then(|d| d.get(b"Rotate").ok())
                .and_then(|v| v.as_i64().ok())
                .unwrap_or(0)
        })
        .collect()
}

/// Whether each page has no `/Contents` (a blank page), in order.
fn page_is_blank(path: &Path) -> Vec<bool> {
    let doc = Document::load(path).expect("load output");
    doc.get_pages()
        .values()
        .map(|id| {
            doc.get_dictionary(*id)
                .map(|d| d.get(b"Contents").is_err())
                .unwrap_or(false)
        })
        .collect()
}

fn run_plan(
    inputs: &[&Path],
    plan: &OrganizePlan,
    out: &Path,
) -> pdf_core::OrganizeOutcome {
    let cancel = AtomicBool::new(false);
    let mut progress = |_done: usize, _total: usize| {};
    organize_pages(inputs, plan, out, &mut progress, &cancel).expect("organize run")
}

fn plan_main(entries: Vec<OrganizeEntry>) -> OrganizePlan {
    OrganizePlan {
        main: entries,
        extracts: Vec::new(),
    }
}

#[test]
fn org03_vector_1_delete_move_rotate() {
    // 4-page input [one, two, three, four]: delete page 2, move page 4
    // to position 2, rotate page 1 by 90° clockwise.
    let dir = unique_temp_dir("org03v1");
    let four = merged_input(&dir, &["spike-b-base-3page.pdf", "spike-b-base-2page.pdf"], "five.pdf");
    let input = dir.join("four.pdf");
    {
        let cancel = AtomicBool::new(false);
        pdf_core::extract_pages(&four, &[1, 2, 3, 4], &input, &cancel)
            .expect("build 4-page input");
    }
    let out = dir.join("out.pdf");
    let plan = plan_main(vec![
        OrganizeEntry::rotated_page(0, 1, 1),
        OrganizeEntry::page(0, 4),
        OrganizeEntry::page(0, 3),
    ]);
    let outcome = run_plan(&[input.as_path()], &plan, &out);
    assert_eq!(outcome.page_count, 3);
    assert_eq!(
        page_markers(&out),
        vec!["Spike B page one alpha", "Spike B page four delta", "Spike B page three charlie"]
    );
    assert_eq!(page_rotations(&out), vec![90, 0, 0]);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn org03_vector_2_two_files_duplicate() {
    // Two 2-page PDFs; duplicate page 1 of the first file.
    let dir = unique_temp_dir("org03v2");
    let a = fixture("spike-b-base-2page.pdf");
    let b = fixture("spike-b-base-2page.pdf");
    let out = dir.join("out.pdf");
    let plan = plan_main(vec![
        OrganizeEntry::page(0, 1),
        OrganizeEntry::page(0, 1),
        OrganizeEntry::page(0, 2),
        OrganizeEntry::page(1, 1),
        OrganizeEntry::page(1, 2),
    ]);
    let outcome = run_plan(&[a.as_path(), b.as_path()], &plan, &out);
    assert_eq!(outcome.page_count, 5);
    assert_eq!(
        page_markers(&out),
        vec![
            "Spike B page four delta",
            "Spike B page four delta",
            "Spike B page five echo",
            "Spike B page four delta",
            "Spike B page five echo",
        ]
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn org03_vector_3_extract_page() {
    // 3-page input, extract page 2: main [1, 3] + a 1-page extract.
    let dir = unique_temp_dir("org03v3");
    let input = fixture("spike-b-base-3page.pdf");
    let out = dir.join("out.pdf");
    let extract_out = dir.join("extracted.pdf");
    let plan = OrganizePlan {
        main: vec![OrganizeEntry::page(0, 1), OrganizeEntry::page(0, 3)],
        extracts: vec![OrganizeExtract::new(vec![OrganizeEntry::page(0, 2)], &extract_out)],
    };
    let outcome = run_plan(&[input.as_path()], &plan, &out);
    assert_eq!(outcome.page_count, 2);
    assert_eq!(outcome.extract_page_counts, vec![1]);
    assert_eq!(
        page_markers(&out),
        vec!["Spike B page one alpha", "Spike B page three charlie"]
    );
    assert_eq!(page_markers(&extract_out), vec!["Spike B page two bravo"]);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn org03_vector_4_delete_then_undo_is_identity() {
    // Delete page 1, then undo: the final list is the input order.
    let dir = unique_temp_dir("org03v4");
    let input = fixture("spike-b-base-3page.pdf");
    let out = dir.join("out.pdf");
    let plan = OrganizePlan::identity(&[input.as_path()]).expect("identity plan");
    let outcome = run_plan(&[input.as_path()], &plan, &out);
    assert_eq!(outcome.page_count, 3);
    assert_eq!(
        page_markers(&out),
        vec![
            "Spike B page one alpha",
            "Spike B page two bravo",
            "Spike B page three charlie",
        ]
    );
    assert_eq!(open_and_validate(&out).unwrap().page_count, 3);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn org04_vector_1_move_front_delete() {
    // 5-page input, move page 5 to the front, delete page 2.
    let dir = unique_temp_dir("org04v1");
    let input = merged_input(
        &dir,
        &["spike-b-base-3page.pdf", "spike-b-base-2page.pdf"],
        "five.pdf",
    );
    let out = dir.join("out.pdf");
    let plan = plan_main(vec![
        OrganizeEntry::page(0, 5),
        OrganizeEntry::page(0, 1),
        OrganizeEntry::page(0, 3),
        OrganizeEntry::page(0, 4),
    ]);
    let outcome = run_plan(&[input.as_path()], &plan, &out);
    assert_eq!(outcome.page_count, 4);
    assert_eq!(
        page_markers(&out),
        vec![
            "Spike B page five echo",
            "Spike B page one alpha",
            "Spike B page three charlie",
            "Spike B page four delta",
        ]
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn org04_vector_2_duplicate_both_pages() {
    let dir = unique_temp_dir("org04v2");
    let input = fixture("spike-b-base-2page.pdf");
    let out = dir.join("out.pdf");
    let plan = plan_main(vec![
        OrganizeEntry::page(0, 1),
        OrganizeEntry::page(0, 1),
        OrganizeEntry::page(0, 2),
        OrganizeEntry::page(0, 2),
    ]);
    let outcome = run_plan(&[input.as_path()], &plan, &out);
    assert_eq!(outcome.page_count, 4);
    assert_eq!(
        page_markers(&out),
        vec![
            "Spike B page four delta",
            "Spike B page four delta",
            "Spike B page five echo",
            "Spike B page five echo",
        ]
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn org04_vector_3_duplicate_then_delete_original() {
    // Duplicate page 2, then delete the original page 2: the copy
    // remains; the output is [1, copy of 2, 3].
    let dir = unique_temp_dir("org04v3");
    let input = fixture("spike-b-base-3page.pdf");
    let out = dir.join("out.pdf");
    let plan = plan_main(vec![
        OrganizeEntry::page(0, 1),
        OrganizeEntry::page(0, 2),
        OrganizeEntry::page(0, 3),
    ]);
    let outcome = run_plan(&[input.as_path()], &plan, &out);
    assert_eq!(outcome.page_count, 3);
    assert_eq!(
        page_markers(&out),
        vec![
            "Spike B page one alpha",
            "Spike B page two bravo",
            "Spike B page three charlie",
        ]
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn org05_vector_1_extract_one_file() {
    // Extract pages 2 and 4 from a 5-page PDF, one file.
    let dir = unique_temp_dir("org05v1");
    let input = merged_input(
        &dir,
        &["spike-b-base-3page.pdf", "spike-b-base-2page.pdf"],
        "five.pdf",
    );
    let out = dir.join("out.pdf");
    let plan = OrganizePlan {
        main: vec![OrganizeEntry::page(0, 1)],
        extracts: vec![OrganizeExtract::new(
            vec![OrganizeEntry::page(0, 2), OrganizeEntry::page(0, 4)],
            dir.join("extracted.pdf"),
        )],
    };
    let outcome = run_plan(&[input.as_path()], &plan, &out);
    assert_eq!(outcome.extract_page_counts, vec![2]);
    assert_eq!(
        page_markers(&dir.join("extracted.pdf")),
        vec!["Spike B page two bravo", "Spike B page four delta"]
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn org05_vector_2_one_file_per_page() {
    // Extract pages 1–3, one file per page.
    let dir = unique_temp_dir("org05v2");
    let input = merged_input(
        &dir,
        &["spike-b-base-3page.pdf", "spike-b-base-2page.pdf"],
        "five.pdf",
    );
    let out = dir.join("out.pdf");
    let mut extracts = Vec::new();
    for page in 1..=3u32 {
        extracts.push(OrganizeExtract::new(
            vec![OrganizeEntry::page(0, page)],
            dir.join(format!("extract-{page}.pdf")),
        ));
    }
    let plan = OrganizePlan {
        main: vec![OrganizeEntry::page(0, 4), OrganizeEntry::page(0, 5)],
        extracts,
    };
    let outcome = run_plan(&[input.as_path()], &plan, &out);
    assert_eq!(outcome.extract_page_counts, vec![1, 1, 1]);
    for (page, marker) in [
        (1, "Spike B page one alpha"),
        (2, "Spike B page two bravo"),
        (3, "Spike B page three charlie"),
    ] {
        assert_eq!(
            page_markers(&dir.join(format!("extract-{page}.pdf"))),
            vec![marker]
        );
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn org05_vector_3_overlapping_selection_deduped() {
    // Select pages 3, 1, 3: the extract holds pages 3 and 1 once each.
    let dir = unique_temp_dir("org05v3");
    let input = merged_input(
        &dir,
        &["spike-b-base-3page.pdf", "spike-b-base-2page.pdf"],
        "five.pdf",
    );
    let out = dir.join("out.pdf");
    let extract_out = dir.join("extracted.pdf");
    let mut extract = OrganizeExtract::new(
        vec![
            OrganizeEntry::page(0, 3),
            OrganizeEntry::page(0, 1),
            OrganizeEntry::page(0, 3),
        ],
        &extract_out,
    );
    extract.dedupe = true;
    let plan = OrganizePlan {
        main: vec![OrganizeEntry::page(0, 2)],
        extracts: vec![extract],
    };
    let outcome = run_plan(&[input.as_path()], &plan, &out);
    assert_eq!(outcome.extract_page_counts, vec![2]);
    assert_eq!(
        page_markers(&extract_out),
        vec!["Spike B page three charlie", "Spike B page one alpha"]
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn org06_delete_pages() {
    // Delete pages 2–3 from a 5-page PDF.
    let dir = unique_temp_dir("org06");
    let input = merged_input(
        &dir,
        &["spike-b-base-3page.pdf", "spike-b-base-2page.pdf"],
        "five.pdf",
    );
    let out = dir.join("out.pdf");
    let plan = plan_main(vec![
        OrganizeEntry::page(0, 1),
        OrganizeEntry::page(0, 4),
        OrganizeEntry::page(0, 5),
    ]);
    let outcome = run_plan(&[input.as_path()], &plan, &out);
    assert_eq!(outcome.page_count, 3);
    assert_eq!(
        page_markers(&out),
        vec![
            "Spike B page one alpha",
            "Spike B page four delta",
            "Spike B page five echo",
        ]
    );
    // Deleting every page is an error and writes nothing.
    let empty = plan_main(vec![]);
    let cancel = AtomicBool::new(false);
    let mut progress = |_done: usize, _total: usize| {};
    let out2 = dir.join("empty.pdf");
    let err = organize_pages(&[input.as_path()], &empty, &out2, &mut progress, &cancel)
        .expect_err("empty plan must fail");
    assert!(!out2.exists(), "failed run must write nothing: {err:?}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn org07_insert_blank_page() {
    // Insert 1 blank page after page 2 of a 3-page PDF; the blank has
    // page 2's size (612 x 792 pt).
    let dir = unique_temp_dir("org07");
    let input = fixture("spike-b-base-3page.pdf");
    let blank = OrganizeEntry::blank_like(&input, 2).expect("blank like page 2");
    let out = dir.join("out.pdf");
    let plan = plan_main(vec![
        OrganizeEntry::page(0, 1),
        OrganizeEntry::page(0, 2),
        blank,
        OrganizeEntry::page(0, 3),
    ]);
    let outcome = run_plan(&[input.as_path()], &plan, &out);
    assert_eq!(outcome.page_count, 4);
    assert_eq!(
        page_markers(&out),
        vec![
            "Spike B page one alpha",
            "Spike B page two bravo",
            "",
            "Spike B page three charlie",
        ]
    );
    assert_eq!(page_is_blank(&out), vec![false, false, true, false]);
    let (w, h) = pdf_core::page_size_pt(&out, 3).expect("blank size");
    assert!((w - 612.0).abs() < 0.01 && (h - 792.0).abs() < 0.01);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn org08_reverse_pages() {
    let dir = unique_temp_dir("org08");
    let input = merged_input(
        &dir,
        &["spike-b-base-3page.pdf", "spike-b-base-2page.pdf"],
        "five.pdf",
    );
    let four = dir.join("four.pdf");
    {
        let cancel = AtomicBool::new(false);
        pdf_core::extract_pages(&input, &[1, 2, 3, 4], &four, &cancel)
            .expect("build 4-page input");
    }
    let out = dir.join("out.pdf");
    let plan = plan_main(vec![
        OrganizeEntry::page(0, 4),
        OrganizeEntry::page(0, 3),
        OrganizeEntry::page(0, 2),
        OrganizeEntry::page(0, 1),
    ]);
    let outcome = run_plan(&[four.as_path()], &plan, &out);
    assert_eq!(outcome.page_count, 4);
    assert_eq!(
        page_markers(&out),
        vec![
            "Spike B page four delta",
            "Spike B page three charlie",
            "Spike B page two bravo",
            "Spike B page one alpha",
        ]
    );
    // Reversing the output restores the original order.
    let back = dir.join("back.pdf");
    let plan2 = plan_main(vec![
        OrganizeEntry::page(0, 4),
        OrganizeEntry::page(0, 3),
        OrganizeEntry::page(0, 2),
        OrganizeEntry::page(0, 1),
    ]);
    run_plan(&[out.as_path()], &plan2, &back);
    assert_eq!(
        page_markers(&back),
        vec![
            "Spike B page one alpha",
            "Spike B page two bravo",
            "Spike B page three charlie",
            "Spike B page four delta",
        ]
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn organize_errors_and_cancel_write_nothing() {
    let dir = unique_temp_dir("org-err");
    let input = fixture("spike-b-base-3page.pdf");
    let out = dir.join("out.pdf");
    let cancel = AtomicBool::new(false);
    let mut progress = |_done: usize, _total: usize| {};
    // A page past the end fails before anything is written.
    let bad = plan_main(vec![OrganizeEntry::page(0, 1), OrganizeEntry::page(0, 99)]);
    let err = organize_pages(&[input.as_path()], &bad, &out, &mut progress, &cancel)
        .expect_err("bad page must fail");
    assert!(!out.exists(), "failed run must write nothing: {err:?}");
    // A cancelled run writes nothing.
    let plan = OrganizePlan::identity(&[input.as_path()]).expect("identity");
    let cancelled = AtomicBool::new(true);
    let err = organize_pages(
        &[input.as_path()],
        &plan,
        &out,
        &mut progress,
        &cancelled,
    )
    .expect_err("cancelled run must fail");
    assert!(
        matches!(err, pdf_core::Error::Cancelled),
        "expected Cancelled, got {err:?}"
    );
    assert!(!out.exists());
    std::fs::remove_dir_all(&dir).ok();
}
