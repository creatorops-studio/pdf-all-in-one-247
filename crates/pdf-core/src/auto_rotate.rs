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

//! One-click Auto-Rotate (T-ORG-09 rules 5–13; architecture-spec.md
//! §2.7; docs/spike-a-osd.md).
//!
//! Per page, in order, the first method that yields an answer wins:
//!
//! 1. **Text-angle vote** (rule 5a): PDFium reports every character's
//!    baseline angle (`FPDFText_GetCharAngle`, via
//!    `render::page_text_char_angles`). The angle is the character's
//!    displayed rotation in degrees clockwise when the page's stored
//!    `/Rotate` is 0 — it does NOT include the stored `/Rotate`
//!    (verified by probe, 2026-12-04: upright text with stored
//!    `/Rotate` 90 still reports angle 0). Each usable character weighs
//!    1 (its text length); whitespace and control characters are
//!    skipped — PDFium reports angle 0 for spaces regardless of the
//!    text's real direction, so counting them would bias the vote
//!    toward 0. Angles snap to the nearest cardinal (0/90/180/270);
//!    the angle with the greatest total weight wins. Its displayed
//!    rotation O converts to the spec's θ (baseline angle measured
//!    counter-clockwise in PDF user space, y-up — spike A §6 issue 1)
//!    as θ = (360 − O) mod 360, and the final `/Rotate` EQUALS θ
//!    (rule 6). The (360−θ) mapping is wrong for 90°/270° and is never
//!    used. A tie between two angles yields no answer: the page is left
//!    unchanged with method `Unchanged` (U-03 is still open; no
//!    tie-break rule is invented here).
//! 2. **Tesseract OSD** (rule 5b), only for pages with no usable text:
//!    the page is rendered grayscale at ~150 dpi, and the OCR adapter
//!    runs orientation detection on it. OSD measures the DISPLAYED
//!    orientation O (clockwise from upright, render includes the stored
//!    `/Rotate`), so the change is delta = (360 − O) mod 360 and the
//!    final stored value is (stored + delta) mod 360 (rule 8). The
//!    rotation is applied only when the OSD confidence is >= 2.0
//!    (spike A §2, tesseract 5.3.4); below that, or when OSD refuses to
//!    answer ("Too few characters"), the page is left unchanged.
//! 3. **No answer** (rule 5d): the page is left unchanged.
//!
//! One bad page never aborts the job (rule 11): it is reported
//! `Failed`, left unchanged, and processing continues. The dimension
//! heuristic (rule 5c) is never used to rotate on its own and is not
//! implemented.
//!
//! Rotation is applied losslessly by setting the page `/Rotate` entry;
//! page content is never re-encoded (rule 13).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

use lopdf::ObjectId;

use crate::document::{
    load_validated_document, open_and_validate, page_stored_rotation, set_page_rotation,
};
use crate::error::Error;
use crate::process::no_window;
use crate::render::{page_text_char_angles, render_page_rgba};

/// Minimum Tesseract OSD confidence that rotates a page.
///
/// Spike A §2 proposed 2.0 (lowest observed *correct* confidence
/// 2.20 on a one-sentence page; 2.0 sits just below it). M11c
/// re-tuned on a real corpus (2026-12-05, tesseract 5.3.4 +
/// osd.traineddata 1:4.1.0-2): 38 OSD measurements — the boss's real
/// 6-page scan at all four displayed orientations (24), the same
/// file already rotated upright (6), and the synthetic scan
/// fixtures (8). 35 correct, 1 wrong, 2 refusals. Lowest correct
/// 2.09 (already-upright table pages), highest wrong 0.93 — the
/// threshold 2.0 sits inside the measured gap (0.93, 2.09], accepts
/// every correct answer and rejects the one wrong answer, so it is
/// KEPT. U16 is CLOSED by this re-tune (see CHANGELOG M11c).
///
/// The scale is tesseract-internal — it is NOT a percentage and must
/// always be recorded with the tesseract + tessdata versions.
pub const OSD_CONFIDENCE_THRESHOLD: f32 = 2.0;

/// Render resolution for OSD, in dpi (spec §2.7: ~150 dpi grayscale).
pub const OSD_RENDER_DPI: f32 = 150.0;

