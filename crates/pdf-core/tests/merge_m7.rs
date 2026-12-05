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

//! M7 merge tests (architecture-spec §9.2).
//!
//! Round-trip rule: "no error" is NOT a passing test — every merged
//! output is re-parsed (lopdf, and pdfium-render when `PDFIUM_LIB`
//! points at a library) and its page count, text markers, and stored
//! rotations are checked. All outputs go to a fresh tempdir; no test
//! touches a real user file.
//!
//! Fixtures are the repo `fixtures/spike-b-*.pdf` files (see
//! `fixtures/MANIFEST.md`). Run pdfium-backed checks with:
//!
//! ```sh
//! PDFIUM_LIB=$PWD/spikes/spike-d-pdfium/pdfium/lib/libpdfium.so \
//!   cargo test -p pdf-core --test merge_m7
//! ```
//!
//! Without `PDFIUM_LIB` the pdfium checks are skipped (not failed),
//! exactly like `tests/render_smoke.rs`.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use lopdf::Document;
use pdf_core::error::Error;
use pdf_core::{merge_pdfs, open_and_validate};

/// SHA-256 of merging `spike-b-base-2page.pdf` + `spike-b-base-3page.pdf`
/// (in that order) with this implementation.
///
/// Pinned to this implementation (lopdf 0.47.0 deterministic output —
/// spike B proved the same merge byte-identical across runs). If the
/// merge code changes, this hash changes and the test fails on purpose:
/// update it only after confirming the new output is still correct.
const GOLDEN_2PLUS3_SHA256: &str =
    "8eb99981accca1c802b09b60959ed6d2c08d56d66cc5f404a5068188b6b359c5";

/// SHA-256 published by spike B (docs/spike-b-lopdf.md §2) for merging
/// `spike-b-base-3page.pdf` + `spike-b-base-2page.pdf` (in that order).
/// Our merge must reproduce those exact bytes.
const SPIKE_B_3PLUS2_SHA256: &str =
    "c1b858b157e82c1a264153cfdd3852b01620469e46da9bcbd509575f24dccbbf";

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name)
}

struct MergeRun {
    // Kept alive so the tempdir is not deleted while the test reads it.
    #[allow(dead_code)]
    dir: tempfile::TempDir,
    output: PathBuf,
    progress_calls: Vec<(usize, usize)>,
}

fn run_merge(
    inputs: &[&Path],
    cancel: &AtomicBool,
) -> (MergeRun, std::result::Result<pdf_core::MergeOutcome, Error>) {
    let dir = tempfile::tempdir().expect("create tempdir");
    let output = dir.path().join("merged.pdf");
    let mut calls = Vec::new();
    let result = {
        let mut progress = |done: usize, total: usize| calls.push((done, total));
        merge_pdfs(inputs, &output, &mut progress, cancel)
    };
    (
        MergeRun {
            dir,
            output,
            progress_calls: calls,
        },
        result,
    )
}

/// Re-parse with lopdf: (page count, concatenated text, stored /Rotate
/// per page in page order, defaulting to 0 when absent).
fn lopdf_check(path: &Path) -> (usize, String, Vec<i64>) {
    let doc = Document::load(path).expect("re-parse merged output with lopdf");
    let pages = doc.get_pages();
    let count = pages.len();
    let numbers: Vec<u32> = (1..=count as u32).collect();
    let text = doc
        .extract_text(&numbers)
        .expect("extract text from merged output");
    let rotations: Vec<i64> = pages
        .values()
        .map(|pid| {
            doc.get_dictionary(*pid)
                .and_then(|d| d.get(b"Rotate"))
                .and_then(|o| o.as_i64())
                .unwrap_or(0)
        })
        .collect();
    (count, text, rotations)
}

/// pdfium-render page count via `pdf-core::render`, or `None` (with a
/// SKIP note) when no PDFium library is configured.
fn pdfium_page_count_if_available(path: &Path) -> Option<usize> {
    if std::env::var("PDFIUM_LIB").is_err() {
        eprintln!("SKIPPED pdfium check: PDFIUM_LIB is unset");
        return None;
    }
    Some(pdf_core::render::page_count(path).expect("pdfium page_count of merged output"))
}

