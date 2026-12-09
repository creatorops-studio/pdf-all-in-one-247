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

//! Office conversion engine (M20, boss order 9/12/2026 16:21):
//! LibreOffice headless, downloaded on first use (option A).
//!
//! What was verified on this VM (LibreOffice 24.2.7.2, Ubuntu 24.04,
//! 9/12/2026 — see CHANGELOG §M20 for the full record):
//!
//! - PDF → Word works with `--infilter=writer_pdf_import` plus
//!   `docx:"MS Word 2007 XML"` — a real OOXML file whose
//!   `word/document.xml` holds the PDF's text. The default import
//!   (Draw) plus `docx:writer8` writes an **ODF Drawing file
//!   misnamed `.docx`** — never used here.
//! - PDF → PowerPoint works with `--infilter=impress_pdf_import`
//!   plus `pptx` — a real OOXML file, slide text present.
//! - PDF → Excel has **no LibreOffice path**: `calc_pdf_import`
//!   does not exist and Draw → xlsx fails with "no export filter".
//!   So PDF → Excel is implemented here in pure Rust: per-page text
//!   from PDFium, written as a minimal `.xlsx` (stored-entry ZIP,
//!   shared strings, one cell per line). No new dependency.
//! - Office → PDF (`docx`/`xlsx`/`pptx` → `pdf`) works with a plain
//!   headless convert; legacy `.doc`/`.xls`/`.ppt` take the same path.
//! - HTML → PDF works with the Writer/Web import; a `<style>@page>`
//!   rule with **explicit millimetre sizes** is honoured (A5
//!   148×210 mm → MediaBox 419.6×595.3 pt, margin 25 mm → text at
//!   70.95 pt), while named sizes (`A5`) are ignored. Options are
//!   therefore injected as explicit millimetres.
//!
//! The engine is 100% local after the first install: no cloud
//! service, no per-page fee. On Windows the first-use download is
//! the pinned MSI below (size + SHA-256 verified against
//! download.documentfoundation.org on 9/12/2026); on other systems
//! the app uses a system-installed LibreOffice found on `PATH`
//! (the VM's test runs use the apt install). The download runs
//! through the system `curl` (ships with Windows 10 1803+), reports
//! real progress from the growing file, verifies size + SHA-256,
//! and never installs anything without the user pressing Download
//! first — and never updates itself silently (the update check only
//! reports that a newer stable release exists).
//!
//! Licensing (LGPL/MPL compliance): LibreOffice is licensed under
//! the Mozilla Public License 2.0 and the GNU LGPLv3+. The app does
//! not bundle the LibreOffice binaries — it downloads the official
//! installer on first use — but it ships the full MPL-2.0 and
//! LGPL-3.0 texts plus an attribution notice in
//! `third-party/libreoffice/` (staged into the Windows installer's
//! `THIRD-PARTY-LICENSES/` folder by `scripts/build-windows-installer.sh`),
//! and the Settings page names the pinned version and its licences.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};

use crate::error::Error;
use crate::process::no_window;

/// Environment override for the LibreOffice binary (tests and
/// power users): when set, it wins over every other lookup.
pub const OFFICE_ENV_OVERRIDE: &str = "PDF_ALL_IN_ONE_OFFICE_BIN";

/// Pinned LibreOffice release for the Windows first-use download
/// (M20 team decision: pin one exact release so the download is
/// reproducible and the SHA-256 below can be checked; the Settings
/// page offers a manual update check, never a silent upgrade).
pub const PINNED_LIBREOFFICE_VERSION: &str = "25.8.7";
/// Official download URL of the pinned Windows installer.
pub const PINNED_LIBREOFFICE_WINDOWS_URL: &str =
    "https://download.documentfoundation.org/libreoffice/stable/25.8.7/win/x86_64/LibreOffice_25.8.7_Win_x86-64.msi";
/// SHA-256 of the pinned installer, read from the `.sha256` file
/// next to it on download.documentfoundation.org (9/12/2026).
pub const PINNED_LIBREOFFICE_WINDOWS_SHA256: &str =
    "ecdb65e76f5e91dc198b8c8dce5b5d6e1eb12fea6023553e52b591afd10b619d";
/// Size of the pinned installer in bytes, from its `Content-Length`
/// header (9/12/2026): 366,170,112 B ≈ 349.2 MiB. Shown to the user
/// before the download starts.
pub const PINNED_LIBREOFFICE_WINDOWS_SIZE_BYTES: u64 = 366_170_112;
/// File name of the pinned installer (the last path segment of
/// the URL above), used for the downloaded file on disk.
pub const PINNED_LIBREOFFICE_WINDOWS_FILE_NAME: &str =
    "LibreOffice_25.8.7_Win_x86-64.msi";
/// Licences of the downloaded engine, shown next to the download.
pub const OFFICE_DOWNLOAD_LICENSES: &str = "MPL-2.0 and LGPLv3+";
/// Directory listing used by the manual update check.
pub const OFFICE_UPDATE_CHECK_URL: &str =
    "https://download.documentfoundation.org/libreoffice/stable/";

/// The LibreOffice engine's state on this machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OfficeStatus {
    /// A usable `soffice` binary was found; `version` is the
    /// `X.Y.Z.W` string from `soffice --version`.
    Ready { path: PathBuf, version: String },
    /// No binary was found anywhere we look.
    Missing,
}

