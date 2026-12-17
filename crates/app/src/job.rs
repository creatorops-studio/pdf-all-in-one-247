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
//! M7 ran only Merge (T-ORG-01). M8 added Split (T-ORG-02) and Rotate
//! (T-ORG-09) to the same worker: [`start_job`] dispatches on the tool
//! id, and a run with no per-tool options in the request uses the spec
//! defaults (Split: one range covering all pages; Rotate: manual 90°
//! clockwise, all pages) until the M9 options panels supply real ones.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::thread::{self, JoinHandle};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::i18n::{self, Language};

/// Messages the worker thread sends to the UI thread.
#[derive(Debug)]
pub enum JobMsg {
    /// Progress as a fraction 0.0–1.0.
    Progress(f32),
    /// The job finished. Every output file the run produced, in order
    /// (one element for single-output tools, one per part for Split).
    Done { outputs: Vec<JobOutput> },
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
    /// Per-page Auto-Rotate results (T-ORG-09 auto mode only).
    /// `None` for every other tool. Confidence is `None` for
    /// TextVote/Failed pages and OSD refusals (U-20 still open — the
    /// UI shows "—" there, it never invents a number); weak/majority
    /// pages carry their best (still low) confidence.
    pub rotation_results: Option<Vec<pdf_core::PageRotationResult>>,
    /// Pages manual Rotate left unchanged because their stored
    /// /Rotate is not a multiple of 90° (U-04). Empty otherwise.
    pub skipped_pages: Vec<u32>,
    /// Files that failed inside an otherwise successful run, plus
    /// notes the result panel should state (Images to PDF: corrupt
    /// or unsupported files, "first frame only" notes). `None` when
    /// there is nothing to report.
    pub note: Option<String>,
}

impl JobOutput {
    /// A plain single output with no rotation detail.
    fn plain(name: String, path: PathBuf, size: u64, pages: Option<usize>) -> Self {
        Self {
            name,
            path,
            size,
            pages,
            rotation_results: None,
            skipped_pages: Vec::new(),
            note: None,
        }
    }
}

/// What Rotate should do (T-ORG-09): a manual quarter-turn, a
/// per-page set of quarter-turns (M18), or the one-click Auto-Rotate
/// detection pipeline.
#[derive(Debug, Clone, PartialEq)]
pub enum RotateRequest {
    Manual {
        amount: pdf_core::Rotation,
        selection: pdf_core::PageSelection,
        /// M18 bulk filter: all selected pages, or only the
        /// portrait / landscape ones among them.
        filter: pdf_core::RotatePageFilter,
    },
    /// M18 per-page mode: one quarter-turn per listed page (1-based);
    /// unlisted pages are copied unchanged.
    PerPage {
        angles: Vec<(u32, pdf_core::Rotation)>,
    },
    Auto,
}

/// What Protect should do (T-SEC-01): the new open password, an
/// optional separate permissions (owner) password, the strength
/// level, the seven restrictions (M18 — all allowed by default),
/// and the current password when the input is already protected.
/// Passwords live in this request only for the run; the worker
/// thread drops the whole request when the run ends, and they are
/// never written to disk or to any log (security.md cross-cutting
/// rules 1–3).
#[derive(Debug, Clone)]
pub struct ProtectRequest {
    /// The new open password (non-empty; the UI blocks empty and
    /// mismatched confirmation before the run starts).
    pub password: String,
    /// A separate permissions password, when the user set one.
    pub owner_password: Option<String>,
    /// Encryption strength. Default (when the UI has no panel yet):
    /// the strongest verified level, AES-256.
    pub strength: pdf_core::EncryptionStrength,
    /// Which of the seven actions the output forbids (M18). All
    /// allowed by default (the pre-M18 behaviour).
    pub restrictions: pdf_core::ProtectRestrictions,
    /// The input's current password, when the input is already
    /// protected.
    pub current_password: Option<String>,
}

/// Where Add Blank Page (T-ORG-07, M26) inserts the blank pages.
/// Page numbers are 1-based and refer to the input document
/// (organize-manage.md §T-ORG-07).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BlankPagePosition {
    /// Before the first page.
    Start,
    /// Before page N (1..=page count).
    Before(u32),
    /// After page N (1..=page count).
    After(u32),
    /// After the last page (the spec default).
    #[default]
    End,
}

/// The size of the inserted blank pages (T-ORG-07, M26).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BlankPageSize {
    /// Same size as the neighbouring page — the page before the
    /// insertion, or the first page when inserting at the start
    /// (the spec default).
    #[default]
    Neighbour,
    /// A4 portrait (595.28 x 841.89 pt, as in pdf-core create.rs).
    A4,
    /// US Letter portrait (612 x 792 pt).
    Letter,
}

/// Add Blank Page (T-ORG-07, M26): position, count and size.
/// The default is the spec default (and the whole of M25): one
/// blank page after the last page, at the last page's size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlankPageOptions {
    pub position: BlankPagePosition,
    /// How many blank pages to insert (1..=MAX_BLANK_PAGES).
    pub count: u32,
    pub size: BlankPageSize,
}

impl Default for BlankPageOptions {
    fn default() -> Self {
        BlankPageOptions {
            position: BlankPagePosition::End,
            count: 1,
            size: BlankPageSize::Neighbour,
        }
    }
}

/// Most blank pages one Add Blank Page run may insert (M26).
/// A larger count is refused, in the panel and in the runner, so a
/// mistyped number cannot produce a huge document.
pub const MAX_BLANK_PAGES: u32 = 1000;

/// Alternate & Mix (T-ORG-11, M26): how many pages to take from
/// each source in turn, and what happens when a source runs out.
/// The default is the spec default (and the whole of M25): step 1,
/// continue with the remaining sources.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlternateMixOptions {
    /// Pages taken from each source per turn (1..=MAX_MIX_STEP).
    /// A step larger than a source's page count is fine: that
    /// source contributes all its pages in its first turn
    /// (spec edge case).
    pub step: u32,
    /// `false` (default): keep cycling over the sources that
    /// still have pages. `true`: stop before the first round in
    /// which some source has no pages left, leaving the remaining
    /// pages of the longer sources out of the output.
    pub stop_when_exhausted: bool,
}

impl Default for AlternateMixOptions {
    fn default() -> Self {
        AlternateMixOptions {
            step: 1,
            stop_when_exhausted: false,
        }
    }
}

/// Largest interleave step one Alternate & Mix run may use (M26).
/// A larger step is refused, in the panel and in the runner.
pub const MAX_MIX_STEP: u32 = 10000;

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
    /// Merge option: insert a blank page between merged documents
    /// (T-ORG-01). Honoured by `merge_pdfs_with_options` since M8.
    pub blank_separator: bool,
    /// Merge (T-ORG-01): the page selection per input, in the same
    /// order as `inputs`. Shorter than `inputs` means "all pages"
    /// for the missing entries; empty means all pages everywhere.
    pub merge_ranges: Vec<pdf_core::PageSelection>,
    /// Merge (T-ORG-01, M18): extra quarter-turns clockwise per
    /// input, in the same order as `inputs`. Shorter than `inputs`
    /// means 0 for the missing entries; empty means no extra turn
    /// anywhere.
    pub merge_rotations: Vec<u8>,
    /// Split (T-ORG-02): how to cut the input. `None` for other tools,
    /// and `None` for Split too — the runner then uses the spec default
    /// (organize-manage.md §T-ORG-02): range mode, a single range
    /// covering all pages.
    pub split_mode: Option<pdf_core::SplitMode>,
    /// Split (T-ORG-02, M17): compress each part after cutting it
    /// (Medium quality, the Compress panel default) before moving it
    /// into place. The engine never grows a file, so a max-size
    /// plan's limit still holds for the compressed part.
    pub split_compress: bool,
    /// Rotate (T-ORG-09): manual amount + selection, or Auto-Rotate.
    /// `None` for other tools, and `None` for Rotate too — the runner
    /// then uses the spec default (organize-manage.md §T-ORG-09):
    /// manual mode, 90° clockwise, all pages.
    pub rotate: Option<RotateRequest>,
    /// Organize (T-ORG-03/04): the final working page list (main
    /// output + extracts). `None` for other tools, and `None` for
    /// Organize too — the runner then uses the identity plan (every
    /// page of every input, in order, unchanged) until the M9
    /// organize screen supplies a real plan.
    pub organize: Option<pdf_core::OrganizePlan>,
    /// PDF to Images (T-CFP-01..05): resolution, quality and page
    /// selection. `None` for other tools, and `None` here too — the
    /// runner then uses the spec defaults (150 dpi, JPEG quality 85,
    /// all pages) until the M9 options panel supplies real options.
    pub pdf_to_images: Option<pdf_core::PdfToImagesOptions>,
    /// PDF to Text (T-CFP-12): the pages to extract. `None` means
    /// all pages.
    pub pdf_to_text_selection: Option<pdf_core::PageSelection>,
    /// Compress (T-CMP-01): quality level and options. `None` means
    /// the spec defaults (Medium, 150 dpi, remove unused objects,
    /// keep metadata and attachments) until the M9 options panel
    /// supplies real options.
    pub compress: Option<pdf_core::CompressOptions>,
    /// Compress (T-CMP-01, M18): target file size in bytes
    /// (T-CMP-02..07: 100 KB / 200 KB / 500 KB / 1 MB / 2 MB / 10 MB).
    /// `Some` runs the target ladder instead of the quality run;
    /// `None` runs the quality run from `compress`.
    pub compress_target: Option<u64>,
    /// Images to PDF (T-C2P-04/11, M18): page size, orientation,
    /// margins, fit and per-file rotations. `None` means the
    /// pre-M18 defaults (one page per image, sized to the image).
    pub images_to_pdf: Option<pdf_core::ImagesToPdfOptions>,
    /// Protect (T-SEC-01): the new password and options. `None`
    /// means "no password supplied yet" — the runner refuses the
    /// run until the M9 options panel supplies one.
    pub protect: Option<ProtectRequest>,
    /// Unlock (T-SEC-02): the input's current password. `None`
    /// means "no password supplied yet" — the runner refuses the
    /// run until the M9 options panel supplies one.
    pub unlock_password: Option<String>,
    /// OCR PDF (T-OCR-01): languages, resolution, page scope.
    /// `None` means the spec defaults (English, 300 dpi, all
    /// pages) until the M9 options panel supplies real options.
    pub ocr: Option<pdf_core::OcrOptions>,
    /// Watermark (T-EDT-04, M19): text/image, font, size, colour,
    /// opacity, position, rotation, layer and scope. `None` means
    /// "no watermark content yet" — the runner refuses the run
    /// until the options panel supplies one.
    pub watermark: Option<pdf_core::WatermarkOptions>,
    /// Page Numbers (T-ORG-25, M19): mode, cover, position,
    /// margin, selection, start, format, font, colour, opacity.
    /// `None` runs the spec defaults (plain digits from 1, bottom
    /// centre, all pages).
    pub page_numbers: Option<pdf_core::PageNumberOptions>,
    /// Delete Pages (T-ORG-06, M19): the pages to remove.
    /// `None` means "no pages chosen yet" — the runner refuses
    /// the run until the options panel supplies a selection.
    pub delete_selection: Option<pdf_core::PageSelection>,
/// Extract Pages (T-ORG-05, M19): the pages to pull out and
    /// whether each gets its own file. `None` means "no pages
    /// chosen yet" — the runner refuses the run until the options
    /// panel supplies a selection.
    pub extract: Option<ExtractRequest>,
    /// Crop (T-EDT-03, M19): margins in millimetres and the pages
    /// to crop. `None` runs with zero margins (a no-op crop).
    pub crop: Option<pdf_core::CropOptions>,
    /// Header & Footer (T-EDT-06, M19): header/footer text,
    /// positions, size, colour, margin, pages, different-first.
    /// `None` means "no text yet" — the runner refuses the run
    /// until the options panel supplies at least one text.
    pub header_footer: Option<pdf_core::HeaderFooterOptions>,
    /// PDF to Word/Excel/PowerPoint (T-CFP-07/08/16, M20): run
    /// the OCR engine first so a scanned PDF converts with text.
    /// `false` converts the PDF as it is.
    pub pdf_ocr_for_office: bool,
    /// PDF to Excel (T-CFP-08, M20): one sheet or one sheet per
    /// page. `None` means the default (one sheet).
    pub excel_layout: Option<pdf_core::ExcelLayout>,
    /// PDF to PDF/A (T-CMP-08, M20): the level and whether a lower
    /// level may be used when the chosen one cannot be met. `None`
    /// means the default (PDF/A-2b, no downgrade).
    pub pdfa: Option<pdf_core::PdfAOptions>,
    /// HTML to PDF (T-C2P-34, M20): paper size, orientation,
    /// margins and single-long-page. `None` means the defaults
    /// (A4, portrait, no margins, single long page on).
    pub html_options: Option<pdf_core::HtmlToPdfOptions>,
    /// Redact (T-SEC-11, M21): search text / quick finders /
    /// manual rects / whole-page. `None` means "nothing to redact
    /// yet" — the runner refuses the run until the options panel
    /// supplies at least one search term, finder, rect or page.
    pub redact: Option<pdf_core::RedactOptions>,
    /// Compare (T-VEW-02, M21): view mode and sensitivity.
    /// `None` runs the defaults (side-by-side, sensitivity 50).
    pub compare: Option<pdf_core::CompareOptions>,
    /// Edit (T-EDT-01, M21): items to add + form values. `None`
    /// means "nothing to add yet" — the runner refuses the run
    /// until the options panel supplies at least one item or value.
    pub edit: Option<pdf_core::EditOptions>,
    /// Sign (T-EDT-07, M21): signature + placement + fields.
    /// `None` means "no signature yet" — the runner refuses the
    /// run until the options panel supplies one.
    pub sign: Option<pdf_core::SignOptions>,
    /// Sign (T-EDT-07, M22): invite others to sign. `None` means
    /// no invitation — the run produces only the signed PDF. When
    /// present, the run also writes a local sign-request file
    /// (`<stem>-sign-request.json`) listing the invitees and the
    /// file's SHA-256; the app never sends the invitation itself
    /// (it works offline).
    pub sign_invite: Option<pdf_core::SignRequest>,
    /// PDF to SVG (T-CFP-06, M22): the pages to convert. `None`
    /// means all pages.
    pub svg: Option<pdf_core::PdfToSvgOptions>,
    /// Digital Signature (T-SEC-08, M22): certificate + password
    /// + reason/location + visible mark. `None` means "no
    /// certificate yet" — the runner refuses the run until the
    /// options panel supplies one.
    pub digital_sign: Option<pdf_core::DigitalSignOptions>,
    /// Add Blank Page (T-ORG-07, M26): position, count, size.
    /// `None` means the spec defaults (one blank page after the
    /// last page, at the last page's size) — the M25 behaviour.
    pub blank_page: Option<BlankPageOptions>,
    /// Alternate & Mix (T-ORG-11, M26): interleave step and what
    /// happens when a source runs out. `None` means the spec
    /// defaults (step 1, continue) — the M25 behaviour.
    pub alternate_mix: Option<AlternateMixOptions>,
}

/// Extract Pages (T-ORG-05, M19): which pages to pull out, and
/// whether each page gets its own output file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractRequest {
    /// The pages to extract (1-based, in selection order).
    pub selection: pdf_core::PageSelection,
    /// One output file per page instead of one file holding all
    /// selected pages.
    pub per_page: bool,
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

/// Images to PDF (T-C2P-04/11, M9b): one PDF from the input images,
/// in listed order. A corrupt or unsupported file does not abort the
/// run — the engine reports it and converts the rest; the failures
/// and notes ride on the output's `note` for the result panel.
fn run_images_to_pdf(
    req: &JobRequest,
    tx: &std::sync::mpsc::Sender<JobMsg>,
    cancel: &AtomicBool,
    lang: Language,
) -> Result<RunOk, RunEnd> {
    let final_path = resolve_output_path(&req.output_dir, &req.output_name);
    let tmp_name = format!(".pdf-all-in-one-247-{}.tmp", temp_suffix());
    let tmp_path = req.output_dir.join(tmp_name);
    let input_refs: Vec<&Path> = req.inputs.iter().map(|p| p.as_path()).collect();
    let tx_progress = tx.clone();
    let mut on_progress = |done: usize, total: usize| {
        if total > 0 {
            let _ = tx_progress.send(JobMsg::Progress(done as f32 / total as f32));
        }
    };
    match pdf_core::images_to_pdf_with_options(
        &input_refs,
        &req.images_to_pdf.clone().unwrap_or_default(),
        &tmp_path,
        &mut on_progress,
        cancel,
    ) {
        Ok(outcome) => {
            let size = finish_output_in(&tmp_path, &final_path, lang).map_err(RunEnd::Failed)?;
            let mut output = JobOutput::plain(
                display_name(&final_path),
                final_path,
                size,
                Some(outcome.page_count),
            );
            let mut parts: Vec<String> = Vec::new();
            for failure in &outcome.failed {
                parts.push(i18n::job_image_convert_failed(
                    lang,
                    &display_name(&failure.path),
                    &failure.reason,
                ));
            }
            for note in &outcome.notes {
                parts.push(note.clone());
            }
            if !parts.is_empty() {
                output.note = Some(parts.join(" "));
            }
            Ok(vec![output])
        }
        Err(e) => {
            let _ = fs::remove_file(&tmp_path);
            if matches!(e, pdf_core::Error::Cancelled) || cancel.load(Ordering::SeqCst) {
                Err(RunEnd::Cancelled)
            } else {
                // The engine's Unparseable detail already carries the
                // per-file reasons ("no image could be converted — …");
                // the generic mapping would wrongly call the output
                // "not a PDF".
                let message = match &e {
                    pdf_core::Error::Unparseable { detail, .. } => detail.clone(),
                    _ => map_error_in(&e, lang),
                };
                Err(RunEnd::Failed(message))
            }
        }
    }
}

/// File name of one exported page (convert-from-pdf.md §0.7):
/// `<input-name>-<page-number>.<ext>`, the page number zero-padded
/// to the width of the total page count (12 pages → `report-01.jpg`
/// … `report-12.jpg`; 3 pages → `report-1.jpg` … `report-3.jpg`).
pub fn image_output_name(stem: &str, page: u32, total_pages: u32, ext: &str) -> String {
    let width = total_pages.to_string().len();
    format!("{stem}-{page:0width$}.{ext}")
}

/// File name of one extracted embedded image (M18, T-CFP-01
/// extract mode): `<input-name>-img-<index>.<ext>`, the index
/// zero-padded to the width of the image count — the `-img-` infix
/// keeps an extracted set distinct from a rendered set.
pub fn extract_image_name(stem: &str, index: u32, total: u32, ext: &str) -> String {
    let width = total.to_string().len();
    format!("{stem}-img-{index:0width$}.{ext}")
}

/// PDF to Images (T-CFP-01..05, M9c): one image file per selected
/// page, named per §0.7. The engine writes to temporary files and
/// the runner renames each into place, so a failed or cancelled run
/// leaves no partial output behind; a collision on a page's name is
/// resolved with the visible " (n)" suffix, never a silent
/// overwrite (architecture-spec §2.2).
fn run_pdf_to_images(
    req: &JobRequest,
    tx: &std::sync::mpsc::Sender<JobMsg>,
    cancel: &AtomicBool,
    lang: Language,
) -> Result<RunOk, RunEnd> {
    let Some(input) = req.inputs.first() else {
        return Err(RunEnd::Failed(
            i18n::job_strings(lang).images_needs_one.to_string(),
        ));
    };
    if req.inputs.len() != 1 {
        return Err(RunEnd::Failed(
            i18n::job_strings(lang).images_needs_exactly_one.to_string(),
        ));
    }
    let Some(format) = pdf_core::ExportImageFormat::from_tool_id(req.tool_id) else {
        // T-CFP-06 (SVG) has its own runner (`run_pdf_to_svg`):
        // reaching here would mean the dispatch mis-routed it.
        // Never produce a raster file with an .svg name.
        return Err(RunEnd::Failed(
            i18n::job_strings(lang).tool_not_built.to_string(),
        ));
    };
    let options = req.pdf_to_images.clone().unwrap_or_default();
    let info = pdf_core::open_and_validate(input)
        .map_err(|e| RunEnd::Failed(map_error_for_input_in(&e, input, lang)))?;
    // M18 extract mode (T-CFP-01): pull the embedded images out
    // instead of rendering pages. No page is rendered; one output
    // file per embedded image, named `<stem>-img-<n>.<ext>` (the
    // `-img-` infix keeps an extracted set distinct from a rendered
    // set, which uses `<stem>-<page>.<ext>`).
    if options.mode == pdf_core::PdfToImagesMode::ExtractImages {
        let tx_progress = tx.clone();
        let mut on_progress = |done: usize, total: usize| {
            if total > 0 {
                let _ = tx_progress.send(JobMsg::Progress(done as f32 / total as f32));
            }
        };
        let outcome = match pdf_core::extract_embedded_images(input, &mut on_progress, cancel) {
            Ok(outcome) => outcome,
            Err(e) => {
                if matches!(e, pdf_core::Error::Cancelled) || cancel.load(Ordering::SeqCst) {
                    return Err(RunEnd::Cancelled);
                }
                return Err(RunEnd::Failed(map_error_for_input_in(&e, input, lang)));
            }
        };
        if outcome.images.is_empty() {
            return Err(RunEnd::Failed(
                i18n::job_strings(lang).extract_no_images.to_string(),
            ));
        }
        let stem = input
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "output".to_string());
        let total = outcome.images.len();
        let mut outputs: Vec<JobOutput> = Vec::with_capacity(total);
        let mut created: Vec<PathBuf> = Vec::new();
        for (index, image) in outcome.images.iter().enumerate() {
            let name = extract_image_name(&stem, (index + 1) as u32, total as u32, image.ext);
            let final_path = resolve_output_path(&req.output_dir, &name);
            match std::fs::write(&final_path, &image.data) {
                Ok(()) => {
                    created.push(final_path.clone());
                    let size = std::fs::metadata(&final_path).map(|m| m.len()).unwrap_or(0);
                    outputs.push(JobOutput::plain(
                        display_name(&final_path),
                        final_path,
                        size,
                        None,
                    ));
                }
                Err(e) => {
                    for path in &created {
                        let _ = fs::remove_file(path);
                    }
                    return Err(RunEnd::Failed(map_error_in(&pdf_core::Error::Io(e), lang)));
                }
            }
            let _ = tx.send(JobMsg::Progress((index + 1) as f32 / total as f32));
        }
        if !outcome.skipped.is_empty() {
            let note = i18n::job_extract_skipped_note(lang, outcome.skipped.len());
            if let Some(first) = outputs.first_mut() {
                first.note = Some(note);
            }
        }
        return Ok(outputs);
    }
    let pages = options
        .selection
        .resolve(info.page_count as u32, input)
        .map_err(|e| RunEnd::Failed(map_error_for_input_in(&e, input, lang)))?;
    let stem = input
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "output".to_string());
    let ext = format.extension();
    // Temporary files, one per page; the engine writes them and
    // deletes them again on error or cancel.
    let tmp_paths: Vec<PathBuf> = pages
        .iter()
        .map(|_| {
            req.output_dir
                .join(format!(".pdf-all-in-one-247-{}.tmp", temp_suffix()))
        })
        .collect();
    let tx_progress = tx.clone();
    let mut on_progress = |done: usize, total: usize| {
        if total > 0 {
            let _ = tx_progress.send(JobMsg::Progress(done as f32 / total as f32));
        }
    };
    let total = pages.len();
    if let Err(e) = pdf_core::pdf_to_images(
        input,
        format,
        &options,
        &tmp_paths,
        &mut on_progress,
        cancel,
    ) {
        for tmp in &tmp_paths {
            let _ = fs::remove_file(tmp);
        }
        if matches!(e, pdf_core::Error::Cancelled) || cancel.load(Ordering::SeqCst) {
            return Err(RunEnd::Cancelled);
        }
        return Err(RunEnd::Failed(map_error_for_input_in(&e, input, lang)));
    }
    // Rename each finished image into place, resolving collisions
    // lazily (a pre-existing report-1.jpg pushes only that page to
    // " (2)").
    let mut outputs: Vec<JobOutput> = Vec::with_capacity(total);
    let mut created: Vec<PathBuf> = Vec::new();
    for (index, page) in pages.iter().enumerate() {
        let name = image_output_name(&stem, *page, info.page_count as u32, ext);
        let final_path = resolve_output_path(&req.output_dir, &name);
        match finish_output_in(&tmp_paths[index], &final_path, lang) {
            Ok(size) => {
                created.push(final_path.clone());
                outputs.push(JobOutput::plain(
                    display_name(&final_path),
                    final_path,
                    size,
                    None,
                ));
            }
            Err(message) => {
                for path in &created {
                    let _ = fs::remove_file(path);
                }
                for tmp in &tmp_paths {
                    let _ = fs::remove_file(tmp);
                }
                return Err(RunEnd::Failed(message));
            }
        }
    }
    Ok(outputs)
}

