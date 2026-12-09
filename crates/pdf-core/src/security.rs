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

//! Protect / Unlock a PDF (T-SEC-01/02, M9e).
//!
//! Encryption is lopdf's, verified by spike B: AES-128 is the
//! standard level (V4, R4), AES-256 R6 is the strongest verified
//! level (V5) and the default (security.md §T-SEC-01 options). The
//! spec's AES-support verification flag is answered here: both
//! levels round-trip through lopdf (protect → fresh
//! `load_with_password` → extract text) and through the tests in
//! `security_m9.rs`; no strength the library cannot produce is
//! offered.
//!
//! Password handling (security.md cross-cutting rules 1–3): a
//! password is held only as a `&str` borrowed from the caller's
//! request for the duration of the single run; it is never written
//! to disk, never put in a log or an error message, and never
//! stored. The runner owns the password string and drops it with
//! the job when the run ends. The engine takes `&str` so no second
//! copy is made.
//!
//! Spike B rules honoured here (verified by re-running spike B on
//! 2026-12-04 — its own output is the evidence):
//! - An encrypted file is opened ONLY via
//!   `Document::load_with_password`: a plain lopdf load succeeds
//!   with ~0 objects, and `decrypt()` after a plain load returns
//!   `Ok` but leaves the document empty (0 pages) — it does NOT
//!   recover the file. `load_with_password` decrypts on load and
//!   yields a usable document; the spike's unlock flow
//!   (`load_with_password` + save) reloads unencrypted with its
//!   text intact.
//! - The trailer `/ID` must exist before encrypting V4 (R4 hashes
//!   the user password against it); V5 does not need it, but the
//!   engine ensures it for both levels — harmless for V5, required
//!   for V4.
//! - The V5 file encryption key is 32 random bytes from `getrandom`
//!   (never a time/pid-derived value).
//! - Permissions are `Permissions::all()` by default: the password gates
//!   opening the file, not what a reader may do with it once open —
//!   unless the caller passes [`ProtectRestrictions`] denying some of
//!   the seven actions below (M18, T-SEC-01). A separate permissions
//!   (owner) password is supported — when given, it governs permission
//!   changes; otherwise the open password does.
//! - After a password load, lopdf strips `/Encrypt` from the
//!   trailer (so `is_encrypted()` reads false) but keeps the old
//!   encryption dictionary object around unreferenced; the engine
//!   prunes unreferenced objects before re-saving, so a re-protected
//!   or unlocked file carries no stale encryption dictionary.
//!
//! Outputs are verified before delivery: a protected output must
//! reload with the new password (and refuse a wrong one — checked
//! by the tests), an unlocked output must reload with a plain load,
//! unencrypted, with the same page count. A protected output's
//! permissions are verified too: the reloaded file's encryption
//! state must carry exactly the permissions the request asked for
//! (M18 — the `/P` value in the file itself, as the reader parses
//! it, not just the value the engine intended to write).

use std::collections::BTreeMap;
use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use lopdf::encryption::crypt_filters::{Aes128CryptFilter, Aes256CryptFilter, CryptFilter};
use lopdf::encryption::{EncryptionState, EncryptionVersion, Permissions};
use lopdf::{Document, Object, StringFormat};

use crate::document::{check_pdf_magic, load_validated_document, validate_document};
use crate::error::Error;

/// Encryption strength (T-SEC-01 options). Default: the strongest
/// verified level, AES-256.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EncryptionStrength {
    /// AES-128 (V4, R4) — the standard level.
    Aes128,
    /// AES-256 R6 (V5) — the strongest verified level.
    #[default]
    Aes256,
}

impl EncryptionStrength {
    /// Plain-language name for the result panel.
    pub fn name(self) -> &'static str {
        match self {
            EncryptionStrength::Aes128 => "AES-128",
            EncryptionStrength::Aes256 => "AES-256",
        }
    }
}