/// Local application-data directory (same rules as the app layer's
/// `storage::usage_path` parent): `%APPDATA%/PDF All in One 247`
/// on Windows, `$XDG_DATA_HOME` or `~/.local/share` on Linux,
/// `~/Library/Application Support` on macOS.
pub fn office_data_dir() -> Option<PathBuf> {
    if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join("PDF All in One 247"))
    } else if cfg!(target_os = "macos") {
        home_dir().map(|p| {
            p.join("Library")
                .join("Application Support")
                .join("PDF All in One 247")
        })
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| home_dir().map(|p| p.join(".local").join("share")))
            .map(|p| p.join("pdf-all-in-one-247"))
    }
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").map(PathBuf::from))
}

/// Parse `soffice --version` output (`LibreOffice 24.2.7.2
/// 420(Build:2)`) into the version number, or `None` when the
/// output does not look like LibreOffice.
pub fn parse_office_version(output: &str) -> Option<String> {
    let mut parts = output.split_whitespace();
    if parts.next() == Some("LibreOffice") {
        parts.next().map(|v| v.to_string())
    } else {
        None
    }
}

/// Well-known Windows install locations for a system-wide
/// LibreOffice (checked after `PATH`).
fn windows_install_paths() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for drive in ["C:", "D:"] {
        for base in [
            format!("{drive}\\Program Files\\LibreOffice\\program\\soffice.exe"),
            format!("{drive}\\Program Files (x86)\\LibreOffice\\program\\soffice.exe"),
        ] {
            out.push(PathBuf::from(base));
        }
    }
    out
}

/// Find a usable `soffice` binary: the `PDF_ALL_IN_ONE_OFFICE_BIN`
/// override first, then a copy bundled under the app data directory
/// (`engines/libreoffice/program/soffice[.exe]` — the layout the
/// first-use download installs into), then `PATH`, then the
/// well-known Windows install locations. Returns `None` when
/// nothing is found.
pub fn resolve_office_binary() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os(OFFICE_ENV_OVERRIDE) {
        let p = PathBuf::from(p);
        if p.is_file() {
            return Some(p);
        }
        return None;
    }
    if let Some(data) = office_data_dir() {
        let exe = if cfg!(target_os = "windows") {
            "soffice.exe"
        } else {
            "soffice"
        };
        let bundled = data
            .join("engines")
            .join("libreoffice")
            .join("program")
            .join(exe);
        if bundled.is_file() {
            return Some(bundled);
        }
    }
    for name in ["soffice", "libreoffice"] {
        if let Some(found) = find_on_path(name) {
            return Some(found);
        }
    }
    if cfg!(target_os = "windows") {
        for p in windows_install_paths() {
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

fn find_on_path(name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    let exe = if cfg!(target_os = "windows") {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(&exe);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Run `<binary> --version` and parse the version string.
pub fn office_version(binary: &Path) -> Result<String, Error> {
    let mut cmd = Command::new(binary);
    cmd.arg("--version");
    no_window(&mut cmd);
    let output = cmd.output().map_err(|e| Error::EngineUnavailable {
        detail: format!("could not run the LibreOffice engine: {e}"),
    })?;
    if !output.status.success() {
        return Err(Error::EngineUnavailable {
            detail: "the LibreOffice engine did not report its version".to_string(),
        });
    }
    let text = String::from_utf8_lossy(&output.stdout);
    parse_office_version(&text).ok_or_else(|| Error::EngineUnavailable {
        detail: "the LibreOffice engine did not report its version".to_string(),
    })
}

/// The engine state: a found binary plus its version, or Missing.
pub fn office_status() -> OfficeStatus {
    match resolve_office_binary() {
        Some(path) => match office_version(&path) {
            Ok(version) => OfficeStatus::Ready { path, version },
            Err(_) => OfficeStatus::Missing,
        },
        None => OfficeStatus::Missing,
    }
}

/// Outcome of a successful Office conversion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfficeOutcome {
    /// Pages in the output, when the output is a PDF.
    pub page_count: Option<usize>,
    /// Extra fact for the result panel (OCR was run first, the
    /// sheet layout, the page size used, …). `None` when there is
    /// nothing to add.
    pub note: Option<String>,
}

fn unique_temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!(
        "pdf-all-in-one-247-{}-{}-{}",
        tag,
        std::process::id(),
        nanos
    ))
}

/// A `file://` URL for a local directory (LibreOffice's
/// `-env:UserInstallation` takes one). Backslashes become slashes;
/// on Windows the drive form is `file:///C:/…`.
fn file_url(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    if text.starts_with('/') {
        format!("file://{text}")
    } else {
        format!("file:///{text}")
    }
}

/// Run a child process to completion, watching the cancel flag:
/// when it is set the child is killed and [`Error::Cancelled`] is
/// returned. Stdout/stderr are captured; on failure the last lines
/// of stderr ride in the error detail so the user sees LibreOffice's
/// own reason instead of a generic message.
fn run_child_cancelable(
    mut cmd: Command,
    cancel: &AtomicBool,
    what: &str,
) -> Result<std::process::Output, Error> {
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());
    no_window(&mut cmd);
    let mut child: Child = cmd.spawn().map_err(|e| Error::EngineUnavailable {
        detail: format!("could not start {what}: {e}"),
    })?;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let mut out = child
                    .wait_with_output()
                    .unwrap_or_else(|_| std::process::Output {
                        status,
                        stdout: Vec::new(),
                        stderr: Vec::new(),
                    });
                out.status = status;
                return Ok(out);
            }
            Ok(None) => {
                if cancel.load(Ordering::SeqCst) {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(Error::Cancelled);
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            Err(e) => {
                return Err(Error::EngineUnavailable {
                    detail: format!("could not run {what}: {e}"),
                });
            }
        }
    }
}