/// PDF to Text (T-CFP-12, M9c): one `.txt` file. Pages with no text
/// layer are named in the output's `note` for the result panel
/// ("Page 4 has no text — it may be a scanned page").
fn run_pdf_to_text(
    req: &JobRequest,
    tx: &std::sync::mpsc::Sender<JobMsg>,
    cancel: &AtomicBool,
    lang: Language,
) -> Result<RunOk, RunEnd> {
    let Some(input) = req.inputs.first() else {
        return Err(RunEnd::Failed(
            i18n::job_strings(lang).pdf_to_text_needs_one.to_string(),
        ));
    };
    if req.inputs.len() != 1 {
        return Err(RunEnd::Failed(
            i18n::job_strings(lang)
                .pdf_to_text_needs_exactly_one
                .to_string(),
        ));
    }
    let selection = req
        .pdf_to_text_selection
        .clone()
        .unwrap_or(pdf_core::PageSelection::All);
    let final_path = resolve_output_path(&req.output_dir, &req.output_name);
    let tmp_name = format!(".pdf-all-in-one-247-{}.tmp", temp_suffix());
    let tmp_path = req.output_dir.join(tmp_name);
    let tx_progress = tx.clone();
    let mut on_progress = |done: usize, total: usize| {
        if total > 0 {
            let _ = tx_progress.send(JobMsg::Progress(done as f32 / total as f32));
        }
    };
    match pdf_core::pdf_to_text(input, &selection, &tmp_path, &mut on_progress, cancel) {
        Ok(outcome) => {
            let total_pages = outcome.pages_with_text.len() + outcome.pages_without_text.len();
            let size = finish_output_in(&tmp_path, &final_path, lang).map_err(RunEnd::Failed)?;
            let mut output = JobOutput::plain(
                display_name(&final_path),
                final_path,
                size,
                Some(total_pages),
            );
            if !outcome.pages_without_text.is_empty() {
                output.note = Some(i18n::job_textless_note(lang, &outcome.pages_without_text));
            }
            Ok(vec![output])
        }
        Err(e) => Err(run_error(e, input, &tmp_path, cancel, lang)),
    }
}

/// Compress PDF (T-CMP-01, M9d): one output PDF with the same pages,
/// smaller (or, when nothing can shrink, a copy of the input). The
/// result panel gets the size report in the output's `note`
/// (compress-optimize.md §1 rule 7): input size, output size and
/// reduction, plus the engine's note when there is one ("no
/// reduction was possible").
fn run_compress(
    req: &JobRequest,
    tx: &std::sync::mpsc::Sender<JobMsg>,
    cancel: &AtomicBool,
    lang: Language,
) -> Result<RunOk, RunEnd> {
    let Some(input) = req.inputs.first() else {
        return Err(RunEnd::Failed(
            i18n::job_strings(lang).compress_needs_one.to_string(),
        ));
    };
    if req.inputs.len() != 1 {
        return Err(RunEnd::Failed(
            i18n::job_strings(lang)
                .compress_needs_exactly_one
                .to_string(),
        ));
    }
    let options = req.compress.clone().unwrap_or_default();
    let info = pdf_core::open_and_validate(input)
        .map_err(|e| RunEnd::Failed(map_error_for_input_in(&e, input, lang)))?;
    let final_path = resolve_output_path(&req.output_dir, &req.output_name);
    let tmp_name = format!(".pdf-all-in-one-247-{}.tmp", temp_suffix());
    let tmp_path = req.output_dir.join(tmp_name);
    let tx_progress = tx.clone();
    let mut on_progress = |done: usize, total: usize| {
        if total > 0 {
            let _ = tx_progress.send(JobMsg::Progress(done as f32 / total as f32));
        }
    };
    // M18: a target size runs the target ladder instead of the
    // quality run (T-CMP-02..07); otherwise the quality run.
    // M23: a target-size variant also derives its fixed target from
    // its tool id when the request carries none, so the tool can
    // never silently run as a quality compress.
    let target = req
        .compress_target
        .or_else(|| pdf_core::target_size_for_tool(req.tool_id));
    let result = match target {
        Some(target) => pdf_core::compress_pdf_to_target(input, target, &tmp_path, &mut on_progress, cancel),
        None => pdf_core::compress_pdf(input, &options, &tmp_path, &mut on_progress, cancel),
    };
    match result {
        Ok(outcome) => {
            let size = finish_output_in(&tmp_path, &final_path, lang).map_err(RunEnd::Failed)?;
            let mut output = JobOutput::plain(
                display_name(&final_path),
                final_path,
                size,
                Some(info.page_count),
            );
            let reduction = if outcome.input_size > 0 {
                (outcome.input_size - outcome.output_size) * 100 / outcome.input_size
            } else {
                0
            };
            let mut note =
                i18n::job_compress_note(lang, outcome.input_size, outcome.output_size, reduction);
            if let Some(extra) = &outcome.note {
                note.push(' ');
                note.push_str(extra);
            }
            output.note = Some(note);
            Ok(vec![output])
        }
        Err(e) => Err(run_error(e, input, &tmp_path, cancel, lang)),
    }
}

/// OCR PDF (T-OCR-01, M9f): add a hidden text layer to scanned
/// pages. The result note states how many pages gained a layer, and
/// names the pages that were already text or could not be
/// recognized (ocr-ai.md rules 3–6, edge case E-01).
fn run_ocr(
    req: &JobRequest,
    tx: &std::sync::mpsc::Sender<JobMsg>,
    cancel: &AtomicBool,
    lang: Language,
) -> Result<RunOk, RunEnd> {
    let Some(input) = req.inputs.first() else {
        return Err(RunEnd::Failed(
            i18n::job_strings(lang).ocr_needs_one.to_string(),
        ));
    };
    if req.inputs.len() != 1 {
        return Err(RunEnd::Failed(
            i18n::job_strings(lang).ocr_needs_exactly_one.to_string(),
        ));
    }
    let options = req.ocr.clone().unwrap_or_default();
    let final_path = resolve_output_path(&req.output_dir, &req.output_name);
    let tmp_name = format!(".pdf-all-in-one-247-{}.tmp", temp_suffix());
    let tmp_path = req.output_dir.join(tmp_name);
    let tx_progress = tx.clone();
    let mut on_progress = |done: usize, total: usize| {
        if total > 0 {
            let _ = tx_progress.send(JobMsg::Progress(done as f32 / total as f32));
        }
    };
    match pdf_core::ocr_pdf(input, &tmp_path, &options, &mut on_progress, cancel) {
        Ok(outcome) => {
            let size = finish_output_in(&tmp_path, &final_path, lang).map_err(RunEnd::Failed)?;
            let mut output = JobOutput::plain(
                display_name(&final_path),
                final_path,
                size,
                Some(outcome.page_count),
            );
            // Whole sentences per language (arch §6.3): the note is
            // sentences joined with spaces, never fragments joined in
            // code order (the old code assembled "N page(s) + was/were"
            // from fragments, which no other language can reuse).
            let mut sentences: Vec<String> = Vec::new();
            if outcome.ocr_pages.is_empty() && outcome.failed_pages.is_empty() {
                sentences.push(i18n::job_strings(lang).ocr_none_needed.to_string());
            } else {
                sentences.push(i18n::job_ocr_added_note(lang, outcome.ocr_pages.len()));
            }
            if !outcome.skipped_text_pages.is_empty() {
                sentences.push(i18n::job_ocr_skipped_note(
                    lang,
                    outcome.skipped_text_pages.len(),
                ));
            }
            if !outcome.failed_pages.is_empty() {
                sentences.push(i18n::job_ocr_failed_note(lang, outcome.failed_pages.len()));
            }
            output.note = Some(sentences.join(" "));
            Ok(vec![output])
        }
        Err(e) => Err(run_error(e, input, &tmp_path, cancel, lang)),
    }
}

/// Protect PDF (T-SEC-01, M9e): lock the file with a password.
/// The result note states the output is password-protected and
/// names the strength (security.md cross-cutting rule 5). The
/// request's password is borrowed by the engine for the run only;
/// it is never written to disk or to any log.
fn run_protect(
    req: &JobRequest,
    tx: &std::sync::mpsc::Sender<JobMsg>,
    cancel: &AtomicBool,
    lang: Language,
) -> Result<RunOk, RunEnd> {
    let Some(input) = req.inputs.first() else {
        return Err(RunEnd::Failed(
            i18n::job_strings(lang).protect_needs_one.to_string(),
        ));
    };
    if req.inputs.len() != 1 {
        return Err(RunEnd::Failed(
            i18n::job_strings(lang)
                .protect_needs_exactly_one
                .to_string(),
        ));
    }
    let Some(protect) = &req.protect else {
        return Err(RunEnd::Failed(
            i18n::job_strings(lang).enter_protect_password.to_string(),
        ));
    };
    if protect.password.is_empty() {
        return Err(RunEnd::Failed(
            i18n::job_strings(lang).enter_protect_password.to_string(),
        ));
    }
    // An already-protected input needs its current password first;
    // refuse plainly instead of letting the engine fail generically.
    if let Ok(true) = pdf_core::is_protected(input) {
        if protect.current_password.as_deref().unwrap_or("").is_empty() {
            return Err(RunEnd::Failed(
                i18n::job_strings(lang).already_protected.to_string(),
            ));
        }
    }
    let final_path = resolve_output_path(&req.output_dir, &req.output_name);
    let tmp_name = format!(".pdf-all-in-one-247-{}.tmp", temp_suffix());
    let tmp_path = req.output_dir.join(tmp_name);
    let tx_progress = tx.clone();
    let mut on_progress = |done: usize, total: usize| {
        if total > 0 {
            let _ = tx_progress.send(JobMsg::Progress(done as f32 / total as f32));
        }
    };
    match pdf_core::protect_pdf(
        input,
        &protect.password,
        protect.owner_password.as_deref(),
        protect.strength,
        &protect.restrictions,
        protect.current_password.as_deref(),
        &tmp_path,
        &mut on_progress,
        cancel,
    ) {
        Ok(outcome) => {
            let size = finish_output_in(&tmp_path, &final_path, lang).map_err(RunEnd::Failed)?;
            let mut output = JobOutput::plain(
                display_name(&final_path),
                final_path,
                size,
                Some(outcome.page_count),
            );
            // M18: the note names the denied actions when any were
            // denied, so the panel states the restrictions instead
            // of only the strength.
            output.note = Some(if outcome.denied.is_empty() {
                i18n::job_protect_note(lang, outcome.strength.name())
            } else {
                let denied = outcome
                    .denied
                    .iter()
                    .map(|kind| i18n::protect_restriction_name(lang, *kind))
                    .collect::<Vec<_>>()
                    .join(", ");
                i18n::job_protect_note_restricted(lang, outcome.strength.name(), &denied)
            });
            Ok(vec![output])
        }
        Err(e) => Err(run_error(e, input, &tmp_path, cancel, lang)),
    }
}

/// Unlock PDF (T-SEC-02, M9e): remove the open password. The result
/// note states the output is no longer password-protected
/// (security.md cross-cutting rule 5).
fn run_unlock(
    req: &JobRequest,
    tx: &std::sync::mpsc::Sender<JobMsg>,
    cancel: &AtomicBool,
    lang: Language,
) -> Result<RunOk, RunEnd> {
    let Some(input) = req.inputs.first() else {
        return Err(RunEnd::Failed(
            i18n::job_strings(lang).unlock_needs_one.to_string(),
        ));
    };
    if req.inputs.len() != 1 {
        return Err(RunEnd::Failed(
            i18n::job_strings(lang).unlock_needs_exactly_one.to_string(),
        ));
    }
    let Some(password) = req.unlock_password.as_deref().filter(|p| !p.is_empty()) else {
        return Err(RunEnd::Failed(
            i18n::job_strings(lang).enter_unlock_password.to_string(),
        ));
    };
    let final_path = resolve_output_path(&req.output_dir, &req.output_name);
    let tmp_name = format!(".pdf-all-in-one-247-{}.tmp", temp_suffix());
    let tmp_path = req.output_dir.join(tmp_name);
    let tx_progress = tx.clone();
    let mut on_progress = |done: usize, total: usize| {
        if total > 0 {
            let _ = tx_progress.send(JobMsg::Progress(done as f32 / total as f32));
        }
    };
    match pdf_core::unlock_pdf(input, password, &tmp_path, &mut on_progress, cancel) {
        Ok(outcome) => {
            let size = finish_output_in(&tmp_path, &final_path, lang).map_err(RunEnd::Failed)?;
            let mut output = JobOutput::plain(
                display_name(&final_path),
                final_path,
                size,
                Some(outcome.page_count),
            );
            output.note = Some(i18n::job_strings(lang).unlock_note.to_string());
            Ok(vec![output])
        }
        Err(e) => Err(run_error(e, input, &tmp_path, cancel, lang)),
    }
}

/// Whether the tool's inputs are PDFs that `start_job` must validate
/// with `open_and_validate` before dispatch. Image tools take image
/// files instead — existence is checked, content is the engine's job
/// (a corrupt image is a per-file failure, not a rejected run).
/// Protect/Unlock (T-SEC-01/02) also skip pre-validation here:
/// their inputs may be encrypted, and `open_and_validate` rejects
/// encrypted files — the engine opens them with the password and
/// validates afterwards instead.
fn inputs_are_pdfs(tool_id: &str) -> bool {
    !matches!(
        tool_id,
        "T-C2P-04" | "T-C2P-11" | "T-SEC-01" | "T-SEC-02"
            | "T-C2P-01" | "T-C2P-02" | "T-C2P-03" | "T-C2P-34"
            | "T-CMP-13" | "T-C2P-35"
    )
}
/// Whether the tool has a real job runner in this milestone.
/// M19 adds Watermark (T-EDT-04), Page Numbers (T-ORG-25), Delete
/// Pages (T-ORG-06), Extract Pages (T-ORG-05), Crop (T-EDT-03) and
/// Header & Footer (T-EDT-06). M20 adds the Office tools — PDF to
/// Word (T-CFP-07), PDF to Excel (T-CFP-08), PDF to PowerPoint
/// (T-CFP-16), Word to PDF (T-C2P-01), Excel to PDF (T-C2P-02),
/// PowerPoint to PDF (T-C2P-03) — plus PDF to PDF/A (T-CMP-08) and
/// HTML to PDF (T-C2P-34).
/// M21 adds Redact (T-SEC-11), Compare (T-VEW-02), Repair
/// (T-CMP-13), Scan to PDF (T-C2P-35), Edit (T-EDT-01) and Sign
/// (T-EDT-07).
/// M7: only Merge (T-ORG-01). M8 added Split (T-ORG-02) and Rotate
/// (T-ORG-09). M9a added Organize (T-ORG-03/04). M9b adds Images to
/// PDF (T-C2P-04/11). M9c adds PDF to Images (T-CFP-01..05) and PDF
/// to Text (T-CFP-12). T-CFP-06 (SVG) stays out: writing SVG needs a
/// vector path (architecture-spec §10 U7, still UNDETERMINED). M9d
/// adds Compress (T-CMP-01); the target-size variants (T-CMP-02..06)
/// share its engine and are exercised by engine tests, but have no
/// registry entry yet, so no tool id maps to them here. M9e adds
/// Protect (T-SEC-01) and Unlock (T-SEC-02). M9f adds OCR PDF
/// (T-OCR-01) — the last of the 10 MVP tools. The remaining M9 work
/// is the options panels (M9g).
pub fn is_implemented(tool_id: &str) -> bool {
    matches!(
        tool_id,
        "T-ORG-01"
            | "T-ORG-02"
            | "T-ORG-09"
            | "T-ORG-03"
            | "T-ORG-04"
            | "T-C2P-04"
            | "T-C2P-11"
            | "T-CFP-01"
            | "T-CFP-02"
            | "T-CFP-03"
            | "T-CFP-04"
            | "T-CFP-05"
            | "T-CFP-12"
            | "T-CMP-01"
            | "T-SEC-01"
            | "T-SEC-02"
            | "T-OCR-01"
            | "T-EDT-04"
            | "T-ORG-25"
            | "T-ORG-06"
            | "T-ORG-05"
            | "T-EDT-03"
            | "T-EDT-06"
            | "T-CFP-07"
            | "T-CFP-08"
            | "T-CFP-16"
            | "T-C2P-01"
            | "T-C2P-02"
            | "T-C2P-03"
            | "T-CMP-08"
            | "T-C2P-34"
            | "T-SEC-11"
            | "T-VEW-02"
            | "T-CMP-13"
            | "T-C2P-35"
            | "T-EDT-01"
            | "T-EDT-07"
            | "T-CFP-06"
            | "T-SEC-08"
            | "T-SEC-09"
            | "T-CMP-02"
            | "T-CMP-03"
            | "T-CMP-04"
            | "T-CMP-05"
            | "T-CMP-06"
            | "T-CMP-07"
            | "T-ORG-07"
            | "T-ORG-08"
            | "T-ORG-11"
    )
}

/// M20 — whether the tool needs the LibreOffice engine to run.
/// PDF to Excel is pure Rust (PDFium text extraction plus a
/// hand-written `.xlsx`), and PDF/A is pure Rust too, so both run
/// without the engine; every other M20 tool converts through
/// LibreOffice headless and refuses to run until it is installed
/// (the UI blocks those tools while the engine is missing).
pub fn tool_needs_office_engine(tool_id: &str) -> bool {
    matches!(
        tool_id,
        "T-CFP-07" | "T-CFP-16" | "T-C2P-01" | "T-C2P-02" | "T-C2P-03" | "T-C2P-34"
    )
}

/// File name of one Split part (T-ORG-02). Part 0 keeps the base
/// name (for example `report-split.pdf`); part 1 is `report-split
/// (2).pdf`, part 2 `report-split (3).pdf`, and so on — the same
/// visible " (n)" suffix `resolve_output_path` uses for collisions,
/// so a user can read the order off the names alone.
pub fn split_part_name(base_name: &str, index: usize) -> String {
    if index == 0 {
        return base_name.to_string();
    }
    match base_name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && !ext.is_empty() => {
            format!("{} ({}).{}", stem, index + 1, ext)
        }
        _ => format!("{} ({})", base_name, index + 1),
    }
}

