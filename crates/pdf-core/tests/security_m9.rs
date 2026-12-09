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

// Protect / Unlock tests (M9e, T-SEC-01/02).
//
// Every vector uses a fresh "reader session": a new lopdf load of
// the output file, so a test passes only when the file itself —
// not an in-memory document — is really protected or unlocked.
// Passwords here are test-only constants, never real user data.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{SystemTime, UNIX_EPOCH};

use lopdf::Document;
use pdf_core::{
    EncryptionStrength, is_protected, open_and_validate, protect_pdf, unlock_pdf,
};
use pdf_core::render::page_text;

const USER_PW: &str = "test-user-password";
const WRONG_PW: &str = "not-the-password";
const OWNER_PW: &str = "test-owner-password";
const NEW_PW: &str = "test-new-password";

fn fixture(name: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name);
    assert!(path.exists(), "fixture missing: {}", path.display());
    path
}

fn unique_temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "pdf-all-in-one-247-security-{}-{}-{}",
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

fn no_progress() -> impl FnMut(usize, usize) {
    |_done: usize, _total: usize| {}
}

fn run_protect(
    input: &Path,
    pw: &str,
    owner: Option<&str>,
    strength: EncryptionStrength,
    restrictions: &pdf_core::ProtectRestrictions,
    current: Option<&str>,
    out: &Path,
) -> pdf_core::ProtectOutcome {
    let cancel = AtomicBool::new(false);
    protect_pdf(
        input,
        pw,
        owner,
        strength,
        restrictions,
        current,
        out,
        &mut no_progress(),
        &cancel,
    )
    .expect("protect run")
}

fn run_unlock(input: &Path, pw: &str, out: &Path) -> pdf_core::UnlockOutcome {
    let cancel = AtomicBool::new(false);
    unlock_pdf(input, pw, out, &mut no_progress(), &cancel).expect("unlock run")
}

/// A fresh reader opening `path` with a wrong password must fail.
fn assert_wrong_password_refused(path: &Path) {
    let err = Document::load_with_password(path, WRONG_PW)
        .expect_err("wrong password must be refused");
    assert!(
        matches!(err, lopdf::Error::InvalidPassword),
        "expected InvalidPassword, got {err:?}"
    );
}