/// Run one headless LibreOffice conversion: `soffice --headless
/// --convert-to <spec> --outdir <out_dir> <input>`, with an
/// isolated throwaway user profile so parallel runs never fight
/// over the default profile lock. Returns the file LibreOffice
/// wrote into `out_dir` (named `<stem>.<ext>`).
fn libreoffice_convert(
    binary: &Path,
    input: &Path,
    out_dir: &Path,
    convert_spec: &str,
    extra_args: &[&str],
    cancel: &AtomicBool,
) -> Result<PathBuf, Error> {
    let profile_dir = unique_temp_dir("lo-profile");
    fs::create_dir_all(&profile_dir).map_err(Error::Io)?;
    let stem = input
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "output".to_string());
    let ext = convert_spec
        .split(':')
        .next()
        .unwrap_or("pdf")
        .trim_matches('"');
    let expected = out_dir.join(format!("{stem}.{ext}"));
    let mut cmd = Command::new(binary);
    cmd.arg(format!(
        "-env:UserInstallation={}",
        file_url(&profile_dir)
    ));
    cmd.args(["--headless", "--norestore"]);
    for arg in extra_args {
        cmd.arg(arg);
    }
    cmd.args(["--convert-to", convert_spec, "--outdir"]);
    cmd.arg(out_dir);
    cmd.arg(input);
    let output = run_child_cancelable(cmd, cancel, "LibreOffice")?;
    let _ = fs::remove_dir_all(&profile_dir);
    if cancel.load(Ordering::SeqCst) {
        return Err(Error::Cancelled);
    }
    if !output.status.success() || !expected.is_file() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let reason = stderr
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.contains("javaldx"))
            .last()
            .unwrap_or("LibreOffice reported no reason")
            .trim()
            .to_string();
        return Err(Error::EngineUnavailable {
            detail: format!("LibreOffice could not convert this file: {reason}"),
        });
    }
    Ok(expected)
}

/// Move a converted file into its final place (rename, falling
/// back to copy + delete across filesystems).
fn move_into_place(from: &Path, to: &Path) -> Result<(), Error> {
    if fs::rename(from, to).is_err() {
        fs::copy(from, to).map_err(Error::Io)?;
        let _ = fs::remove_file(from);
    }
    Ok(())
}

/// Check a file is a real OOXML zip holding `required_entry`
/// (central-directory scan, no decompression): a Draw export
/// misnamed `.docx` fails this check instead of reaching the user.
pub fn zip_has_entry(path: &Path, required_entry: &str) -> Result<bool, Error> {
    let bytes = fs::read(path).map_err(Error::Io)?;
    Ok(zip_entries(&bytes)
        .iter()
        .any(|name| name == required_entry))
}

/// Entry names of a ZIP file, read from its central directory.
pub fn zip_entries(bytes: &[u8]) -> Vec<String> {
    let mut names = Vec::new();
    // End of central directory: last 22+ bytes, signature PK\x05\x06.
    let mut eocd: Option<usize> = None;
    if bytes.len() >= 22 {
        let mut i = bytes.len() - 22;
        loop {
            if &bytes[i..i + 4] == b"PK\x05\x06" {
                eocd = Some(i);
                break;
            }
            if i == 0 {
                break;
            }
            i -= 1;
            if bytes.len() - i > 65557 {
                break;
            }
        }
    }
    let Some(eocd) = eocd else {
        return names;
    };
    let count = u16::from_le_bytes([bytes[eocd + 10], bytes[eocd + 11]]) as usize;
    let cd_offset = u32::from_le_bytes([
        bytes[eocd + 16],
        bytes[eocd + 17],
        bytes[eocd + 18],
        bytes[eocd + 19],
    ]) as usize;
    let mut pos = cd_offset;
    for _ in 0..count {
        if pos + 46 > bytes.len() || &bytes[pos..pos + 4] != b"PK\x01\x02" {
            break;
        }
        let name_len = u16::from_le_bytes([bytes[pos + 28], bytes[pos + 29]]) as usize;
        let extra_len = u16::from_le_bytes([bytes[pos + 30], bytes[pos + 31]]) as usize;
        let comment_len = u16::from_le_bytes([bytes[pos + 32], bytes[pos + 33]]) as usize;
        let start = pos + 46;
        if start + name_len > bytes.len() {
            break;
        }
        names.push(String::from_utf8_lossy(&bytes[start..start + name_len]).to_string());
        pos = start + name_len + extra_len + comment_len;
    }
    names
}

/// Convert any Office file (`.docx`/`.doc`/`.xlsx`/`.xls`/
/// `.pptx`/`.ppt`, …) to PDF with LibreOffice headless.
pub fn office_to_pdf(
    binary: &Path,
    input: &Path,
    output: &Path,
    cancel: &AtomicBool,
) -> Result<OfficeOutcome, Error> {
    let work = unique_temp_dir("lo-out");
    fs::create_dir_all(&work).map_err(Error::Io)?;
    let produced = libreoffice_convert(binary, input, &work, "pdf", &[], cancel);
    let result = match produced {
        Ok(path) => {
            move_into_place(&path, output)?;
            let info = crate::document::open_and_validate(output)?;
            Ok(OfficeOutcome {
                page_count: Some(info.page_count),
                note: None,
            })
        }
        Err(e) => Err(e),
    };
    let _ = fs::remove_dir_all(&work);
    result
}

