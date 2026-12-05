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

//! PDFium integrity tests for `pdf-core::render` (M11b, 2026-12-05).
//!
//! The smoke test of 2026-12-05 found a truncated `pdfium.dll` on the
//! boss's machine (5,566,668 B — exactly the first 73.4% of the real
//! 7,586,816 B file, byte-identical over the shared prefix) that
//! Velopack had reported as installed successfully. The app must now
//! catch that at startup instead of failing later with a bare
//! LoadLibrary error 193 (ERROR_BAD_EXE_FORMAT).
//!
//! These tests run on Linux: the hash half of the check does not bind
//! the library, so it works on any platform. The real LoadLibrary
//! branch (hash right, bind fails) can only be exercised on Windows
//! and is still open — see CHANGELOG.md (M11b, "Still open").
//!
//! Run with:
//!
//! ```sh
//! PDFIUM_LIB=$PWD/spikes/spike-d-pdfium/pdfium/lib/libpdfium.so \
//!   cargo test -p pdf-core --test render_integrity
//! ```
//!
//! `PDFIUM_LIB` is only needed for `good_library_binds_ok`; the
//! hash tests run without it.

use std::path::PathBuf;

use pdf_core::render::{
    EXPECTED_PDFIUM_LEN, EXPECTED_PDFIUM_SHA256, verify_pdfium_library,
};

/// The shipped Windows DLL, measured in spike D.
fn spike_windows_dll() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../spikes/spike-d-pdfium/pdfium/win/bin/pdfium.dll")
}

#[test]
fn corrupt_file_is_rejected_as_corrupt() {
    // A short file with plausible DLL-looking bytes: wrong size AND
    // wrong hash, like the truncated file from the smoke test.
    let dir = tempfile::tempdir().expect("tempdir");
    let bad = dir.path().join("pdfium.dll");
    let mut bytes = b"MZ".to_vec();
    bytes.resize(1024, 0);
    std::fs::write(&bad, &bytes).expect("write bad dll");

    let err = verify_pdfium_library(&bad).expect_err("short file must be rejected");
    let msg = format!("{err}");
    assert!(
        msg.contains("corrupt"),
        "error must say corrupt, got: {msg}"
    );
    assert!(
        msg.contains("expected sha256"),
        "error must show the expected hash, got: {msg}"
    );
    assert!(
        msg.contains(EXPECTED_PDFIUM_SHA256),
        "error must show the full expected hash, got: {msg}"
    );
    assert!(
        msg.contains("reinstall/repair"),
        "error must tell the user to reinstall/repair, got: {msg}"
    );
    // The message names the actual size so a truncated file is obvious.
    assert!(msg.contains("1024 B"), "error must show actual size, got: {msg}");
}

#[test]
fn truncated_spike_dll_is_rejected_as_corrupt() {
    // The exact smoke-test failure of 2026-12-05: the first 5,566,668 B
    // (73.4%) of the shipped DLL, byte-identical over the shared prefix.
    // Its SHA-256 is 2aeb30d5109a87a08cf30ee6ccb906e5f19cdb748ed040b4e98ad9bad224bd8c
    // (the .bad file measured on the boss's machine). Must be reported
    // as `corrupt` with expected vs. actual size/hash — never `missing`.
    let dir = tempfile::tempdir().expect("tempdir");
    let bad = dir.path().join("pdfium.dll");
    let full = std::fs::read(spike_windows_dll()).expect("read spike DLL");
    std::fs::write(&bad, &full[..5_566_668]).expect("write truncated dll");

    let err = verify_pdfium_library(&bad).expect_err("truncated DLL must be rejected");
    let msg = format!("{err}");
    assert!(msg.contains("corrupt"), "error must say corrupt, got: {msg}");
    assert!(
        !msg.contains("missing"),
        "a present-but-truncated file must not be called missing, got: {msg}"
    );
    assert!(
        msg.contains("5566668 B"),
        "error must show the actual truncated size, got: {msg}"
    );
    assert!(
        msg.contains("7586816 B"),
        "error must show the expected size, got: {msg}"
    );
    assert!(
        msg.contains("2aeb30d5109a87a08cf30ee6ccb906e5f19cdb748ed040b4e98ad9bad224bd8c"),
        "error must show the actual (truncated) hash, got: {msg}"
    );
    assert!(
        msg.contains(EXPECTED_PDFIUM_SHA256),
        "error must show the expected hash, got: {msg}"
    );
}

#[test]
fn missing_file_is_reported_missing_not_corrupt() {
    let absent = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../no-such-dir/pdfium.dll");
    assert!(!absent.exists());
    let err = verify_pdfium_library(&absent).expect_err("absent file must be rejected");
    let msg = format!("{err}");
    assert!(msg.contains("missing"), "error must say missing, got: {msg}");
    assert!(
        !msg.contains("corrupt"),
        "a missing file must not be called corrupt, got: {msg}"
    );
}

#[test]
fn spike_windows_dll_matches_expected_hash() {
    // Locks the constants to the shipped binary: if the PDFium binary
    // is ever replaced without updating EXPECTED_PDFIUM_SHA256 /
    // EXPECTED_PDFIUM_LEN, this test fails instead of the app
    // reporting every good install as corrupt.
    let dll = spike_windows_dll();
    assert!(dll.exists(), "spike DLL missing: {}", dll.display());
    assert_eq!(
        std::fs::metadata(&dll).expect("metadata").len(),
        EXPECTED_PDFIUM_LEN,
        "spike DLL size must match EXPECTED_PDFIUM_LEN"
    );
    verify_pdfium_library(&dll).expect("spike DLL must pass verification");
}

#[test]
fn good_library_binds_ok() {
    // The gateway still binds a good library end to end. Needs a
    // loadable library: on this VM, spike D's Linux build. Skipped
    // (not failed) when PDFIUM_LIB is unset, like render_smoke.
    let Ok(_lib) = std::env::var("PDFIUM_LIB") else {
        eprintln!("SKIPPED: set PDFIUM_LIB to a libpdfium.so to run this test");
        return;
    };
    let pdf: PathBuf = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/text-4rot.pdf");
    assert!(pdf.exists(), "fixture missing: {}", pdf.display());
    let pages = pdf_core::render::page_count(&pdf).expect("page_count with good library");
    assert!(pages >= 1, "fixture should have at least 1 page");
}