/// Default output name for a tool (organize-manage.md §0.3 rule 5):
/// the first input's file stem + a suffix naming the operation + the
/// output extension. Never equals an input name: the suffix is always
/// appended, so even an input already carrying the suffix gains another.
///
/// PDF to Images (T-CFP-01..05) is the exception: one file is written
/// per page, named `<stem>-<page>.<ext>` (convert-from-pdf.md §0.7),
/// so the field previews the first page's name (`report-1.jpg`) and
/// the runner derives the real names from the input stem. The preview
/// is unpadded — a document of 10+ pages pads the real first file to
/// `report-01.jpg`; the M9 options panel will show the real names.
pub fn default_output_name(tool_id: &str, first_input: &Path) -> String {
    let (suffix, ext) = match tool_id {
        "T-ORG-01" => ("-merged", "pdf"),     // Merge
        "T-ORG-02" => ("-split", "pdf"),      // Split
        "T-CMP-01" => ("-compressed", "pdf"), // Compress
        // M23: target-size variants (suffix names the target).
        "T-CMP-02" => ("-compressed-100kb", "pdf"),
        "T-CMP-03" => ("-compressed-200kb", "pdf"),
        "T-CMP-04" => ("-compressed-500kb", "pdf"),
        "T-CMP-05" => ("-compressed-1mb", "pdf"),
        "T-CMP-06" => ("-compressed-2mb", "pdf"),
        "T-CMP-07" => ("-compressed-10mb", "pdf"),
        "T-ORG-09" => ("-rotated", "pdf"),    // Rotate
        "T-ORG-03" | "T-ORG-04" => ("-organized", "pdf"), // Organize
        "T-SEC-01" => ("-protected", "pdf"),  // Protect
        "T-SEC-02" => ("-unlocked", "pdf"),   // Unlock
        "T-OCR-01" => ("-ocr", "pdf"),        // OCR PDF
        "T-EDT-04" => ("-watermarked", "pdf"), // Watermark
        "T-ORG-25" => ("-numbered", "pdf"),   // Page Numbers
        "T-ORG-06" => ("-deleted", "pdf"),    // Delete Pages
        "T-ORG-05" => ("-extracted", "pdf"),  // Extract Pages
        "T-ORG-07" => ("-blank-page", "pdf"), // Add Blank Page
        "T-ORG-08" => ("-reversed", "pdf"),   // Reverse Pages
        "T-ORG-11" => ("-mixed", "pdf"),      // Alternate & Mix
        "T-EDT-03" => ("-cropped", "pdf"),    // Crop
        "T-EDT-06" => ("-header-footer", "pdf"), // Header & Footer
        "T-CFP-07" => ("-word", "docx"),      // PDF to Word
        "T-CFP-08" => ("-excel", "xlsx"),     // PDF to Excel
        "T-CFP-16" => ("-powerpoint", "pptx"), // PDF to PowerPoint
        "T-C2P-01" | "T-C2P-02" | "T-C2P-03" => ("-pdf", "pdf"), // Office to PDF
        "T-CMP-08" => ("-pdfa", "pdf"),       // PDF to PDF/A
        "T-C2P-34" => ("-html", "pdf"),       // HTML to PDF
        "T-SEC-11" => ("-redacted", "pdf"),   // Redact
        "T-VEW-02" => ("-compare", "pdf"),    // Compare
        "T-CMP-13" => ("-repaired", "pdf"),   // Repair
        "T-C2P-35" => ("-scan", "pdf"),       // Scan to PDF
        "T-EDT-01" => ("-edited", "pdf"),     // Edit
        "T-EDT-07" => ("-signed", "pdf"),     // Sign
        "T-CFP-06" => ("-1", "svg"),         // PDF to SVG (first page)
        "T-SEC-08" => ("-digitally-signed", "pdf"), // Digital Signature
        "T-SEC-09" => ("-signature-report", "txt"), // Validate Signature
        "T-CFP-12" => ("-text", "txt"),       // PDF to Text
        "T-C2P-04" | "T-C2P-11" => ("-images", "pdf"), // Images to PDF
        "T-CFP-01" => ("-1", "jpg"),         // PDF to JPG (first page)
        "T-CFP-02" => ("-1", "png"),         // PDF to PNG (first page)
        "T-CFP-03" => ("-1", "webp"),        // PDF to WebP (first page)
        "T-CFP-04" => ("-1", "bmp"),         // PDF to BMP (first page)
        "T-CFP-05" => ("-1", "tiff"),        // PDF to TIFF (first page)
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
    map_error_in(e, Language::English)
}

/// Map a `pdf-core` error to a plain-language message for the user,
/// in `lang`. See [`map_error`] for the English entry point.
pub fn map_error_in(e: &pdf_core::Error, lang: Language) -> String {
    match e {
        pdf_core::Error::NotPdf { path, .. } => i18n::job_not_pdf(lang, &display_name(path)),
        pdf_core::Error::Unparseable { path, .. } => {
            i18n::job_unparseable(lang, &display_name(path))
        }
        pdf_core::Error::EncryptedNoPassword { path, .. } => {
            i18n::job_encrypted_no_password(lang, &display_name(path))
        }
        pdf_core::Error::NotProtected { path, .. } => {
            i18n::job_not_protected(lang, &display_name(path))
        }
        pdf_core::Error::EngineUnavailable { detail } => i18n::job_engine_unavailable(lang, detail),
        pdf_core::Error::DownloadFailed { detail } => i18n::job_download_failed(lang, detail),
        pdf_core::Error::WrongPassword { path, .. } => {
            i18n::job_wrong_password(lang, &display_name(path))
        }
        pdf_core::Error::EmptyDocument { path, .. } => {
            i18n::job_empty_document(lang, &display_name(path))
        }
        pdf_core::Error::Io(e) => {
            // The landed `pdf-core` error carries no file path for I/O
            // failures (tuple variant, OS error only), so this branch
            // cannot name a file. The runner names the file for
            // validation failures instead (see `map_error_for_input`),
            // which is the case the per-file message describes; this
            // branch covers failures found later (for example, the
            // output could not be written) and keeps the OS reason.
            i18n::job_io_error(lang, &e.to_string())
        }
        pdf_core::Error::Lopdf(_) => {
            // The lopdf error carries no file path of its own, so this
            // branch cannot name a file. The runner names the input it
            // was working on instead (see `map_error_for_input`).
            i18n::job_strings(lang).process_failed.to_string()
        }
        pdf_core::Error::Cancelled => {
            // Unreachable by construction — the runner matches
            // `Cancelled` before calling `map_error` — but the match
            // must stay exhaustive if the error type grows.
            i18n::job_strings(lang).job_cancelled.to_string()
        }
    }
}

/// Map a `pdf-core` error that names no file (the `Lopdf` case) — or
/// an I/O failure for a known input — while still naming the input
/// being processed, for the runner's failure path. Kept separate from
/// [`map_error`] so the public mapping stays exactly the per-kind
/// messages above.
fn map_error_for_input_in(e: &pdf_core::Error, input: &Path, lang: Language) -> String {
    match e {
        pdf_core::Error::Lopdf(_) => i18n::job_process_file_failed(lang, &display_name(input)),
        pdf_core::Error::Io(_) => i18n::job_could_not_read_file(lang, &display_name(input)),
        _ => map_error_in(e, lang),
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

/// A run that ended without outputs: it failed with a user-facing
/// message, or the user cancelled it.
enum RunEnd {
    Failed(String),
    Cancelled,
}

/// A successful run: its outputs, in order.
type RunOk = Vec<JobOutput>;

/// Rename a finished temporary file into place. On failure the
/// temporary file is deleted and the user-facing message is returned.
fn finish_output_in(tmp_path: &Path, final_path: &Path, lang: Language) -> Result<u64, String> {
    if let Err(e) = fs::rename(tmp_path, final_path) {
        let _ = fs::remove_file(tmp_path);
        return Err(i18n::job_could_not_write_file(
            lang,
            &display_name(final_path),
            &e.to_string(),
        ));
    }
    Ok(fs::metadata(final_path).map(|m| m.len()).unwrap_or(0))
}

/// Map a `pdf-core` failure from a single-input run to its end state:
/// the temporary file is deleted, cancellation wins over any other
/// error, and anything else names the input file where the error does
/// not name one itself.
fn run_error(
    e: pdf_core::Error,
    input: &Path,
    tmp_path: &Path,
    cancel: &AtomicBool,
    lang: Language,
) -> RunEnd {
    let _ = fs::remove_file(tmp_path);
    if matches!(e, pdf_core::Error::Cancelled) || cancel.load(Ordering::SeqCst) {
        RunEnd::Cancelled
    } else {
        RunEnd::Failed(map_error_for_input_in(&e, input, lang))
    }
}

/// Merge (T-ORG-01, M8): per-input page selections plus the blank
/// separator, through `merge_pdfs_with_options`. One output file.
fn run_merge(
    req: &JobRequest,
    tx: &std::sync::mpsc::Sender<JobMsg>,
    cancel: &AtomicBool,
    lang: Language,
) -> Result<RunOk, RunEnd> {
    // Resolve the final path now, so the name is fixed for the whole
    // run even if a file appears mid-run.
    let final_path = resolve_output_path(&req.output_dir, &req.output_name);
    let tmp_name = format!(".pdf-all-in-one-247-{}.tmp", temp_suffix());
    let tmp_path = req.output_dir.join(tmp_name);
    let inputs: Vec<pdf_core::MergeInput> = req
        .inputs
        .iter()
        .enumerate()
        .map(|(i, p)| pdf_core::MergeInput {
            path: p.clone(),
            pages: req
                .merge_ranges
                .get(i)
                .cloned()
                .unwrap_or(pdf_core::PageSelection::All),
            // M18: extra quarter-turns for this file (0 when the
            // list is shorter than the inputs).
            rotation: req.merge_rotations.get(i).copied().unwrap_or(0),
        })
        .collect();
    let options = pdf_core::MergeOptions {
        blank_separator: req.blank_separator,
    };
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
    match pdf_core::merge_pdfs_with_options(&inputs, &options, &tmp_path, &mut on_progress, cancel)
    {
        Ok(merge) => {
            let size = finish_output_in(&tmp_path, &final_path, lang).map_err(RunEnd::Failed)?;
            let name = display_name(&final_path);
            Ok(vec![JobOutput::plain(
                name,
                final_path,
                size,
                Some(merge.page_count),
            )])
        }
        Err(pdf_core::Error::Cancelled) => {
            let _ = fs::remove_file(&tmp_path);
            Err(RunEnd::Cancelled)
        }
        Err(_) if cancel.load(Ordering::SeqCst) => {
            // The engine reported another error, but the user asked
            // to cancel: cancellation wins, and no output is kept.
            let _ = fs::remove_file(&tmp_path);
            Err(RunEnd::Cancelled)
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
                    map_error_for_input_in(&e, &req.inputs[idx], lang)
                }
                _ => map_error_in(&e, lang),
            };
            Err(RunEnd::Failed(message))
        }
    }
}

/// Split (T-ORG-02, M8): plan the cut, then write one output file per
/// part. A part that is already written is deleted again when a later
/// part fails or the run is cancelled, so a failed run leaves no
/// partial output behind (organize-manage.md §0.3 rule 7).
fn run_split(
    req: &JobRequest,
    tx: &std::sync::mpsc::Sender<JobMsg>,
    cancel: &AtomicBool,
    lang: Language,
) -> Result<RunOk, RunEnd> {
    let Some(input) = req.inputs.first() else {
        return Err(RunEnd::Failed(
            i18n::job_strings(lang).split_needs_one.to_string(),
        ));
    };
    if req.inputs.len() != 1 {
        return Err(RunEnd::Failed(
            i18n::job_strings(lang).split_needs_exactly_one.to_string(),
        ));
    }
    // No mode in the request means the spec default (§T-ORG-02):
    // range mode, a single range covering all pages.
    let mode = match &req.split_mode {
        Some(mode) => mode.clone(),
        None => {
            let info = pdf_core::open_and_validate(input)
                .map_err(|e| RunEnd::Failed(map_error_for_input_in(&e, input, lang)))?;
            pdf_core::SplitMode::Ranges(vec![(1, info.page_count as u32)])
        }
    };
    let plan = pdf_core::split_plan(input, &mode)
        .map_err(|e| RunEnd::Failed(map_error_for_input_in(&e, input, lang)))?;
    let total = plan.len();
    let mut outputs: Vec<JobOutput> = Vec::with_capacity(total);
    let mut created: Vec<PathBuf> = Vec::new();
    for (index, pages) in plan.iter().enumerate() {
        if cancel.load(Ordering::SeqCst) {
            for path in &created {
                let _ = fs::remove_file(path);
            }
            return Err(RunEnd::Cancelled);
        }
        // Resolve each part's name lazily, just before its rename:
        // part 0 falls back to " (2)" when the base name is taken,
        // and part 1's own name is " (2)" — resolving all names up
        // front would hand both parts the same name.
        let part_name = split_part_name(&req.output_name, index);
        let final_path = resolve_output_path(&req.output_dir, &part_name);
        let tmp_name = format!(".pdf-all-in-one-247-{}.tmp", temp_suffix());
        let tmp_path = req.output_dir.join(tmp_name);
        match pdf_core::extract_pages(input, pages, &tmp_path, cancel) {
            Ok(count) => {
                // M17: compress-while-splitting — the part is
                // compressed (Medium, the Compress panel default)
                // before it is moved into place. The engine never
                // grows a file, so a max-size plan's limit still
                // holds for the compressed part.
                let deliver_path = if req.split_compress {
                    let compressed_tmp = req
                        .output_dir
                        .join(format!(".pdf-all-in-one-247-{}.tmp", temp_suffix()));
                    let mut noop = |_, _| {};
                    match pdf_core::compress_pdf(
                        &tmp_path,
                        &pdf_core::CompressOptions::default(),
                        &compressed_tmp,
                        &mut noop,
                        cancel,
                    ) {
                        Ok(_) => {
                            let _ = fs::remove_file(&tmp_path);
                            compressed_tmp
                        }
                        Err(e) => {
                            let _ = fs::remove_file(&tmp_path);
                            for path in &created {
                                let _ = fs::remove_file(path);
                            }
                            return Err(run_error(e, input, &compressed_tmp, cancel, lang));
                        }
                    }
                } else {
                    tmp_path.clone()
                };
                let size = match finish_output_in(&deliver_path, &final_path, lang) {
                    Ok(size) => size,
                    Err(message) => {
                        for path in &created {
                            let _ = fs::remove_file(path);
                        }
                        return Err(RunEnd::Failed(message));
                    }
                };
                created.push(final_path.clone());
                outputs.push(JobOutput::plain(
                    display_name(&final_path),
                    final_path,
                    size,
                    Some(count),
                ));
                let _ = tx.send(JobMsg::Progress((index + 1) as f32 / total as f32));
            }
            Err(e) => {
                for path in &created {
                    let _ = fs::remove_file(path);
                }
                return Err(run_error(e, input, &tmp_path, cancel, lang));
            }
        }
    }
    Ok(outputs)
}

/// Rotate (T-ORG-09, M8 single-file, M9 batch): manual quarter-turn,
/// or the one-click Auto-Rotate detection pipeline.
///
/// Batch (organize-manage.md §T-ORG-09 Outputs): one output file per
/// input file. A single input keeps the request's output name; with
/// several inputs each output is named from its own input
/// (`<stem>-rotated.pdf`, collision-resolved). Progress spans the
/// whole batch (pages done / total pages). An output already written
/// is deleted again when a later file fails or the run is cancelled,
/// so a failed run leaves no partial output behind.
fn run_rotate(
    req: &JobRequest,
    tx: &std::sync::mpsc::Sender<JobMsg>,
    cancel: &AtomicBool,
    lang: Language,
) -> Result<RunOk, RunEnd> {
    // No rotation in the request means the spec default (§T-ORG-09):
    // manual mode, 90° clockwise, all pages.
    let rotate = req.rotate.clone().unwrap_or(RotateRequest::Manual {
        amount: pdf_core::Rotation::Cw90,
        selection: pdf_core::PageSelection::All,
        filter: pdf_core::RotatePageFilter::All,
    });
    // M11c A3: Auto-Rotate needs Tesseract. A missing engine fails
    // the whole job BEFORE any page is processed and BEFORE any
    // output is written (boss decision 2026-12-05: never write an
    // unchanged file and call it Done — the 2026-12-05 smoke test
    // did exactly that on all 6 pages). Manual Rotate needs no
    // engine and is unaffected.
    if matches!(rotate, RotateRequest::Auto) {
        if let Some(message) = pdf_core::auto_rotate_preflight() {
            return Err(RunEnd::Failed(message));
        }
    }
    // Total pages across the batch, for progress. Inputs were already
    // validated by `start_job`, so this cannot fail in practice; a
    // failure here still names the file.
    let mut total_pages: usize = 0;
    let mut page_counts: Vec<usize> = Vec::with_capacity(req.inputs.len());
    for input in &req.inputs {
        let info = pdf_core::open_and_validate(input)
            .map_err(|e| RunEnd::Failed(map_error_for_input_in(&e, input, lang)))?;
        total_pages += info.page_count;
        page_counts.push(info.page_count);
    }
    let mut outputs: Vec<JobOutput> = Vec::with_capacity(req.inputs.len());
    let mut created: Vec<PathBuf> = Vec::new();
    let mut pages_done: usize = 0;
    for (index, input) in req.inputs.iter().enumerate() {
        if cancel.load(Ordering::SeqCst) {
            for path in &created {
                let _ = fs::remove_file(path);
            }
            return Err(RunEnd::Cancelled);
        }
        let output_name = if req.inputs.len() == 1 {
            req.output_name.clone()
        } else {
            default_output_name("T-ORG-09", input)
        };
        let final_path = resolve_output_path(&req.output_dir, &output_name);
        let tmp_name = format!(".pdf-all-in-one-247-{}.tmp", temp_suffix());
        let tmp_path = req.output_dir.join(tmp_name);
        let tx_progress = tx.clone();
        let file_pages = page_counts[index];
        let mut on_progress = |done: usize, _total: usize| {
            if total_pages > 0 {
                let _ = tx_progress.send(JobMsg::Progress(
                    (pages_done + done) as f32 / total_pages as f32,
                ));
            }
        };
        let result = match &rotate {
            RotateRequest::Manual {
                amount,
                selection,
                filter,
            } => pdf_core::rotate_pdf(
                input,
                &tmp_path,
                *amount,
                selection,
                *filter,
                &mut on_progress,
                cancel,
            )
            .map(|outcome| (outcome.page_count, outcome.skipped_non_quarter_turn, None)),
            // M18 per-page mode: each listed page turns by its own
            // amount; unlisted pages are copied unchanged.
            RotateRequest::PerPage { angles } => pdf_core::rotate_pdf_per_page(
                input,
                &tmp_path,
                angles,
                &mut on_progress,
                cancel,
            )
            .map(|outcome| (outcome.page_count, outcome.skipped_non_quarter_turn, None)),
            RotateRequest::Auto => pdf_core::auto_rotate(
                input,
                &tmp_path,
                &mut on_progress,
                cancel,
            )
            .map(|results| (results.len(), Vec::new(), Some(results))),
        };
        match result {
            Ok((count, skipped, rotation_results)) => {
                let size = match finish_output_in(&tmp_path, &final_path, lang) {
                    Ok(size) => size,
                    Err(message) => {
                        for path in &created {
                            let _ = fs::remove_file(path);
                        }
                        return Err(RunEnd::Failed(message));
                    }
                };
                created.push(final_path.clone());
                let mut output = JobOutput::plain(
                    display_name(&final_path),
                    final_path,
                    size,
                    Some(count),
                );
                output.skipped_pages = skipped;
                output.rotation_results = rotation_results;
                outputs.push(output);
                pages_done += file_pages;
                let _ = tx.send(JobMsg::Progress(pages_done as f32 / total_pages as f32));
            }
            Err(e) => {
                for path in &created {
                    let _ = fs::remove_file(path);
                }
                return Err(run_error(e, input, &tmp_path, cancel, lang));
            }
        }
    }
    Ok(outputs)
}

/// File name of one Organize extract (T-ORG-03 rule 6): the main
/// output's stem + `-extract-N` (1-based), so extracts sort after
/// their main output and read in plan order.
fn organize_extract_name(base_name: &str, index: usize) -> String {
    match base_name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && !ext.is_empty() => {
            format!("{}-extract-{}.{}", stem, index + 1, ext)
        }
        _ => format!("{}-extract-{}", base_name, index + 1),
    }
}

/// Organize (T-ORG-03/04, M9): run the working-list plan — one main
/// output plus one file per extract. A run with no plan in the request
/// uses the identity plan (every page of every input, in order,
/// unchanged). Extracts are written to temporary files and renamed
/// only on success; a failure or cancel deletes the main output and
/// any extract already written, so no partial output is left behind.
fn run_organize(
    req: &JobRequest,
    tx: &std::sync::mpsc::Sender<JobMsg>,
    cancel: &AtomicBool,
    lang: Language,
) -> Result<RunOk, RunEnd> {
    let input_refs: Vec<&Path> = req.inputs.iter().map(|p| p.as_path()).collect();
    let mut plan = match &req.organize {
        Some(plan) => plan.clone(),
        None => pdf_core::OrganizePlan::identity(&input_refs)
            .map_err(|e| RunEnd::Failed(map_error_for_input_in(&e, &req.inputs[0], lang)))?,
    };
    // Resolve the final main path now, so the name is fixed for the
    // whole run even if a file appears mid-run.
    let final_path = resolve_output_path(&req.output_dir, &req.output_name);
    let tmp_name = format!(".pdf-all-in-one-247-{}.tmp", temp_suffix());
    let tmp_path = req.output_dir.join(tmp_name);
    // Extracts go to their own temporary files, resolved to final
    // names up front (names are fixed before the run starts).
    let mut extract_tmps: Vec<PathBuf> = Vec::with_capacity(plan.extracts.len());
    let mut extract_finals: Vec<PathBuf> = Vec::with_capacity(plan.extracts.len());
    for (index, extract) in plan.extracts.iter_mut().enumerate() {
        let name = organize_extract_name(&req.output_name, index);
        let final_extract = resolve_output_path(&req.output_dir, &name);
        let tmp = req
            .output_dir
            .join(format!(".pdf-all-in-one-247-{}.tmp", temp_suffix()));
        extract.output = tmp.clone();
        extract_tmps.push(tmp);
        extract_finals.push(final_extract);
    }
    let tx_progress = tx.clone();
    let mut on_progress = |done: usize, total: usize| {
        if total > 0 {
            let _ = tx_progress.send(JobMsg::Progress(done as f32 / total as f32));
        }
    };
    match pdf_core::organize_pages(&input_refs, &plan, &tmp_path, &mut on_progress, cancel) {
        Ok(outcome) => {
            let size = finish_output_in(&tmp_path, &final_path, lang).map_err(RunEnd::Failed)?;
            let mut outputs = vec![JobOutput::plain(
                display_name(&final_path),
                final_path.clone(),
                size,
                Some(outcome.page_count),
            )];
            let mut created = vec![final_path];
            for (index, tmp) in extract_tmps.iter().enumerate() {
                let final_extract = &extract_finals[index];
                match finish_output_in(tmp, final_extract, lang) {
                    Ok(size) => {
                        created.push(final_extract.clone());
                        outputs.push(JobOutput::plain(
                            display_name(final_extract),
                            final_extract.clone(),
                            size,
                            Some(outcome.extract_page_counts[index]),
                        ));
                    }
                    Err(message) => {
                        for path in &created {
                            let _ = fs::remove_file(path);
                        }
                        return Err(RunEnd::Failed(message));
                    }
                }
            }
            Ok(outputs)
        }
        Err(e) => {
            let _ = fs::remove_file(&tmp_path);
            for tmp in &extract_tmps {
                let _ = fs::remove_file(tmp);
            }
            if matches!(e, pdf_core::Error::Cancelled) || cancel.load(Ordering::SeqCst) {
                Err(RunEnd::Cancelled)
            } else {
                Err(RunEnd::Failed(map_error_in(&e, lang)))
            }
        }
    }
}


/// One single-input, single-output stamp run (Watermark, Page
/// Numbers, Crop, Header & Footer — M19): the engine writes to a
/// temporary file in the output folder and it is renamed into
/// place only on success, so a failed or cancelled run never
/// leaves a partial output behind. `needs` names the tool's
/// guard strings; `engine` is the pdf-core call, returning the
/// output page count.
fn run_single_stamp(
    req: &JobRequest,
    tx: &std::sync::mpsc::Sender<JobMsg>,
    cancel: &AtomicBool,
    lang: Language,
    needs_one: &str,
    needs_exactly_one: &str,
    engine: impl FnOnce(
        &Path,
        &Path,
        &mut dyn FnMut(usize, usize),
        &AtomicBool,
    ) -> std::result::Result<usize, pdf_core::Error>,
) -> Result<RunOk, RunEnd> {
    let Some(input) = req.inputs.first() else {
        return Err(RunEnd::Failed(needs_one.to_string()));
    };
    if req.inputs.len() != 1 {
        return Err(RunEnd::Failed(needs_exactly_one.to_string()));
    }
    let final_path = resolve_output_path(&req.output_dir, &req.output_name);
    let tmp_name = format!(".pdf-all-in-one-247-{}.tmp", temp_suffix());
    let tmp_path = req.output_dir.join(tmp_name);
    let tx_progress = tx.clone();
    let mut on_progress = |done: usize, total: usize| {
        if total > 0 {
            let _ = tx_progress.send(JobMsg::Progress(done as f32 / total as f32));
        }
    };
    match engine(input, &tmp_path, &mut on_progress, cancel) {
        Ok(page_count) => {
            let size = finish_output_in(&tmp_path, &final_path, lang).map_err(RunEnd::Failed)?;
            Ok(vec![JobOutput::plain(
                display_name(&final_path),
                final_path,
                size,
                Some(page_count),
            )])
        }
        Err(e) => Err(run_error(e, input, &tmp_path, cancel, lang)),
    }
}