/// One of the seven actions a Protect run can forbid (M18,
/// T-SEC-01 — the same seven restrictions iLovePDF's Protect
/// offers: print, modify, copy, comment/annotate, fill forms,
/// extract for accessibility, assemble). Each variant names the
/// action that is DENIED, so a `ProtectOutcome` can list exactly
/// what the output forbids.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProtectRestriction {
    /// Printing (low- and high-quality alike).
    Print,
    /// Modifying the document contents.
    Modify,
    /// Copying or otherwise extracting text and graphics.
    Copy,
    /// Adding or modifying text annotations / comments.
    Annotate,
    /// Filling in interactive form fields.
    FillForms,
    /// Copying text and graphics for assistive technology.
    AccessibilityExtract,
    /// Assembling the document (insert, rotate, delete pages).
    Assemble,
}

/// Which actions a protected file allows (M18, T-SEC-01). Every
/// field defaults to `true` — the pre-M18 behaviour (password gates
/// opening only, every action allowed once open). Setting a field
/// to `false` clears the matching permission bits in the
/// encryption dictionary's `/P` value, so a reader that honours
/// the owner password really refuses the action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProtectRestrictions {
    /// Allow printing the document.
    pub allow_print: bool,
    /// Allow modifying the document contents.
    pub allow_modify: bool,
    /// Allow copying or otherwise extracting text and graphics.
    pub allow_copy: bool,
    /// Allow adding or modifying text annotations / comments.
    pub allow_annotate: bool,
    /// Allow filling in interactive form fields.
    pub allow_fill_forms: bool,
    /// Allow copying text and graphics for assistive technology.
    pub allow_accessibility: bool,
    /// Allow assembling the document (insert, rotate, delete pages).
    pub allow_assemble: bool,
}

impl Default for ProtectRestrictions {
    fn default() -> Self {
        ProtectRestrictions {
            allow_print: true,
            allow_modify: true,
            allow_copy: true,
            allow_annotate: true,
            allow_fill_forms: true,
            allow_accessibility: true,
            allow_assemble: true,
        }
    }
}

impl ProtectRestrictions {
    /// The lopdf permission bits for these restrictions: start from
    /// every permission and clear one bit per denied action.
    /// Forbidding printing clears both the print bit and the
    /// high-quality-print bit — a low-quality-only print is not a
    /// "no printing" restriction.
    pub fn permissions(self) -> Permissions {
        let mut permissions = Permissions::all();
        if !self.allow_print {
            permissions.remove(Permissions::PRINTABLE | Permissions::PRINTABLE_IN_HIGH_QUALITY);
        }
        if !self.allow_modify {
            permissions.remove(Permissions::MODIFIABLE);
        }
        if !self.allow_copy {
            permissions.remove(Permissions::COPYABLE);
        }
        if !self.allow_annotate {
            permissions.remove(Permissions::ANNOTABLE);
        }
        if !self.allow_fill_forms {
            permissions.remove(Permissions::FILLABLE);
        }
        if !self.allow_accessibility {
            permissions.remove(Permissions::COPYABLE_FOR_ACCESSIBILITY);
        }
        if !self.allow_assemble {
            permissions.remove(Permissions::ASSEMBLABLE);
        }
        permissions
    }

    /// The denied actions, in the fixed order above — the list the
    /// result panel reports.
    pub fn denied(self) -> Vec<ProtectRestriction> {
        let mut out = Vec::new();
        if !self.allow_print {
            out.push(ProtectRestriction::Print);
        }
        if !self.allow_modify {
            out.push(ProtectRestriction::Modify);
        }
        if !self.allow_copy {
            out.push(ProtectRestriction::Copy);
        }
        if !self.allow_annotate {
            out.push(ProtectRestriction::Annotate);
        }
        if !self.allow_fill_forms {
            out.push(ProtectRestriction::FillForms);
        }
        if !self.allow_accessibility {
            out.push(ProtectRestriction::AccessibilityExtract);
        }
        if !self.allow_assemble {
            out.push(ProtectRestriction::Assemble);
        }
        out
    }

    /// Read back from lopdf permission bits (the `/P` value as a
    /// reader parses it): the inverse of [`ProtectRestrictions::permissions`].
    pub fn from_permissions(permissions: Permissions) -> Self {
        ProtectRestrictions {
            allow_print: permissions.contains(Permissions::PRINTABLE),
            allow_modify: permissions.contains(Permissions::MODIFIABLE),
            allow_copy: permissions.contains(Permissions::COPYABLE),
            allow_annotate: permissions.contains(Permissions::ANNOTABLE),
            allow_fill_forms: permissions.contains(Permissions::FILLABLE),
            allow_accessibility: permissions.contains(Permissions::COPYABLE_FOR_ACCESSIBILITY),
            allow_assemble: permissions.contains(Permissions::ASSEMBLABLE),
        }
    }
}