#[test]
fn open_valid_fixtures_reports_page_counts() {
    assert_eq!(
        open_and_validate(&fixture("spike-b-base-3page.pdf"))
            .expect("base 3-page fixture")
            .page_count,
        3
    );
    assert_eq!(
        open_and_validate(&fixture("spike-b-base-2page.pdf"))
            .expect("base 2-page fixture")
            .page_count,
        2
    );
    assert_eq!(
        open_and_validate(&fixture("spike-b-big-200page.pdf"))
            .expect("big 200-page fixture")
            .page_count,
        200
    );
}

#[test]
fn merge_two_plus_three_produces_five_pages_with_all_text() {
    let base2 = fixture("spike-b-base-2page.pdf");
    let base3 = fixture("spike-b-base-3page.pdf");
    let inputs: Vec<&Path> = vec![base2.as_path(), base3.as_path()];
    let cancel = AtomicBool::new(false);
    let (run, result) = run_merge(&inputs, &cancel);
    let outcome = result.expect("merge 2+3 should succeed");
    assert_eq!(outcome.page_count, 5);
    assert_eq!(run.progress_calls, vec![(1, 2), (2, 2)]);

    // Re-parse with lopdf: page count, text markers of both inputs,
    // rotations, and input order (delta/echo from the 2-page file come
    // before alpha/bravo/charlie from the 3-page file).
    let (count, text, rotations) = lopdf_check(&run.output);
    assert_eq!(count, 5);
    for marker in ["alpha", "bravo", "charlie", "delta", "echo"] {
        assert!(
            text.contains(marker),
            "merged text missing marker {marker:?}: {text:?}"
        );
    }
    assert_eq!(rotations, vec![0, 0, 0, 0, 0]);
    let delta = text.find("delta").expect("delta in merged text");
    let alpha = text.find("alpha").expect("alpha in merged text");
    assert!(
        delta < alpha,
        "pages must stay in input order (delta before alpha)"
    );

    // Same output re-parsed with pdfium-render.
    if let Some(pdfium_pages) = pdfium_page_count_if_available(&run.output) {
        assert_eq!(pdfium_pages, 5);
    }
}

#[test]
fn merge_three_plus_two_matches_spike_b_published_hash() {
    // Independent cross-check: spike B merged 3+2 with the same
    // algorithm and published this hash; our merge must reproduce the
    // exact same bytes.
    let base3 = fixture("spike-b-base-3page.pdf");
    let base2 = fixture("spike-b-base-2page.pdf");
    let inputs: Vec<&Path> = vec![base3.as_path(), base2.as_path()];
    let cancel = AtomicBool::new(false);
    let (run, result) = run_merge(&inputs, &cancel);
    result.expect("merge 3+2 should succeed");
    let bytes = std::fs::read(&run.output).expect("read merged output");
    assert_eq!(sha256_hex(&bytes), SPIKE_B_3PLUS2_SHA256);
}

#[test]
fn merge_is_deterministic() {
    let base2 = fixture("spike-b-base-2page.pdf");
    let base3 = fixture("spike-b-base-3page.pdf");
    let inputs: Vec<&Path> = vec![base2.as_path(), base3.as_path()];
    let cancel = AtomicBool::new(false);
    let (run1, result1) = run_merge(&inputs, &cancel);
    let (run2, result2) = run_merge(&inputs, &cancel);
    result1.expect("first merge");
    result2.expect("second merge");
    let bytes1 = std::fs::read(&run1.output).expect("read first merge");
    let bytes2 = std::fs::read(&run2.output).expect("read second merge");
    assert_eq!(bytes1, bytes2, "same merge twice must be byte-identical");
    assert_eq!(sha256_hex(&bytes1), sha256_hex(&bytes2));
    println!("deterministic merge sha256: {}", sha256_hex(&bytes1));
}