/// Redact (T-SEC-11, M21): scrub the matched text out of the
/// content streams (true removal, not a black cover) and paint
/// black over each match. No options in the request means "nothing
/// to redact yet" — the run is refused. The note names how many
/// matches were scrubbed, and warns when a match was only painted
/// over because its text could not be matched to a content string.
fn run_redact(
    req: &JobRequest,
    tx: &std::sync::mpsc::Sender<JobMsg>,
    cancel: &AtomicBool,
    lang: Language,
) -> Result<RunOk, RunEnd> {
    let Some(options) = req.redact.clone() else {
        return Err(RunEnd::Failed(
            i18n::job_strings(lang).redact_needs_one.to_string(),
        ));
    };
    let strings = i18n::job_strings(lang);
    let Some(input) = req.inputs.first() else {
        return Err(RunEnd::Failed(strings.redact_needs_one.to_string()));
    };
    if req.inputs.len() != 1 {
        return Err(RunEnd::Failed(
            strings.redact_needs_exactly_one.to_string(),
        ));
    }
    let final_path = resolve_output_path(&req.output_dir, &req.output_name);
    let tmp_name = format!(".pdf-all-in-one-247-{}.tmp", temp_suffix());
    let tmp_path = req.output_dir.join(tmp_name);
    let tx_progress = tx.clone();
    let mut on_progress = |done: usize, total: usize| {
        if total > 0 {
            let _ = tx_progress.send(JobMsg::Progress(done as f32 / total as f32));
        }
    };
    match pdf_core::redact_pdf(input, &options, &tmp_path, &mut on_progress, cancel) {
        Ok(outcome) => {
            let size = finish_output_in(&tmp_path, &final_path, lang).map_err(RunEnd::Failed)?;
            let pages = pdf_core::open_and_validate(input)
                .map(|i| i.page_count as usize)
                .ok();
            let mut output =
                JobOutput::plain(display_name(&final_path), final_path, size, pages);
            let mut note = i18n::job_redact_note(
                lang,
                outcome.matches.len(),
                outcome.pages_redacted.len(),
                outcome.strings_scrubbed,
            );
            if !outcome.painted_only.is_empty() {
                note.push(' ');
                note.push_str(&i18n::job_redact_painted_only_note(
                    lang,
                    outcome.painted_only.len(),
                ));
            }
            if !outcome.metadata_removed.is_empty() {
                note.push(' ');
                note.push_str(&i18n::job_redact_metadata_note(
                    lang,
                    &outcome.metadata_removed.join(", "),
                ));
            }
            output.note = Some(note);
            Ok(vec![output])
        }
        Err(e) => Err(run_error(e, input, &tmp_path, cancel, lang)),
    }
}

/// Compare (T-VEW-02, M21): diff two PDFs and write the overlay /
/// side-by-side PDF plus the plain-text report. Exactly two inputs
/// (old, then new). The engine writes into a temporary folder and
/// the files are moved into place only on success, so a failed run
/// never leaves a partial overlay behind.
fn run_compare(
    req: &JobRequest,
    tx: &std::sync::mpsc::Sender<JobMsg>,
    cancel: &AtomicBool,
    lang: Language,
) -> Result<RunOk, RunEnd> {
    let strings = i18n::job_strings(lang);
    if req.inputs.len() != 2 {
        return Err(RunEnd::Failed(strings.compare_needs_two.to_string()));
    }
    let options = req.compare.clone().unwrap_or_default();
    // The overlay stem follows the output name (default
    // "<first-stem>-compare"); a collision appends " (2)" to the
    // stem, so the report keeps the same stem.
    let base = req
        .output_name
        .strip_suffix(".pdf")
        .unwrap_or(&req.output_name);
    let base = base.strip_suffix("-compare").unwrap_or(base);
    let mut stem = base.to_string();
    let mut n = 2u32;
    while req
        .output_dir
        .join(format!("{}-compare.pdf", stem))
        .exists()
    {
        stem = format!("{} ({})", base, n);
        n += 1;
    }
    let overlay_final = req
        .output_dir
        .join(format!("{}-compare.pdf", stem));
    let report_final = req
        .output_dir
        .join(format!("{}-compare-report.txt", stem));
    let tmp_dir = req
        .output_dir
        .join(format!(".pdf-all-in-one-247-{}-cmp", temp_suffix()));
    if let Err(e) = fs::create_dir(&tmp_dir) {
        return Err(RunEnd::Failed(i18n::job_io_error(
            lang,
            &e.to_string(),
        )));
    }
    let tx_progress = tx.clone();
    let mut on_progress = |done: usize, total: usize| {
        if total > 0 {
            let _ = tx_progress.send(JobMsg::Progress(done as f32 / total as f32));
        }
    };
    let outcome = pdf_core::compare_pdfs(
        &req.inputs[0],
        &req.inputs[1],
        &options,
        &tmp_dir,
        &stem,
        &mut on_progress,
        cancel,
    );
    let outcome = match outcome {
        Ok(outcome) => outcome,
        Err(e) => {
            let _ = fs::remove_dir_all(&tmp_dir);
            if matches!(e, pdf_core::Error::Cancelled) || cancel.load(Ordering::SeqCst) {
                return Err(RunEnd::Cancelled);
            }
            return Err(RunEnd::Failed(map_error_in(&e, lang)));
        }
    };
    // Move both files into place; a failure removes what was moved.
    let overlay_tmp = tmp_dir.join(format!("{}-compare.pdf", stem));
    let report_tmp = tmp_dir.join(format!("{}-compare-report.txt", stem));
    let overlay_size =
        match finish_output_in(&overlay_tmp, &overlay_final, lang) {
            Ok(size) => size,
            Err(message) => {
                let _ = fs::remove_dir_all(&tmp_dir);
                return Err(RunEnd::Failed(message));
            }
        };
    let report_size = match finish_output_in(&report_tmp, &report_final, lang) {
        Ok(size) => size,
        Err(message) => {
            let _ = fs::remove_file(&overlay_final);
            let _ = fs::remove_dir_all(&tmp_dir);
            return Err(RunEnd::Failed(message));
        }
    };
    let _ = fs::remove_dir_all(&tmp_dir);
    let overlay_pages = pdf_core::open_and_validate(&overlay_final)
        .map(|i| i.page_count as usize)
        .ok();
    let total = outcome.identical_pages + outcome.different_pages;
    let note = i18n::job_compare_note(lang, outcome.different_pages, total);
    let mut overlay = JobOutput::plain(
        display_name(&overlay_final),
        overlay_final,
        overlay_size,
        overlay_pages,
    );
    overlay.note = Some(note);
    let report = JobOutput::plain(
        display_name(&report_final),
        report_final,
        report_size,
        None,
    );
    Ok(vec![overlay, report])
}

/// Repair (T-CMP-13, M21): rebuild a damaged PDF so it opens
/// again. No options — the engine recovers what it can and the
/// note names the pages that were lost. A file with nothing
/// recoverable produces no output and an error.
fn run_repair(
    req: &JobRequest,
    tx: &std::sync::mpsc::Sender<JobMsg>,
    cancel: &AtomicBool,
    lang: Language,
) -> Result<RunOk, RunEnd> {
    let strings = i18n::job_strings(lang);
    let Some(input) = req.inputs.first() else {
        return Err(RunEnd::Failed(strings.repair_needs_one.to_string()));
    };
    if req.inputs.len() != 1 {
        return Err(RunEnd::Failed(
            strings.repair_needs_exactly_one.to_string(),
        ));
    }
    let final_path = resolve_output_path(&req.output_dir, &req.output_name);
    let tmp_name = format!(".pdf-all-in-one-247-{}.tmp", temp_suffix());
    let tmp_path = req.output_dir.join(tmp_name);
    let tx_progress = tx.clone();
    let mut on_progress = |done: usize, total: usize| {
        if total > 0 {
            let _ = tx_progress.send(JobMsg::Progress(done as f32 / total as f32));
        }
    };
    match pdf_core::repair_pdf(input, &tmp_path, &mut on_progress, cancel) {
        Ok(outcome) => {
            let size = finish_output_in(&tmp_path, &final_path, lang).map_err(RunEnd::Failed)?;
            let lost = if outcome.pages_lost.is_empty() {
                "—".to_string()
            } else {
                outcome
                    .pages_lost
                    .iter()
                    .map(|p| p.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let mut output = JobOutput::plain(
                display_name(&final_path),
                final_path,
                size,
                Some(outcome.pages_recovered),
            );
            output.note = Some(i18n::job_repair_note(
                lang,
                outcome.pages_recovered,
                outcome.pages_claimed,
                &lost,
            ));
            Ok(vec![output])
        }
        Err(e) => Err(run_error(e, input, &tmp_path, cancel, lang)),
    }
}

/// Edit (T-EDT-01, M21): add text, images, shapes, freehand
/// strokes, highlights and white-out on top of the original pages,
/// and fill existing form fields. The original text is never
/// rewritten. No items and no form values in the request means
/// "nothing to add yet" — the run is refused.
fn run_edit(
    req: &JobRequest,
    tx: &std::sync::mpsc::Sender<JobMsg>,
    cancel: &AtomicBool,
    lang: Language,
) -> Result<RunOk, RunEnd> {
    let Some(options) = req.edit.clone() else {
        return Err(RunEnd::Failed(
            i18n::job_strings(lang).edit_needs_one.to_string(),
        ));
    };
    let strings = i18n::job_strings(lang);
    let Some(input) = req.inputs.first() else {
        return Err(RunEnd::Failed(strings.edit_needs_one.to_string()));
    };
    if req.inputs.len() != 1 {
        return Err(RunEnd::Failed(
            strings.edit_needs_exactly_one.to_string(),
        ));
    }
    let final_path = resolve_output_path(&req.output_dir, &req.output_name);
    let tmp_name = format!(".pdf-all-in-one-247-{}.tmp", temp_suffix());
    let tmp_path = req.output_dir.join(tmp_name);
    let tx_progress = tx.clone();
    let mut on_progress = |done: usize, total: usize| {
        if total > 0 {
            let _ = tx_progress.send(JobMsg::Progress(done as f32 / total as f32));
        }
    };
    match pdf_core::edit_pdf(input, &options, &tmp_path, &mut on_progress, cancel) {
        Ok(outcome) => {
            let size = finish_output_in(&tmp_path, &final_path, lang).map_err(RunEnd::Failed)?;
            let pages = pdf_core::open_and_validate(input)
                .map(|i| i.page_count as usize)
                .ok();
            let mut output =
                JobOutput::plain(display_name(&final_path), final_path, size, pages);
            output.note = Some(i18n::job_edit_note(
                lang,
                outcome.items_applied,
                outcome.fields_filled.len(),
            ));
            Ok(vec![output])
        }
        Err(e) => Err(run_error(e, input, &tmp_path, cancel, lang)),
    }
}

/// Sign (T-EDT-07, M21): draw a visible signature (typed, drawn
/// or uploaded) plus Name/Initials/Date/Text fields onto the chosen
/// pages. This is a visible signature only — NOT a cryptographic /
/// X.509 digital signature. No signature and no fields in the
/// request means "nothing to place yet" — the run is refused.
fn run_sign(
    req: &JobRequest,
    tx: &std::sync::mpsc::Sender<JobMsg>,
    cancel: &AtomicBool,
    lang: Language,
) -> Result<RunOk, RunEnd> {
    let Some(options) = req.sign.clone() else {
        return Err(RunEnd::Failed(
            i18n::job_strings(lang).sign_needs_one.to_string(),
        ));
    };
    let strings = i18n::job_strings(lang);
    let Some(input) = req.inputs.first() else {
        return Err(RunEnd::Failed(strings.sign_needs_one.to_string()));
    };
    if req.inputs.len() != 1 {
        return Err(RunEnd::Failed(
            strings.sign_needs_exactly_one.to_string(),
        ));
    }
    let final_path = resolve_output_path(&req.output_dir, &req.output_name);
    let tmp_name = format!(".pdf-all-in-one-247-{}.tmp", temp_suffix());
    let tmp_path = req.output_dir.join(tmp_name);
    let tx_progress = tx.clone();
    let mut on_progress = |done: usize, total: usize| {
        if total > 0 {
            let _ = tx_progress.send(JobMsg::Progress(done as f32 / total as f32));
        }
    };
    match pdf_core::sign_pdf(input, &options, &tmp_path, &mut on_progress, cancel) {
        Ok(outcome) => {
            let size = finish_output_in(&tmp_path, &final_path, lang).map_err(RunEnd::Failed)?;
            let pages = pdf_core::open_and_validate(input)
                .map(|i| i.page_count as usize)
                .ok();
            let mut output =
                JobOutput::plain(display_name(&final_path), final_path, size, pages);
            output.note = Some(i18n::job_sign_note(lang, outcome.fields_placed));
            let mut outputs = vec![output];
            // M22 — Invite others: a local sign-request file the
            // user shares themselves. The app never sends it.
            if let Some(invite) = &req.sign_invite {
                let stem = input
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "output".to_string());
                let name = format!("{stem}-sign-request.json");
                let invite_tmp = req.output_dir.join(format!(
                    ".pdf-all-in-one-247-{}.tmp",
                    temp_suffix()
                ));
                match pdf_core::prepare_sign_request(input, invite, &invite_tmp) {
                    Ok(outcome) => {
                        let invite_final = resolve_output_path(&req.output_dir, &name);
                        match finish_output_in(&invite_tmp, &invite_final, lang) {
                            Ok(size) => {
                                let mut invite_out = JobOutput::plain(
                                    display_name(&invite_final),
                                    invite_final,
                                    size,
                                    None,
                                );
                                invite_out.note = Some(format!(
                                    "Sign request for {} invitee(s).",
                                    outcome.invitees
                                ));
                                outputs.push(invite_out);
                            }
                            Err(message) => {
                                let _ = fs::remove_file(&invite_tmp);
                                return Err(RunEnd::Failed(message));
                            }
                        }
                    }
                    Err(e) => {
                        let _ = fs::remove_file(&invite_tmp);
                        return Err(RunEnd::Failed(map_error_for_input_in(&e, input, lang)));
                    }
                }
            }
            Ok(outputs)
        }
        Err(e) => Err(run_error(e, input, &tmp_path, cancel, lang)),
    }
}

/// PDF to SVG (T-CFP-06, M22): one real vector SVG per selected
/// page — paths and text from the content stream, embedded images
/// kept as raster data, never a raster file renamed to .svg. The
/// engine writes into a temporary folder and the files are moved
/// into place only on success, so a failed run leaves no partial
/// output behind.
fn run_pdf_to_svg(
    req: &JobRequest,
    tx: &std::sync::mpsc::Sender<JobMsg>,
    cancel: &AtomicBool,
    lang: Language,
) -> Result<RunOk, RunEnd> {
    let strings = i18n::job_strings(lang);
    let Some(input) = req.inputs.first() else {
        return Err(RunEnd::Failed(strings.svg_needs_one.to_string()));
    };
    if req.inputs.len() != 1 {
        return Err(RunEnd::Failed(
            strings.svg_needs_exactly_one.to_string(),
        ));
    }
    let options = req.svg.clone().unwrap_or_default();
    let info = pdf_core::open_and_validate(input)
        .map_err(|e| RunEnd::Failed(map_error_for_input_in(&e, input, lang)))?;
    let pages = options
        .selection
        .resolve(info.page_count as u32, input)
        .map_err(|e| RunEnd::Failed(map_error_for_input_in(&e, input, lang)))?;
    let stem = input
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "output".to_string());
    // Temporary files, one per page; the engine writes them and
    // the runner renames each into place, so a failed or cancelled
    // run leaves no partial output behind.
    let tmp_paths: Vec<PathBuf> = pages
        .iter()
        .map(|_| {
            req.output_dir
                .join(format!(".pdf-all-in-one-247-{}.tmp", temp_suffix()))
        })
        .collect();
    let tx_progress = tx.clone();
    let mut on_progress = |done: usize, total: usize| {
        if total > 0 {
            let _ = tx_progress.send(JobMsg::Progress(done as f32 / total as f32));
        }
    };
    let total = pages.len();
    let outcome = match pdf_core::pdf_to_svg(input, &options, &tmp_paths, &mut on_progress, cancel)
    {
        Ok(outcome) => outcome,
        Err(e) => {
            for tmp in &tmp_paths {
                let _ = fs::remove_file(tmp);
            }
            if matches!(e, pdf_core::Error::Cancelled) || cancel.load(Ordering::SeqCst) {
                return Err(RunEnd::Cancelled);
            }
            return Err(RunEnd::Failed(map_error_for_input_in(&e, input, lang)));
        }
    };
    let mut outputs: Vec<JobOutput> = Vec::with_capacity(total);
    let mut created: Vec<PathBuf> = Vec::new();
    for (index, page) in pages.iter().enumerate() {
        let name = image_output_name(&stem, *page, total as u32, "svg");
        let final_path = resolve_output_path(&req.output_dir, &name);
        match finish_output_in(&tmp_paths[index], &final_path, lang) {
            Ok(size) => {
                created.push(final_path.clone());
                outputs.push(JobOutput::plain(
                    display_name(&final_path),
                    final_path,
                    size,
                    None,
                ));
            }
            Err(message) => {
                for path in &created {
                    let _ = fs::remove_file(path);
                }
                return Err(RunEnd::Failed(message));
            }
        }
    }
    if let Some(first) = outputs.first_mut() {
        let mut note = i18n::job_svg_note(lang, total, outcome.warnings.len());
        if !outcome.warnings.is_empty() {
            note.push(' ');
            note.push_str(&outcome.warnings.join(" "));
        }
        first.note = Some(note);
    }
    Ok(outputs)
}

/// Digital Signature (T-SEC-08, M22): sign with the user's own
/// X.509 certificate (PKCS#12 or PEM) — the app never generates a
/// certificate. The signature is a detached PKCS#7/CMS over the
/// ByteRange; the note names the signer from the certificate.
fn run_digital_sign(
    req: &JobRequest,
    tx: &std::sync::mpsc::Sender<JobMsg>,
    cancel: &AtomicBool,
    lang: Language,
) -> Result<RunOk, RunEnd> {
    let Some(options) = req.digital_sign.clone() else {
        return Err(RunEnd::Failed(
            i18n::job_strings(lang).digisign_needs_cert.to_string(),
        ));
    };
    let strings = i18n::job_strings(lang);
    let Some(input) = req.inputs.first() else {
        return Err(RunEnd::Failed(strings.digisign_needs_one.to_string()));
    };
    if req.inputs.len() != 1 {
        return Err(RunEnd::Failed(
            strings.digisign_needs_exactly_one.to_string(),
        ));
    }
    let final_path = resolve_output_path(&req.output_dir, &req.output_name);
    let tmp_name = format!(".pdf-all-in-one-247-{}.tmp", temp_suffix());
    let tmp_path = req.output_dir.join(tmp_name);
    let tx_progress = tx.clone();
    let mut on_progress = |done: usize, total: usize| {
        if total > 0 {
            let _ = tx_progress.send(JobMsg::Progress(done as f32 / total as f32));
        }
    };
    match pdf_core::digital_sign_pdf(input, &options, &tmp_path, &mut on_progress, cancel) {
        Ok(outcome) => {
            let size = finish_output_in(&tmp_path, &final_path, lang).map_err(RunEnd::Failed)?;
            let pages = pdf_core::open_and_validate(input)
                .map(|i| i.page_count as usize)
                .ok();
            let mut output =
                JobOutput::plain(display_name(&final_path), final_path, size, pages);
            output.note = Some(i18n::job_digisign_note(lang, &outcome.signer));
            Ok(vec![output])
        }
        Err(e) => Err(run_error(e, input, &tmp_path, cancel, lang)),
    }
}