/// Run the OCR pre-pass shared by the three PDF → Office tools:
/// when `use_ocr` is on, the input first gains a searchable text
/// layer (the existing T-OCR-01 engine, English, 300 dpi), so
/// LibreOffice can extract text from scanned pages too. Returns
/// the file to convert (the original, or a temp searchable copy
/// the caller must delete).
fn maybe_ocr_first(
    input: &Path,
    use_ocr: bool,
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> Result<(PathBuf, Option<PathBuf>), Error> {
    if !use_ocr {
        return Ok((input.to_path_buf(), None));
    }
    let dir = unique_temp_dir("lo-ocr");
    fs::create_dir_all(&dir).map_err(Error::Io)?;
    let tmp = dir.join("searchable.pdf");
    let options = crate::ocr::OcrOptions::default();
    crate::ocr::ocr_pdf(input, &tmp, &options, progress, cancel)?;
    Ok((tmp.clone(), Some(dir)))
}

/// PDF → Word (T-CFP-07): Writer import, real OOXML out.
/// Verified 9/12/2026: the default Draw import must NOT be used —
/// it writes an ODF Drawing file misnamed `.docx`.
pub fn pdf_to_word(
    binary: &Path,
    input: &Path,
    output: &Path,
    use_ocr: bool,
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> Result<OfficeOutcome, Error> {
    let (source, temp_dir) = maybe_ocr_first(input, use_ocr, progress, cancel)?;
    let work = unique_temp_dir("lo-out");
    fs::create_dir_all(&work).map_err(Error::Io)?;
    let produced = libreoffice_convert(
        binary,
        &source,
        &work,
        "docx:MS Word 2007 XML",
        &["--infilter=writer_pdf_import"],
        cancel,
    );
    let result = match produced {
        Ok(path) => {
            if !zip_has_entry(&path, "word/document.xml")? {
                return Err(Error::Unparseable {
                    path: input.to_path_buf(),
                    detail: "LibreOffice produced a file that is not a valid Word document"
                        .to_string(),
                });
            }
            move_into_place(&path, output)?;
            Ok(OfficeOutcome {
                page_count: None,
                note: use_ocr.then(|| "OCR was run first so scanned pages convert too.".to_string()),
            })
        }
        Err(e) => Err(e),
    };
    let _ = fs::remove_dir_all(&work);
    if let Some(dir) = temp_dir {
        let _ = fs::remove_dir_all(&dir);
    }
    result
}

/// PDF → PowerPoint (T-CFP-16): Impress import, real OOXML out.
pub fn pdf_to_powerpoint(
    binary: &Path,
    input: &Path,
    output: &Path,
    use_ocr: bool,
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> Result<OfficeOutcome, Error> {
    let (source, temp_dir) = maybe_ocr_first(input, use_ocr, progress, cancel)?;
    let work = unique_temp_dir("lo-out");
    fs::create_dir_all(&work).map_err(Error::Io)?;
    let produced = libreoffice_convert(
        binary,
        &source,
        &work,
        "pptx:Impress MS PowerPoint 2007 XML",
        &["--infilter=impress_pdf_import"],
        cancel,
    );
    let result = match produced {
        Ok(path) => {
            if !zip_has_entry(&path, "ppt/presentation.xml")? {
                return Err(Error::Unparseable {
                    path: input.to_path_buf(),
                    detail: "LibreOffice produced a file that is not a valid PowerPoint file"
                        .to_string(),
                });
            }
            move_into_place(&path, output)?;
            Ok(OfficeOutcome {
                page_count: None,
                note: use_ocr.then(|| "OCR was run first so scanned pages convert too.".to_string()),
            })
        }
        Err(e) => Err(e),
    };
    let _ = fs::remove_dir_all(&work);
    if let Some(dir) = temp_dir {
        let _ = fs::remove_dir_all(&dir);
    }
    result
}

// ---------------------------------------------------------------------------
// PDF → Excel (T-CFP-08): pure-Rust .xlsx writer (M20 decision —
// LibreOffice has no PDF → Calc import path, verified 9/12/2026).
// ---------------------------------------------------------------------------

/// How the extracted text is laid out in the workbook.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExcelLayout {
    /// Every page's lines go into one sheet, with a `Page N`
    /// header row before each page's lines.
    #[default]
    OneSheet,
    /// One sheet per page (`Page 1`, `Page 2`, …).
    MultipleSheets,
}

/// CRC-32 (IEEE, polynomial 0xEDB88320), for the stored-entry ZIP
/// writer below. Table-driven, no dependency.
fn crc32(data: &[u8]) -> u32 {
    // Built once per call from the polynomial: fast enough for
    // spreadsheet-sized files (a few hundred KB at most).
    let mut table = [0u32; 256];
    for (i, entry) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
        *entry = c;
    }
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc = table[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

/// Write a ZIP archive holding `files` as **stored** (uncompressed)
/// entries: no DEFLATE dependency, and readers can verify the
/// contents without inflating. Names use forward slashes.
pub fn write_zip_stored(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    for (name, data) in files {
        let offset = out.len() as u32;
        let crc = crc32(data);
        let name_bytes = name.as_bytes();
        // Local file header.
        out.extend_from_slice(b"PK\x03\x04");
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0u16.to_le_bytes()); // flags
        out.extend_from_slice(&0u16.to_le_bytes()); // method = stored
        out.extend_from_slice(&0u16.to_le_bytes()); // mod time
        out.extend_from_slice(&0u16.to_le_bytes()); // mod date
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra length
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(data);
        // Central directory entry.
        central.extend_from_slice(b"PK\x01\x02");
        central.extend_from_slice(&20u16.to_le_bytes()); // version made by
        central.extend_from_slice(&20u16.to_le_bytes()); // version needed
        central.extend_from_slice(&0u16.to_le_bytes()); // flags
        central.extend_from_slice(&0u16.to_le_bytes()); // method
        central.extend_from_slice(&0u16.to_le_bytes()); // mod time
        central.extend_from_slice(&0u16.to_le_bytes()); // mod date
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra
        central.extend_from_slice(&0u16.to_le_bytes()); // comment
        central.extend_from_slice(&0u16.to_le_bytes()); // disk
        central.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
        central.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name_bytes);
    }
    let cd_offset = out.len() as u32;
    let cd_size = central.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(b"PK\x05\x06");
    out.extend_from_slice(&0u16.to_le_bytes()); // disk
    out.extend_from_slice(&0u16.to_le_bytes()); // cd disk
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // comment length
    out
}

fn xml_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}

