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

//! M17 split tests (T-ORG-02): the range-text parser's rejections,
//! the fixed-count / every-page plans, the new max-size mode
//! (`SplitMode::MaxSizeBytes`) — including the proof that every
//! multi-page output file really stays under the limit — and the
//! unselected-pages helper the M17 panel warns with.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{SystemTime, UNIX_EPOCH};

use pdf_core::{
    MergeInput, PageSelection, SplitMode, compress_pdf, extract_pages, merge_pdfs_with_options,
    split_plan, split_unselected_pages,
};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name)
}

/// Build the 10-page fixture (3+2+3+2) in `dir`; returns its path.
/// Same construction as `split_m8.rs`: pages 1–3 alpha/bravo/charlie,
/// p4 delta, p5 echo, p6 alpha, p7 bravo, p8 charlie, p9 delta, p10 echo.
fn ten_page_fixture(dir: &Path) -> PathBuf {
    let base3 = fixture("spike-b-base-3page.pdf");
    let base2 = fixture("spike-b-base-2page.pdf");
    let inputs = vec![
        MergeInput::all(&base3),
        MergeInput::all(&base2),
        MergeInput::all(&base3),
        MergeInput::all(&base2),
    ];
    let output = dir.join("ten.pdf");
    let cancel = AtomicBool::new(false);
    let mut noop = |_, _| {};
    merge_pdfs_with_options(
        &inputs,
        &pdf_core::MergeOptions::default(),
        &output,
        &mut noop,
        &cancel,
    )
    .expect("build 10-page fixture");
    assert_eq!(
        pdf_core::open_and_validate(&output)
            .expect("validate 10-page fixture")
            .page_count,
        10
    );
    output
}

fn unique_temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "pdf-all-in-one-247-split-m17-{}-{}-{}",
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

/// Size of each page of `input` written alone (the same measurement
/// the max-size planner uses).
fn single_page_sizes(input: &Path, dir: &Path) -> Vec<u64> {
    let cancel = AtomicBool::new(false);
    let count = pdf_core::open_and_validate(input)
        .expect("validate input")
        .page_count;
    (1..=count)
        .map(|page| {
            let probe = dir.join(format!("probe-{page}.pdf"));
            extract_pages(input, &[page as u32], &probe, &cancel).expect("extract single page");
            std::fs::metadata(&probe).expect("probe metadata").len()
        })
        .collect()
}

#[test]
fn range_text_parse_accepts_the_documented_notation() {
    assert_eq!(
        PageSelection::parse("1-3, 5, 8-10").unwrap(),
        PageSelection::Ranges(vec![(1, 3), (5, 5), (8, 10)])
    );
    assert_eq!(
        PageSelection::parse(" 2 ").unwrap(),
        PageSelection::Ranges(vec![(2, 2)])
    );
    assert_eq!(
        PageSelection::parse("1 - 3 , 5").unwrap(),
        PageSelection::Ranges(vec![(1, 3), (5, 5)])
    );
    // Empty means "all pages" (the shared notation's rule).
    assert_eq!(PageSelection::parse("").unwrap(), PageSelection::All);
    assert_eq!(PageSelection::parse("   ").unwrap(), PageSelection::All);
}

#[test]
fn range_text_parse_rejects_bad_input() {
    // Page 0 does not exist.
    assert!(PageSelection::parse("0").is_err());
    assert!(PageSelection::parse("0-3").is_err());
    // Reversed range.
    assert!(PageSelection::parse("5-2").is_err());
    // Not a number.
    assert!(PageSelection::parse("abc").is_err());
    assert!(PageSelection::parse("1-x").is_err());
    // Empty item (double comma, trailing comma, bare dash).
    assert!(PageSelection::parse("1,,3").is_err());
    assert!(PageSelection::parse("1-3,").is_err());
    assert!(PageSelection::parse("-3").is_err());
    assert!(PageSelection::parse("3-").is_err());
    // Two dashes in one item.
    assert!(PageSelection::parse("1-3-5").is_err());
}

