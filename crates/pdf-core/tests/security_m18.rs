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

// Protect restrictions tests (M18, T-SEC-01).
//
// The point of these tests is that a denied action is denied FOR
// REAL: every test protects a file, then opens the output file
// fresh (a new lopdf reader session) and reads the permissions
// back out of the encryption dictionary's `/P` value
// (`read_protections`) — the bits a reader honours — instead of
// trusting the value the engine intended to write. The engine
// itself verifies the same thing before delivering the file
// (security.rs `protect_pdf`), so a mismatch fails the run, not
// just the test.
//
// Passwords here are test-only constants, never real user data.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{SystemTime, UNIX_EPOCH};

use lopdf::Document;
use pdf_core::{
    EncryptionStrength, ProtectRestriction, ProtectRestrictions, protect_pdf, read_protections,
};

const USER_PW: &str = "test-user-password";
const WRONG_PW: &str = "not-the-password";

fn fixture(name: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name);
    assert!(path.exists(), "fixture missing: {}", path.display());
    path
}

fn unique_temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "pdf-all-in-one-247-security-m18-{}-{}-{}",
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
    restrictions: &ProtectRestrictions,
    strength: EncryptionStrength,
    out: &Path,
) -> pdf_core::ProtectOutcome {
    let cancel = AtomicBool::new(false);
    protect_pdf(
        input,
        USER_PW,
        None,
        strength,
        restrictions,
        None,
        out,
        &mut no_progress(),
        &cancel,
    )
    .expect("protect run")
}

/// Every restriction on its own: exactly that action is denied in
/// the written file, and the other six stay allowed.
#[test]
fn sec01_each_restriction_alone_denies_only_that_action() {
    let dir = unique_temp_dir("singles");
    let input = fixture("spike-b-base-3page.pdf");
    // (field setter, expected denied list, human name)
    let cases: [(
        fn(&mut ProtectRestrictions),
        ProtectRestriction,
        &str,
    ); 7] = [
        (|r| r.allow_print = false, ProtectRestriction::Print, "print"),
        (
            |r| r.allow_modify = false,
            ProtectRestriction::Modify,
            "modify",
        ),
        (|r| r.allow_copy = false, ProtectRestriction::Copy, "copy"),
        (
            |r| r.allow_annotate = false,
            ProtectRestriction::Annotate,
            "annotate",
        ),
        (
            |r| r.allow_fill_forms = false,
            ProtectRestriction::FillForms,
            "fill forms",
        ),
        (
            |r| r.allow_accessibility = false,
            ProtectRestriction::AccessibilityExtract,
            "accessibility extract",
        ),
        (
            |r| r.allow_assemble = false,
            ProtectRestriction::Assemble,
            "assemble",
        ),
    ];
    for (index, (deny, expected, name)) in cases.iter().enumerate() {
        let mut restrictions = ProtectRestrictions::default();
        deny(&mut restrictions);
        let out = dir.join(format!("single-{index}.pdf"));
        let outcome = run_protect(&input, &restrictions, EncryptionStrength::Aes256, &out);
        assert_eq!(outcome.page_count, 3);
        assert_eq!(
            outcome.denied,
            vec![*expected],
            "denying {name} must report exactly that denial"
        );
        // The file itself — read back through a fresh reader.
        let back = read_protections(&out, USER_PW).expect("read back permissions");
        assert_eq!(
            back, restrictions,
            "denying {name}: /P bits read back must match the request"
        );
        assert_eq!(
            back.denied(),
            vec![*expected],
            "denying {name}: read-back denied list must name only {name}"
        );
        // The user password still opens the file; the wrong one does not.
        let doc = Document::load_with_password(&out, USER_PW).expect("user password opens it");
        assert_eq!(doc.get_pages().len(), 3);
        assert!(
            Document::load_with_password(&out, WRONG_PW).is_err(),
            "wrong password must still be refused when {name} is denied"
        );
    }
    std::fs::remove_dir_all(&dir).ok();
}

/// All seven denied at once, on both strengths: every bit is clear
/// in the written file, and the file still opens with the password.
#[test]
fn sec01_all_restrictions_denied_on_both_strengths() {
    let dir = unique_temp_dir("all-denied");
    let input = fixture("spike-b-base-3page.pdf");
    let denied = ProtectRestrictions {
        allow_print: false,
        allow_modify: false,
        allow_copy: false,
        allow_annotate: false,
        allow_fill_forms: false,
        allow_accessibility: false,
        allow_assemble: false,
    };
    let expected = vec![
        ProtectRestriction::Print,
        ProtectRestriction::Modify,
        ProtectRestriction::Copy,
        ProtectRestriction::Annotate,
        ProtectRestriction::FillForms,
        ProtectRestriction::AccessibilityExtract,
        ProtectRestriction::Assemble,
    ];
    for (index, strength) in [
        EncryptionStrength::Aes256,
        EncryptionStrength::Aes128,
    ]
    .iter()
    .enumerate()
    {
        let out = dir.join(format!("all-{index}.pdf"));
        let outcome = run_protect(&input, &denied, *strength, &out);
        assert_eq!(outcome.page_count, 3);
        assert_eq!(outcome.denied, expected);
        let back = read_protections(&out, USER_PW).expect("read back permissions");
        assert_eq!(
            back, denied,
            "{strength:?}: all seven /P bits must read back clear"
        );
        assert_eq!(back.denied(), expected);
        let doc = Document::load_with_password(&out, USER_PW).expect("user password opens it");
        assert_eq!(doc.get_pages().len(), 3);
    }
    std::fs::remove_dir_all(&dir).ok();
}

/// Default restrictions (nothing denied): every bit stays set in
/// the written file — the pre-M18 behaviour, pinned.
#[test]
fn sec01_default_restrictions_allow_everything() {
    let dir = unique_temp_dir("default");
    let input = fixture("spike-b-base-3page.pdf");
    let out = dir.join("default.pdf");
    let outcome = run_protect(
        &input,
        &ProtectRestrictions::default(),
        EncryptionStrength::Aes256,
        &out,
    );
    assert!(outcome.denied.is_empty());
    let back = read_protections(&out, USER_PW).expect("read back permissions");
    assert_eq!(back, ProtectRestrictions::default());
    assert!(back.allow_print);
    assert!(back.allow_modify);
    assert!(back.allow_copy);
    assert!(back.allow_annotate);
    assert!(back.allow_fill_forms);
    assert!(back.allow_accessibility);
    assert!(back.allow_assemble);
    std::fs::remove_dir_all(&dir).ok();
}

/// `read_protections` refuses a wrong password and an unprotected file.
#[test]
fn sec01_read_protections_refuses_wrong_password_and_plain_file() {
    let dir = unique_temp_dir("read-refuse");
    let input = fixture("spike-b-base-3page.pdf");
    let out = dir.join("protected.pdf");
    run_protect(
        &input,
        &ProtectRestrictions::default(),
        EncryptionStrength::Aes256,
        &out,
    );
    assert!(
        read_protections(&out, WRONG_PW).is_err(),
        "wrong password must be refused"
    );
    assert!(
        read_protections(&input, USER_PW).is_err(),
        "an unprotected file has no permissions to read"
    );
    std::fs::remove_dir_all(&dir).ok();
}
