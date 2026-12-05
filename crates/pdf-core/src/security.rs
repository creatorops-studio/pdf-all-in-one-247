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
//! - Permissions are `Permissions::all()`: the password gates
//!   opening the file, not what a reader may do with it once open.
//!   A separate permissions (owner) password is supported — when
//!   given, it governs permission changes; otherwise the open
//!   password does.
//! - After a password load, lopdf strips `/Encrypt` from the
//!   trailer (so `is_encrypted()` reads false) but keeps the old
//!   encryption dictionary object around unreferenced; the engine
//!   prunes unreferenced objects before re-saving, so a re-protected
//!   or unlocked file carries no stale encryption dictionary.
//!
//! Outputs are verified before delivery: a protected output must
//! reload with the new password (and refuse a wrong one — checked
//! by the tests), an unlocked output must reload with a plain load,
//! unencrypted, with the same page count.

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

/// Outcome of a successful Protect run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProtectOutcome {
    /// Pages in the output (same as the input).
    pub page_count: usize,
    /// Strength that was applied.
    pub strength: EncryptionStrength,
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
/// `current_password` opens an already-protected input (required
/// when the input is protected; a wrong one refuses the run).
/// The output is a new file; the input is never modified.
#[allow(clippy::too_many_arguments)]
pub fn protect_pdf(
    input: &Path,
    password: &str,
    owner_password: Option<&str>,
    strength: EncryptionStrength,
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
    let state = build_state(&doc, strength, password, owner, &key32)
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
    let check = Document::load_mem_with_password(&bytes, password)
        .map_err(|e| map_load_error(input, e))?;
    if !check.was_encrypted() || check.get_pages().len() != page_count {
        return Err(Error::Unparseable {
            path: input.to_path_buf(),
            detail: "protected output failed verification (not encrypted or page count changed)"
                .to_string(),
        });
    }
    std::fs::write(output, &bytes).map_err(Error::Io)?;
    progress(1, 1);
    Ok(ProtectOutcome {
        page_count,
        strength,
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

/// Build the lopdf encryption state for one strength level.
/// Mirrors spike B's `build_state` (verified against lopdf 0.47.0).
fn build_state(
    doc: &Document,
    strength: EncryptionStrength,
    user_pw: &str,
    owner_pw: &str,
    key32: &[u8; 32],
) -> std::result::Result<EncryptionState, lopdf::Error> {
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
            permissions: Permissions::all(),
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
            permissions: Permissions::all(),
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