#[test]
fn ranges_merged_mode_is_one_file_in_listed_order() {
    let dir = unique_temp_dir("ranges-merged");
    let input = ten_page_fixture(&dir);
    let plan = split_plan(&input, &SplitMode::RangesMerged(vec![(7, 10), (1, 3)])).unwrap();
    // One file, ranges concatenated in the user's listing order —
    // not in page order (spec §T-ORG-02 behavior 5).
    assert_eq!(plan, vec![vec![7, 8, 9, 10, 1, 2, 3]]);
    // Same validation as Ranges: overlap is still an error.
    assert!(split_plan(&input, &SplitMode::RangesMerged(vec![(1, 5), (4, 8)])).is_err());
    // Same unselected warning: pages 4–6 appear in no output.
    assert_eq!(
        split_unselected_pages(&input, &SplitMode::RangesMerged(vec![(1, 3), (7, 10)])).unwrap(),
        vec![4, 5, 6]
    );
}

#[test]
fn fixed_count_and_every_page_plans() {
    let dir = unique_temp_dir("fixed-every");
    let input = ten_page_fixture(&dir);
    assert_eq!(
        split_plan(&input, &SplitMode::FixedCount(4)).unwrap(),
        vec![vec![1, 2, 3, 4], vec![5, 6, 7, 8], vec![9, 10],]
    );
    // A count above the page count is one file, not an error.
    assert_eq!(
        split_plan(&input, &SplitMode::FixedCount(99)).unwrap(),
        vec![vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10]]
    );
    assert!(split_plan(&input, &SplitMode::FixedCount(0)).is_err());
    let every = split_plan(&input, &SplitMode::EveryPage).unwrap();
    assert_eq!(every.len(), 10);
    assert!(
        every
            .iter()
            .enumerate()
            .all(|(i, p)| *p == vec![i as u32 + 1])
    );
}

#[test]
fn ranges_plan_still_rejects_overlap_and_overflow() {
    let dir = unique_temp_dir("ranges-reject");
    let input = ten_page_fixture(&dir);
    let err = split_plan(&input, &SplitMode::Ranges(vec![(1, 5), (4, 8)]))
        .expect_err("overlapping ranges must fail");
    let detail = format!("{err:?}");
    assert!(
        detail.contains("1-5") && detail.contains("4-8") && detail.contains("overlap"),
        "overlap error must name both ranges, got: {detail}"
    );
    assert!(split_plan(&input, &SplitMode::Ranges(vec![(1, 11)])).is_err());
    assert!(split_plan(&input, &SplitMode::Ranges(vec![])).is_err());
}

#[test]
fn max_size_zero_is_an_error() {
    let dir = unique_temp_dir("max-zero");
    let input = ten_page_fixture(&dir);
    assert!(split_plan(&input, &SplitMode::MaxSizeBytes(0)).is_err());
}

#[test]
fn max_size_tiny_limit_is_one_page_per_file() {
    let dir = unique_temp_dir("max-tiny");
    let input = ten_page_fixture(&dir);
    let plan = split_plan(&input, &SplitMode::MaxSizeBytes(1)).unwrap();
    assert_eq!(plan.len(), 10);
    assert!(plan.iter().all(|chunk| chunk.len() == 1));
}

#[test]
fn max_size_huge_limit_is_one_file() {
    let dir = unique_temp_dir("max-huge");
    let input = ten_page_fixture(&dir);
    let plan = split_plan(&input, &SplitMode::MaxSizeBytes(u64::MAX)).unwrap();
    assert_eq!(plan, vec![vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10]]);
}