#[test]
fn merge_golden_sha256() {
    let base2 = fixture("spike-b-base-2page.pdf");
    let base3 = fixture("spike-b-base-3page.pdf");
    let inputs: Vec<&Path> = vec![base2.as_path(), base3.as_path()];
    let cancel = AtomicBool::new(false);
    let (run, result) = run_merge(&inputs, &cancel);
    result.expect("merge 2+3 should succeed");
    let bytes = std::fs::read(&run.output).expect("read merged output");
    let hash = sha256_hex(&bytes);
    println!("golden 2+3 merge sha256: {hash}");
    assert_eq!(hash, GOLDEN_2PLUS3_SHA256);
}

#[test]
fn merge_same_file_twice_doubles_pages() {
    let base3 = fixture("spike-b-base-3page.pdf");
    let inputs: Vec<&Path> = vec![base3.as_path(), base3.as_path()];
    let cancel = AtomicBool::new(false);
    let (run, result) = run_merge(&inputs, &cancel);
    let outcome = result.expect("merge same file twice should succeed");
    assert_eq!(outcome.page_count, 6);
    let (count, text, _) = lopdf_check(&run.output);
    assert_eq!(count, 6);
    assert_eq!(
        text.matches("alpha").count(),
        2,
        "page 1 of the input must appear twice: {text:?}"
    );
}

#[test]
fn merge_preserves_stored_rotation() {
    let rotated = fixture("spike-b-rotated-4page.pdf");
    let inputs: Vec<&Path> = vec![rotated.as_path()];
    let cancel = AtomicBool::new(false);
    let (run, result) = run_merge(&inputs, &cancel);
    result.expect("merge rotated fixture");
    let (count, _, rotations) = lopdf_check(&run.output);
    assert_eq!(count, 4);
    assert_eq!(rotations, vec![90, 180, 270, 0]);
}

#[test]
fn merge_cancel_after_first_file_returns_cancelled() {
    let base2 = fixture("spike-b-base-2page.pdf");
    let big = fixture("spike-b-big-200page.pdf");
    let inputs: Vec<&Path> = vec![base2.as_path(), big.as_path()];
    let dir = tempfile::tempdir().expect("create tempdir");
    let output = dir.path().join("merged.pdf");
    let cancel = AtomicBool::new(false);
    let mut calls: Vec<(usize, usize)> = Vec::new();
    let result = {
        let cancel_ref = &cancel;
        let mut progress = |done: usize, total: usize| {
            calls.push((done, total));
            if done == 1 {
                cancel_ref.store(true, Ordering::SeqCst);
            }
        };
        merge_pdfs(&inputs, &output, &mut progress, &cancel)
    };
    let err = result.expect_err("merge must be cancelled after the first file");
    assert!(
        matches!(err, Error::Cancelled),
        "expected Cancelled, got {err:?}"
    );
    assert_eq!(err.kind(), "cancelled");
    assert_eq!(calls, vec![(1, 2)]);
    assert!(
        !output.exists(),
        "cancelled merge must not write any output"
    );
}

#[test]
fn merge_cancel_before_start_returns_cancelled_immediately() {
    let base2 = fixture("spike-b-base-2page.pdf");
    let inputs: Vec<&Path> = vec![base2.as_path()];
    let dir = tempfile::tempdir().expect("create tempdir");
    let output = dir.path().join("merged.pdf");
    let cancel = AtomicBool::new(true);
    let mut calls: Vec<(usize, usize)> = Vec::new();
    let result = merge_pdfs(
        &inputs,
        &output,
        &mut |done, total| calls.push((done, total)),
        &cancel,
    );
    let err = result.expect_err("pre-cancelled merge must fail");
    assert!(
        matches!(err, Error::Cancelled),
        "expected Cancelled, got {err:?}"
    );
    assert!(
        calls.is_empty(),
        "no progress on an immediately-cancelled merge"
    );
    assert!(!output.exists());
}