/// Which detection method decided a page's rotation (T-ORG-09 rule 12).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectionMethod {
    /// The text-angle vote answered.
    TextVote,
    /// Tesseract OSD answered (scanned / textless page).
    Osd,
    /// No method yielded an answer, or the answer was below the
    /// confidence threshold: the page was left unchanged.
    Unchanged,
    /// Detection or application failed for this page: the page was
    /// left unchanged and processing continued with the next page
    /// (rule 11).
    Failed,
}

/// Per-page result of an Auto-Rotate run (T-ORG-09 rule 12).
#[derive(Debug, Clone, PartialEq)]
pub struct PageRotationResult {
    /// 1-based page number.
    pub page: u32,
    /// Final `/Rotate` value of the page (0, 90, 180, or 270; the
    /// stored value unchanged for `Unchanged`/`Failed` pages).
    pub rotation: u16,
    /// Detection confidence for the page: `Some(tesseract OSD
    /// confidence)` for `Osd` pages, `None` for `TextVote`,
    /// `Unchanged`, and `Failed` pages (U-20 is still open — a text
    /// vote has no natural confidence, so none is invented).
    pub confidence: Option<f32>,
    /// Which detection method produced the answer.
    pub method: DetectionMethod,
}

/// Orientation detection over a rendered page image (T-ORG-09 rule 5b).
///
/// The adapter boundary keeps the OCR engine replaceable: a native
/// binding (U9 — tesseract-rs vs kreuzberg-tesseract, still open) can
/// replace the CLI behind this trait without changing `auto_rotate`.
///
/// M16: the trait is `Sync` — phase 1 detects pages on up to 4
/// worker threads at once (the OSD spawn is ~1.1 s per page, see
/// CHANGELOG M16), so one adapter instance is shared between them.
pub trait OcrAdapter: Sync {
    /// Detect the displayed orientation of the page in `image_png`
    /// (a grayscale PNG render of the page).
    ///
    /// - `Ok(Some((orientation_degrees, confidence)))`: the detector
    ///   answered; orientation is clockwise degrees from upright.
    /// - `Ok(None)`: the detector refused to answer (too little text,
    ///   blank page) — a normal "no answer", not a failure.
    /// - `Err(reason)`: the detector itself is unavailable or failed
    ///   to run (e.g. the binary is missing).
    fn detect_orientation(&self, image_png: &Path) -> std::result::Result<Option<(u16, f32)>, String>;
}

/// Tesseract command-line OSD adapter:
/// `tesseract <image> stdout --psm 0`, parsing the
/// "Orientation in degrees: N" and "Orientation confidence: X" lines.
///
/// A nonzero tesseract exit with no orientation output (observed as
/// "Too few characters. Skipping this page") is `Ok(None)` — a refusal,
/// never a job failure (spike A §6 issue 5).
#[derive(Debug, Clone)]
pub struct TesseractCli {
    /// Path to the tesseract binary (`"tesseract"` = PATH lookup).
    pub binary: PathBuf,
}

impl TesseractCli {
    /// Use the `tesseract` binary found on `PATH`.
    pub fn new() -> Self {
        TesseractCli {
            binary: PathBuf::from("tesseract"),
        }
    }

    /// Use the tesseract binary at `binary`.
    pub fn with_binary(binary: impl Into<PathBuf>) -> Self {
        TesseractCli {
            binary: binary.into(),
        }
    }
}

impl Default for TesseractCli {
    fn default() -> Self {
        Self::new()
    }
}

/// The one user-facing message for a missing Tesseract engine (M11c
/// A3). The UI block, the options-panel warning, and the job failure
/// all use these exact words, so the user sees the same reason
/// whichever layer stops the run.
pub const TESSERACT_MISSING_MESSAGE: &str = "Tesseract is missing, so Auto-Rotate cannot detect page orientation. The app bundles Tesseract — reinstall the app to restore it, or install Tesseract and add it to your PATH.";

/// Platform file name of the tesseract binary.
fn tesseract_binary_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "tesseract.exe"
    } else {
        "tesseract"
    }
}

/// Resolve the tesseract binary Auto-Rotate runs for OSD (M11c A2):
/// `TESSERACT_BIN` wins when set (tests, power users — mirrors the
/// `PDFIUM_LIB` override in `render.rs`); then the binary bundled
/// next to the current exe (the Windows installer stages
/// `tesseract.exe` beside the app exe, like `pdfium.dll`); then
/// plain `"tesseract"` on PATH.
pub fn resolve_tesseract_binary() -> PathBuf {
    if let Ok(env_path) = std::env::var("TESSERACT_BIN") {
        if !env_path.is_empty() {
            return PathBuf::from(env_path);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let bundled = dir.join(tesseract_binary_name());
            if bundled.exists() {
                return bundled;
            }
        }
    }
    PathBuf::from(tesseract_binary_name())
}