#[test]
fn max_size_packs_greedily_in_order() {
    let dir = unique_temp_dir("max-pack");
    let input = ten_page_fixture(&dir);
    let sizes = single_page_sizes(&input, &dir);
    let biggest = *sizes.iter().max().unwrap();
    // A limit that fits two of the biggest pages but not three.
    let max = biggest * 2;
    let plan = split_plan(&input, &SplitMode::MaxSizeBytes(max)).unwrap();
    // Every page appears exactly once, in input order.
    let flat: Vec<u32> = plan.iter().flatten().copied().collect();
    assert_eq!(flat, (1..=10).collect::<Vec<u32>>());
    assert!(plan.len() > 1, "limit must force more than one file");
    assert!(plan.len() < 10, "limit must allow multi-page files");
    // A multi-page chunk's measured size never exceeds the limit;
    // a single page may exceed it (it cannot be split further).
    for chunk in &plan {
        if chunk.len() > 1 {
            let sum: u64 = chunk.iter().map(|p| sizes[(p - 1) as usize]).sum();
            assert!(sum <= max, "chunk {chunk:?} measures {sum} > {max}");
        }
    }
    // Greedy: no chunk could have taken the next page without
    // breaking the limit (unless the next page alone exceeds it).
    for window in plan.windows(2) {
        let (left, right) = (&window[0], &window[1]);
        let left_sum: u64 = left.iter().map(|p| sizes[(p - 1) as usize]).sum();
        let next = sizes[(right[0] - 1) as usize];
        if next <= max {
            assert!(
                left_sum + next > max,
                "chunk {left:?} could have taken page {} without breaking the limit",
                right[0]
            );
        }
    }
}

/// The proof the task asks for: every multi-page output file the
/// plan produces, written for real, stays under the limit — and so
/// does its compressed form (the M17 "compress while splitting"
/// toggle). A single-page output may exceed the limit; the test
/// asserts it is alone in its file then.
#[test]
fn max_size_actual_output_files_stay_under_limit() {
    let dir = unique_temp_dir("max-real");
    let input = ten_page_fixture(&dir);
    let sizes = single_page_sizes(&input, &dir);
    let biggest = *sizes.iter().max().unwrap();
    let max = biggest * 2;
    let plan = split_plan(&input, &SplitMode::MaxSizeBytes(max)).unwrap();
    assert!(plan.len() > 1, "test needs more than one output file");
    let cancel = AtomicBool::new(false);
    let mut noop = |_, _| {};
    for (index, pages) in plan.iter().enumerate() {
        let out = dir.join(format!("part-{index}.pdf"));
        let count = extract_pages(&input, pages, &out, &cancel).expect("extract max-size part");
        assert_eq!(count, pages.len());
        let real = std::fs::metadata(&out).expect("part metadata").len();
        if pages.len() > 1 {
            assert!(
                real <= max,
                "part {index} ({pages:?}) is {real} bytes, over the {max}-byte limit"
            );
        }
        // Compressed form (the split-compress toggle) is never
        // larger than the uncompressed part, so it stays under the
        // limit too.
        let compressed = dir.join(format!("part-{index}-compressed.pdf"));
        let outcome = compress_pdf(
            &out,
            &pdf_core::CompressOptions::default(),
            &compressed,
            &mut noop,
            &cancel,
        )
        .expect("compress max-size part");
        assert!(
            outcome.output_size <= real,
            "compression must not grow the file ({} > {})",
            outcome.output_size,
            real
        );
        if pages.len() > 1 {
            assert!(
                outcome.output_size <= max,
                "compressed part {index} is {} bytes, over the {max}-byte limit",
                outcome.output_size
            );
        }
    }
}

#[test]
fn unselected_pages_for_ranges() {
    let dir = unique_temp_dir("unselected");
    let input = ten_page_fixture(&dir);
    assert_eq!(
        split_unselected_pages(&input, &SplitMode::Ranges(vec![(1, 3), (7, 10)])).unwrap(),
        vec![4, 5, 6]
    );
    // Modes that cover every page report nothing unselected.
    assert!(
        split_unselected_pages(&input, &SplitMode::EveryPage)
            .unwrap()
            .is_empty()
    );
    assert!(
        split_unselected_pages(&input, &SplitMode::FixedCount(3))
            .unwrap()
            .is_empty()
    );
    assert!(
        split_unselected_pages(&input, &SplitMode::MaxSizeBytes(1))
            .unwrap()
            .is_empty()
    );
    // An invalid plan is an error, not an empty warning.
    assert!(split_unselected_pages(&input, &SplitMode::Ranges(vec![(1, 5), (4, 8)])).is_err());
}