/// Build a minimal valid `.xlsx` from per-page text lines: one cell
/// per line, column A. `pages` is the text of each page as lines.
/// One-sheet mode puts every page's lines in `Sheet1` with a
/// `Page N` header row before each page; multi-sheet mode makes
/// one sheet per page.
pub fn build_xlsx(pages: &[Vec<String>], layout: ExcelLayout) -> Vec<u8> {
    // Shared strings, in first-appearance order.
    let mut strings: Vec<String> = Vec::new();
    let index_of = |text: &str, strings: &mut Vec<String>| -> usize {
        if let Some(i) = strings.iter().position(|s| s == text) {
            i
        } else {
            strings.push(text.to_string());
            strings.len() - 1
        }
    };
    // Sheets: (name, rows of shared-string indices).
    let mut sheets: Vec<(String, Vec<usize>)> = Vec::new();
    match layout {
        ExcelLayout::OneSheet => {
            let mut rows: Vec<usize> = Vec::new();
            for (page_no, lines) in pages.iter().enumerate() {
                rows.push(index_of(&format!("Page {}", page_no + 1), &mut strings));
                for line in lines {
                    rows.push(index_of(line, &mut strings));
                }
            }
            sheets.push(("Sheet1".to_string(), rows));
        }
        ExcelLayout::MultipleSheets => {
            for (page_no, lines) in pages.iter().enumerate() {
                let mut rows: Vec<usize> = Vec::new();
                for line in lines {
                    rows.push(index_of(line, &mut strings));
                }
                sheets.push((format!("Page {}", page_no + 1), rows));
            }
            if sheets.is_empty() {
                sheets.push(("Sheet1".to_string(), Vec::new()));
            }
        }
    }
    if sheets.is_empty() {
        sheets.push(("Sheet1".to_string(), Vec::new()));
    }
    let mut shared = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<sst xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" count=\"",
    );
    let total_cells: usize = sheets.iter().map(|(_, rows)| rows.len()).sum();
    shared.push_str(&total_cells.to_string());
    shared.push_str("\" uniqueCount=\"");
    shared.push_str(&strings.len().to_string());
    shared.push_str("\">");
    for s in &strings {
        shared.push_str("<si><t xml:space=\"preserve\">");
        shared.push_str(&xml_escape(s));
        shared.push_str("</t></si>");
    }
    shared.push_str("</sst>");
    let mut content_types = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/>",
    );
    for (i, _) in sheets.iter().enumerate() {
        content_types.push_str(&format!(
            "<Override PartName=\"/xl/worksheets/sheet{}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>",
            i + 1
        ));
    }
    content_types.push_str("<Override PartName=\"/xl/sharedStrings.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sharedStrings+xml\"/><Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/></Types>");
    let mut workbook = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets>",
    );
    for (i, (name, _)) in sheets.iter().enumerate() {
        workbook.push_str(&format!(
            "<sheet name=\"{}\" sheetId=\"{}\" r:id=\"rId{}\"/>",
            xml_escape(name),
            i + 1,
            i + 1
        ));
    }
    workbook.push_str("</sheets></workbook>");
    let mut workbook_rels = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
    );
    for (i, _) in sheets.iter().enumerate() {
        workbook_rels.push_str(&format!(
            "<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet{}.xml\"/>",
            i + 1,
            i + 1
        ));
    }
    workbook_rels.push_str("<Relationship Id=\"rIdShared\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/sharedStrings\" Target=\"sharedStrings.xml\"/><Relationship Id=\"rIdStyles\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/></Relationships>");
    let rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>";
    let styles = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><fonts><font><sz val=\"11\"/><name val=\"Calibri\"/></font></fonts><fills><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill></fills><borders><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs><cellXfs><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/></cellXfs><cellStyles><cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/></cellStyles></styleSheet>";
    let mut files: Vec<(&str, &[u8])> = vec![
        ("[Content_Types].xml", content_types.as_bytes()),
        ("_rels/.rels", rels.as_bytes()),
        ("xl/workbook.xml", workbook.as_bytes()),
        ("xl/_rels/workbook.xml.rels", workbook_rels.as_bytes()),
        ("xl/sharedStrings.xml", shared.as_bytes()),
        ("xl/styles.xml", styles.as_bytes()),
    ];
    let mut sheet_xmls: Vec<String> = Vec::new();
    for (_, rows) in &sheets {
        let mut xml = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData>",
        );
        for (row_no, cell) in rows.iter().enumerate() {
            xml.push_str(&format!(
                "<row r=\"{}\"><c r=\"A{}\" t=\"s\"><v>{}</v></c></row>",
                row_no + 1,
                row_no + 1,
                cell
            ));
        }
        xml.push_str("</sheetData></worksheet>");
        sheet_xmls.push(xml);
    }
    let mut owned: Vec<(String, Vec<u8>)> = Vec::new();
    for (i, xml) in sheet_xmls.into_iter().enumerate() {
        owned.push((format!("xl/worksheets/sheet{}.xml", i + 1), xml.into_bytes()));
    }
    for (name, data) in &owned {
        files.push((name.as_str(), data.as_slice()));
    }
    write_zip_stored(&files)
}