/// Outcome of a successful Protect run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProtectOutcome {
    /// Pages in the output (same as the input).
    pub page_count: usize,
    /// Strength that was applied.
    pub strength: EncryptionStrength,
    /// The actions this output forbids (empty when nothing is
    /// denied — the pre-M18 behaviour).
    pub denied: Vec<ProtectRestriction>,
}

/// Outcome of a successful Unlock run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnlockOutcome {
    /// Pages in the output (same as the input).
    pub page_count: usize,
}

/// Whether a file is password-protected.
///
/// A plain lopdf load of an encrypted file succeeds with zero
/// objects — that is exactly the signal used here
/// (`is_encrypted()`), never the page count.
pub fn is_protected(path: &Path) -> std::result::Result<bool, Error> {
    check_pdf_magic(path)?;
    let doc = Document::load(path).map_err(|e| map_load_error(path, e))?;
    Ok(doc.is_encrypted())
}

/// Protect one PDF with a password (T-SEC-01).
///
/// `password` is the new open password (must be non-empty).
/// `owner_password` is the separate permissions password, when the
/// user set one — otherwise the open password governs permissions.
/// `restrictions` denies any of the seven actions (M18); the
/// default allows everything (the pre-M18 behaviour).
/// `current_password` opens an already-protected input (required
/// when the input is protected; a wrong one refuses the run).
/// The output is a new file; the input is never modified.
#[allow(clippy::too_many_arguments)]
pub fn protect_pdf(
    input: &Path,
    password: &str,
    owner_password: Option<&str>,
    strength: EncryptionStrength,
    restrictions: &ProtectRestrictions,
    current_password: Option<&str>,
    output: &Path,
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> std::result::Result<ProtectOutcome, Error> {
    if password.is_empty() {
        return Err(Error::Unparseable {
            path: input.to_path_buf(),
            detail: "password must not be empty".to_string(),
        });
    }
    if cancel.load(Ordering::SeqCst) {
        return Err(Error::Cancelled);
    }
    progress(0, 1);
    let mut doc = if is_protected(input)? {
        let Some(current) = current_password else {
            return Err(Error::Unparseable {
                path: input.to_path_buf(),
                detail: "input is password-protected; supply its current password first"
                    .to_string(),
            });
        };
        if current.is_empty() {
            return Err(Error::WrongPassword {
                path: input.to_path_buf(),
            });
        }
        // Open with the current password: the only path that yields
        // a usable document (see the module docs — plain load +
        // decrypt() leaves an empty document).
        let mut doc = Document::load_with_password(input, current)
            .map_err(|e| map_load_error(input, e))?;
        // Drop the stale, now-unreferenced encryption dictionary
        // the password load leaves behind.
        doc.prune_objects();
        validate_document(&doc, input)?;
        doc
    } else {
        load_validated_document(input)?
    };
    let page_count = doc.get_pages().len();
    ensure_id(&mut doc, input)?;
    let mut key32 = [0u8; 32];
    getrandom::fill(&mut key32).map_err(|_| Error::Unparseable {
        path: input.to_path_buf(),
        detail: "could not generate random data for encryption".to_string(),
    })?;
    let owner = owner_password.unwrap_or(password);
    let state = build_state(&doc, strength, password, owner, &key32, restrictions)
        .map_err(|e| map_crypto_error(input, e))?;
    if cancel.load(Ordering::SeqCst) {
        return Err(Error::Cancelled);
    }
    doc.encrypt(&state).map_err(|e| map_crypto_error(input, e))?;
    let mut out = Cursor::new(Vec::new());
    doc.save_to(&mut out).map_err(Error::Io)?;
    let bytes = out.into_inner();
    // Verify the output opens with the new password, encrypted, with
    // the same page count — before anything is written to disk.
    // Note: lopdf's reader strips /Encrypt from the trailer after a
    // password load, so `was_encrypted()` (not `is_encrypted()`) is
    // the check that the file was encrypted when loaded.
    //
    // M18: the reload also verifies the permissions the file really
    // carries — the encryption state's `/P` bits as the reader
    // parses them must equal the requested restrictions. A mismatch
    // means the written dictionary does not enforce what the user
    // asked for, and the run fails rather than delivering a file
    // whose restrictions are only on paper.
    let check = Document::load_mem_with_password(&bytes, password)
        .map_err(|e| map_load_error(input, e))?;
    if !check.was_encrypted() || check.get_pages().len() != page_count {
        return Err(Error::Unparseable {
            path: input.to_path_buf(),
            detail: "protected output failed verification (not encrypted or page count changed)"
                .to_string(),
        });
    }
    match check
        .encryption_state
        .as_ref()
        .map(|state| ProtectRestrictions::from_permissions(state.permissions()))
    {
        Some(actual) if actual == *restrictions => {}
        Some(actual) => {
            return Err(Error::Unparseable {
                path: input.to_path_buf(),
                detail: format!(
                    "protected output failed verification (permissions do not match the request: denied {actual:?}, expected {restrictions:?})"
                ),
            });
        }
        None => {
            return Err(Error::Unparseable {
                path: input.to_path_buf(),
                detail: "protected output failed verification (no encryption state on reload)"
                    .to_string(),
            });
        }
    }
    std::fs::write(output, &bytes).map_err(Error::Io)?;
    progress(1, 1);
    Ok(ProtectOutcome {
        page_count,
        strength,
        denied: restrictions.denied(),
    })
}

/// Unlock one PDF (T-SEC-02): remove its open password.
///
/// Refuses an unprotected input (`Error::NotProtected`) rather than
/// producing a pointless copy, and refuses a wrong password
/// (`Error::WrongPassword`) with no output file.
pub fn unlock_pdf(
    input: &Path,
    password: &str,
    output: &Path,
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> std::result::Result<UnlockOutcome, Error> {
    if password.is_empty() {
        return Err(Error::Unparseable {
            path: input.to_path_buf(),
            detail: "password must not be empty".to_string(),
        });
    }
    if cancel.load(Ordering::SeqCst) {
        return Err(Error::Cancelled);
    }
    progress(0, 1);
    if !is_protected(input)? {
        return Err(Error::NotProtected {
            path: input.to_path_buf(),
        });
    }
    // Open with the password: the only path that yields a usable
    // document (see the module docs — plain load + decrypt() leaves
    // an empty document).
    let mut doc = Document::load_with_password(input, password)
        .map_err(|e| map_load_error(input, e))?;
    // Drop the stale, now-unreferenced encryption dictionary the
    // password load leaves behind, so the saved file carries no
    // leftover /Encrypt object.
    doc.prune_objects();
    validate_document(&doc, input)?;
    let page_count = doc.get_pages().len();
    if cancel.load(Ordering::SeqCst) {
        return Err(Error::Cancelled);
    }
    let mut out = Cursor::new(Vec::new());
    doc.save_to(&mut out).map_err(Error::Io)?;
    let bytes = out.into_inner();
    // Verify the output opens with a plain load, unencrypted, with
    // the same page count.
    let check = Document::load_mem(&bytes).map_err(|e| map_load_error(input, e))?;
    if check.is_encrypted() || check.get_pages().len() != page_count {
        return Err(Error::Unparseable {
            path: input.to_path_buf(),
            detail: "unlocked output failed verification (still encrypted or page count changed)"
                .to_string(),
        });
    }
    std::fs::write(output, &bytes).map_err(Error::Io)?;
    progress(1, 1);
    Ok(UnlockOutcome { page_count })
}

/// Read the restrictions a protected file really enforces (M18):
/// open it with the password and read the encryption dictionary's
/// `/P` bits back through the reader's parsed encryption state.
/// A wrong password fails; an unprotected file fails with
/// `NotProtected`.
pub fn read_protections(
    path: &Path,
    password: &str,
) -> std::result::Result<ProtectRestrictions, Error> {
    check_pdf_magic(path)?;
    let doc = Document::load_with_password(path, password)
        .map_err(|e| map_load_error(path, e))?;
    match doc.encryption_state.as_ref() {
        Some(state) => Ok(ProtectRestrictions::from_permissions(
            state.permissions(),
        )),
        None => Err(Error::NotProtected {
            path: path.to_path_buf(),
        }),
    }
}

/// Build the lopdf encryption state for one strength level.
/// Mirrors spike B's `build_state` (verified against lopdf 0.47.0).
/// M18: the permissions come from the requested restrictions
/// instead of the old unconditional `Permissions::all()`.
fn build_state(
    doc: &Document,
    strength: EncryptionStrength,
    user_pw: &str,
    owner_pw: &str,
    key32: &[u8; 32],
    restrictions: &ProtectRestrictions,
) -> std::result::Result<EncryptionState, lopdf::Error> {
    let permissions = restrictions.permissions();
    let version = match strength {
        EncryptionStrength::Aes128 => EncryptionVersion::V4 {
            document: doc,
            encrypt_metadata: true,
            crypt_filters: BTreeMap::from([(
                b"StdCF".to_vec(),
                Arc::new(Aes128CryptFilter) as Arc<dyn CryptFilter>,
            )]),
            stream_filter: b"StdCF".to_vec(),
            string_filter: b"StdCF".to_vec(),
            owner_password: owner_pw,
            user_password: user_pw,
            permissions,
        },
        EncryptionStrength::Aes256 => EncryptionVersion::V5 {
            encrypt_metadata: true,
            crypt_filters: BTreeMap::from([(
                b"StdCF".to_vec(),
                Arc::new(Aes256CryptFilter) as Arc<dyn CryptFilter>,
            )]),
            file_encryption_key: key32,
            stream_filter: b"StdCF".to_vec(),
            string_filter: b"StdCF".to_vec(),
            owner_password: owner_pw,
            user_password: user_pw,
            permissions,
        },
    };
    EncryptionState::try_from(version)
}

/// Ensure the trailer carries a `/ID` (two 16-byte random values).
/// Required before encrypting V4 (the R4 user hash is computed
/// against it); harmless for V5.
fn ensure_id(doc: &mut Document, input: &Path) -> std::result::Result<(), Error> {
    if doc.trailer.get(b"ID").is_ok() {
        return Ok(());
    }
    let mut first = [0u8; 16];
    let mut second = [0u8; 16];
    let random_failed = || Error::Unparseable {
        path: input.to_path_buf(),
        detail: "could not generate random data for encryption".to_string(),
    };
    getrandom::fill(&mut first).map_err(|_| random_failed())?;
    getrandom::fill(&mut second).map_err(|_| random_failed())?;
    doc.trailer.set(
        b"ID",
        Object::Array(vec![
            Object::String(first.to_vec(), StringFormat::Hexadecimal),
            Object::String(second.to_vec(), StringFormat::Hexadecimal),
        ]),
    );
    Ok(())
}

/// Map a lopdf load failure onto the typed `pdf-core` error
/// (mirrors `document.rs::map_load_error`, which is private).
fn map_load_error(path: &Path, err: lopdf::Error) -> Error {
    match err {
        lopdf::Error::InvalidPassword => Error::WrongPassword {
            path: path.to_path_buf(),
        },
        lopdf::Error::IO(io_err) => Error::Io(io_err),
        lopdf::Error::Parse(lopdf::ParseError::InvalidFileHeader) => Error::NotPdf {
            path: path.to_path_buf(),
        },
        lopdf::Error::Parse(other) => Error::Unparseable {
            path: path.to_path_buf(),
            detail: format!("parse error: {other}"),
        },
        other => Error::Lopdf(other),
    }
}

/// Map a lopdf encryption/decryption failure onto the typed error.
/// A password failure is always `WrongPassword` — never a message
/// that repeats or hints at the password.
fn map_crypto_error(path: &Path, err: lopdf::Error) -> Error {
    match err {
        lopdf::Error::InvalidPassword => Error::WrongPassword {
            path: path.to_path_buf(),
        },
        lopdf::Error::NotEncrypted => Error::NotProtected {
            path: path.to_path_buf(),
        },
        lopdf::Error::AlreadyEncrypted => Error::Unparseable {
            path: path.to_path_buf(),
            detail: "document is already password-protected".to_string(),
        },
        other => Error::Lopdf(other),
    }
}
