// Copyright 2026 CreatorOps Studio
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! Job runner — the async-job pattern (spec/architecture-spec.md §2.1–§2.2).
//!
//! A long job never blocks the interface: the job runs on a worker thread,
//! reports progress through a channel, and the UI repaints on progress.
//! The user can cancel a running job from every tool screen.
//!
//! M7: the worker runs a REAL job through `pdf-core` — it validates every
//! input first, writes to a temporary file in the output folder, and
//! renames it to the final name only on success, so a failed or cancelled
//! run never leaves a partial output behind (organize-manage.md §0.3
//! rules 2, 7, 10). The UI never touches PDF bytes (§2.6).
//!
//! Only Merge (T-ORG-01) has a real runner in M7; every other tool
//! reports itself as not built yet via [`is_implemented`] and the UI
//! refuses to start a job for it.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::thread::{self, JoinHandle};
use std::time::{SystemTime, UNIX_EPOCH};

/// Messages the worker thread sends to the UI thread.
#[derive(Debug)]
pub enum JobMsg {
    /// Progress as a fraction 0.0–1.0.
    Progress(f32),
    /// The job finished. The output is a real file on disk.
    Done { output: JobOutput },
    /// The job failed. `message` is plain language for the result area;
    /// the user's files and options are kept so the run can be retried.
    Failed { message: String },
    /// The job was cancelled and stopped cleanly; no output was written.
    Cancelled,
}

/// The output of a successful job.
#[derive(Debug, Clone)]
pub struct JobOutput {
    /// File name of the output (the resolved name, after collision handling).
    pub name: String,
    /// Full path of the output file.
    pub path: PathBuf,
    /// Output size in bytes.
    pub size: u64,
    /// Output page count, where the tool produces pages.
    pub pages: Option<usize>,
}

/// Everything a job needs, decided before the worker thread starts.
#[derive(Debug, Clone)]
pub struct JobRequest {
    /// Stable spec id of the tool to run (for example "T-ORG-01").
    pub tool_id: &'static str,
    /// Input files, in the order the user listed them.
    pub inputs: Vec<PathBuf>,
    /// Folder the output is written to.
    pub output_dir: PathBuf,
    /// Output file name (no folder). Already resolved against collisions
    /// by the worker; the caller passes the name the user sees.
    pub output_name: String,
    /// Merge option: insert a blank page between merged documents.
    /// NOTE (M7): `pdf-core::merge_pdfs` takes no blank-separator
    /// parameter, so the runner accepts the flag but cannot honour it
    /// yet — see the integration note in the M7 report. The flag is
    /// kept on the request so the option survives until the engine
    /// gains the parameter; it is never silently treated as applied.
    pub blank_separator: bool,
}

/// A running job: its progress channel, its cancel flag, and its thread.
pub struct JobHandle {
    /// The UI polls this every frame (non-blocking `try_recv`).
    pub rx: Receiver<JobMsg>,
    /// Setting this to `true` asks the worker to stop at the next step.
    pub cancel: Arc<AtomicBool>,
    /// Held so the thread is joined (detached on drop is not used: the
    /// worker always exits promptly after cancel or completion).
    _thread: JoinHandle<()>,
}

/// Whether the tool has a real job runner in this milestone.
/// M7: only Merge (T-ORG-01). All other tools arrive in M8/M9.
pub fn is_implemented(tool_id: &str) -> bool {
    tool_id == "T-ORG-01"
}

/// Default output name for a tool (organize-manage.md §0.3 rule 5):
/// the first input's file stem + a suffix naming the operation + the
/// output extension. Never equals an input name: the suffix is always
/// appended, so even an input already carrying the suffix gains another.
pub fn default_output_name(tool_id: &str, first_input: &Path) -> String {
    let (suffix, ext) = match tool_id {
        "T-ORG-01" => ("-merged", "pdf"),     // Merge
        "T-ORG-02" => ("-split", "pdf"),      // Split
        "T-CMP-01" => ("-compressed", "pdf"), // Compress
        "T-ORG-09" => ("-rotated", "pdf"),    // Rotate
        "T-SEC-01" => ("-protected", "pdf"),  // Protect
        "T-SEC-02" => ("-unlocked", "pdf"),   // Unlock
        "T-CFP-12" => ("-text", "txt"),       // PDF to Text
        "T-C2P-04" => ("-images", "pdf"),     // Images to PDF
        "T-CFP-01" => ("-page", "jpg"),       // PDF to Images
        _ => ("-output", "pdf"),
    };
    let stem = first_input
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "output".to_string());
    let name = format!("{}{}.{}", stem, suffix, ext);
    // Defensive: never hand back a name equal to the input's own name.
    let input_name = first_input
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    if name == input_name {
        format!("{}-output.{}", stem, ext)
    } else {
        name
    }
}