/// PDF → Excel (T-CFP-08): extract each page's text with PDFium
/// and write it as a spreadsheet. One cell per text line — the
/// tool extracts text, it does not reconstruct tables (the survey's
/// "tables" wording is iLovePDF's; a faithful table rebuild from
/// raw PDF text is a separate, harder problem, recorded in
/// CHANGELOG §M20).
pub fn pdf_to_excel(
    input: &Path,
    output: &Path,
    layout: ExcelLayout,
    use_ocr: bool,
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> Result<OfficeOutcome, Error> {
    let (source, temp_dir) = maybe_ocr_first(input, use_ocr, progress, cancel)?;
    let info = crate::document::open_and_validate(&source)?;
    let total = info.page_count;
    let mut pages: Vec<Vec<String>> = Vec::with_capacity(total);
    let mut textless: Vec<u32> = Vec::new();
    for page in 1..=total as u32 {
        if cancel.load(Ordering::SeqCst) {
            if let Some(dir) = &temp_dir {
                let _ = fs::remove_dir_all(dir);
            }
            return Err(Error::Cancelled);
        }
        let text = crate::render::page_text(&source, page - 1)
            .map_err(|e| crate::export::map_render_error(&source, e))?;
        let lines: Vec<String> = text
            .lines()
            .map(|l| l.trim_end().to_string())
            .filter(|l| !l.trim().is_empty())
            .collect();
        if lines.is_empty() {
            textless.push(page);
        }
        pages.push(lines);
        progress(page as usize, total);
    }
    let bytes = build_xlsx(&pages, layout);
    fs::write(output, &bytes).map_err(Error::Io)?;
    if let Some(dir) = temp_dir {
        let _ = fs::remove_dir_all(&dir);
    }
    let note = if textless.is_empty() {
        None
    } else {
        Some(format!(
            "{} of {} pages had no text to extract.",
            textless.len(),
            total
        ))
    };
    Ok(OfficeOutcome {
        page_count: None,
        note,
    })
}

// ---------------------------------------------------------------------------
// HTML → PDF (T-C2P-34).
// ---------------------------------------------------------------------------

/// Paper sizes for HTML → PDF (explicit millimetres — LibreOffice
/// honours `@page { size: 148mm 210mm; }` but ignores named sizes
/// such as `A5`, verified 9/12/2026).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HtmlPageSize {
    A3,
    #[default]
    A4,
    A5,
    Letter,
}

impl HtmlPageSize {
    /// Width × height in millimetres, portrait.
    pub fn dimensions_mm(self) -> (f32, f32) {
        match self {
            HtmlPageSize::A3 => (297.0, 420.0),
            HtmlPageSize::A4 => (210.0, 297.0),
            HtmlPageSize::A5 => (148.0, 210.0),
            HtmlPageSize::Letter => (215.9, 279.4),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            HtmlPageSize::A3 => "A3",
            HtmlPageSize::A4 => "A4",
            HtmlPageSize::A5 => "A5",
            HtmlPageSize::Letter => "US Letter",
        }
    }
}

/// Page orientation for HTML → PDF.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HtmlOrientation {
    #[default]
    Portrait,
    Landscape,
}

/// Page margins for HTML → PDF (survey values: Small 10 mm,
/// Big 25 mm).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HtmlMargin {
    #[default]
    None,
    Small,
    Big,
}

impl HtmlMargin {
    pub fn millimetres(self) -> f32 {
        match self {
            HtmlMargin::None => 0.0,
            HtmlMargin::Small => 10.0,
            HtmlMargin::Big => 25.0,
        }
    }
}

/// Options for HTML → PDF (T-C2P-34).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HtmlToPdfOptions {
    pub page_size: HtmlPageSize,
    pub orientation: HtmlOrientation,
    pub margin: HtmlMargin,
    /// One continuous long page instead of paged output
    /// (two-pass render: count pages first, then re-render with a
    /// page height of pages × page height).
    pub single_long_page: bool,
}

impl Default for HtmlToPdfOptions {
    fn default() -> Self {
        HtmlToPdfOptions {
            page_size: HtmlPageSize::A4,
            orientation: HtmlOrientation::Portrait,
            margin: HtmlMargin::None,
            single_long_page: true,
        }
    }
}

/// LibreOffice Writer's maximum page height, in millimetres
/// (600 cm). The single-long-page height is capped here.
pub const MAX_LONG_PAGE_HEIGHT_MM: f32 = 6000.0;

/// Inject the `@page` rule for the chosen size / orientation /
/// margin into an HTML document (right after `<head…>` when there
/// is one, otherwise at the very top).
pub fn inject_page_css(html: &str, options: HtmlToPdfOptions, height_mm: f32) -> String {
    let (mut w, mut h) = options.page_size.dimensions_mm();
    if options.orientation == HtmlOrientation::Landscape {
        std::mem::swap(&mut w, &mut h);
    }
    h = height_mm;
    let rule = format!(
        "<style>@page {{ size: {w}mm {h}mm; margin: {m}mm; }}</style>",
        w = format_mm(w),
        h = format_mm(h),
        m = format_mm(options.margin.millimetres()),
    );
    if let Some(pos) = find_head_end(html) {
        let mut out = String::with_capacity(html.len() + rule.len());
        out.push_str(&html[..pos]);
        out.push_str(&rule);
        out.push_str(&html[pos..]);
        out
    } else {
        format!("{rule}{html}")
    }
}