#[test]
fn sec01_protect_aes256_round_trip() {
    let dir = unique_temp_dir("sec01");
    let input = fixture("spike-b-base-3page.pdf");
    let out = dir.join("protected.pdf");
    let outcome = run_protect(&input, USER_PW, None, EncryptionStrength::Aes256, &pdf_core::ProtectRestrictions::default(), None, &out);
    assert_eq!(outcome.page_count, 3);
    assert_eq!(outcome.strength, EncryptionStrength::Aes256);
    // Fresh reader: asks for the password (encrypted), refuses a
    // wrong one, opens with the right one.
    assert!(is_protected(&out).unwrap());
    assert_wrong_password_refused(&out);
    let doc = Document::load_with_password(&out, USER_PW).expect("open with the right password");
    assert_eq!(doc.get_pages().len(), 3);
    // The protected file must not open through the normal path…
    assert!(matches!(
        open_and_validate(&out),
        Err(pdf_core::Error::EncryptedNoPassword { .. })
    ));
    // …and the raw bytes must not contain the visible text.
    let raw = std::fs::read(&out).unwrap();
    assert!(
        !raw.windows(5).any(|w| w == b"alpha"),
        "protected file must not leak plaintext"
    );
    // Input untouched.
    assert!(!is_protected(&input).unwrap());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn sec01_protect_aes128_round_trip() {
    let dir = unique_temp_dir("sec01-128");
    let input = fixture("spike-b-base-3page.pdf");
    let out = dir.join("protected128.pdf");
    let outcome = run_protect(&input, USER_PW, None, EncryptionStrength::Aes128, &pdf_core::ProtectRestrictions::default(), None, &out);
    assert_eq!(outcome.strength, EncryptionStrength::Aes128);
    assert!(is_protected(&out).unwrap());
    assert_wrong_password_refused(&out);
    let doc = Document::load_with_password(&out, USER_PW).expect("open with the right password");
    assert_eq!(doc.get_pages().len(), 3);
    // The /Encrypt dictionary must say V=4 (AES-128). A plain load
    // keeps /Encrypt in the trailer (a password load strips it), so
    // the dict is read from the plain load.
    let plain = Document::load(&out).expect("plain load of a protected file");
    assert!(plain.is_encrypted());
    let dict = plain.get_encrypted().expect("encrypt dict");
    assert_eq!(dict.get(b"V").and_then(|v| v.as_i64()).unwrap(), 4);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn sec01_protect_aes256_encrypt_dict_is_v5() {
    let dir = unique_temp_dir("sec01-v5");
    let input = fixture("spike-b-base-3page.pdf");
    let out = dir.join("protected256.pdf");
    run_protect(
        &input,
        USER_PW,
        None,
        EncryptionStrength::Aes256,
        &pdf_core::ProtectRestrictions::default(),
        None,
        &out,
    );
    // V=5, R=6 (AES-256 R6), read from a plain load — a password
    // load strips /Encrypt from the trailer.
    let plain = Document::load(&out).expect("plain load of a protected file");
    assert!(plain.is_encrypted());
    let dict = plain.get_encrypted().expect("encrypt dict");
    assert_eq!(dict.get(b"V").and_then(|v| v.as_i64()).unwrap(), 5);
    assert_eq!(dict.get(b"R").and_then(|v| v.as_i64()).unwrap(), 6);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn sec01_protect_with_separate_owner_password() {
    let dir = unique_temp_dir("sec01-owner");
    let input = fixture("spike-b-base-3page.pdf");
    let out = dir.join("protected-owner.pdf");
    run_protect(
        &input,
        USER_PW,
        Some(OWNER_PW),
        EncryptionStrength::Aes256,
        &pdf_core::ProtectRestrictions::default(),
        None,
        &out,
    );
    // The owner password also opens the file.
    let doc = Document::load_with_password(&out, OWNER_PW).expect("owner password opens it");
    assert_eq!(doc.get_pages().len(), 3);
    assert_wrong_password_refused(&out);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn sec01_empty_password_refused() {
    let dir = unique_temp_dir("sec01-empty");
    let input = fixture("spike-b-base-3page.pdf");
    let out = dir.join("protected.pdf");
    let cancel = AtomicBool::new(false);
    let err = protect_pdf(
        &input,
        "",
        None,
        EncryptionStrength::Aes256,
        &pdf_core::ProtectRestrictions::default(),
        None,
        &out,
        &mut no_progress(),
        &cancel,
    )
    .expect_err("empty password must be refused");
    assert!(!out.exists(), "refused run must write nothing: {err:?}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn sec01_reprotect_with_current_password() {
    let dir = unique_temp_dir("sec01-re");
    let input = fixture("spike-b-base-3page.pdf");
    let once = dir.join("once.pdf");
    run_protect(&input, USER_PW, None, EncryptionStrength::Aes256, &pdf_core::ProtectRestrictions::default(), None, &once);
    // Correct current password: re-protect with a new one.
    let twice = dir.join("twice.pdf");
    let outcome = run_protect(
        &once,
        NEW_PW,
        None,
        EncryptionStrength::Aes256,
        &pdf_core::ProtectRestrictions::default(),
        Some(USER_PW),
        &twice,
    );
    assert_eq!(outcome.page_count, 3);
    // The new password opens it; the old one does not.
    let doc = Document::load_with_password(&twice, NEW_PW).expect("new password opens it");
    assert_eq!(doc.get_pages().len(), 3);
    assert!(
        Document::load_with_password(&twice, USER_PW).is_err(),
        "old password must be refused after re-protect"
    );
    // Wrong current password: refused, no output.
    let failed = dir.join("failed.pdf");
    let cancel = AtomicBool::new(false);
    let err = protect_pdf(
        &once,
        NEW_PW,
        None,
        EncryptionStrength::Aes256,
        &pdf_core::ProtectRestrictions::default(),
        Some(WRONG_PW),
        &failed,
        &mut no_progress(),
        &cancel,
    )
    .expect_err("wrong current password must be refused");
    assert!(
        matches!(err, pdf_core::Error::WrongPassword { .. }),
        "expected WrongPassword, got {err:?}"
    );
    assert!(!failed.exists());
    // No current password at all: refused, no output.
    let failed2 = dir.join("failed2.pdf");
    let err = protect_pdf(
        &once,
        NEW_PW,
        None,
        EncryptionStrength::Aes256,
        &pdf_core::ProtectRestrictions::default(),
        None,
        &failed2,
        &mut no_progress(),
        &cancel,
    )
    .expect_err("missing current password must be refused");
    assert!(!failed2.exists(), "refused run must write nothing: {err:?}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn sec02_unlock_round_trip() {
    let dir = unique_temp_dir("sec02");
    let input = fixture("spike-b-base-3page.pdf");
    let protected = dir.join("protected.pdf");
    run_protect(&input, USER_PW, None, EncryptionStrength::Aes256, &pdf_core::ProtectRestrictions::default(), None, &protected);
    let out = dir.join("unlocked.pdf");
    let outcome = run_unlock(&protected, USER_PW, &out);
    assert_eq!(outcome.page_count, 3);
    // Fresh reader: opens with a plain load, no password prompt.
    assert!(!is_protected(&out).unwrap());
    let info = open_and_validate(&out).expect("unlocked output opens plainly");
    assert_eq!(info.page_count, 3);
    // Same readable text as the original.
    for page in 1..=3u32 {
        assert_eq!(
            page_text(&out, page - 1).unwrap(),
            page_text(&input, page - 1).unwrap(),
            "page {page} text must survive the round trip"
        );
    }
    // The protected input is unchanged.
    assert!(is_protected(&protected).unwrap());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn sec02_unlock_wrong_password_refused() {
    let dir = unique_temp_dir("sec02-wrong");
    let input = fixture("spike-b-base-3page.pdf");
    let protected = dir.join("protected.pdf");
    run_protect(&input, USER_PW, None, EncryptionStrength::Aes128, &pdf_core::ProtectRestrictions::default(), None, &protected);
    let out = dir.join("unlocked.pdf");
    let cancel = AtomicBool::new(false);
    let err = unlock_pdf(&protected, WRONG_PW, &out, &mut no_progress(), &cancel)
        .expect_err("wrong password must be refused");
    assert!(
        matches!(err, pdf_core::Error::WrongPassword { .. }),
        "expected WrongPassword, got {err:?}"
    );
    assert!(!out.exists());
    // Input unchanged: still protected, still opens with the right one.
    assert!(is_protected(&protected).unwrap());
    assert!(Document::load_with_password(&protected, USER_PW).is_ok());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn sec02_unlock_unprotected_refused() {
    let dir = unique_temp_dir("sec02-plain");
    let input = fixture("spike-b-base-3page.pdf");
    let out = dir.join("unlocked.pdf");
    let cancel = AtomicBool::new(false);
    let err = unlock_pdf(&input, USER_PW, &out, &mut no_progress(), &cancel)
        .expect_err("unprotected input must be refused");
    assert!(
        matches!(err, pdf_core::Error::NotProtected { .. }),
        "expected NotProtected, got {err:?}"
    );
    assert!(!out.exists(), "refused run must not produce a copy");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn sec01_cancel_writes_nothing() {
    let dir = unique_temp_dir("sec01-cancel");
    let input = fixture("spike-b-base-3page.pdf");
    let out = dir.join("protected.pdf");
    let cancelled = AtomicBool::new(true);
    let err = protect_pdf(
        &input,
        USER_PW,
        None,
        EncryptionStrength::Aes256,
        &pdf_core::ProtectRestrictions::default(),
        None,
        &out,
        &mut no_progress(),
        &cancelled,
    )
    .expect_err("cancelled run must fail");
    assert!(matches!(err, pdf_core::Error::Cancelled), "got {err:?}");
    assert!(!out.exists());
    std::fs::remove_dir_all(&dir).ok();
}