#[test]
fn open_missing_file_is_io_error() {
    let missing = fixture("does-not-exist.pdf");
    let err = open_and_validate(&missing).expect_err("missing file must fail");
    assert!(matches!(err, Error::Io(_)), "expected Io, got {err:?}");
    assert_eq!(err.kind(), "io");

    // Merge fails fast on a missing input and writes nothing.
    let base2 = fixture("spike-b-base-2page.pdf");
    let inputs: Vec<&Path> = vec![base2.as_path(), missing.as_path()];
    let dir = tempfile::tempdir().expect("create tempdir");
    let output = dir.path().join("merged.pdf");
    let cancel = AtomicBool::new(false);
    let mut calls: Vec<(usize, usize)> = Vec::new();
    let result = merge_pdfs(
        &inputs,
        &output,
        &mut |done, total| calls.push((done, total)),
        &cancel,
    );
    let err = result.expect_err("merge with a missing input must fail");
    assert!(matches!(err, Error::Io(_)), "expected Io, got {err:?}");
    assert!(calls.is_empty(), "no progress before fail-fast validation");
    assert!(!output.exists());
}

#[test]
fn open_truncated_is_unparseable_not_panic() {
    let err =
        open_and_validate(&fixture("spike-b-truncated.pdf")).expect_err("truncated file must fail");
    assert!(
        matches!(err, Error::Unparseable { .. }),
        "expected Unparseable, got {err:?}"
    );
    assert_eq!(err.kind(), "unparseable");
}

#[test]
fn open_zero_page_is_empty_document() {
    let err =
        open_and_validate(&fixture("spike-b-zero-page.pdf")).expect_err("zero-page file must fail");
    assert!(
        matches!(err, Error::EmptyDocument { .. }),
        "expected EmptyDocument, got {err:?}"
    );
    assert_eq!(err.kind(), "empty_document");
}

#[test]
fn open_non_pdf_and_empty_files_are_not_pdf() {
    let dir = tempfile::tempdir().expect("create tempdir");
    let txt = dir.path().join("not-a-pdf.pdf");
    std::fs::write(&txt, b"This is plain text, not a PDF file.\n").expect("write text file");
    let err = open_and_validate(&txt).expect_err("plain-text file must fail");
    assert!(
        matches!(err, Error::NotPdf { .. }),
        "expected NotPdf, got {err:?}"
    );
    assert_eq!(err.kind(), "not_pdf");

    let empty = dir.path().join("empty.pdf");
    std::fs::write(&empty, b"").expect("write empty file");
    let err = open_and_validate(&empty).expect_err("empty file must fail");
    assert!(
        matches!(err, Error::NotPdf { .. }),
        "expected NotPdf, got {err:?}"
    );
}

#[test]
fn open_broken_xref_recovers_as_valid() {
    // lopdf rebuilds the xref table; all content intact (spike B §3).
    // A validated recovery is a valid document, not an error.
    let info = open_and_validate(&fixture("spike-b-broken-xref.pdf"))
        .expect("broken-xref file must recover");
    assert_eq!(info.page_count, 3);
    assert!(!info.encrypted);
}

#[test]
fn open_deeply_nested_catalog_is_empty_document() {
    // The unparsable catalog is dropped by lopdf, leaving a 0-page
    // shell: EmptyDocument, never a panic or stack overflow (spike B §3,
    // GHSA-6fj4-rcr3-r7rr).
    let err = open_and_validate(&fixture("spike-b-nested-20000.pdf"))
        .expect_err("deeply-nested file must fail");
    assert!(
        matches!(err, Error::EmptyDocument { .. }),
        "expected EmptyDocument, got {err:?}"
    );
}

// --- SHA-256 (test-only helper) ---
//
// Implemented here instead of adding a `sha2` dev-dependency: the task's
// file ownership covers only the pdf-core sources and this test file,
// not `crates/pdf-core/Cargo.toml`. Verified against the FIPS 180-4
// known vectors below, and independently cross-checked by
// `merge_three_plus_two_matches_spike_b_published_hash` (spike B's
// published hash was computed with an independent implementation).

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

fn sha256_hex(data: &[u8]) -> String {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    let bitlen = (data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bitlen.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = String::with_capacity(64);
    for word in h {
        out.push_str(&format!("{word:08x}"));
    }
    out
}

#[test]
fn sha256_helper_matches_known_vectors() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}