fn format_mm(value: f32) -> String {
    if value.fract() == 0.0 {
        format!("{value:.0}")
    } else {
        format!("{value:.1}")
    }
}

/// Byte index just past the `<head…>` opening tag, if any.
fn find_head_end(html: &str) -> Option<usize> {
    let lower = html.to_ascii_lowercase();
    let start = lower.find("<head")?;
    let after = lower[start..].find('>')?;
    Some(start + after + 1)
}

/// HTML → PDF (T-C2P-34) via LibreOffice's Writer/Web import.
/// `single_long_page` renders twice: once paged to count pages,
/// once with a tall `@page` so the whole document is one page.
pub fn html_to_pdf(
    binary: &Path,
    input: &Path,
    output: &Path,
    options: HtmlToPdfOptions,
    cancel: &AtomicBool,
) -> Result<OfficeOutcome, Error> {
    let raw = fs::read_to_string(input).map_err(|e| Error::Unparseable {
        path: input.to_path_buf(),
        detail: format!("could not read the HTML file: {e}"),
    })?;
    let work = unique_temp_dir("lo-html");
    fs::create_dir_all(&work).map_err(Error::Io)?;
    let (_, page_h) = options.page_size.dimensions_mm();
    let paged = inject_page_css(&raw, options, page_h);
    let paged_path = work.join("page.html");
    fs::write(&paged_path, paged.as_bytes()).map_err(Error::Io)?;
    let out_dir = work.join("out");
    fs::create_dir_all(&out_dir).map_err(Error::Io)?;
    let first = libreoffice_convert(binary, &paged_path, &out_dir, "pdf", &[], cancel)?;
    let info = crate::document::open_and_validate(&first)?;
    let pages = info.page_count;
    if !options.single_long_page || pages <= 1 {
        move_into_place(&first, output)?;
        let _ = fs::remove_dir_all(&work);
        return Ok(OfficeOutcome {
            page_count: Some(pages),
            note: None,
        });
    }
    let tall_h = (pages as f32 * page_h).min(MAX_LONG_PAGE_HEIGHT_MM);
    let capped = tall_h < pages as f32 * page_h;
    let long = inject_page_css(&raw, options, tall_h);
    let long_path = work.join("long.html");
    fs::write(&long_path, long.as_bytes()).map_err(Error::Io)?;
    let out_dir2 = work.join("out2");
    fs::create_dir_all(&out_dir2).map_err(Error::Io)?;
    let second = libreoffice_convert(binary, &long_path, &out_dir2, "pdf", &[], cancel)?;
    let info2 = crate::document::open_and_validate(&second)?;
    move_into_place(&second, output)?;
    let _ = fs::remove_dir_all(&work);
    Ok(OfficeOutcome {
        page_count: Some(info2.page_count),
        note: capped.then(|| {
            "The page was capped at the tallest size LibreOffice allows, so very long pages may still split.".to_string()
        }),
    })
}

// ---------------------------------------------------------------------------
// First-use download (Windows MSI) + update check, via system curl.
// ---------------------------------------------------------------------------

/// SHA-256 of bytes, lowercase hex.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// SHA-256 of a file, streamed (the installer is ~350 MB).
fn sha256_file(path: &Path) -> Result<String, Error> {
    use std::io::Read;
    let file = fs::File::open(path).map_err(Error::Io)?;
    let mut reader = std::io::BufReader::new(file);
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = reader.read(&mut buf).map_err(Error::Io)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
}

fn curl_binary() -> Result<PathBuf, Error> {
    if cfg!(target_os = "windows") {
        if let Some(p) = find_on_path("curl") {
            return Ok(p);
        }
        // curl.exe ships with Windows 10 1803+ in System32.
        let sys32 = std::env::var_os("SystemRoot")
            .map(|r| PathBuf::from(r).join("System32").join("curl.exe"));
        if let Some(p) = sys32 {
            if p.is_file() {
                return Ok(p);
            }
        }
        Err(Error::EngineUnavailable {
            detail: "curl is not available on this machine, so the LibreOffice installer cannot be downloaded automatically. Install LibreOffice from libreoffice.org and the app will find it.".to_string(),
        })
    } else {
        find_on_path("curl").ok_or_else(|| Error::EngineUnavailable {
            detail: "curl is not installed, so the file cannot be downloaded automatically.".to_string(),
        })
    }
}