/// Validate Signature (T-SEC-09, M22): check every digital
/// signature in the file — message digest against the ByteRange,
/// RSA verification over the signed attributes, certificate
/// validity at signing time — and write a plain-text report. A
/// file with no signature is a completed check, not an error.
/// Revocation is not checked (the app works offline).
fn run_validate_signature(
    req: &JobRequest,
    _tx: &std::sync::mpsc::Sender<JobMsg>,
    _cancel: &AtomicBool,
    lang: Language,
) -> Result<RunOk, RunEnd> {
    let strings = i18n::job_strings(lang);
    let Some(input) = req.inputs.first() else {
        return Err(RunEnd::Failed(strings.validate_needs_one.to_string()));
    };
    if req.inputs.len() != 1 {
        return Err(RunEnd::Failed(
            strings.validate_needs_exactly_one.to_string(),
        ));
    }
    let checks = match pdf_core::validate_signatures(input) {
        Ok(checks) => checks,
        Err(e) => {
            return Err(RunEnd::Failed(map_error_for_input_in(&e, input, lang)));
        }
    };
    let mut report = String::from("PDF All in One 247 — Signature validation report
");
    report.push_str(&format!(
        "File: {}\n\n",
        input
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default()
    ));
    let mut valid = 0usize;
    if checks.is_empty() {
        report.push_str("No digital signatures found in this file.\n");
    }
    for check in &checks {
        let status = match check.status {
            pdf_core::SignatureStatus::Valid => {
                valid += 1;
                "Valid"
            }
            pdf_core::SignatureStatus::InvalidDocumentChanged => "Invalid — document changed",
            pdf_core::SignatureStatus::InvalidSignature => "Invalid — signature",
            pdf_core::SignatureStatus::InvalidCertificate => "Invalid — certificate",
        };
        report.push_str(&format!("Signer: {}\n", check.signer));
        report.push_str(&format!("Status: {}\n", status));
        if let Some(t) = &check.signing_time {
            report.push_str(&format!("Signed (unix time): {}\n", t));
        }
        report.push_str(&format!("Detail: {}\n\n", check.detail));
    }
    report.push_str("Note: revocation was not checked (this app works offline).\n");
    let final_path = resolve_output_path(&req.output_dir, &req.output_name);
    let tmp_name = format!(".pdf-all-in-one-247-{}.tmp", temp_suffix());
    let tmp_path = req.output_dir.join(tmp_name);
    if let Err(e) = fs::write(&tmp_path, report.as_bytes()) {
        return Err(RunEnd::Failed(i18n::job_io_error(
            lang,
            &format!("{}: {}", display_name(&tmp_path), e),
        )));
    }
    let size = finish_output_in(&tmp_path, &final_path, lang).map_err(RunEnd::Failed)?;
    let mut output = JobOutput::plain(display_name(&final_path), final_path, size, None);
    let summary = if checks.is_empty() {
        "no signatures".to_string()
    } else {
        format!("{valid} of {} valid", checks.len())
    };
    output.note = Some(i18n::job_validate_note(lang, checks.len(), &summary));
    Ok(vec![output])
}

/// Watermark (T-EDT-04, M19): stamp text or an image onto the
/// chosen pages. No options in the request means "no watermark
/// content yet" — the run is refused, never run on an empty stamp.
fn run_watermark(
    req: &JobRequest,
    tx: &std::sync::mpsc::Sender<JobMsg>,
    cancel: &AtomicBool,
    lang: Language,
) -> Result<RunOk, RunEnd> {
    let Some(options) = req.watermark.clone() else {
        return Err(RunEnd::Failed(
            i18n::job_strings(lang).watermark_needs_one.to_string(),
        ));
    };
    let strings = i18n::job_strings(lang);
    run_single_stamp(
        req,
        tx,
        cancel,
        lang,
        strings.watermark_needs_one,
        strings.watermark_needs_exactly_one,
        |input, tmp, progress, cancel| {
            pdf_core::watermark_pdf(input, tmp, &options, progress, cancel)
                .map(|o| o.page_count)
        },
    )
}

/// Page Numbers (T-ORG-25, M19): stamp numbers onto the chosen
/// pages. No options in the request runs the spec defaults (plain
/// digits from 1, bottom centre, all pages).
fn run_page_numbers(
    req: &JobRequest,
    tx: &std::sync::mpsc::Sender<JobMsg>,
    cancel: &AtomicBool,
    lang: Language,
) -> Result<RunOk, RunEnd> {
    let options = req.page_numbers.clone().unwrap_or_default();
    let strings = i18n::job_strings(lang);
    run_single_stamp(
        req,
        tx,
        cancel,
        lang,
        strings.pagenumbers_needs_one,
        strings.pagenumbers_needs_exactly_one,
        |input, tmp, progress, cancel| {
            pdf_core::page_numbers_pdf(input, tmp, &options, progress, cancel)
                .map(|o| o.page_count)
        },
    )
}

/// Crop (T-EDT-03, M19): set the CropBox of the chosen pages. No
/// options in the request runs with zero margins (a no-op crop).
fn run_crop(
    req: &JobRequest,
    tx: &std::sync::mpsc::Sender<JobMsg>,
    cancel: &AtomicBool,
    lang: Language,
) -> Result<RunOk, RunEnd> {
    let options = req.crop.clone().unwrap_or_default();
    let strings = i18n::job_strings(lang);
    run_single_stamp(
        req,
        tx,
        cancel,
        lang,
        strings.crop_needs_one,
        strings.crop_needs_exactly_one,
        |input, tmp, progress, cancel| {
            pdf_core::crop_pdf(input, tmp, &options, progress, cancel).map(|o| o.page_count)
        },
    )
}

/// Header & Footer (T-EDT-06, M19): stamp repeated header/footer
/// text onto the chosen pages. No options in the request means "no
/// text yet" — the run is refused, never run on empty texts.
fn run_header_footer(
    req: &JobRequest,
    tx: &std::sync::mpsc::Sender<JobMsg>,
    cancel: &AtomicBool,
    lang: Language,
) -> Result<RunOk, RunEnd> {
    let Some(options) = req.header_footer.clone() else {
        return Err(RunEnd::Failed(
            i18n::job_strings(lang).headerfooter_needs_one.to_string(),
        ));
    };
    let strings = i18n::job_strings(lang);
    run_single_stamp(
        req,
        tx,
        cancel,
        lang,
        strings.headerfooter_needs_one,
        strings.headerfooter_needs_exactly_one,
        |input, tmp, progress, cancel| {
            pdf_core::header_footer_pdf(input, tmp, &options, progress, cancel)
                .map(|o| o.page_count)
        },
    )
}

/// Delete Pages (T-ORG-06, M19): keep every page except the
/// selected ones, in original order, via the OrganizePlan the
/// editor already uses — the run is the plan with the deleted
/// pages absent. No selection in the request means "no pages
/// chosen yet" — the run is refused. Deleting every page is
/// refused by the engine (an empty working list is an error).
fn run_delete(
    req: &JobRequest,
    tx: &std::sync::mpsc::Sender<JobMsg>,
    cancel: &AtomicBool,
    lang: Language,
) -> Result<RunOk, RunEnd> {
    let strings = i18n::job_strings(lang);
    let Some(input) = req.inputs.first() else {
        return Err(RunEnd::Failed(strings.delete_needs_one.to_string()));
    };
    if req.inputs.len() != 1 {
        return Err(RunEnd::Failed(
            strings.delete_needs_exactly_one.to_string(),
        ));
    }
    let Some(selection) = &req.delete_selection else {
        return Err(RunEnd::Failed(strings.delete_needs_one.to_string()));
    };
    let info = pdf_core::open_and_validate(input)
        .map_err(|e| RunEnd::Failed(map_error_for_input_in(&e, input, lang)))?;
    let selected = selection
        .resolve(info.page_count as u32, input)
        .map_err(|e| RunEnd::Failed(map_error_for_input_in(&e, input, lang)))?;
    let selected: std::collections::HashSet<u32> = selected.into_iter().collect();
    let plan = pdf_core::OrganizePlan {
        main: (1..=info.page_count as u32)
            .filter(|p| !selected.contains(p))
            .map(|p| pdf_core::OrganizeEntry::page(0, p))
            .collect(),
        extracts: Vec::new(),
    };
    let final_path = resolve_output_path(&req.output_dir, &req.output_name);
    let tmp_name = format!(".pdf-all-in-one-247-{}.tmp", temp_suffix());
    let tmp_path = req.output_dir.join(tmp_name);
    let input_refs: Vec<&Path> = vec![input.as_path()];
    let tx_progress = tx.clone();
    let mut on_progress = |done: usize, total: usize| {
        if total > 0 {
            let _ = tx_progress.send(JobMsg::Progress(done as f32 / total as f32));
        }
    };
    match pdf_core::organize_pages(&input_refs, &plan, &tmp_path, &mut on_progress, cancel) {
        Ok(outcome) => {
            let size = finish_output_in(&tmp_path, &final_path, lang).map_err(RunEnd::Failed)?;
            Ok(vec![JobOutput::plain(
                display_name(&final_path),
                final_path,
                size,
                Some(outcome.page_count),
            )])
        }
        Err(e) => Err(run_error(e, input, &tmp_path, cancel, lang)),
    }
}

/// M25 organize tools (organize-manage.md T-ORG-07/08/11), with
/// the M26 options panels for T-ORG-07 and T-ORG-11: blank pages
/// at the chosen position/count/size (default: one after the last
/// page at the last page's size); exact page reversal (no options
/// beyond the output name); round-robin interleave with the chosen
/// step, continuing with the remaining sources when one runs out
/// or stopping there (default: step 1, continue). All three reduce
/// to an OrganizePlan over the existing engine — page content,
/// size, orientation and rotation are preserved losslessly. The
/// runner re-checks every option (position within the document,
/// count/step in range) so a request built without the panel
/// cannot insert past the end or produce a huge document.
fn run_m25_organize(
    req: &JobRequest,
    tx: &std::sync::mpsc::Sender<JobMsg>,
    cancel: &AtomicBool,
    lang: Language,
) -> Result<RunOk, RunEnd> {
    let strings = i18n::job_strings(lang);
    if req.inputs.is_empty() {
        return Err(RunEnd::Failed(strings.delete_needs_one.to_string()));
    }
    if req.tool_id != "T-ORG-11" && req.inputs.len() != 1 {
        return Err(RunEnd::Failed(
            strings.delete_needs_exactly_one.to_string(),
        ));
    }
    if req.tool_id == "T-ORG-11" && req.inputs.len() < 2 {
        return Err(RunEnd::Failed(strings.delete_needs_one.to_string()));
    }
    let mut counts: Vec<u32> = Vec::with_capacity(req.inputs.len());
    for input in &req.inputs {
        let info = pdf_core::open_and_validate(input)
            .map_err(|e| RunEnd::Failed(map_error_for_input_in(&e, input, lang)))?;
        counts.push(info.page_count as u32);
    }
    let main: Vec<pdf_core::OrganizeEntry> = match req.tool_id {
        "T-ORG-07" => {
            let options = req.blank_page.unwrap_or_default();
            if options.count == 0 || options.count > MAX_BLANK_PAGES {
                return Err(RunEnd::Failed(strings.blank_bad_count.to_string()));
            }
            let total = counts[0];
            // Where the blanks land (index into the page list) and
            // which existing page the Neighbour size copies: the
            // page before the insertion, or the first page when
            // inserting at the start (spec rule 3).
            let (insert_at, neighbour) = match options.position {
                BlankPagePosition::Start => (0usize, 1u32),
                BlankPagePosition::Before(page) if (1..=total).contains(&page) => {
                    ((page - 1) as usize, page.saturating_sub(1).max(1))
                }
                BlankPagePosition::After(page) if (1..=total).contains(&page) => {
                    (page as usize, page)
                }
                BlankPagePosition::End => (total as usize, total),
                _ => {
                    return Err(RunEnd::Failed(
                        strings
                            .blank_bad_position
                            .replace("{}", &total.to_string()),
                    ));
                }
            };
            let blank = match options.size {
                BlankPageSize::Neighbour => {
                    pdf_core::OrganizeEntry::blank_like(&req.inputs[0], neighbour).map_err(|e| {
                        RunEnd::Failed(map_error_for_input_in(&e, &req.inputs[0], lang))
                    })?
                }
                BlankPageSize::A4 => pdf_core::OrganizeEntry::Blank {
                    width_pt: 595.28,
                    height_pt: 841.89,
                },
                BlankPageSize::Letter => pdf_core::OrganizeEntry::Blank {
                    width_pt: 612.0,
                    height_pt: 792.0,
                },
            };
            let mut entries: Vec<_> = (1..=total)
                .map(|p| pdf_core::OrganizeEntry::page(0, p))
                .collect();
            for offset in 0..options.count as usize {
                entries.insert(insert_at + offset, blank.clone());
            }
            entries
        }
        "T-ORG-08" => (1..=counts[0])
            .rev()
            .map(|p| pdf_core::OrganizeEntry::page(0, p))
            .collect(),
        _ => {
            // T-ORG-11 round-robin: take `step` pages from each
            // source in turn. Continue (default): an exhausted
            // source drops out and the rest keep cycling. Stop:
            // end before the first round in which some source has
            // no pages left, so the output holds only whole rounds
            // (A3+B2 step 1 stops after A1 B1 A2 B2).
            let options = req.alternate_mix.unwrap_or_default();
            if options.step == 0 || options.step > MAX_MIX_STEP {
                return Err(RunEnd::Failed(strings.mix_bad_step.to_string()));
            }
            let mut entries = Vec::new();
            let mut next = vec![1u32; counts.len()];
            loop {
                if options.stop_when_exhausted
                    && (0..counts.len()).any(|file| next[file] > counts[file])
                {
                    break;
                }
                let mut progressed = false;
                for file in 0..counts.len() {
                    let remaining = counts[file].saturating_sub(next[file] - 1);
                    let take = remaining.min(options.step);
                    for _ in 0..take {
                        entries.push(pdf_core::OrganizeEntry::page(file, next[file]));
                        next[file] += 1;
                        progressed = true;
                    }
                }
                if !progressed {
                    break;
                }
            }
            entries
        }
    };
    let plan = pdf_core::OrganizePlan {
        main,
        extracts: Vec::new(),
    };
    let final_path = resolve_output_path(&req.output_dir, &req.output_name);
    let tmp_path = req
        .output_dir
        .join(format!(".pdf-all-in-one-247-{}.tmp", temp_suffix()));
    let input_refs: Vec<&Path> = req.inputs.iter().map(|p| p.as_path()).collect();
    let tx_progress = tx.clone();
    let mut on_progress = |done: usize, total: usize| {
        if total > 0 {
            let _ = tx_progress.send(JobMsg::Progress(done as f32 / total as f32));
        }
    };
    match pdf_core::organize_pages(&input_refs, &plan, &tmp_path, &mut on_progress, cancel) {
        Ok(outcome) => {
            let size = finish_output_in(&tmp_path, &final_path, lang).map_err(RunEnd::Failed)?;
            Ok(vec![JobOutput::plain(
                display_name(&final_path),
                final_path,
                size,
                Some(outcome.page_count),
            )])
        }
        Err(e) => Err(run_error(e, &req.inputs[0], &tmp_path, cancel, lang)),
    }
}


/// Extract Pages (T-ORG-05, M19): pull the selected pages out —
/// one file holding all of them (in document order, each page
/// once), or one file per page. No selection in the request means
/// "no pages chosen yet" — the run is refused.
fn run_extract(
    req: &JobRequest,
    tx: &std::sync::mpsc::Sender<JobMsg>,
    cancel: &AtomicBool,
    lang: Language,
) -> Result<RunOk, RunEnd> {
    let strings = i18n::job_strings(lang);
    let Some(input) = req.inputs.first() else {
        return Err(RunEnd::Failed(strings.extract_needs_one.to_string()));
    };
    if req.inputs.len() != 1 {
        return Err(RunEnd::Failed(
            strings.extract_needs_exactly_one.to_string(),
        ));
    }
    let Some(extract) = &req.extract else {
        return Err(RunEnd::Failed(strings.extract_needs_one.to_string()));
    };
    let info = pdf_core::open_and_validate(input)
        .map_err(|e| RunEnd::Failed(map_error_for_input_in(&e, input, lang)))?;
    // Resolve, then deduplicate into document order (spec T-ORG-05
    // rules 1 and 5): overlapping ranges name a page once.
    let resolved = extract
        .selection
        .resolve(info.page_count as u32, input)
        .map_err(|e| RunEnd::Failed(map_error_for_input_in(&e, input, lang)))?;
    let pages = pdf_core::dedupe_pages_sorted(&resolved);
    let mut outputs: Vec<JobOutput> = Vec::new();
    let mut created: Vec<PathBuf> = Vec::new();
    let groups: Vec<Vec<u32>> = if extract.per_page {
        pages.iter().map(|p| vec![*p]).collect()
    } else {
        vec![pages]
    };
    for (index, group) in groups.iter().enumerate() {
        if cancel.load(Ordering::SeqCst) {
            for path in &created {
                let _ = fs::remove_file(path);
            }
            return Err(RunEnd::Cancelled);
        }
        let part_name = split_part_name(&req.output_name, index);
        let final_path = resolve_output_path(&req.output_dir, &part_name);
        let tmp_name = format!(".pdf-all-in-one-247-{}.tmp", temp_suffix());
        let tmp_path = req.output_dir.join(tmp_name);
        match pdf_core::extract_pages(input, group, &tmp_path, cancel) {
            Ok(count) => {
                match finish_output_in(&tmp_path, &final_path, lang) {
                    Ok(size) => {
                        created.push(final_path.clone());
                        outputs.push(JobOutput::plain(
                            display_name(&final_path),
                            final_path,
                            size,
                            Some(count),
                        ));
                    }
                    Err(message) => {
                        for path in &created {
                            let _ = fs::remove_file(path);
                        }
                        return Err(RunEnd::Failed(message));
                    }
                }
            }
            Err(e) => {
                let _ = fs::remove_file(&tmp_path);
                for path in &created {
                    let _ = fs::remove_file(path);
                }
                if matches!(e, pdf_core::Error::Cancelled) || cancel.load(Ordering::SeqCst) {
                    return Err(RunEnd::Cancelled);
                }
                return Err(RunEnd::Failed(map_error_for_input_in(&e, input, lang)));
            }
        }
        let _ = tx.send(JobMsg::Progress(
            (index + 1) as f32 / groups.len() as f32,
        ));
    }
    Ok(outputs)
}

/// M20 — the single-input guards shared by the new runners: no
/// input, or more than one input, fails with the tool's localised
/// message. Returns the input on success.
fn single_input<'a>(
    req: &'a JobRequest,
    one: &'static str,
    exactly_one: &'static str,
) -> Result<&'a Path, RunEnd> {
    let Some(input) = req.inputs.first() else {
        return Err(RunEnd::Failed(one.to_string()));
    };
    if req.inputs.len() != 1 {
        return Err(RunEnd::Failed(exactly_one.to_string()));
    }
    Ok(input)
}

/// M20 — resolve the LibreOffice binary for a run, or refuse with
/// the plain-language reason the UI shows while the engine is
/// missing. `None` from `resolve_office_binary` means "not
/// installed yet" (or the env override points nowhere).
fn office_binary_or_fail(lang: Language) -> Result<PathBuf, RunEnd> {
    match pdf_core::resolve_office_binary() {
        Some(binary) => Ok(binary),
        None => Err(RunEnd::Failed(
            i18n::app_strings(lang).office_not_ready.to_string(),
        )),
    }
}

/// M20 — PDF to Word / Excel / PowerPoint (T-CFP-07/08/16).
/// Word and PowerPoint go through LibreOffice headless (real
/// OOXML out, verified by the engine); Excel is pure Rust (text
/// extraction into a hand-written `.xlsx`) and needs no engine.
/// The result note names the LibreOffice version when one was
/// used, plus any engine note (OCR pre-pass, sheet layout).
fn run_pdf_to_office(
    req: &JobRequest,
    tx: &std::sync::mpsc::Sender<JobMsg>,
    cancel: &AtomicBool,
    lang: Language,
) -> Result<RunOk, RunEnd> {
    let s = i18n::job_strings(lang);
    let (one, exactly_one) = match req.tool_id {
        "T-CFP-08" => (
            s.pdf_to_excel_needs_one,
            s.pdf_to_excel_needs_exactly_one,
        ),
        "T-CFP-16" => (
            s.pdf_to_powerpoint_needs_one,
            s.pdf_to_powerpoint_needs_exactly_one,
        ),
        _ => (s.pdf_to_word_needs_one, s.pdf_to_word_needs_exactly_one),
    };
    let input = single_input(req, one, exactly_one)?;
    let final_path = resolve_output_path(&req.output_dir, &req.output_name);
    let tmp_name = format!(".pdf-all-in-one-247-{}.tmp", temp_suffix());
    let tmp_path = req.output_dir.join(tmp_name);
    let tx_progress = tx.clone();
    let mut on_progress = |done: usize, total: usize| {
        if total > 0 {
            let _ = tx_progress.send(JobMsg::Progress(done as f32 / total as f32));
        }
    };
    // Resolve the engine up front for the LibreOffice tools so a
    // missing engine fails before any work starts.
    let engine: Option<(PathBuf, String)> = match req.tool_id {
        "T-CFP-08" => None,
        _ => {
            let binary = office_binary_or_fail(lang)?;
            let version = pdf_core::office_version(&binary).unwrap_or_default();
            Some((binary, version))
        }
    };
    let result = match req.tool_id {
        "T-CFP-08" => pdf_core::pdf_to_excel(
            input,
            &tmp_path,
            req.excel_layout.unwrap_or_default(),
            req.pdf_ocr_for_office,
            &mut on_progress,
            cancel,
        ),
        "T-CFP-16" => {
            let (binary, _) = engine.as_ref().unwrap();
            pdf_core::pdf_to_powerpoint(
                binary,
                input,
                &tmp_path,
                req.pdf_ocr_for_office,
                &mut on_progress,
                cancel,
            )
        }
        _ => {
            let (binary, _) = engine.as_ref().unwrap();
            pdf_core::pdf_to_word(
                binary,
                input,
                &tmp_path,
                req.pdf_ocr_for_office,
                &mut on_progress,
                cancel,
            )
        }
    };
    match result {
        Ok(outcome) => {
            let size = finish_output_in(&tmp_path, &final_path, lang).map_err(RunEnd::Failed)?;
            let mut output = JobOutput::plain(
                display_name(&final_path),
                final_path,
                size,
                outcome.page_count,
            );
            let mut notes: Vec<String> = Vec::new();
            if let Some(note) = outcome.note {
                notes.push(note);
            }
            if let Some((_, version)) = &engine {
                if !version.is_empty() {
                    notes.push(i18n::job_office_note(lang, version));
                }
            }
            if !notes.is_empty() {
                output.note = Some(notes.join(" "));
            }
            Ok(vec![output])
        }
        Err(e) => Err(run_error(e, input, &tmp_path, cancel, lang)),
    }
}

/// M20 — Word / Excel / PowerPoint to PDF (T-C2P-01/02/03) via
/// LibreOffice headless. The result note names the engine version.
fn run_office_to_pdf(
    req: &JobRequest,
    tx: &std::sync::mpsc::Sender<JobMsg>,
    cancel: &AtomicBool,
    lang: Language,
) -> Result<RunOk, RunEnd> {
    let s = i18n::job_strings(lang);
    let (one, exactly_one) = match req.tool_id {
        "T-C2P-02" => (
            s.excel_to_pdf_needs_one,
            s.excel_to_pdf_needs_exactly_one,
        ),
        "T-C2P-03" => (
            s.powerpoint_to_pdf_needs_one,
            s.powerpoint_to_pdf_needs_exactly_one,
        ),
        _ => (s.word_to_pdf_needs_one, s.word_to_pdf_needs_exactly_one),
    };
    let input = single_input(req, one, exactly_one)?;
    let binary = office_binary_or_fail(lang)?;
    let version = pdf_core::office_version(&binary).unwrap_or_default();
    let final_path = resolve_output_path(&req.output_dir, &req.output_name);
    let tmp_name = format!(".pdf-all-in-one-247-{}.tmp", temp_suffix());
    let tmp_path = req.output_dir.join(tmp_name);
    let _ = tx;
    match pdf_core::office_to_pdf(&binary, input, &tmp_path, cancel) {
        Ok(outcome) => {
            let size = finish_output_in(&tmp_path, &final_path, lang).map_err(RunEnd::Failed)?;
            let mut output = JobOutput::plain(
                display_name(&final_path),
                final_path,
                size,
                outcome.page_count,
            );
            let mut notes: Vec<String> = Vec::new();
            if let Some(note) = outcome.note {
                notes.push(note);
            }
            if !version.is_empty() {
                notes.push(i18n::job_office_note(lang, &version));
            }
            if !notes.is_empty() {
                output.note = Some(notes.join(" "));
            }
            Ok(vec![output])
        }
        Err(e) => Err(run_error(e, input, &tmp_path, cancel, lang)),
    }
}

/// M20 — PDF to PDF/A (T-CMP-08), pure Rust. The result note
/// names the level actually produced; when the requested level
/// had to be downgraded the engine's note says why.
fn run_pdfa(
    req: &JobRequest,
    tx: &std::sync::mpsc::Sender<JobMsg>,
    cancel: &AtomicBool,
    lang: Language,
) -> Result<RunOk, RunEnd> {
    let s = i18n::job_strings(lang);
    let input = single_input(req, s.pdfa_needs_one, s.pdfa_needs_exactly_one)?;
    let options = req.pdfa.clone().unwrap_or_default();
    let final_path = resolve_output_path(&req.output_dir, &req.output_name);
    let tmp_name = format!(".pdf-all-in-one-247-{}.tmp", temp_suffix());
    let tmp_path = req.output_dir.join(tmp_name);
    let tx_progress = tx.clone();
    let mut on_progress = |done: usize, total: usize| {
        if total > 0 {
            let _ = tx_progress.send(JobMsg::Progress(done as f32 / total as f32));
        }
    };
    match pdf_core::convert_to_pdfa(input, &tmp_path, &options, &mut on_progress, cancel) {
        Ok(outcome) => {
            let size = finish_output_in(&tmp_path, &final_path, lang).map_err(RunEnd::Failed)?;
            let mut output = JobOutput::plain(
                display_name(&final_path),
                final_path,
                size,
                Some(outcome.page_count),
            );
            let mut parts = vec![i18n::job_pdfa_note(lang, outcome.level.label())];
            if let Some(note) = outcome.note {
                parts.push(note);
            }
            output.note = Some(parts.join(" "));
            Ok(vec![output])
        }
        Err(e) => Err(run_error(e, input, &tmp_path, cancel, lang)),
    }
}

/// M20 — HTML to PDF (T-C2P-34) via LibreOffice's Writer/Web
/// import. The input is the HTML file the UI prepared (a chosen
/// file, a downloaded URL, or pasted HTML written to a temp file).
/// The result note names the engine version.
fn run_html_to_pdf(
    req: &JobRequest,
    tx: &std::sync::mpsc::Sender<JobMsg>,
    cancel: &AtomicBool,
    lang: Language,
) -> Result<RunOk, RunEnd> {
    let s = i18n::job_strings(lang);
    let input = single_input(req, s.html_to_pdf_needs_one, s.html_to_pdf_needs_exactly_one)?;
    let binary = office_binary_or_fail(lang)?;
    let version = pdf_core::office_version(&binary).unwrap_or_default();
    let options = req.html_options.clone().unwrap_or_default();
    let final_path = resolve_output_path(&req.output_dir, &req.output_name);
    let tmp_name = format!(".pdf-all-in-one-247-{}.tmp", temp_suffix());
    let tmp_path = req.output_dir.join(tmp_name);
    let _ = tx;
    match pdf_core::html_to_pdf(&binary, input, &tmp_path, options, cancel) {
        Ok(outcome) => {
            let size = finish_output_in(&tmp_path, &final_path, lang).map_err(RunEnd::Failed)?;
            let mut output = JobOutput::plain(
                display_name(&final_path),
                final_path,
                size,
                outcome.page_count,
            );
            let mut notes: Vec<String> = Vec::new();
            if let Some(note) = outcome.note {
                notes.push(note);
            }
            if !version.is_empty() {
                notes.push(i18n::job_office_note(lang, &version));
            }
            if !notes.is_empty() {
                output.note = Some(notes.join(" "));
            }
            Ok(vec![output])
        }
        Err(e) => Err(run_error(e, input, &tmp_path, cancel, lang)),
    }
}