/// Resolve the final output path (architecture-spec §2.2): a collision
/// is resolved by a visible suffix before the extension — " (2)",
/// " (3)", … — never by silent overwrite.
pub fn resolve_output_path(output_dir: &Path, output_name: &str) -> PathBuf {
    let first = output_dir.join(output_name);
    if !first.exists() {
        return first;
    }
    let path = Path::new(output_name);
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| output_name.to_string());
    let ext = path.extension().map(|e| e.to_string_lossy().to_string());
    let mut n = 2u32;
    loop {
        let candidate_name = match &ext {
            Some(ext) => format!("{} ({}).{}", stem, n, ext),
            None => format!("{} ({})", stem, n),
        };
        let candidate = output_dir.join(candidate_name);
        if !candidate.exists() {
            return candidate;
        }
        n += 1;
    }
}

/// File name for a user-facing message: the plain name, falling back to
/// the full path when the path has no file name.
fn display_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.display().to_string())
}

/// Map a `pdf-core` error to a plain-language message for the user.
/// The message names the file where the error carries one. `Cancelled`
/// is never mapped: the runner handles cancellation separately.
pub fn map_error(e: &pdf_core::Error) -> String {
    match e {
        pdf_core::Error::NotPdf { path, .. } => {
            format!("\"{}\" is not a PDF file.", display_name(path))
        }
        pdf_core::Error::Unparseable { path, .. } => {
            format!(
                "\"{}\" could not be read as a PDF (the file may be damaged).",
                display_name(path)
            )
        }
        pdf_core::Error::EncryptedNoPassword { path, .. } => {
            format!(
                "\"{}\" is password-protected. Add the password to continue.",
                display_name(path)
            )
        }
        pdf_core::Error::WrongPassword { path, .. } => {
            format!("The password for \"{}\" is wrong.", display_name(path))
        }
        pdf_core::Error::EmptyDocument { path, .. } => {
            format!("\"{}\" has no pages.", display_name(path))
        }
        pdf_core::Error::Io(e) => {
            // The landed `pdf-core` error carries no file path for I/O
            // failures (tuple variant, OS error only), so this branch
            // cannot name a file. The runner names the file for
            // validation failures instead (see `map_error_for_input`),
            // which is the case the per-file message describes; this
            // branch covers failures found later (for example, the
            // output could not be written) and keeps the OS reason.
            format!("Could not read or write the file ({}).", e)
        }
        pdf_core::Error::Lopdf(_) => {
            // The lopdf error carries no file path of its own, so this
            // branch cannot name a file. The runner names the input it
            // was working on instead (see `map_error_for_input`).
            "Could not process the file (damaged or unsupported PDF).".to_string()
        }
        pdf_core::Error::Cancelled => {
            // Unreachable by construction — the runner matches
            // `Cancelled` before calling `map_error` — but the match
            // must stay exhaustive if the error type grows.
            "The job was cancelled.".to_string()
        }
    }
}

/// Map a `pdf-core` error that names no file (the `Lopdf` case) — or
/// an I/O failure for a known input — while still naming the input
/// being processed, for the runner's failure path. Kept separate from
/// [`map_error`] so the public mapping stays exactly the per-kind
/// messages above.
fn map_error_for_input(e: &pdf_core::Error, input: &Path) -> String {
    match e {
        pdf_core::Error::Lopdf(_) => {
            format!(
                "Could not process \"{}\" (damaged or unsupported PDF).",
                display_name(input)
            )
        }
        pdf_core::Error::Io(_) => {
            format!("Could not read \"{}\".", display_name(input))
        }
        _ => map_error(e),
    }
}

/// A short random suffix for the temporary file name, from the system
/// clock plus the process id — no new dependency.
fn temp_suffix() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{}-{}", std::process::id(), nanos)
}