/// Whether the tesseract binary at `binary` starts (`--version`
/// exits 0). A missing or unstartable binary is the M11c A3
/// preflight failure: the job must fail before any page is
/// processed, never silently write an unchanged file.
pub fn tesseract_runs(binary: &Path) -> bool {
    // M15: no console window for the child (see `process::no_window`).
    let mut cmd = Command::new(binary);
    no_window(&mut cmd);
    cmd.arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Auto-Rotate preflight (M11c A3): `None` when the engine runs,
/// else [`TESSERACT_MISSING_MESSAGE`]. Callers check this before
/// starting the run; a failure means the job must not start at all.
pub fn auto_rotate_preflight() -> Option<String> {
    let binary = resolve_tesseract_binary();
    if tesseract_runs(&binary) {
        None
    } else {
        Some(TESSERACT_MISSING_MESSAGE.to_string())
    }
}

impl OcrAdapter for TesseractCli {
    fn detect_orientation(&self, image_png: &Path) -> std::result::Result<Option<(u16, f32)>, String> {
        // M15: no console window for the child (see `process::no_window`).
        let mut cmd = Command::new(&self.binary);
        no_window(&mut cmd);
        let output = cmd
            .arg(image_png)
            .arg("stdout")
            .arg("--psm")
            .arg("0")
            .output()
            .map_err(|e| {
                format!(
                    "could not run tesseract ({}): {e}",
                    self.binary.display()
                )
            })?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut orientation: Option<u16> = None;
        let mut confidence: Option<f32> = None;
        for line in stdout.lines() {
            if let Some(value) = line.strip_prefix("Orientation in degrees:") {
                orientation = value.trim().parse::<u16>().ok();
            }
            if let Some(value) = line.strip_prefix("Orientation confidence:") {
                confidence = value.trim().parse::<f32>().ok();
            }
        }
        match (orientation, confidence) {
            (Some(o), Some(c)) => Ok(Some((o, c))),
            // No orientation line: OSD refused (or its output could
            // not be parsed) — no answer, not a failure.
            _ => Ok(None),
        }
    }
}

/// Auto-rotate every page of one PDF (T-ORG-09 Auto-Rotate mode, M8).
///
/// Returns one [`PageRotationResult`] per page, in page order. The
/// output file is written only after all pages are processed; a
/// cancelled run writes nothing. A page whose detection fails is
/// reported `Failed` and left unchanged — it never aborts the job
/// (rule 11).
///
/// Uses the resolved [`TesseractCli`] for OSD (M11c A2: the binary
/// bundled next to the exe wins over PATH); see
/// [`auto_rotate_with_ocr`] to inject a different OCR adapter. This
/// function itself never fails fast on a missing engine — a page
/// whose detection fails is reported `Failed` and left unchanged
/// (rule 11). The app layer runs [`auto_rotate_preflight`] first and
/// refuses the run outright when the engine is missing (M11c A3).
pub fn auto_rotate(
    input: &Path,
    output: &Path,
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> std::result::Result<Vec<PageRotationResult>, Error> {
    auto_rotate_with_ocr(
        input,
        output,
        &TesseractCli::with_binary(resolve_tesseract_binary()),
        progress,
        cancel,
    )
}

/// Auto-rotate with an injected OCR adapter (same contract as
/// [`auto_rotate`]; the adapter is used for pages with no usable text).
///
/// M15 (boss point 3): two phases, not one page at a time.
/// Phase 1 scans every page and fixes each page's rotation up front
/// ([`detect_rotations_with_ocr`] — text vote, then Tesseract OSD for
/// textless pages). Phase 2 applies ALL detected rotations in a single
/// pass and writes the output once ([`apply_rotations`]). The old
/// code detected a page and mutated the document inside the same
/// per-page loop, so a long scan looked — and behaved — like
/// rotating one page at a time; the result rows are identical, only
/// the flow changed. Progress still reports after each scanned page,
/// exactly as before, so existing progress assertions hold.
pub fn auto_rotate_with_ocr(
    input: &Path,
    output: &Path,
    ocr: &dyn OcrAdapter,
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> std::result::Result<Vec<PageRotationResult>, Error> {
    let results = detect_rotations_with_ocr(input, ocr, progress, cancel)?;
    apply_rotations(input, output, &results, cancel)?;
    Ok(results)
}

/// Phase 1 of Auto-Rotate (M15): scan every page of `input` and
/// decide its final rotation, WITHOUT writing any output file. The
/// returned rows are the preset angles: the caller (or
/// [`apply_rotations`]) applies them all at once afterwards.
/// `progress` reports after each scanned page, `(done, total)`.
/// A cancelled scan writes nothing and returns `Error::Cancelled`.
pub fn detect_rotations(
    input: &Path,
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> std::result::Result<Vec<PageRotationResult>, Error> {
    detect_rotations_with_ocr(
        input,
        &TesseractCli::with_binary(resolve_tesseract_binary()),
        progress,
        cancel,
    )
}

/// Phase 1 with an injected OCR adapter (same contract as
/// [`detect_rotations`]; the adapter is used for pages with no usable
/// text).
pub fn detect_rotations_with_ocr(
    input: &Path,
    ocr: &dyn OcrAdapter,
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> std::result::Result<Vec<PageRotationResult>, Error> {
    let info = open_and_validate(input)?;
    let page_count = info.page_count as u32;
    let total = page_count as usize;
    let doc = load_validated_document(input)?;
    let page_ids: Vec<(u32, ObjectId)> = doc.get_pages().into_iter().collect();
    // Stored rotations are read up front, so the lopdf document can
    // be dropped before the (possibly long) scan.
    let stored: Vec<(u32, i64)> = page_ids
        .iter()
        .map(|(n, id)| (*n, page_stored_rotation(&doc, *id)))
        .collect();
    drop(doc);

    // M16 (boss 8/12 20:09 — "xoay vẫn chậm lắm"): phase 1 used to
    // detect pages one by one. Profiling on this VM (bench_m16,
    // 8/12) showed the per-page work is NOT the lopdf load or the
    // 150 dpi render (44 ms) — it is the Tesseract OSD spawn,
    // ~1.05 s per page, ~93% of a scanned page's detect time, and
    // the text-vote path is 7 ms for 4 pages once PDFium is warm
    // (the 1.4 s cold cost is the one-time PDFium bind, paid once
    // per process, usually by the first thumbnail render). Lower
    // OSD DPI is NOT an option: at 100 dpi the confidence collapses
    // to 0.20 (below the 2.0 threshold, so the page would silently
    // stay unrotated) and at 75/50 dpi the answer itself is wrong
    // (270°/0° instead of 90°) — measured, not guessed. So the
    // fix is concurrency: up to 4 worker threads detect pages in
    // parallel (each OSD spawn is its own process; the PDFium
    // renders serialize on the gateway lock, 44 ms each). A
    // 6-page scan went from ~6.7 s to ~2.5 s on this VM (4 cores).
    //
    // Progress keeps the exact sequential contract the tests and
    // the UI rely on — `(1, total), (2, total), …` in page order —
    // even though the work finishes out of order: the main thread
    // collects completions and only reports a page once every
    // earlier page has reported too. A cancelled scan reports a
    // prefix and returns `Error::Cancelled`, as before.
    let workers = total.min(4).max(1);
    let next = AtomicUsize::new(0);
    let slots: Vec<std::sync::Mutex<Option<PageRotationResult>>> =
        (0..total).map(|_| std::sync::Mutex::new(None)).collect();
    let (done_tx, done_rx) = std::sync::mpsc::channel::<usize>();
    // Shared references for the worker closures: `move` would take
    // the values themselves on the first spawn, so the references
    // (which are `Copy`) are what each worker owns.
    let next = &next;
    let slots = &slots;
    let stored = &stored;
    std::thread::scope(|s| {
        for _ in 0..workers {
            let tx = done_tx.clone();
            s.spawn(move || {
                loop {
                    if cancel.load(Ordering::SeqCst) {
                        break;
                    }
                    let idx = next.fetch_add(1, Ordering::SeqCst);
                    if idx >= total {
                        break;
                    }
                    let (number, stored) = stored[idx];
                    let row = detect_page_rotation(input, number, stored, ocr);
                    *slots[idx].lock().expect("detect result slot") = Some(row);
                    let _ = tx.send(number as usize);
                }
            });
        }
        drop(done_tx);
        let mut done = vec![false; total];
        let mut next_report = 0usize;
        let mut received = 0usize;
        while received < total {
            // `recv_timeout` (not blocking `recv`): when the scan
            // is cancelled the workers stop starting pages, so some
            // pages never complete — the loop must still notice the
            // cancellation and return instead of waiting forever.
            match done_rx.recv_timeout(std::time::Duration::from_millis(50)) {
                Ok(n) => {
                    received += 1;
                    done[n - 1] = true;
                    while next_report < total && done[next_report] {
                        next_report += 1;
                        progress(next_report, total);
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    if cancel.load(Ordering::SeqCst) {
                        break;
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
    });
    if cancel.load(Ordering::SeqCst) {
        return Err(Error::Cancelled);
    }
    let mut results: Vec<PageRotationResult> = Vec::with_capacity(total);
    for slot in slots.iter() {
        match slot.lock().expect("detect result slot").take() {
            Some(row) => results.push(row),
            // A page was never started (cancelled mid-run).
            None => return Err(Error::Cancelled),
        }
    }
    Ok(results)
}

/// Phase 2 of Auto-Rotate (M15): apply the preset `rotations`
/// (one row per page, in page order, as returned by
/// [`detect_rotations`]) to `input` and write `output` with a single
/// `save`. Pages whose row is `Unchanged`/`Failed` keep their stored
/// `/Rotate`; a stored value that is not a multiple of 90° is left
/// alone, as in detection. A cancelled apply writes nothing.
pub fn apply_rotations(
    input: &Path,
    output: &Path,
    rotations: &[PageRotationResult],
    cancel: &AtomicBool,
) -> std::result::Result<(), Error> {
    let info = open_and_validate(input)?;
    if rotations.len() != info.page_count {
        return Err(Error::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!(
                "rotation preset has {} rows for a {}-page document",
                rotations.len(),
                info.page_count
            ),
        )));
    }
    let mut doc = load_validated_document(input)?;
    let page_ids: Vec<(u32, ObjectId)> = doc.get_pages().into_iter().collect();
    for ((number, page_id), row) in page_ids.iter().zip(rotations.iter()) {
        if cancel.load(Ordering::SeqCst) {
            return Err(Error::Cancelled);
        }
        debug_assert_eq!(*number, row.page, "preset rows are in page order");
        let stored_norm = page_stored_rotation(&doc, *page_id).rem_euclid(360) as u16;
        if stored_norm % 90 != 0 {
            continue;
        }
        if row.rotation != stored_norm {
            set_page_rotation(&mut doc, *page_id, row.rotation as i64)?;
        }
    }
    doc.save(output).map_err(Error::Io)?;
    Ok(())
}

/// Outcome of the text-angle vote for one page.
enum TextVote {
    /// The dominant displayed text angle (0/90/180/270, clockwise).
    Answer(u16),
    /// No usable text on the page — fall through to OSD.
    NoText,
    /// Two or more angles tie for the greatest weight — leave the page
    /// unchanged (U-03: no tie-break rule is invented).
    Tie,
}

/// Detect the rotation for one page (M15 phase 1): pure detection,
/// the document is NOT touched here. The returned row already holds
/// the final `/Rotate` the page should have; [`apply_rotations`]
/// writes it. The page is left unchanged for `Unchanged` and
/// `Failed` outcomes.
fn detect_page_rotation(
    input: &Path,
    number: u32,
    stored: i64,
    ocr: &dyn OcrAdapter,
) -> PageRotationResult {
    let stored_norm = stored.rem_euclid(360) as u16;
    let unchanged = || PageRotationResult {
        page: number,
        rotation: stored_norm,
        confidence: None,
        method: DetectionMethod::Unchanged,
    };
    let failed = || PageRotationResult {
        page: number,
        rotation: stored_norm,
        confidence: None,
        method: DetectionMethod::Failed,
    };
    // A stored /Rotate that is not a multiple of 90 is unsupported:
    // report the page and leave it unchanged (T-ORG-09 edge cases;
    // U-04). (No per-page reason field exists on PageRotationResult —
    // the `Failed` method is the record; see the M8 report.)
    if stored_norm % 90 != 0 {
        return failed();
    }

    // 1. Text-angle vote.
    match page_text_char_angles(input, number - 1) {
        Ok(chars) => match text_vote(&chars) {
            TextVote::Answer(displayed) => {
                // θ = (360 − O) mod 360; final /Rotate EQUALS θ (rule 6).
                let theta = (360 - displayed) % 360;
                return PageRotationResult {
                    page: number,
                    rotation: theta,
                    confidence: None,
                    method: DetectionMethod::TextVote,
                };
            }
            TextVote::Tie => return unchanged(),
            TextVote::NoText => {} // Fall through to OSD.
        },
        Err(_) => {} // Text extraction failed: try OSD (render may still work).
    }

    // 2. Tesseract OSD (textless / scanned pages only).
    let png = match render_page_gray_png(input, number - 1) {
        Ok(path) => path,
        Err(_) => return failed(),
    };
    let outcome = ocr.detect_orientation(&png);
    let _ = std::fs::remove_file(&png);
    match outcome {
        Err(_) => failed(), // Detector unavailable (e.g. binary missing).
        Ok(None) => unchanged(), // OSD refused to answer.
        Ok(Some((orientation, confidence))) => {
            if confidence < OSD_CONFIDENCE_THRESHOLD {
                unchanged()
            } else {
                // OSD measures the DISPLAYED orientation O, so
                // delta = (360 − O) mod 360 and the final stored value
                // is (stored + delta) mod 360 (rule 8).
                let delta = (360 - orientation) % 360;
                PageRotationResult {
                    page: number,
                    rotation: (stored_norm + delta) % 360,
                    confidence: Some(confidence),
                    method: DetectionMethod::Osd,
                }
            }
        }
    }
}

/// The text-angle vote (rule 5a): each usable character weighs 1 (its
/// text length); angles snap to the nearest cardinal; the angle with
/// the greatest total weight wins.
fn text_vote(chars: &[(char, f32)]) -> TextVote {
    let mut weights = [0f32; 4];
    let mut usable = 0usize;
    for (c, angle) in chars {
        // Whitespace/control characters carry no baseline direction
        // (PDFium reports angle 0 for spaces whatever the text's real
        // direction) — counting them would bias the vote toward 0.
        if c.is_whitespace() || c.is_control() {
            continue;
        }
        let snapped = snap_to_cardinal(*angle);
        weights[(snapped / 90) as usize] += 1.0;
        usable += 1;
    }
    if usable == 0 {
        return TextVote::NoText;
    }
    let max = weights
        .iter()
        .cloned()
        .fold(f32::NEG_INFINITY, f32::max);
    let winners: Vec<usize> = weights
        .iter()
        .enumerate()
        .filter(|(_, w)| **w == max)
        .map(|(index, _)| index)
        .collect();
    if winners.len() != 1 {
        return TextVote::Tie;
    }
    TextVote::Answer((winners[0] as u16) * 90)
}

/// Snap an angle in degrees to the nearest cardinal (0/90/180/270).
fn snap_to_cardinal(angle: f32) -> u16 {
    let norm = angle.rem_euclid(360.0);
    (((norm + 45.0) / 90.0).floor() as u16 % 4) * 90
}

/// Render one page grayscale at [`OSD_RENDER_DPI`] to a PNG in the
/// temp dir, for OSD. The caller deletes the file.
fn render_page_gray_png(input: &Path, page_index: u32) -> std::result::Result<PathBuf, String> {
    let bitmap = render_page_rgba(input, page_index, OSD_RENDER_DPI)
        .map_err(|e| format!("render failed: {e:?}"))?;
    let rgba = image::RgbaImage::from_raw(bitmap.width, bitmap.height, bitmap.rgba)
        .ok_or_else(|| "rendered bitmap has the wrong byte length".to_string())?;
    let gray = image::DynamicImage::ImageRgba8(rgba).to_luma8();
    let path = temp_png_path();
    gray.save(&path)
        .map_err(|e| format!("could not write OSD image {}: {e}", path.display()))?;
    Ok(path)
}

static OSD_TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// A fresh temp path for one OSD render (pid + a process-wide counter,
/// so parallel runs never share a name).
fn temp_png_path() -> PathBuf {
    let n = OSD_TMP_COUNTER.fetch_add(1, Ordering::SeqCst);
    std::env::temp_dir().join(format!("pdf247-osd-{}-{n}.png", std::process::id()))
}