/// Start a real job on a worker thread.
///
/// The worker:
/// 1. validates every input (exists, and `pdf-core::open_and_validate`
///    passes) — on failure it sends `Failed` and writes NOTHING;
/// 2. dispatches on the tool id to [`run_merge`], [`run_split`], or
///    [`run_rotate`], each of which writes to temporary file(s) in the
///    output folder (`.pdf-all-in-one-247-<random>.tmp`) and renames
///    them to the final name(s) only on success — on failure or cancel
///    the temporary files (and, for Split, any part already written)
///    are deleted, so no partial output is ever left behind
///    (organize-manage.md §0.3 rules 2, 7, 10). The UI never touches
///    PDF bytes (§2.6).
///
/// Progress comes from the engine's per-file / per-page callback. The
/// cancel flag is checked before the run starts and is passed to
/// `pdf-core`, which checks it while it works.
pub fn start_job(req: JobRequest) -> JobHandle {
    start_job_in(req, Language::English)
}

/// Start a real job on a worker thread, with user-facing messages in
/// `lang`. [`start_job`] is the English entry point. The language is
/// captured when the job starts, so a language change mid-run never
/// mixes two languages inside one job's messages.
///
/// NOTE (M11f): the UI still calls [`start_job`] (English) until the
/// final M11 worker wires `App::language()` through here — that call
/// site lives in `app.rs`, outside this milestone's file zone.
pub fn start_job_in(req: JobRequest, lang: Language) -> JobHandle {
    let (tx, rx) = channel::<JobMsg>();
    let cancel = Arc::new(AtomicBool::new(false));
    let cancel_worker = Arc::clone(&cancel);
    let thread = thread::spawn(move || {
        // Guard: a job with no inputs cannot run.
        if req.inputs.is_empty() {
            let _ = tx.send(JobMsg::Failed {
                message: i18n::job_strings(lang).no_inputs.to_string(),
            });
            return;
        }
        // Guard: only implemented tools run. The UI refuses earlier,
        // but the runner must never run a tool it does not know.
        if !is_implemented(req.tool_id) {
            let _ = tx.send(JobMsg::Failed {
                message: i18n::job_strings(lang).tool_not_built.to_string(),
            });
            return;
        }

        // 1. Validate every input before any processing starts
        // (organize-manage.md §0.3 rule 2). The first failing input
        // stops the run; nothing has been written yet.
        for input in &req.inputs {
            if !input.exists() {
                let _ = tx.send(JobMsg::Failed {
                    message: i18n::job_could_not_read_file(lang, &display_name(input)),
                });
                return;
            }
            // Image tools (T-C2P-04/11) skip PDF validation: their
            // inputs are image files, checked for existence above and
            // for content by the engine (a corrupt image is a per-file
            // failure, not a rejected run).
            if inputs_are_pdfs(req.tool_id) {
                if let Err(e) = pdf_core::open_and_validate(input) {
                    if matches!(e, pdf_core::Error::Cancelled) {
                        let _ = tx.send(JobMsg::Cancelled);
                        return;
                    }
                    let _ = tx.send(JobMsg::Failed {
                        message: map_error_for_input_in(&e, input, lang),
                    });
                    return;
                }
            }
            if cancel_worker.load(Ordering::SeqCst) {
                let _ = tx.send(JobMsg::Cancelled);
                return;
            }
        }

        // 2. Dispatch to the tool's runner; it reports progress on
        // the same channel and owns its temporary files.
        let outcome = match req.tool_id {
            "T-ORG-01" => run_merge(&req, &tx, &cancel_worker, lang),
            "T-ORG-02" => run_split(&req, &tx, &cancel_worker, lang),
            "T-ORG-09" => run_rotate(&req, &tx, &cancel_worker, lang),
            "T-ORG-03" | "T-ORG-04" => run_organize(&req, &tx, &cancel_worker, lang),
            "T-C2P-04" | "T-C2P-11" => run_images_to_pdf(&req, &tx, &cancel_worker, lang),
            "T-CFP-01" | "T-CFP-02" | "T-CFP-03" | "T-CFP-04" | "T-CFP-05" => {
                run_pdf_to_images(&req, &tx, &cancel_worker, lang)
            }
            "T-CFP-12" => run_pdf_to_text(&req, &tx, &cancel_worker, lang),
            "T-CMP-01" => run_compress(&req, &tx, &cancel_worker, lang),
            // M23: the target-size variants run the same compressor
            // with the tool's fixed target (req.compress_target).
            "T-CMP-02" | "T-CMP-03" | "T-CMP-04" | "T-CMP-05" | "T-CMP-06" | "T-CMP-07" => {
                run_compress(&req, &tx, &cancel_worker, lang)
            }
            "T-SEC-01" => run_protect(&req, &tx, &cancel_worker, lang),
            "T-SEC-02" => run_unlock(&req, &tx, &cancel_worker, lang),
            "T-OCR-01" => run_ocr(&req, &tx, &cancel_worker, lang),
            "T-EDT-04" => run_watermark(&req, &tx, &cancel_worker, lang),
            "T-ORG-25" => run_page_numbers(&req, &tx, &cancel_worker, lang),
            "T-ORG-06" => run_delete(&req, &tx, &cancel_worker, lang),
            "T-ORG-05" => run_extract(&req, &tx, &cancel_worker, lang),
            "T-ORG-07" | "T-ORG-08" | "T-ORG-11" => {
                run_m25_organize(&req, &tx, &cancel_worker, lang)
            }
            "T-EDT-03" => run_crop(&req, &tx, &cancel_worker, lang),
            "T-EDT-06" => run_header_footer(&req, &tx, &cancel_worker, lang),
            "T-CFP-07" | "T-CFP-08" | "T-CFP-16" => {
                run_pdf_to_office(&req, &tx, &cancel_worker, lang)
            }
            "T-C2P-01" | "T-C2P-02" | "T-C2P-03" => {
                run_office_to_pdf(&req, &tx, &cancel_worker, lang)
            }
            "T-CMP-08" => run_pdfa(&req, &tx, &cancel_worker, lang),
            "T-C2P-34" => run_html_to_pdf(&req, &tx, &cancel_worker, lang),
            "T-SEC-11" => run_redact(&req, &tx, &cancel_worker, lang),
            "T-VEW-02" => run_compare(&req, &tx, &cancel_worker, lang),
            "T-CMP-13" => run_repair(&req, &tx, &cancel_worker, lang),
            "T-C2P-35" => run_images_to_pdf(&req, &tx, &cancel_worker, lang),
            "T-EDT-01" => run_edit(&req, &tx, &cancel_worker, lang),
            "T-EDT-07" => run_sign(&req, &tx, &cancel_worker, lang),
            "T-CFP-06" => run_pdf_to_svg(&req, &tx, &cancel_worker, lang),
            "T-SEC-08" => run_digital_sign(&req, &tx, &cancel_worker, lang),
            "T-SEC-09" => run_validate_signature(&req, &tx, &cancel_worker, lang),
            // Guarded by `is_implemented` above.
            _ => unreachable!("unimplemented tool passed the is_implemented guard"),
        };
        match outcome {
            Ok(outputs) => {
                let _ = tx.send(JobMsg::Done { outputs });
            }
            Err(RunEnd::Failed(message)) => {
                let _ = tx.send(JobMsg::Failed { message });
            }
            Err(RunEnd::Cancelled) => {
                let _ = tx.send(JobMsg::Cancelled);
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
    use image::ImageEncoder;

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
            ("T-CMP-02", "compressed-100kb", "pdf"),
            ("T-CMP-03", "compressed-200kb", "pdf"),
            ("T-CMP-04", "compressed-500kb", "pdf"),
            ("T-CMP-05", "compressed-1mb", "pdf"),
            ("T-CMP-06", "compressed-2mb", "pdf"),
            ("T-CMP-07", "compressed-10mb", "pdf"),
            ("T-ORG-09", "rotated", "pdf"),
            ("T-ORG-03", "organized", "pdf"),
            ("T-ORG-04", "organized", "pdf"),
            ("T-SEC-01", "protected", "pdf"),
            ("T-SEC-02", "unlocked", "pdf"),
            ("T-CFP-12", "text", "txt"),
            ("T-C2P-04", "images", "pdf"),
            ("T-C2P-11", "images", "pdf"),
            ("T-CFP-01", "1", "jpg"),
            ("T-CFP-02", "1", "png"),
            ("T-CFP-03", "1", "webp"),
            ("T-CFP-04", "1", "bmp"),
            ("T-CFP-05", "1", "tiff"),
            ("T-SEC-11", "redacted", "pdf"),
            ("T-VEW-02", "compare", "pdf"),
            ("T-CMP-13", "repaired", "pdf"),
            ("T-C2P-35", "scan", "pdf"),
            ("T-EDT-01", "edited", "pdf"),
            ("T-EDT-07", "signed", "pdf"),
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
    fn is_implemented_merge_split_rotate_organize_images_in_m9() {
        for done in [
            "T-ORG-01", "T-ORG-02", "T-ORG-09", "T-ORG-03", "T-ORG-04", "T-C2P-04", "T-C2P-11",
            "T-CFP-01", "T-CFP-02", "T-CFP-03", "T-CFP-04", "T-CFP-05", "T-CFP-12", "T-CMP-01",
            "T-SEC-01", "T-SEC-02", "T-OCR-01",
        ] {
            assert!(is_implemented(done), "{} must be implemented in M9", done);
        }
        // M22: PDF to SVG, Digital Signature and Validate
        // Signature arrive (T-CFP-06 leaves the not-built list).
        for m22 in ["T-CFP-06", "T-SEC-08", "T-SEC-09"] {
            assert!(is_implemented(m22), "{} must be implemented in M22", m22);
        }
        // M20: the Office tools arrive (T-CFP-07 included).
        for m20 in [
            "T-CFP-07", "T-CFP-08", "T-CFP-16", "T-C2P-01", "T-C2P-02", "T-C2P-03", "T-CMP-08",
            "T-C2P-34",
        ] {
            assert!(is_implemented(m20), "{} must be implemented in M20", m20);
        }
        // M21: Edit arrives (T-EDT-01 leaves the not-built list),
        // with Redact, Compare, Repair, Scan and Sign.
        for m21 in [
            "T-SEC-11", "T-VEW-02", "T-CMP-13", "T-C2P-35", "T-EDT-01", "T-EDT-07",
        ] {
            assert!(is_implemented(m21), "{} must be implemented in M21", m21);
        }
    }

    #[test]
    fn split_part_name_numbering() {
        assert_eq!(split_part_name("report-split.pdf", 0), "report-split.pdf");
        assert_eq!(
            split_part_name("report-split.pdf", 1),
            "report-split (2).pdf"
        );
        assert_eq!(
            split_part_name("report-split.pdf", 2),
            "report-split (3).pdf"
        );
        // Dotted stems keep their dots; extension-less names get the
        // suffix at the end.
        assert_eq!(
            split_part_name("my.report-split.pdf", 1),
            "my.report-split (2).pdf"
        );
        assert_eq!(split_part_name("notes", 1), "notes (2)");
    }

    /// Repo fixture path (same layout as the integration tests).
    fn fixture(name: &str) -> PathBuf {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures")
            .join(name);
        assert!(path.exists(), "fixture missing: {}", path.display());
        path
    }

    /// Drain a job handle until a terminal message arrives (Done /
    /// Failed / Cancelled), failing the test on timeout. Progress
    /// messages are ignored.
    fn run_to_end(handle: JobHandle) -> JobMsg {
        use std::sync::mpsc::RecvTimeoutError;
        use std::time::Duration;
        let deadline = std::time::Instant::now() + Duration::from_secs(60);
        loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                panic!("job did not finish within 60s");
            }
            match handle.rx.recv_timeout(left) {
                Ok(JobMsg::Progress(_)) => continue,
                Ok(msg) => return msg,
                Err(RecvTimeoutError::Timeout) => panic!("job did not finish within 60s"),
                Err(RecvTimeoutError::Disconnected) => panic!("job channel closed early"),
            }
        }
    }

    fn base_request(tool_id: &'static str, inputs: Vec<PathBuf>, dir: &Path) -> JobRequest {
        JobRequest {
            tool_id,
            inputs,
            output_dir: dir.to_path_buf(),
            output_name: default_output_name(tool_id, Path::new("/tmp/in.pdf")),
            blank_separator: false,
            merge_ranges: Vec::new(),
            merge_rotations: Vec::new(),
            split_mode: None,
            split_compress: false,
            rotate: None,
            organize: None,
            pdf_to_images: None,
            pdf_to_text_selection: None,
            compress: None,
            compress_target: None,
            images_to_pdf: None,
            protect: None,
            unlock_password: None,
            ocr: None,
            watermark: None,
            page_numbers: None,
            delete_selection: None,
            extract: None,
            crop: None,
            header_footer: None,
            pdf_ocr_for_office: false,
            excel_layout: None,
            pdfa: None,
            html_options: None,
            redact: None,
            compare: None,
            edit: None,
            sign: None,
            sign_invite: None,
            svg: None,
            digital_sign: None,
            blank_page: None,
            alternate_mix: None,
        }
    }

    #[test]
    fn start_job_split_ranges_writes_parts() {
        // spike-b-base-3page.pdf has 3 pages: ranges 1-1 and 2-3 must
        // produce two outputs with 1 and 2 pages.
        let dir = unique_temp_dir("split-job");
        let input = dir.join("in.pdf");
        std::fs::copy(fixture("spike-b-base-3page.pdf"), &input).unwrap();
        let mut req = base_request("T-ORG-02", vec![input], &dir);
        req.split_mode = Some(pdf_core::SplitMode::Ranges(vec![(1, 1), (2, 3)]));
        match run_to_end(start_job(req)) {
            JobMsg::Done { outputs } => {
                assert_eq!(outputs.len(), 2);
                assert_eq!(outputs[0].pages, Some(1));
                assert_eq!(outputs[1].pages, Some(2));
                assert_eq!(outputs[0].name, "in-split.pdf");
                assert_eq!(outputs[1].name, "in-split (2).pdf");
                for output in &outputs {
                    assert!(output.path.exists(), "missing {}", output.path.display());
                    let info = pdf_core::open_and_validate(&output.path).unwrap();
                    assert_eq!(info.page_count, output.pages.unwrap());
                }
            }
            other => panic!("split job should succeed, got {:?}", other),
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn start_job_split_default_is_one_range_all_pages() {
        // No split_mode in the request: the spec default (one range
        // covering all pages) yields a single output identical in
        // page count to the input.
        let dir = unique_temp_dir("split-default");
        let input = dir.join("in.pdf");
        std::fs::copy(fixture("spike-b-base-3page.pdf"), &input).unwrap();
        let req = base_request("T-ORG-02", vec![input], &dir);
        match run_to_end(start_job(req)) {
            JobMsg::Done { outputs } => {
                assert_eq!(outputs.len(), 1);
                assert_eq!(outputs[0].pages, Some(3));
            }
            other => panic!("split job should succeed, got {:?}", other),
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn start_job_rotate_manual_quarter_turn() {
        // Manual 90° clockwise on all pages of the 3-page fixture:
        // one output, same page count, no skipped pages.
        let dir = unique_temp_dir("rotate-manual");
        let input = dir.join("in.pdf");
        std::fs::copy(fixture("spike-b-base-3page.pdf"), &input).unwrap();
        let mut req = base_request("T-ORG-09", vec![input], &dir);
        req.rotate = Some(RotateRequest::Manual {
            amount: pdf_core::Rotation::Cw90,
            selection: pdf_core::PageSelection::All,
            filter: pdf_core::RotatePageFilter::All,
        });
        match run_to_end(start_job(req)) {
            JobMsg::Done { outputs } => {
                assert_eq!(outputs.len(), 1);
                assert_eq!(outputs[0].pages, Some(3));
                assert!(outputs[0].skipped_pages.is_empty());
                assert!(outputs[0].rotation_results.is_none());
                let info = pdf_core::open_and_validate(&outputs[0].path).unwrap();
                assert_eq!(info.page_count, 3);
            }
            other => panic!("rotate job should succeed, got {:?}", other),
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn start_job_rotate_auto_without_tesseract_fails_without_output() {
        // M11c A3 (boss rule 2026-12-05): with no Tesseract, an
        // Auto-Rotate job FAILS with a message and writes NO output
        // file — the 2026-12-05 smoke test wrote an unchanged file
        // and reported Done instead. The guard restores TESSERACT_BIN
        // when the run ends, so the override cannot leak into other
        // tests in this process.
        let dir = unique_temp_dir("rotate-auto-no-tesseract");
        let input = dir.join("in.pdf");
        std::fs::copy(fixture("scan-4rot.pdf"), &input).unwrap();
        let mut req = base_request("T-ORG-09", vec![input], &dir);
        req.rotate = Some(RotateRequest::Auto);
        let message = {
            let _guard = TesseractBinGuard::set("/nonexistent/tesseract-xyz");
            match run_to_end(start_job(req)) {
                JobMsg::Failed { message } => message,
                other => panic!("auto job without tesseract must fail, got {:?}", other),
            }
        };
        assert!(
            message.contains("Tesseract"),
            "failure must name the missing engine, got: {message}"
        );
        // No output file: the preflight fails before any path is
        // resolved or written (the default name is in-rotated.pdf).
        assert!(
            !dir.join("in-rotated.pdf").exists(),
            "a failed Auto-Rotate run must not leave an output file"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// RAII guard for the `TESSERACT_BIN` override (M11c): restores
    /// the previous value (or removes the variable) on drop, so a
    /// test that simulates a missing engine never leaks the override
    /// into other tests running in the same process.
    struct TesseractBinGuard {
        prev: Option<std::ffi::OsString>,
    }

    impl TesseractBinGuard {
        fn set(value: &str) -> Self {
            let prev = std::env::var_os("TESSERACT_BIN");
            // SAFETY: edition 2024 marks env mutation unsafe (it is
            // process-global). This guard is only used by the one
            // test that simulates a missing engine, and no other
            // test in this binary runs an Auto-Rotate job while it
            // is held; the value is restored on drop.
            unsafe { std::env::set_var("TESSERACT_BIN", value) };
            TesseractBinGuard { prev }
        }
    }

    impl Drop for TesseractBinGuard {
        fn drop(&mut self) {
            // SAFETY: same as `set` above — restores the value this
            // guard replaced.
            unsafe {
                match &self.prev {
                    Some(value) => std::env::set_var("TESSERACT_BIN", value),
                    None => std::env::remove_var("TESSERACT_BIN"),
                }
            }
        }
    }

    #[test]
    fn organize_extract_name_numbering() {
        assert_eq!(
            organize_extract_name("report-organized.pdf", 0),
            "report-organized-extract-1.pdf"
        );
        assert_eq!(
            organize_extract_name("report-organized.pdf", 1),
            "report-organized-extract-2.pdf"
        );
        assert_eq!(
            organize_extract_name("notes", 0),
            "notes-extract-1"
        );
    }

    #[test]
    fn start_job_organize_default_is_identity() {
        // No plan in the request: the identity plan copies every page
        // of the input, in order.
        let dir = unique_temp_dir("organize-default");
        let input = dir.join("in.pdf");
        std::fs::copy(fixture("spike-b-base-3page.pdf"), &input).unwrap();
        let req = base_request("T-ORG-03", vec![input], &dir);
        match run_to_end(start_job(req)) {
            JobMsg::Done { outputs } => {
                assert_eq!(outputs.len(), 1);
                assert_eq!(outputs[0].pages, Some(3));
                assert_eq!(outputs[0].name, "in-organized.pdf");
            }
            other => panic!("organize job should succeed, got {:?}", other),
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn start_job_organize_plan_with_extract() {
        // Explicit plan: reverse the 3 pages, extract page 2 to a
        // second file.
        let dir = unique_temp_dir("organize-plan");
        let input = dir.join("in.pdf");
        std::fs::copy(fixture("spike-b-base-3page.pdf"), &input).unwrap();
        let mut req = base_request("T-ORG-04", vec![input.clone()], &dir);
        req.organize = Some(pdf_core::OrganizePlan {
            main: vec![
                pdf_core::OrganizeEntry::page(0, 3),
                pdf_core::OrganizeEntry::page(0, 2),
                pdf_core::OrganizeEntry::page(0, 1),
            ],
            extracts: vec![pdf_core::OrganizeExtract::new(
                vec![pdf_core::OrganizeEntry::page(0, 2)],
                dir.join("placeholder.pdf"),
            )],
        });
        match run_to_end(start_job(req)) {
            JobMsg::Done { outputs } => {
                assert_eq!(outputs.len(), 2);
                assert_eq!(outputs[0].pages, Some(3));
                assert_eq!(outputs[0].name, "in-organized.pdf");
                assert_eq!(outputs[1].pages, Some(1));
                assert_eq!(outputs[1].name, "in-organized-extract-1.pdf");
                for output in &outputs {
                    assert!(output.path.exists(), "missing {}", output.path.display());
                }
            }
            other => panic!("organize job should succeed, got {:?}", other),
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn start_job_rotate_batch_two_files() {
        // Rotate batch (T-ORG-09 rule 9): two inputs, one output per
        // input, each named from its own stem.
        let dir = unique_temp_dir("rotate-batch");
        let first = dir.join("a.pdf");
        let second = dir.join("b.pdf");
        std::fs::copy(fixture("spike-b-base-2page.pdf"), &first).unwrap();
        std::fs::copy(fixture("spike-b-base-3page.pdf"), &second).unwrap();
        let mut req = base_request("T-ORG-09", vec![first, second], &dir);
        req.rotate = Some(RotateRequest::Manual {
            amount: pdf_core::Rotation::Cw90,
            selection: pdf_core::PageSelection::All,
            filter: pdf_core::RotatePageFilter::All,
        });
        match run_to_end(start_job(req)) {
            JobMsg::Done { outputs } => {
                assert_eq!(outputs.len(), 2);
                assert_eq!(outputs[0].pages, Some(2));
                assert_eq!(outputs[0].name, "a-rotated.pdf");
                assert_eq!(outputs[1].pages, Some(3));
                assert_eq!(outputs[1].name, "b-rotated.pdf");
                for output in &outputs {
                    assert!(output.path.exists(), "missing {}", output.path.display());
                    let info = pdf_core::open_and_validate(&output.path).unwrap();
                    assert_eq!(info.page_count, output.pages.unwrap());
                }
            }
            other => panic!("rotate batch should succeed, got {:?}", other),
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn start_job_rotate_twice_same_output_name_second_is_suffixed() {
        // M11a regression lock: Rotate (T-ORG-09) twice with the SAME
        // requested output name, like the boss did on 2026-12-05.
        // The second run's JobOutput.path is the exact value the
        // "Show in Folder" button receives, so it must be the real
        // suffixed file on disk (`...-rotated (2).pdf`), not the
        // already-taken plain name.
        let dir = unique_temp_dir("rotate-twice");
        let input = dir.join("img-Z03155617.pdf");
        std::fs::copy(fixture("spike-b-base-3page.pdf"), &input).unwrap();
        let mut req = base_request("T-ORG-09", vec![input.clone()], &dir);
        req.output_name = "img-Z03155617-rotated.pdf".to_string();
        req.rotate = Some(RotateRequest::Manual {
            amount: pdf_core::Rotation::Cw90,
            selection: pdf_core::PageSelection::All,
            filter: pdf_core::RotatePageFilter::All,
        });

        // Run 1 — no collision.
        let out1 = match run_to_end(start_job(req.clone())) {
            JobMsg::Done { outputs } => outputs,
            other => panic!("run 1 should succeed, got {:?}", other),
        };
        assert_eq!(out1.len(), 1);
        assert_eq!(out1[0].name, "img-Z03155617-rotated.pdf");
        assert_eq!(out1[0].path, dir.join("img-Z03155617-rotated.pdf"));
        assert!(out1[0].path.exists(), "run 1 output must exist on disk");

        // Run 2 — same requested name, destination already taken.
        let out2 = match run_to_end(start_job(req)) {
            JobMsg::Done { outputs } => outputs,
            other => panic!("run 2 should succeed, got {:?}", other),
        };
        assert_eq!(out2.len(), 1);
        assert_eq!(out2[0].name, "img-Z03155617-rotated (2).pdf");
        assert_eq!(out2[0].path, dir.join("img-Z03155617-rotated (2).pdf"));
        assert!(out2[0].path.exists(), "run 2 output must exist on disk");

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn start_job_images_to_pdf_with_corrupt_file() {
        // Two images plus one corrupt file: one PDF with 2 pages, and
        // the corrupt file is named in the output note.
        let dir = unique_temp_dir("images-job");
        let a = dir.join("a.jpg");
        image::DynamicImage::ImageRgb8(image::ImageBuffer::from_pixel(
            100,
            100,
            image::Rgb([200u8, 0, 0]),
        ))
        .save_with_format(&a, image::ImageFormat::Jpeg)
        .unwrap();
        let b = dir.join("b.png");
        image::DynamicImage::ImageRgb8(image::ImageBuffer::from_pixel(
            200,
            100,
            image::Rgb([0u8, 200, 0]),
        ))
        .save_with_format(&b, image::ImageFormat::Png)
        .unwrap();
        let corrupt = dir.join("bad.jpg");
        std::fs::write(&corrupt, b"not an image").unwrap();
        let req = base_request(
            "T-C2P-11",
            vec![a, b, corrupt.clone()],
            &dir,
        );
        match run_to_end(start_job(req)) {
            JobMsg::Done { outputs } => {
                assert_eq!(outputs.len(), 1);
                assert_eq!(outputs[0].pages, Some(2));
                assert_eq!(outputs[0].name, "in-images.pdf");
                let note = outputs[0]
                    .note
                    .as_ref()
                    .expect("corrupt file must be noted");
                assert!(note.contains("bad.jpg"), "note: {note}");
                let info = pdf_core::open_and_validate(&outputs[0].path).unwrap();
                assert_eq!(info.page_count, 2);
            }
            other => panic!("images job should succeed, got {:?}", other),
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn start_job_images_to_pdf_all_failed() {
        // Every file corrupt: the run fails and writes nothing.
        let dir = unique_temp_dir("images-job-fail");
        let bad = dir.join("bad.jpg");
        std::fs::write(&bad, b"not an image").unwrap();
        let req = base_request("T-C2P-04", vec![bad], &dir);
        match run_to_end(start_job(req)) {
            JobMsg::Failed { message } => {
                assert!(message.contains("no image could be converted"), "message: {message}");
                assert!(
                    !dir.join("in-images.pdf").exists(),
                    "failed run must write nothing"
                );
            }
            other => panic!("images job should fail, got {:?}", other),
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn start_job_merge_with_ranges_and_separator() {
        // Merge the 2-page and 3-page fixtures, taking only page 2 of
        // the first, with a blank separator: 1 + 1 blank + 3 = 5 pages.
        let dir = unique_temp_dir("merge-m8");
        let first = dir.join("a.pdf");
        let second = dir.join("b.pdf");
        std::fs::copy(fixture("spike-b-base-2page.pdf"), &first).unwrap();
        std::fs::copy(fixture("spike-b-base-3page.pdf"), &second).unwrap();
        let mut req = base_request("T-ORG-01", vec![first, second], &dir);
        req.blank_separator = true;
        req.merge_ranges = vec![
            pdf_core::PageSelection::parse("2").unwrap(),
            pdf_core::PageSelection::All,
        ];
        match run_to_end(start_job(req)) {
            JobMsg::Done { outputs } => {
                assert_eq!(outputs.len(), 1);
                assert_eq!(outputs[0].pages, Some(5));
            }
            other => panic!("merge job should succeed, got {:?}", other),
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn image_output_name_padding() {
        assert_eq!(image_output_name("report", 1, 3, "jpg"), "report-1.jpg");
        assert_eq!(image_output_name("report", 3, 3, "jpg"), "report-3.jpg");
        assert_eq!(
            image_output_name("report", 1, 12, "jpg"),
            "report-01.jpg"
        );
        assert_eq!(
            image_output_name("report", 12, 12, "jpg"),
            "report-12.jpg"
        );
    }

    #[test]
    fn start_job_pdf_to_jpg_names_pages_per_spec() {
        // 3 pages → report-1.jpg, report-2.jpg, report-3.jpg
        // (convert-from-pdf.md §0.7).
        let dir = unique_temp_dir("cfp-job");
        let input = dir.join("report.pdf");
        std::fs::copy(fixture("spike-b-base-3page.pdf"), &input).unwrap();
        let req = base_request("T-CFP-01", vec![input], &dir);
        match run_to_end(start_job(req)) {
            JobMsg::Done { outputs } => {
                assert_eq!(outputs.len(), 3);
                let names: Vec<&str> = outputs.iter().map(|o| o.name.as_str()).collect();
                assert_eq!(
                    names,
                    ["report-1.jpg", "report-2.jpg", "report-3.jpg"]
                );
                for output in &outputs {
                    assert!(output.path.exists(), "missing {}", output.path.display());
                    assert!(output.size > 0);
                }
            }
            other => panic!("jpg job should succeed, got {:?}", other),
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn start_job_pdf_to_jpg_collision_gets_suffix() {
        // A pre-existing report-1.jpg pushes only that page to
        // " (2)"; the other pages keep their names.
        let dir = unique_temp_dir("cfp-job-collision");
        let input = dir.join("report.pdf");
        std::fs::copy(fixture("spike-b-base-3page.pdf"), &input).unwrap();
        std::fs::write(dir.join("report-1.jpg"), b"already here").unwrap();
        let req = base_request("T-CFP-01", vec![input], &dir);
        match run_to_end(start_job(req)) {
            JobMsg::Done { outputs } => {
                assert_eq!(outputs.len(), 3);
                assert_eq!(outputs[0].name, "report-1 (2).jpg");
                assert_eq!(outputs[1].name, "report-2.jpg");
                assert_eq!(outputs[2].name, "report-3.jpg");
            }
            other => panic!("jpg job should succeed, got {:?}", other),
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn start_job_pdf_to_png_zero_padded_for_twelve_pages() {
        // 12 pages → report-01.png … report-12.png.
        let dir = unique_temp_dir("cfp-job-12");
        let input = dir.join("report.pdf");
        {
            let cancel = std::sync::atomic::AtomicBool::new(false);
            let mut progress = |_done: usize, _total: usize| {};
            let three = fixture("spike-b-base-3page.pdf");
            pdf_core::merge_pdfs(&[three.as_path(); 4], &input, &mut progress, &cancel)
                .expect("build 12-page pdf");
        }
        let req = base_request("T-CFP-02", vec![input], &dir);
        match run_to_end(start_job(req)) {
            JobMsg::Done { outputs } => {
                assert_eq!(outputs.len(), 12);
                assert_eq!(outputs[0].name, "report-01.png");
                assert_eq!(outputs[11].name, "report-12.png");
            }
            other => panic!("png job should succeed, got {:?}", other),
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn start_job_pdf_to_text_names_textless_page() {
        // 3 text pages + 1 scanned page: the txt holds the text and
        // the output note names page 4.
        let dir = unique_temp_dir("cfp-job-text");
        let png = dir.join("scan.png");
        image::DynamicImage::ImageRgb8(image::ImageBuffer::from_pixel(
            200,
            100,
            image::Rgb([40u8, 40, 40]),
        ))
        .save_with_format(&png, image::ImageFormat::Png)
        .unwrap();
        let scanned = dir.join("scanned.pdf");
        {
            let cancel = std::sync::atomic::AtomicBool::new(false);
            let mut progress = |_done: usize, _total: usize| {};
            pdf_core::images_to_pdf(&[png.as_path()], &scanned, &mut progress, &cancel)
                .expect("build scanned pdf");
        }
        let input = dir.join("mixed.pdf");
        {
            let cancel = std::sync::atomic::AtomicBool::new(false);
            let mut progress = |_done: usize, _total: usize| {};
            pdf_core::merge_pdfs(
                &[
                    fixture("spike-b-base-3page.pdf").as_path(),
                    scanned.as_path(),
                ],
                &input,
                &mut progress,
                &cancel,
            )
            .expect("build mixed pdf");
        }
        let req = base_request("T-CFP-12", vec![input], &dir);
        match run_to_end(start_job(req)) {
            JobMsg::Done { outputs } => {
                assert_eq!(outputs.len(), 1);
                // base_request names the output from /tmp/in.pdf.
                assert_eq!(outputs[0].name, "in-text.txt");
                assert_eq!(outputs[0].pages, Some(4));
                let note = outputs[0]
                    .note
                    .as_ref()
                    .expect("textless page must be noted");
                assert!(note.contains("Page 4"), "note: {note}");
                let text = std::fs::read_to_string(&outputs[0].path).unwrap();
                assert!(text.contains("Spike B page one alpha"));
                assert!(text.contains("Spike B page three charlie"));
            }
            other => panic!("text job should succeed, got {:?}", other),
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn start_job_compress_text_never_larger_and_reports_sizes() {
        // A text-only PDF at the spec defaults: one output, same
        // page count, never larger than the input, and the note
        // reports input size, output size and reduction.
        let dir = unique_temp_dir("cmp-job");
        let input = dir.join("report.pdf");
        std::fs::copy(fixture("spike-b-base-3page.pdf"), &input).unwrap();
        let input_size = std::fs::metadata(&input).unwrap().len();
        let req = base_request("T-CMP-01", vec![input], &dir);
        match run_to_end(start_job(req)) {
            JobMsg::Done { outputs } => {
                assert_eq!(outputs.len(), 1);
                assert_eq!(outputs[0].name, "in-compressed.pdf");
                assert_eq!(outputs[0].pages, Some(3));
                assert!(
                    outputs[0].size <= input_size,
                    "compressed output must never be larger than input"
                );
                let note = outputs[0].note.as_ref().expect("size report");
                assert!(note.contains(&input_size.to_string()), "note: {note}");
                assert!(note.contains(&outputs[0].size.to_string()), "note: {note}");
                assert!(note.contains("smaller"), "note: {note}");
                assert_eq!(
                    pdf_core::open_and_validate(&outputs[0].path).unwrap().page_count,
                    3
                );
            }
            other => panic!("compress job should succeed, got {:?}", other),
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn start_job_compress_photo_medium_is_smaller() {
        // A photo page (built through Images to PDF, then compressed
        // at the defaults): the output must be smaller than the input.
        let dir = unique_temp_dir("cmp-job-photo");
        let png = dir.join("photo.png");
        // A smooth 1200x900 photo: JPEG re-encode at quality 70 must
        // beat the Flate-compressed RGB the image import stores.
        let mut state = 0x1234_5678_9ABC_DEF0u64;
        let mut rgb = Vec::with_capacity(1200 * 900 * 3);
        for y in 0..900u32 {
            for x in 0..1200u32 {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                let noise = (state % 21) as f32 - 10.0;
                let fx = x as f32 / 1200.0;
                let fy = y as f32 / 900.0;
                let base = 90.0 + 90.0 * fx + 60.0 * fy
                    + 40.0 * (fx * 6.0).sin()
                    + 30.0 * (fy * 9.0 + fx * 4.0).sin()
                    + noise;
                let r = base.clamp(0.0, 255.0) as u8;
                let g = (base * 0.85 + 20.0).clamp(0.0, 255.0) as u8;
                let b = (base * 0.7 + 40.0).clamp(0.0, 255.0) as u8;
                rgb.extend_from_slice(&[r, g, b]);
            }
        }
        image::DynamicImage::ImageRgb8(
            image::ImageBuffer::from_raw(1200, 900, rgb).unwrap(),
        )
        .save_with_format(&png, image::ImageFormat::Png)
        .unwrap();
        let input = dir.join("photo.pdf");
        {
            let cancel = std::sync::atomic::AtomicBool::new(false);
            let mut progress = |_done: usize, _total: usize| {};
            pdf_core::images_to_pdf(&[png.as_path()], &input, &mut progress, &cancel)
                .expect("build photo pdf");
        }
        let input_size = std::fs::metadata(&input).unwrap().len();
        assert!(input_size > 100_000, "photo pdf must be sizable, got {input_size}");
        let req = base_request("T-CMP-01", vec![input], &dir);
        match run_to_end(start_job(req)) {
            JobMsg::Done { outputs } => {
                assert_eq!(outputs.len(), 1);
                assert!(
                    outputs[0].size < input_size,
                    "photo PDF must shrink: {input_size} -> {}",
                    outputs[0].size
                );
                assert_eq!(outputs[0].pages, Some(1));
            }
            other => panic!("compress job should succeed, got {:?}", other),
        }
        std::fs::remove_dir_all(&dir).ok();
    }

#[test]
    fn m25_organize_defaults_blank_reverse_alternate() {
        // M25 spec vectors at the defaults: blank after last page
        // (3 -> 4 pages), reverse keeps count, alternate A(3)+B(2)
        // interleaves to 5 pages; names carry the operation suffix.
        for (tool, inputs, pages, name) in [
            ("T-ORG-07", vec!["spike-b-base-3page.pdf"], 4usize, "in-blank-page.pdf"),
            ("T-ORG-08", vec!["spike-b-base-3page.pdf"], 3, "in-reversed.pdf"),
            (
                "T-ORG-11",
                vec!["spike-b-base-3page.pdf", "spike-b-base-2page.pdf"],
                5,
                "in-mixed.pdf",
            ),
        ] {
            assert!(is_implemented(tool));
            let dir = unique_temp_dir("m25-job");
            let paths: Vec<PathBuf> = inputs
                .iter()
                .enumerate()
                .map(|(i, f)| {
                    let dst = dir.join(format!("in{i}.pdf"));
                    std::fs::copy(fixture(f), &dst).unwrap();
                    dst
                })
                .collect();
            let req = base_request(tool, paths, &dir);
            match run_to_end(start_job(req)) {
                JobMsg::Done { outputs } => {
                    assert_eq!(outputs.len(), 1, "{tool}");
                    assert_eq!(outputs[0].name, name, "{tool}");
                    assert_eq!(outputs[0].pages, Some(pages), "{tool}");
                    assert_eq!(
                        pdf_core::open_and_validate(&outputs[0].path)
                            .unwrap()
                            .page_count,
                        pages,
                        "{tool}"
                    );
                }
                other => panic!("{tool} should succeed, got {:?}", other),
            }
            std::fs::remove_dir_all(&dir).ok();
        }
        // Alternate & Mix refuses a single file (spec: >= 2 sources).
        let dir = unique_temp_dir("m25-guard");
        let input = dir.join("in.pdf");
        std::fs::copy(fixture("spike-b-base-3page.pdf"), &input).unwrap();
        let req = base_request("T-ORG-11", vec![input], &dir);
        match run_to_end(start_job(req)) {
            JobMsg::Failed { .. } => {}
            other => panic!("single-file mix must fail, got {:?}", other),
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    /// M26: the page texts of an output, in order ("" for a blank
    /// page, which has no content stream). The spike-b fixtures
    /// name their pages: 3page = one/two/three, 2page = four/five.
    fn m26_page_texts(path: &Path) -> Vec<String> {
        let doc = lopdf::Document::load(path).unwrap();
        let mut pages: Vec<(u32, lopdf::ObjectId)> = doc.get_pages().into_iter().collect();
        pages.sort();
        pages
            .iter()
            .map(|(_, id)| {
                let content = doc.get_page_content(*id);
                let text = String::from_utf8_lossy(&content).into_owned();
                match (text.find('('), text.find(')')) {
                    (Some(a), Some(b)) if a < b => text[a + 1..b].to_string(),
                    _ => String::new(),
                }
            })
            .collect()
    }

    #[test]
    fn m26_blank_page_options_position_count_size() {
        // Spec vectors (organize-manage.md T-ORG-07): 1 blank after
        // page 2 of 3 -> one, two, blank, three at page 2's size;
        // 2 blanks at the start of 2 -> blank, blank, four, five;
        // A4 and Letter sizes run and size the blank page.
        let dir = unique_temp_dir("m26-blank");
        let three = dir.join("three.pdf");
        std::fs::copy(fixture("spike-b-base-3page.pdf"), &three).unwrap();
        let two = dir.join("two.pdf");
        std::fs::copy(fixture("spike-b-base-2page.pdf"), &two).unwrap();
        let run = |input: &Path, options: BlankPageOptions| {
            let mut req = base_request("T-ORG-07", vec![input.to_path_buf()], &dir);
            req.blank_page = Some(options);
            match run_to_end(start_job(req)) {
                JobMsg::Done { outputs } => outputs[0].path.clone(),
                other => panic!("blank page job should succeed, got {:?}", other),
            }
        };
        let out = run(
            &three,
            BlankPageOptions {
                position: BlankPagePosition::After(2),
                count: 1,
                size: BlankPageSize::Neighbour,
            },
        );
        assert_eq!(
            m26_page_texts(&out),
            [
                "Spike B page one alpha",
                "Spike B page two bravo",
                "",
                "Spike B page three charlie"
            ]
        );
        assert_eq!(
            pdf_core::page_size_pt(&out, 3).unwrap(),
            pdf_core::page_size_pt(&three, 2).unwrap(),
            "neighbour size copies page 2"
        );
        let out = run(
            &two,
            BlankPageOptions {
                position: BlankPagePosition::Start,
                count: 2,
                size: BlankPageSize::Neighbour,
            },
        );
        assert_eq!(
            m26_page_texts(&out),
            ["", "", "Spike B page four delta", "Spike B page five echo"]
        );
        // Before page 1 is the start; the blank copies page 1.
        let out = run(
            &two,
            BlankPageOptions {
                position: BlankPagePosition::Before(1),
                count: 1,
                size: BlankPageSize::Neighbour,
            },
        );
        assert_eq!(m26_page_texts(&out)[0], "");
        assert_eq!(pdf_core::open_and_validate(&out).unwrap().page_count, 3);
        for (size, width, height) in [
            (BlankPageSize::A4, 595.28f32, 841.89f32),
            (BlankPageSize::Letter, 612.0, 792.0),
        ] {
            let out = run(
                &two,
                BlankPageOptions {
                    position: BlankPagePosition::End,
                    count: 1,
                    size,
                },
            );
            assert_eq!(pdf_core::open_and_validate(&out).unwrap().page_count, 3);
            let (w, h) = pdf_core::page_size_pt(&out, 3).unwrap();
            assert!(
                (w - width).abs() < 0.5 && (h - height).abs() < 0.5,
                "{size:?} blank is {w}x{h}, expected {width}x{height}"
            );
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn m26_alternate_mix_options_step_and_stop() {
        // A = one/two/three, B = four/five. Step 2 continue:
        // A1 A2 B1 B2 A3 (5 pages). Step 1 stop-when-exhausted:
        // A1 B1 A2 B2 (4 pages, A3 left out). A step larger than
        // either source takes each source whole in its first turn.
        let dir = unique_temp_dir("m26-mix");
        let a = dir.join("a.pdf");
        std::fs::copy(fixture("spike-b-base-3page.pdf"), &a).unwrap();
        let b = dir.join("b.pdf");
        std::fs::copy(fixture("spike-b-base-2page.pdf"), &b).unwrap();
        let run = |options: AlternateMixOptions| {
            let mut req = base_request("T-ORG-11", vec![a.clone(), b.clone()], &dir);
            req.alternate_mix = Some(options);
            match run_to_end(start_job(req)) {
                JobMsg::Done { outputs } => m26_page_texts(&outputs[0].path),
                other => panic!("mix job should succeed, got {:?}", other),
            }
        };
        assert_eq!(
            run(AlternateMixOptions {
                step: 2,
                stop_when_exhausted: false
            }),
            [
                "Spike B page one alpha",
                "Spike B page two bravo",
                "Spike B page four delta",
                "Spike B page five echo",
                "Spike B page three charlie"
            ]
        );
        assert_eq!(
            run(AlternateMixOptions {
                step: 1,
                stop_when_exhausted: true
            }),
            [
                "Spike B page one alpha",
                "Spike B page four delta",
                "Spike B page two bravo",
                "Spike B page five echo"
            ]
        );
        assert_eq!(
            run(AlternateMixOptions {
                step: 99,
                stop_when_exhausted: false
            }),
            [
                "Spike B page one alpha",
                "Spike B page two bravo",
                "Spike B page three charlie",
                "Spike B page four delta",
                "Spike B page five echo"
            ]
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn m26_organize_options_guards_refuse_bad_values() {
        // The runner itself refuses (not only the panel): a position
        // past the end of the document, page 0, a blank count of 0
        // or over the cap, a mix step of 0 or over the cap.
        let dir = unique_temp_dir("m26-guard");
        let a = dir.join("a.pdf");
        std::fs::copy(fixture("spike-b-base-3page.pdf"), &a).unwrap();
        let b = dir.join("b.pdf");
        std::fs::copy(fixture("spike-b-base-2page.pdf"), &b).unwrap();
        for options in [
            BlankPageOptions {
                position: BlankPagePosition::After(99),
                ..Default::default()
            },
            BlankPageOptions {
                position: BlankPagePosition::Before(0),
                ..Default::default()
            },
            BlankPageOptions {
                count: 0,
                ..Default::default()
            },
            BlankPageOptions {
                count: MAX_BLANK_PAGES + 1,
                ..Default::default()
            },
        ] {
            let mut req = base_request("T-ORG-07", vec![a.clone()], &dir);
            req.blank_page = Some(options);
            match run_to_end(start_job(req)) {
                JobMsg::Failed { .. } => {}
                other => panic!("{options:?} must fail, got {:?}", other),
            }
        }
        for options in [
            AlternateMixOptions {
                step: 0,
                stop_when_exhausted: false,
            },
            AlternateMixOptions {
                step: MAX_MIX_STEP + 1,
                stop_when_exhausted: false,
            },
        ] {
            let mut req = base_request("T-ORG-11", vec![a.clone(), b.clone()], &dir);
            req.alternate_mix = Some(options);
            match run_to_end(start_job(req)) {
                JobMsg::Failed { .. } => {}
                other => panic!("{options:?} must fail, got {:?}", other),
            }
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn target_size_variants_are_implemented_named_and_mapped() {
        // M23: all five variants are implemented, name their output
        // after their target, and map to the spec's fixed target size
        // (compress-optimize.md §0). M24 adds T-CMP-07 the same way,
        // with the 10 MB target fixed to resolve U-1.
        for (tool_id, suffix, target) in [
            ("T-CMP-02", "compressed-100kb", 100 * 1024),
            ("T-CMP-03", "compressed-200kb", 200 * 1024),
            ("T-CMP-04", "compressed-500kb", 500 * 1024),
            ("T-CMP-05", "compressed-1mb", 1024 * 1024),
            ("T-CMP-06", "compressed-2mb", 2 * 1024 * 1024),
            ("T-CMP-07", "compressed-10mb", 10 * 1024 * 1024),
        ] {
            assert!(is_implemented(tool_id), "{tool_id} must be implemented");
            assert_eq!(
                default_output_name(tool_id, Path::new("/tmp/in.pdf")),
                format!("in-{suffix}.pdf"),
                "{tool_id} output name"
            );
            assert_eq!(
                pdf_core::target_size_for_tool(tool_id),
                Some(target),
                "{tool_id} target"
            );
        }
        assert_eq!(pdf_core::target_size_for_tool("T-CMP-01"), None);
    }

    #[test]
    fn start_job_compress_to_100kb_reports_target() {
        // M23: T-CMP-02 on a small text PDF (already below the
        // target) delivers a copy whose note names the target and
        // reports it already met — never a silent quality run.
        let dir = unique_temp_dir("cmp-job-target");
        let input = dir.join("in.pdf");
        std::fs::copy(fixture("spike-b-base-3page.pdf"), &input).unwrap();
        let mut req = base_request("T-CMP-02", vec![input], &dir);
        req.compress_target = Some(100 * 1024);
        match run_to_end(start_job(req)) {
            JobMsg::Done { outputs } => {
                assert_eq!(outputs.len(), 1);
                assert_eq!(outputs[0].name, "in-compressed-100kb.pdf");
                assert_eq!(outputs[0].pages, Some(3));
                let note = outputs[0].note.as_ref().expect("size report");
                assert!(
                    note.contains("already at or below the target (102400 bytes)"),
                    "note: {note}"
                );
            }
            other => panic!("target compress job should succeed, got {:?}", other),
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn start_job_compress_variant_derives_target_from_tool_id() {
        // M23: a T-CMP-05 request carrying no explicit target still
        // runs the target ladder (target derived from the tool id),
        // so a UI/request slip can never silently quality-compress.
        let dir = unique_temp_dir("cmp-job-target-id");
        let input = dir.join("in.pdf");
        std::fs::copy(fixture("spike-b-base-3page.pdf"), &input).unwrap();
        let req = base_request("T-CMP-05", vec![input], &dir);
        assert_eq!(req.compress_target, None);
        match run_to_end(start_job(req)) {
            JobMsg::Done { outputs } => {
                assert_eq!(outputs.len(), 1);
                assert_eq!(outputs[0].name, "in-compressed-1mb.pdf");
                let note = outputs[0].note.as_ref().expect("size report");
                assert!(
                    note.contains("already at or below the target (1048576 bytes)"),
                    "note: {note}"
                );
            }
            other => panic!("target compress job should succeed, got {:?}", other),
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn start_job_compress_for_email_derives_target_from_tool_id() {
        // M24: a T-CMP-07 request carrying no explicit target still
        // runs the 10 MB target ladder (target derived from the tool
        // id), so a UI/request slip can never silently quality-compress
        // — and the tool never delivers an oversized file as if the
        // email target had been met.
        let dir = unique_temp_dir("cmp-job-email-id");
        let input = dir.join("in.pdf");
        std::fs::copy(fixture("spike-b-base-3page.pdf"), &input).unwrap();
        let req = base_request("T-CMP-07", vec![input], &dir);
        assert_eq!(req.compress_target, None);
        match run_to_end(start_job(req)) {
            JobMsg::Done { outputs } => {
                assert_eq!(outputs.len(), 1);
                assert_eq!(outputs[0].name, "in-compressed-10mb.pdf");
                let note = outputs[0].note.as_ref().expect("size report");
                assert!(
                    note.contains("already at or below the target (10485760 bytes)"),
                    "note: {note}"
                );
            }
            other => panic!("email compress job should succeed, got {:?}", other),
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn start_job_protect_unlock_round_trip() {
        // Protect through the job runner, then unlock the output
        // through the job runner: both notes state the protection
        // state, and the unlocked file opens plainly.
        let dir = unique_temp_dir("sec-job");
        let input = dir.join("report.pdf");
        std::fs::copy(fixture("spike-b-base-3page.pdf"), &input).unwrap();
        let mut protect_req = base_request("T-SEC-01", vec![input.clone()], &dir);
        protect_req.protect = Some(ProtectRequest {
            password: "job-test-password".to_string(),
            owner_password: None,
            strength: pdf_core::EncryptionStrength::Aes256,
            restrictions: pdf_core::ProtectRestrictions::default(),
            current_password: None,
        });
        let protected_path = match run_to_end(start_job(protect_req)) {
            JobMsg::Done { outputs } => {
                assert_eq!(outputs.len(), 1);
                assert_eq!(outputs[0].name, "in-protected.pdf");
                assert_eq!(outputs[0].pages, Some(3));
                let note = outputs[0].note.as_ref().expect("protect note");
                assert!(note.contains("password-protected"), "note: {note}");
                assert!(note.contains("AES-256"), "note: {note}");
                outputs[0].path.clone()
            }
            other => panic!("protect job should succeed, got {:?}", other),
        };
        assert!(pdf_core::is_protected(&protected_path).unwrap());
        let mut unlock_req = base_request("T-SEC-02", vec![protected_path], &dir);
        unlock_req.unlock_password = Some("job-test-password".to_string());
        match run_to_end(start_job(unlock_req)) {
            JobMsg::Done { outputs } => {
                assert_eq!(outputs.len(), 1);
                assert_eq!(outputs[0].name, "in-unlocked.pdf");
                assert_eq!(outputs[0].pages, Some(3));
                let note = outputs[0].note.as_ref().expect("unlock note");
                assert!(note.contains("no longer password-protected"), "note: {note}");
                assert!(!pdf_core::is_protected(&outputs[0].path).unwrap());
                assert_eq!(
                    pdf_core::open_and_validate(&outputs[0].path).unwrap().page_count,
                    3
                );
            }
            other => panic!("unlock job should succeed, got {:?}", other),
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn start_job_protect_without_password_and_unlock_wrong_password_fail() {
        let dir = unique_temp_dir("sec-job-fail");
        let input = dir.join("report.pdf");
        std::fs::copy(fixture("spike-b-base-3page.pdf"), &input).unwrap();
        // No password supplied: refused before any file is written.
        let req = base_request("T-SEC-01", vec![input.clone()], &dir);
        match run_to_end(start_job(req)) {
            JobMsg::Failed { message } => {
                assert!(message.contains("password"), "message: {message}");
                assert!(!dir.join("in-protected.pdf").exists());
            }
            other => panic!("protect without a password must fail, got {:?}", other),
        }
        // Protect it (engine-level), then unlock with a wrong
        // password through the runner: refused, no output.
        let protected = dir.join("protected.pdf");
        {
            let cancel = std::sync::atomic::AtomicBool::new(false);
            let mut progress = |_done: usize, _total: usize| {};
            pdf_core::protect_pdf(
                &input,
                "job-test-password",
                None,
                pdf_core::EncryptionStrength::Aes256,
                &pdf_core::ProtectRestrictions::default(),
                None,
                &protected,
                &mut progress,
                &cancel,
            )
            .expect("protect for the test");
        }
        let mut unlock_req = base_request("T-SEC-02", vec![protected], &dir);
        unlock_req.unlock_password = Some("wrong-password".to_string());
        match run_to_end(start_job(unlock_req)) {
            JobMsg::Failed { message } => {
                assert!(message.contains("wrong"), "message: {message}");
                assert!(!dir.join("in-unlocked.pdf").exists());
            }
            other => panic!("unlock with a wrong password must fail, got {:?}", other),
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn start_job_unlock_unprotected_fails() {
        let dir = unique_temp_dir("sec-job-plain");
        let input = dir.join("report.pdf");
        std::fs::copy(fixture("spike-b-base-3page.pdf"), &input).unwrap();
        let mut req = base_request("T-SEC-02", vec![input], &dir);
        req.unlock_password = Some("any-password".to_string());
        match run_to_end(start_job(req)) {
            JobMsg::Failed { message } => {
                assert!(message.contains("no password to remove"), "message: {message}");
                assert!(!dir.join("in-unlocked.pdf").exists());
            }
            other => panic!("unlock of an unprotected file must fail, got {:?}", other),
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Build a 1-page Letter scan PDF from the first page of the
    /// 3-page text fixture: render it at 300 dpi, draw the picture
    /// full-page into a 612x792 pt page. (Built here with lopdf so
    /// the page stays Letter — `images_to_pdf` would size the page
    /// in pixels and the OCR render would explode.)
    fn make_scan_pdf(dir: &Path) -> PathBuf {
        let text_pdf = fixture("spike-b-base-3page.pdf");
        let bitmap = pdf_core::render::render_page_rgba(&text_pdf, 0, 300.0).unwrap();
        let mut png_buf = Vec::new();
        image::codecs::png::PngEncoder::new(&mut png_buf)
            .write_image(
                &bitmap.rgba,
                bitmap.width,
                bitmap.height,
                image::ExtendedColorType::Rgba8,
            )
            .unwrap();
        let rgb = image::load_from_memory(&png_buf).unwrap().to_rgb8();
        let (width_px, height_px) = rgb.dimensions();
        let mut doc = lopdf::Document::with_version("1.7");
        let mut img_dict = lopdf::Dictionary::new();
        img_dict.set(b"Type", lopdf::Object::Name(b"XObject".to_vec()));
        img_dict.set(b"Subtype", lopdf::Object::Name(b"Image".to_vec()));
        img_dict.set(b"Width", lopdf::Object::Integer(width_px as i64));
        img_dict.set(b"Height", lopdf::Object::Integer(height_px as i64));
        img_dict.set(b"BitsPerComponent", lopdf::Object::Integer(8));
        img_dict.set(b"ColorSpace", lopdf::Object::Name(b"DeviceRGB".to_vec()));
        let mut img_stream = lopdf::Stream::new(img_dict, rgb.into_raw());
        let _ = img_stream.compress();
        let image_id = doc.add_object(img_stream);
        let content = b"q 612 0 0 792 0 0 cm /Im1 Do Q".to_vec();
        let mut content_stream = lopdf::Stream::new(lopdf::Dictionary::new(), content);
        let _ = content_stream.compress();
        let content_id = doc.add_object(content_stream);
        let page_id = doc.add_object(lopdf::Object::Dictionary({
            let mut d = lopdf::Dictionary::new();
            d.set(b"Type", lopdf::Object::Name(b"Page".to_vec()));
            d.set(
                b"MediaBox",
                lopdf::Object::Array(vec![
                    lopdf::Object::Integer(0),
                    lopdf::Object::Integer(0),
                    lopdf::Object::Integer(612),
                    lopdf::Object::Integer(792),
                ]),
            );
            d.set(
                b"Resources",
                lopdf::Object::Dictionary({
                    let mut r = lopdf::Dictionary::new();
                    r.set(
                        b"XObject",
                        lopdf::Object::Dictionary({
                            let mut x = lopdf::Dictionary::new();
                            x.set(b"Im1", lopdf::Object::Reference(image_id));
                            x
                        }),
                    );
                    r
                }),
            );
            d.set(b"Contents", lopdf::Object::Reference(content_id));
            d
        }));
        let pages_id = doc.add_object(lopdf::Object::Dictionary({
            let mut d = lopdf::Dictionary::new();
            d.set(b"Type", lopdf::Object::Name(b"Pages".to_vec()));
            d.set(
                b"Kids",
                lopdf::Object::Array(vec![lopdf::Object::Reference(page_id)]),
            );
            d.set(b"Count", lopdf::Object::Integer(1));
            d
        }));
        if let Ok(page) = doc.get_dictionary_mut(page_id) {
            page.set(b"Parent", lopdf::Object::Reference(pages_id));
        }
        let catalog_id = doc.add_object(lopdf::Object::Dictionary({
            let mut d = lopdf::Dictionary::new();
            d.set(b"Type", lopdf::Object::Name(b"Catalog".to_vec()));
            d.set(b"Pages", lopdf::Object::Reference(pages_id));
            d
        }));
        doc.trailer.set(b"Root", lopdf::Object::Reference(catalog_id));
        doc.max_id = doc.objects.keys().map(|(n, _)| *n).max().unwrap_or(0);
        let scan = dir.join("scan.pdf");
        doc.save(&scan).expect("save scan pdf");
        assert!(
            pdf_core::render::page_text(&scan, 0).unwrap().trim().is_empty(),
            "scan fixture must have no text layer"
        );
        scan
    }

    #[test]
    fn start_job_ocr_scan_gains_searchable_text() {
        // A 1-page scan through the job runner: the output is
        // named `-ocr.pdf`, the note states a hidden layer was
        // added, and the page's words are searchable.
        let dir = unique_temp_dir("ocr-job");
        let input = make_scan_pdf(&dir);
        let req = base_request("T-OCR-01", vec![input], &dir);
        match run_to_end(start_job(req)) {
            JobMsg::Done { outputs } => {
                assert_eq!(outputs.len(), 1);
                assert_eq!(outputs[0].name, "in-ocr.pdf");
                assert_eq!(outputs[0].pages, Some(1));
                let note = outputs[0].note.as_ref().expect("ocr note");
                assert!(note.contains("hidden text layer"), "note: {note}");
                let text = pdf_core::render::page_text(&outputs[0].path, 0)
                    .unwrap()
                    .to_lowercase();
                assert!(text.contains("alpha"), "missing 'alpha': {text:?}");
            }
            other => panic!("ocr job should succeed, got {:?}", other),
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn start_job_ocr_already_searchable_reports_noop() {
        let dir = unique_temp_dir("ocr-job-noop");
        let input = dir.join("in.pdf");
        std::fs::copy(fixture("spike-b-base-3page.pdf"), &input).unwrap();
        let req = base_request("T-OCR-01", vec![input], &dir);
        match run_to_end(start_job(req)) {
            JobMsg::Done { outputs } => {
                assert_eq!(outputs.len(), 1);
                let note = outputs[0].note.as_ref().expect("ocr note");
                assert!(
                    note.contains("No page needed recognition"),
                    "note: {note}"
                );
            }
            other => panic!("ocr of a text pdf should succeed, got {:?}", other),
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn start_job_ocr_unknown_language_fails() {
        let dir = unique_temp_dir("ocr-job-lang");
        let input = make_scan_pdf(&dir);
        let mut req = base_request("T-OCR-01", vec![input], &dir);
        let mut options = pdf_core::OcrOptions::default();
        options.languages = vec!["zzz".to_string()];
        req.ocr = Some(options);
        match run_to_end(start_job(req)) {
            JobMsg::Failed { message } => {
                assert!(message.contains("zzz"), "message: {message}");
                assert!(!dir.join("in-ocr.pdf").exists());
            }
            other => panic!("ocr with an unknown language must fail, got {:?}", other),
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    // M20 — the new runners, end to end through `start_job`.

    /// The Office engine tests share one lock: one of them points
    /// the env override at a bogus binary to prove the missing
    /// engine gate, and the others must not resolve the binary
    /// while it points nowhere. A poisoned lock still grants
    /// access — a failed test must not fail the rest.
    static OFFICE_ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    fn office_env_guard() -> std::sync::MutexGuard<'static, ()> {
        OFFICE_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[test]
    fn start_job_pdf_to_word_via_libreoffice() {
        let _guard = office_env_guard();
        let dir = unique_temp_dir("m20-word-job");
        let input = dir.join("in.pdf");
        std::fs::copy(fixture("spike-b-base-2page.pdf"), &input).unwrap();
        let req = base_request("T-CFP-07", vec![input], &dir);
        match run_to_end(start_job(req)) {
            JobMsg::Done { outputs } => {
                assert_eq!(outputs.len(), 1);
                assert_eq!(outputs[0].name, "in-word.docx");
                assert!(outputs[0].path.exists());
                let note = outputs[0].note.as_ref().expect("office note");
                assert!(note.contains("LibreOffice"), "note: {note}");
            }
            other => panic!("pdf to word should succeed, got {:?}", other),
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn start_job_pdf_to_excel_pure_rust() {
        let _guard = office_env_guard();
        let dir = unique_temp_dir("m20-excel-job");
        let input = dir.join("in.pdf");
        std::fs::copy(fixture("spike-b-base-2page.pdf"), &input).unwrap();
        let mut req = base_request("T-CFP-08", vec![input], &dir);
        req.excel_layout = Some(pdf_core::ExcelLayout::MultipleSheets);
        match run_to_end(start_job(req)) {
            JobMsg::Done { outputs } => {
                assert_eq!(outputs.len(), 1);
                assert_eq!(outputs[0].name, "in-excel.xlsx");
                assert!(outputs[0].path.exists());
                let raw = std::fs::read(&outputs[0].path).unwrap();
                let text = String::from_utf8_lossy(&raw);
                assert!(
                    text.contains("Spike B page four delta"),
                    "workbook must hold the extracted text"
                );
            }
            other => panic!("pdf to excel should succeed, got {:?}", other),
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn start_job_office_to_pdf_from_docx() {
        let _guard = office_env_guard();
        let dir = unique_temp_dir("m20-office2pdf-job");
        // Build a real .docx first with the engine itself.
        let txt = dir.join("note.txt");
        std::fs::write(&txt, "Hello from the M20 job test").unwrap();
        let binary = pdf_core::resolve_office_binary().expect("libreoffice on the test VM");
        let mut cmd = std::process::Command::new(&binary);
        cmd.args([
            &format!(
                "-env:UserInstallation=file://{}/profile",
                dir.display()
            ),
            "--headless",
            "--convert-to",
            "docx",
            "--outdir",
        ]);
        cmd.arg(&dir);
        cmd.arg(&txt);
        assert!(cmd.output().unwrap().status.success());
        let docx = dir.join("note.docx");
        assert!(docx.exists());
        let req = base_request("T-C2P-01", vec![docx], &dir);
        match run_to_end(start_job(req)) {
            JobMsg::Done { outputs } => {
                assert_eq!(outputs.len(), 1);
                // `base_request` names the output from "/tmp/in.pdf".
                assert_eq!(outputs[0].name, "in-pdf.pdf");
                assert_eq!(outputs[0].pages, Some(1));
                let note = outputs[0].note.as_ref().expect("office note");
                assert!(note.contains("LibreOffice"), "note: {note}");
            }
            other => panic!("word to pdf should succeed, got {:?}", other),
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn start_job_pdfa_2b() {
        let dir = unique_temp_dir("m20-pdfa-job");
        let input = dir.join("in.pdf");
        std::fs::copy(fixture("spike-b-base-2page.pdf"), &input).unwrap();
        let req = base_request("T-CMP-08", vec![input], &dir);
        match run_to_end(start_job(req)) {
            JobMsg::Done { outputs } => {
                assert_eq!(outputs.len(), 1);
                assert_eq!(outputs[0].name, "in-pdfa.pdf");
                assert!(outputs[0].path.exists());
                let note = outputs[0].note.as_ref().expect("pdfa note");
                assert!(note.contains("PDF/A-2b"), "note: {note}");
            }
            other => panic!("pdf to pdfa should succeed, got {:?}", other),
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn start_job_html_to_pdf_from_file() {
        let _guard = office_env_guard();
        let dir = unique_temp_dir("m20-html-job");
        let input = dir.join("page.html");
        std::fs::write(
            &input,
            "<html><body><h1>M20 HTML test</h1><p>Hello, PDF.</p></body></html>",
        )
        .unwrap();
        let req = base_request("T-C2P-34", vec![input], &dir);
        match run_to_end(start_job(req)) {
            JobMsg::Done { outputs } => {
                assert_eq!(outputs.len(), 1);
                // `base_request` names the output from "/tmp/in.pdf".
                assert_eq!(outputs[0].name, "in-html.pdf");
                assert!(outputs[0].path.exists());
                let txt = dir.join("out.txt");
                let mut sink = |_: usize, _: usize| {};
                let cancel = std::sync::atomic::AtomicBool::new(false);
                pdf_core::pdf_to_text(
                    &outputs[0].path,
                    &pdf_core::PageSelection::All,
                    &txt,
                    &mut sink,
                    &cancel,
                )
                .unwrap();
                let text = std::fs::read_to_string(&txt).unwrap();
                assert!(
                    text.contains("M20 HTML test"),
                    "output must hold the page text"
                );
            }
            other => panic!("html to pdf should succeed, got {:?}", other),
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn start_job_pdf_to_word_guard_two_inputs() {
        let dir = unique_temp_dir("m20-word-guard");
        let input = dir.join("in.pdf");
        std::fs::copy(fixture("spike-b-base-2page.pdf"), &input).unwrap();
        let second = dir.join("in2.pdf");
        std::fs::copy(fixture("spike-b-base-2page.pdf"), &second).unwrap();
        let req = base_request("T-CFP-07", vec![input, second], &dir);
        match run_to_end(start_job(req)) {
            JobMsg::Failed { message } => {
                assert_eq!(message, "PDF to Word needs exactly one input file.");
                assert!(!dir.join("in-word.docx").exists());
            }
            other => panic!("two inputs must fail, got {:?}", other),
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn start_job_office_tool_without_engine_refuses() {
        let _guard = office_env_guard();
        // Point the env override at a binary that does not exist:
        // `resolve_office_binary` then reports no engine at all.
        unsafe {
            std::env::set_var(
                pdf_core::OFFICE_ENV_OVERRIDE,
                "/nonexistent/soffice-for-m20-test",
            );
        }
        let dir = unique_temp_dir("m20-no-engine");
        let input = dir.join("in.pdf");
        std::fs::copy(fixture("spike-b-base-2page.pdf"), &input).unwrap();
        let req = base_request("T-CFP-07", vec![input], &dir);
        let outcome = run_to_end(start_job(req));
        unsafe {
            std::env::remove_var(pdf_core::OFFICE_ENV_OVERRIDE);
        }
        match outcome {
            JobMsg::Failed { message } => {
                assert!(
                    message.contains("Install LibreOffice first"),
                    "message: {message}"
                );
                assert!(!dir.join("in-word.docx").exists());
            }
            other => panic!("missing engine must fail, got {:?}", other),
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn default_output_name_m20_suffixes() {
        let cases = [
            ("T-CFP-07", "word", "docx"),
            ("T-CFP-08", "excel", "xlsx"),
            ("T-CFP-16", "powerpoint", "pptx"),
            ("T-C2P-01", "pdf", "pdf"),
            ("T-C2P-02", "pdf", "pdf"),
            ("T-C2P-03", "pdf", "pdf"),
            ("T-CMP-08", "pdfa", "pdf"),
            ("T-C2P-34", "html", "pdf"),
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
}