/// Start a real job on a worker thread.
///
/// The worker:
/// 1. validates every input (exists, and `pdf-core::open_and_validate`
///    passes) — on failure it sends `Failed` and writes NOTHING;
/// 2. resolves the final output path (visible " (2)" suffix on
///    collision, never a silent overwrite);
/// 3. merges into a temporary file in the output folder
///    (`.pdf-all-in-one-247-<random>.tmp`);
/// 4. renames the temporary file to the final path ONLY on success —
///    on failure or cancel the temporary file is deleted, so no
///    partial output is ever left behind.
///
/// Progress comes from the merge's per-file callback. The cancel flag
/// is checked before the merge starts and is passed to `pdf-core`,
/// which checks it while it works.
pub fn start_job(req: JobRequest) -> JobHandle {
    let (tx, rx) = channel::<JobMsg>();
    let cancel = Arc::new(AtomicBool::new(false));
    let cancel_worker = Arc::clone(&cancel);
    let thread = thread::spawn(move || {
        // Guard: a job with no inputs cannot run.
        if req.inputs.is_empty() {
            let _ = tx.send(JobMsg::Failed {
                message: "No input files were provided.".to_string(),
            });
            return;
        }
        // Guard: only implemented tools run. The UI refuses earlier,
        // but the runner must never run a tool it does not know.
        if !is_implemented(req.tool_id) {
            let _ = tx.send(JobMsg::Failed {
                message: "This tool is not built yet.".to_string(),
            });
            return;
        }

        // 1. Validate every input before any processing starts
        // (organize-manage.md §0.3 rule 2). The first failing input
        // stops the run; nothing has been written yet.
        for input in &req.inputs {
            if !input.exists() {
                let _ = tx.send(JobMsg::Failed {
                    message: format!("Could not read \"{}\".", display_name(input)),
                });
                return;
            }
            if let Err(e) = pdf_core::open_and_validate(input) {
                if matches!(e, pdf_core::Error::Cancelled) {
                    let _ = tx.send(JobMsg::Cancelled);
                    return;
                }
                let _ = tx.send(JobMsg::Failed {
                    message: map_error_for_input(&e, input),
                });
                return;
            }
            if cancel_worker.load(Ordering::SeqCst) {
                let _ = tx.send(JobMsg::Cancelled);
                return;
            }
        }

        // 2. Resolve the final path now, so the name is fixed for the
        // whole run even if a file appears mid-run.
        let final_path = resolve_output_path(&req.output_dir, &req.output_name);

        // 3. Merge into a temporary file in the output folder.
        let tmp_name = format!(".pdf-all-in-one-247-{}.tmp", temp_suffix());
        let tmp_path = req.output_dir.join(tmp_name);
        let input_refs: Vec<&Path> = req.inputs.iter().map(|p| p.as_path()).collect();
        let tx_progress = tx.clone();
        // Index of the last input the merge reported as done. On a
        // failure that carries no file path of its own (the `Lopdf`
        // case), the failing input is most likely the next one after
        // this index, so the error can still name a file.
        let progress_index = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let progress_index_worker = Arc::clone(&progress_index);
        let mut on_progress = |done: usize, total: usize| {
            if total > 0 {
                progress_index_worker.store(done, Ordering::SeqCst);
                let _ = tx_progress.send(JobMsg::Progress(done as f32 / total as f32));
            }
        };
        let outcome =
            pdf_core::merge_pdfs(&input_refs, &tmp_path, &mut on_progress, &cancel_worker);
        match outcome {
            Ok(merge) => {
                // 4. Success: move the finished file into place.
                if let Err(e) = fs::rename(&tmp_path, &final_path) {
                    let _ = fs::remove_file(&tmp_path);
                    let _ = tx.send(JobMsg::Failed {
                        message: format!(
                            "Could not write \"{}\": {}.",
                            display_name(&final_path),
                            e
                        ),
                    });
                    return;
                }
                let size = fs::metadata(&final_path).map(|m| m.len()).unwrap_or(0);
                let name = display_name(&final_path);
                let _ = tx.send(JobMsg::Done {
                    output: JobOutput {
                        name,
                        path: final_path,
                        size,
                        pages: Some(merge.page_count),
                    },
                });
            }
            Err(pdf_core::Error::Cancelled) => {
                let _ = fs::remove_file(&tmp_path);
                let _ = tx.send(JobMsg::Cancelled);
            }
            Err(_) if cancel_worker.load(Ordering::SeqCst) => {
                // The engine reported another error, but the user asked
                // to cancel: cancellation wins, and no output is kept.
                let _ = fs::remove_file(&tmp_path);
                let _ = tx.send(JobMsg::Cancelled);
            }
            Err(e) => {
                let _ = fs::remove_file(&tmp_path);
                // A `Lopdf` failure names no file of its own; name the
                // input the merge was working on (see above).
                let message = match &e {
                    pdf_core::Error::Lopdf(_) => {
                        let idx = progress_index
                            .load(Ordering::SeqCst)
                            .min(req.inputs.len().saturating_sub(1));
                        map_error_for_input(&e, &req.inputs[idx])
                    }
                    _ => map_error(&e),
                };
                let _ = tx.send(JobMsg::Failed { message });
            }
        }
    });
    JobHandle {
        rx,
        cancel,
        _thread: thread,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn default_output_name_merge() {
        assert_eq!(
            default_output_name("T-ORG-01", Path::new("/tmp/report.pdf")),
            "report-merged.pdf"
        );
    }

    #[test]
    fn default_output_name_suffixes() {
        let cases = [
            ("T-ORG-02", "split", "pdf"),
            ("T-CMP-01", "compressed", "pdf"),
            ("T-ORG-09", "rotated", "pdf"),
            ("T-SEC-01", "protected", "pdf"),
            ("T-SEC-02", "unlocked", "pdf"),
            ("T-CFP-12", "text", "txt"),
            ("T-C2P-04", "images", "pdf"),
            ("T-CFP-01", "page", "jpg"),
        ];
        for (tool_id, suffix, ext) in cases {
            assert_eq!(
                default_output_name(tool_id, Path::new("/tmp/report.pdf")),
                format!("report-{}.{}", suffix, ext),
                "tool {}",
                tool_id
            );
        }
    }

    #[test]
    fn default_output_name_unknown_tool() {
        assert_eq!(
            default_output_name("T-XXX-99", Path::new("/tmp/report.pdf")),
            "report-output.pdf"
        );
    }

    #[test]
    fn default_output_name_never_equals_input() {
        // An input that already carries the suffix still gains another.
        let input = Path::new("/tmp/report-merged.pdf");
        let name = default_output_name("T-ORG-01", input);
        assert_eq!(name, "report-merged-merged.pdf");
        assert_ne!(name, "report-merged.pdf");
        // A stem with dots keeps the dots; an input with no extension
        // still gets a different name.
        assert_eq!(
            default_output_name("T-ORG-01", Path::new("/tmp/my.report.pdf")),
            "my.report-merged.pdf"
        );
        let bare = default_output_name("T-ORG-01", Path::new("/tmp/report"));
        assert_ne!(bare, "report");
        assert_eq!(bare, "report-merged.pdf");
    }

    fn unique_temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "pdf-all-in-one-247-job-test-{}-{}-{}",
            tag,
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn resolve_output_path_no_collision() {
        let dir = unique_temp_dir("nocollide");
        let resolved = resolve_output_path(&dir, "report-merged.pdf");
        assert_eq!(resolved, dir.join("report-merged.pdf"));
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn resolve_output_path_collision_sequence() {
        let dir = unique_temp_dir("collide");
        fs::write(dir.join("report-merged.pdf"), b"x").unwrap();
        assert_eq!(
            resolve_output_path(&dir, "report-merged.pdf"),
            dir.join("report-merged (2).pdf")
        );
        fs::write(dir.join("report-merged (2).pdf"), b"x").unwrap();
        assert_eq!(
            resolve_output_path(&dir, "report-merged.pdf"),
            dir.join("report-merged (3).pdf")
        );
        // Extension-less names get the suffix at the end.
        fs::write(dir.join("notes"), b"x").unwrap();
        assert_eq!(resolve_output_path(&dir, "notes"), dir.join("notes (2)"));
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn map_error_per_kind() {
        let pdf = PathBuf::from("/tmp/broken.pdf");
        assert_eq!(
            map_error(&pdf_core::Error::NotPdf { path: pdf.clone() }),
            "\"broken.pdf\" is not a PDF file."
        );
        assert_eq!(
            map_error(&pdf_core::Error::Unparseable {
                path: pdf.clone(),
                detail: "truncated".to_string(),
            }),
            "\"broken.pdf\" could not be read as a PDF (the file may be damaged)."
        );
        assert_eq!(
            map_error(&pdf_core::Error::EncryptedNoPassword { path: pdf.clone() }),
            "\"broken.pdf\" is password-protected. Add the password to continue."
        );
        assert_eq!(
            map_error(&pdf_core::Error::WrongPassword { path: pdf.clone() }),
            "The password for \"broken.pdf\" is wrong."
        );
        assert_eq!(
            map_error(&pdf_core::Error::EmptyDocument { path: pdf.clone() }),
            "\"broken.pdf\" has no pages."
        );
        assert_eq!(
            map_error(&pdf_core::Error::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "not found"
            ))),
            "Could not read or write the file (not found)."
        );
    }

    #[test]
    fn is_implemented_only_merge_in_m7() {
        assert!(is_implemented("T-ORG-01"));
        for other in ["T-ORG-02", "T-CMP-01", "T-SEC-01", "T-CFP-07", "T-EDT-01"] {
            assert!(
                !is_implemented(other),
                "{} must not be implemented in M7",
                other
            );
        }
    }
}