/// Download `url` to `dest` with the system curl, reporting
/// progress as `(downloaded_bytes, expected_total_bytes)` — the
/// total is `expected_size` when given, else `None`. The callback
/// fires from a watcher thread that polls the growing file, so the
/// progress bar moves even though curl itself runs silently. On
/// any failure (network error, size mismatch, hash mismatch) the
/// partial file is removed and a plain-language error is returned,
/// so the user can press Download again.
pub fn download_file(
    url: &str,
    dest: &Path,
    expected_sha256: Option<&str>,
    expected_size: Option<u64>,
    progress: &mut dyn FnMut(u64, Option<u64>),
    cancel: &AtomicBool,
) -> Result<u64, Error> {
    let curl = curl_binary()?;
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(Error::Io)?;
    }
    let _ = fs::remove_file(dest);
    let dest_owned = dest.to_path_buf();
    let (stop_tx, stop_rx) = mpsc::channel::<()>();
    let (prog_tx, prog_rx) = mpsc::channel::<u64>();
    let watcher = std::thread::spawn(move || loop {
        if stop_rx.try_recv().is_ok() {
            break;
        }
        let size = fs::metadata(&dest_owned).map(|m| m.len()).unwrap_or(0);
        let _ = prog_tx.send(size);
        std::thread::sleep(std::time::Duration::from_millis(100));
    });
    let mut cmd = Command::new(curl);
    cmd.args(["-L", "--fail", "--max-time", "3600", "-o"]);
    cmd.arg(dest);
    cmd.arg(url);
    let result = run_child_cancelable(cmd, cancel, "the download");
    let _ = stop_tx.send(());
    let _ = watcher.join();
    // Drain the last progress values; the final size is read below.
    while let Ok(size) = prog_rx.try_recv() {
        progress(size, expected_size);
    }
    match result {
        Err(e) => {
            let _ = fs::remove_file(dest);
            if matches!(e, Error::Cancelled) {
                return Err(e);
            }
            return Err(Error::DownloadFailed {
                detail: "The download failed — check the network connection and try again. Nothing was installed.".to_string(),
            });
        }
        Ok(output) => {
            if !output.status.success() {
                let _ = fs::remove_file(dest);
                return Err(Error::DownloadFailed {
                    detail: "The download failed — check the network connection and try again. Nothing was installed.".to_string(),
                });
            }
        }
    }
    let size = fs::metadata(dest).map(|m| m.len()).unwrap_or(0);
    progress(size, expected_size);
    if let Some(expected) = expected_size {
        if size != expected {
            let _ = fs::remove_file(dest);
            return Err(Error::DownloadFailed {
                detail: format!(
                    "The downloaded file is {size} bytes but should be {expected} bytes, so it was discarded. Try the download again."
                ),
            });
        }
    }
    if let Some(expected_hash) = expected_sha256 {
        let actual = sha256_file(dest)?;
        if actual != expected_hash.to_ascii_lowercase() {
            let _ = fs::remove_file(dest);
            return Err(Error::DownloadFailed {
                detail: "The downloaded file failed its checksum, so it was discarded. Try the download again.".to_string(),
            });
        }
    }
    Ok(size)
}

/// Parse a download.documentfoundation.org directory listing for
/// stable release numbers (`href="25.8.7/"`), newest first.
pub fn parse_stable_versions(listing: &str) -> Vec<String> {
    let mut versions: Vec<String> = Vec::new();
    for part in listing.split("href=\"").skip(1) {
        let Some(end) = part.find('"') else {
            continue;
        };
        let href = &part[..end];
        let name = href.trim_end_matches('/');
        let mut dots = name.split('.');
        let ok = name.len() >= 5
            && !name.contains(|c: char| !(c.is_ascii_digit() || c == '.'))
            && dots.clone().count() == 3
            && dots.all(|p| !p.is_empty() && p.parse::<u32>().is_ok());
        if ok && !versions.contains(&name.to_string()) {
            versions.push(name.to_string());
        }
    }
    versions.sort_by(|a, b| version_cmp(b, a));
    versions
}

fn version_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let pa: Vec<u32> = a.split('.').filter_map(|p| p.parse().ok()).collect();
    let pb: Vec<u32> = b.split('.').filter_map(|p| p.parse().ok()).collect();
    pa.cmp(&pb)
}

/// Manual update check: fetch the stable listing and return the
/// newest stable release number. Never downloads or installs
/// anything; the caller decides what to tell the user.
pub fn latest_stable_version(cancel: &AtomicBool) -> Result<String, Error> {
    let dir = unique_temp_dir("lo-check");
    fs::create_dir_all(&dir).map_err(Error::Io)?;
    let dest = dir.join("stable.html");
    let mut sink = |_: u64, _: Option<u64>| {};
    let result = download_file(OFFICE_UPDATE_CHECK_URL, &dest, None, None, &mut sink, cancel);
    let text = result.and_then(|_| fs::read_to_string(&dest).map_err(Error::Io));
    let _ = fs::remove_dir_all(&dir);
    let text = text?;
    parse_stable_versions(&text)
        .into_iter()
        .next()
        .ok_or_else(|| Error::DownloadFailed {
            detail: "The update check could not read the LibreOffice release list. Try again later.".to_string(),
        })
}

/// Run the pinned Windows installer quietly (`msiexec /qn`).
/// Windows only: on other systems the user runs the installer
/// themselves (the app only ever downloads on Windows).
#[cfg(target_os = "windows")]
pub fn install_office_msi(msi_path: &Path, cancel: &AtomicBool) -> Result<(), Error> {
    let mut cmd = Command::new("msiexec");
    cmd.args(["/i"]);
    cmd.arg(msi_path);
    cmd.args(["/qn", "/norestart"]);
    let output = run_child_cancelable(cmd, cancel, "the LibreOffice installer")?;
    if output.status.success() {
        Ok(())
    } else {
        Err(Error::EngineUnavailable {
            detail: format!(
                "The LibreOffice installer did not finish (it may need administrator rights). The downloaded file is still at {} — run it by hand to finish the install.",
                msi_path.display()
            ),
        })
    }
}

/// Write pasted HTML to a file the converter can read (the HTML
/// tool's Paste tab). The file lives in the system temp directory
/// under a unique name; the caller deletes it after the run.
pub fn write_pasted_html(text: &str) -> Result<PathBuf, Error> {
    let dir = unique_temp_dir("lo-paste");
    fs::create_dir_all(&dir).map_err(Error::Io)?;
    let path = dir.join("pasted.html");
    fs::write(&path, text.as_bytes()).map_err(Error::Io)?;
    Ok(path)
}
