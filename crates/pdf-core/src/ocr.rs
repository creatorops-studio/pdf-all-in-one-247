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

//! OCR PDF (T-OCR-01, M9f) — add a hidden text layer to scanned pages.
//!
//! Spec: `ocr-ai.md` §T-OCR-01; test vectors in `test-vectors.md` §8.
//!
//! Pipeline per page, in document order:
//!
//! 1. A page that already has a real text layer is left exactly as it
//!    is (rule 3) — no recognition runs on it.
//! 2. Other pages are rendered with PDFium (300 dpi by default) and
//!    recognized with the `tesseract` command-line tool (TSV output,
//!    one row per word with pixel boxes).
//! 3. The recognized words are added as a hidden text layer: a new
//!    content stream appended to the page, drawing the words with
//!    rendering mode 3 (invisible text, `3 Tr`), positioned where the
//!    words appear on the page. The page's original content — its
//!    images included — is never re-encoded or re-rendered: the new
//!    stream is appended to `/Contents`, the image XObjects are
//!    untouched, so the page displays pixel-identical to the input.
//! 4. A page that yields no recognizable words is copied unchanged
//!    (rule 4); a page that fails (cannot be rendered, tesseract
//!    fails on it) is copied unchanged and recorded against that
//!    page, and the run continues (rule 6).
//!
//! The document is loaded once with lopdf, modified in memory, and
//! saved once at the end — so a cancelled or failed run writes
//! nothing, and an encrypted or damaged input fails before any
//! recognition (edge case E-06).
//!
//! Team decisions recorded in CHANGELOG.md (M9f):
//! - Default language is `eng` (ocr-ai.md U-01 leaves the default
//!   UNDETERMINED); the user picks languages from the installed
//!   tessdata when the M9 options panel ships. A picked language
//!   whose data is not installed fails the run before recognition
//!   (E-05), naming the language.
//! - No straightening/rotation before recognition (U-03): pages are
//!   recognized as they are. (OSD is verified by spike A and used
//!   by Auto-Rotate; this tool does not rotate pages.)
//! - Page scope is all pages by default (U-02); a `PageSelection`
//!   may restrict the run when the panel supplies one.
//! - Bookmarks, annotations, form fields and document properties
//!   are preserved (U-04): the load-modify-save approach keeps the
//!   whole document structure, touching only the pages that gain a
//!   layer.
//! - The engine uses the system `tesseract` CLI and the tessdata
//!   already installed on the machine — there is no download step in
//!   this milestone, so a run with installed data works offline
//!   (V-03). The lazy-download UI (T-OTH-02) is a later milestone.
//! - Words outside WinAnsi are skipped (the hidden layer uses the
//!   standard Helvetica font with WinAnsiEncoding, so it needs no
//!   embedded font). Latin-1 and common punctuation map to their
//!   WinAnsi bytes; anything else is dropped, never garbled.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};

use image::codecs::png::PngEncoder;
use image::ImageEncoder;
use lopdf::{Dictionary, Document, Object, Stream};

use crate::document::load_validated_document;
use crate::error::{Error, PdfCoreError};
use crate::export::map_render_error;
use crate::pages::PageSelection;
use crate::process::no_window;
use crate::render::{page_text, render_page_rgba};

/// Default recognition resolution: 300 dpi, the standard OCR
/// resolution (clean printed scans read reliably at it).
pub const DEFAULT_OCR_DPI: f32 = 300.0;

/// Lowest/highest resolution the engine accepts (same bounds as
/// PDF-to-Images, convert-from-pdf.md team decision in M9c).
pub const MIN_OCR_DPI: f32 = 36.0;
pub const MAX_OCR_DPI: f32 = 600.0;

/// What OCR PDF should do (T-OCR-01).
#[derive(Debug, Clone)]
pub struct OcrOptions {
    /// Document languages, as tesseract language codes
    /// (e.g. `["eng"]`, `["eng", "deu"]`). Empty means the default
    /// (`["eng"]`).
    pub languages: Vec<String>,
    /// Render resolution in dpi. Default [`DEFAULT_OCR_DPI`].
    pub dpi: f32,
    /// Pages to process. `None` means all pages (spec default).
    pub selection: Option<PageSelection>,
    /// Tesseract binary to run (`"tesseract"` = PATH lookup).
    /// Tests inject a bogus path here to exercise the
    /// engine-unavailable error.
    pub tesseract_binary: PathBuf,
}

impl Default for OcrOptions {
    fn default() -> Self {
        OcrOptions {
            languages: vec!["eng".to_string()],
            dpi: DEFAULT_OCR_DPI,
            selection: None,
            tesseract_binary: PathBuf::from("tesseract"),
        }
    }
}

/// The result of an OCR run. Page numbers are 1-based.
#[derive(Debug, Clone, Default)]
pub struct OcrOutcome {
    /// Pages in the output (same as the input).
    pub page_count: usize,
    /// Pages that gained a hidden text layer.
    pub ocr_pages: Vec<usize>,
    /// Pages that already had real text and were left unchanged.
    pub skipped_text_pages: Vec<usize>,
    /// Pages that yielded no recognizable words and were copied
    /// unchanged.
    pub no_text_pages: Vec<usize>,
    /// Pages that failed (could not be rendered, or tesseract
    /// failed on them) and were copied unchanged, with the reason.
    pub failed_pages: Vec<(usize, String)>,
    /// Total recognized words placed in hidden layers.
    pub words: usize,
}

/// One recognized word with its box in render-image pixels
/// (tesseract TSV coordinates: origin top-left).
#[derive(Debug, Clone)]
struct OcrWord {
    left: f32,
    top: f32,
    // Kept from the TSV row for future use (e.g. horizontal scaling
    // so a word spans its box exactly); the M9f layer positions by
    // left/top and sizes by height only.
    #[allow(dead_code)]
    width: f32,
    height: f32,
    text: String,
}

/// Languages with installed tesseract data (M9g: the OCR options
/// panel offers exactly these). Runs `tesseract --list-langs` and
/// returns the codes, lower-cased, without `osd` (orientation data,
/// not a document language). An empty list means tesseract is not
/// installed or reported no languages.
pub fn available_languages(binary: &Path) -> Vec<String> {
    // M15: no console window for the child (see `process::no_window`).
    let mut cmd = Command::new(binary);
    no_window(&mut cmd);
    let Ok(output) = cmd.arg("--list-langs").output() else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    stdout
        .lines()
        .skip(1) // "List of available languages in ..."
        .map(|l| l.trim().to_lowercase())
        .filter(|l| !l.is_empty() && l != "osd")
        .collect()
}

/// Check the tesseract binary runs and the requested languages have
/// installed data. A missing binary or a missing language fails the
/// run before any recognition (ocr-ai.md E-05 / rule 7).
fn preflight(options: &OcrOptions) -> std::result::Result<Vec<String>, Error> {
    let languages: Vec<String> = if options.languages.is_empty() {
        vec!["eng".to_string()]
    } else {
        options
            .languages
            .iter()
            .map(|l| l.trim().to_lowercase())
            .filter(|l| !l.is_empty())
            .collect()
    };
    if languages.is_empty() {
        return Err(Error::EngineUnavailable {
            detail: "no OCR language was picked".to_string(),
        });
    }
    // M15: no console window for the child (see `process::no_window`).
    let mut version_cmd = Command::new(&options.tesseract_binary);
    no_window(&mut version_cmd);
    let version = version_cmd
        .arg("--version")
        .output()
        .map_err(|e| Error::EngineUnavailable {
            detail: format!(
                "tesseract is not installed (could not run {}: {e})",
                options.tesseract_binary.display()
            ),
        })?;
    if !version.status.success() {
        return Err(Error::EngineUnavailable {
            detail: "tesseract is installed but would not start".to_string(),
        });
    }
    let installed = available_languages(&options.tesseract_binary);
    for lang in &languages {
        if !installed.iter().any(|i| i == lang) {
            return Err(Error::EngineUnavailable {
                detail: format!(
                    "language data for '{lang}' is not installed, so OCR cannot run in that language"
                ),
            });
        }
    }
    Ok(languages)
}

/// Parse tesseract TSV output (`tesseract <image> stdout --psm 3
/// -l <langs> tsv`) into words. Only level-5 rows (words) with a
/// non-negative confidence and non-empty text are kept.
fn parse_tsv(tsv: &str) -> Vec<OcrWord> {
    let mut words = Vec::new();
    for (i, line) in tsv.lines().enumerate() {
        if i == 0 {
            continue; // header row
        }
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() < 12 || cols[0] != "5" {
            continue;
        }
        let conf: f32 = cols[10].parse().unwrap_or(-1.0);
        if conf < 0.0 {
            continue;
        }
        let text = cols[11].trim();
        if text.is_empty() {
            continue;
        }
        let parsed: std::result::Result<Vec<f32>, _> =
            [cols[6], cols[7], cols[8], cols[9]]
                .iter()
                .map(|c| c.parse::<f32>())
                .collect();
        let Ok(nums) = parsed else { continue };
        let (left, top, width, height) = (nums[0], nums[1], nums[2], nums[3]);
        if width <= 0.0 || height <= 0.0 {
            continue;
        }
        words.push(OcrWord {
            left,
            top,
            width,
            height,
            text: text.to_string(),
        });
    }
    words
}

/// Map one character to its WinAnsi byte. ASCII prints as itself;
/// Latin-1 letters map to the same byte in WinAnsi; a few common
/// punctuation marks map to their WinAnsi slots. Anything else
/// returns `None` — the word is skipped, never garbled.
fn winansi_char(c: char) -> Option<u8> {
    match c {
        c if (' '..='~').contains(&c) => Some(c as u8),
        '\u{20AC}' => Some(0x80),
        '\u{201A}' => Some(0x82),
        '\u{0192}' => Some(0x83),
        '\u{201E}' => Some(0x84),
        '\u{2026}' => Some(0x85),
        '\u{2020}' => Some(0x86),
        '\u{2021}' => Some(0x87),
        '\u{02C6}' => Some(0x88),
        '\u{2030}' => Some(0x89),
        '\u{0160}' => Some(0x8A),
        '\u{2039}' => Some(0x8B),
        '\u{0152}' => Some(0x8C),
        '\u{017D}' => Some(0x8E),
        '\u{2018}' => Some(0x91),
        '\u{2019}' => Some(0x92),
        '\u{201C}' => Some(0x93),
        '\u{201D}' => Some(0x94),
        '\u{2022}' => Some(0x95),
        '\u{2013}' => Some(0x96),
        '\u{2014}' => Some(0x97),
        '\u{02DC}' => Some(0x98),
        '\u{2122}' => Some(0x99),
        '\u{0161}' => Some(0x9A),
        '\u{203A}' => Some(0x9B),
        '\u{0153}' => Some(0x9C),
        '\u{017E}' => Some(0x9E),
        '\u{0178}' => Some(0x9F),
        c if ('\u{A0}'..='\u{FF}').contains(&c) => Some(c as u8),
        _ => None,
    }
}

/// Encode a word to WinAnsi bytes, or `None` when it contains a
/// character with no WinAnsi mapping.
fn winansi_word(word: &str) -> Option<Vec<u8>> {
    word.chars().map(winansi_char).collect()
}

/// Escape bytes for a PDF literal string.
fn escape_pdf_string(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    for b in bytes {
        match b {
            b'\\' | b'(' | b')' => {
                out.push(b'\\');
                out.push(*b);
            }
            _ => out.push(*b),
        }
    }
    out
}

/// Build the hidden text layer content stream for one page: the
/// words drawn with rendering mode 3 (invisible), each positioned
/// where tesseract found it. `page_height_pt` is the page height in
/// points; tesseract boxes are in render-image pixels at `dpi`
/// (origin top-left), PDF coordinates are points from bottom-left.
fn hidden_text_content(words: &[OcrWord], page_height_pt: f32, dpi: f32, font_name: &str) -> Vec<u8> {
    let scale = 72.0 / dpi;
    let mut out = Vec::new();
    out.extend_from_slice(b"q\n3 Tr\n");
    for word in words {
        let Some(bytes) = winansi_word(&word.text) else {
            continue;
        };
        let height_pt = word.height * scale;
        if height_pt < 1.0 {
            continue;
        }
        let x = word.left * scale;
        let y = page_height_pt - (word.top + word.height) * scale;
        out.extend_from_slice(b"BT /");
        out.extend_from_slice(font_name.as_bytes());
        out.extend_from_slice(format!(" {height_pt:.2} Tf 1 0 0 1 {x:.2} {y:.2} Tm (").as_bytes());
        out.extend_from_slice(&escape_pdf_string(&bytes));
        out.extend_from_slice(b") Tj ET\n");
    }
    out.extend_from_slice(b"Q\n");
    out
}

/// Pick a font name that is free in this page's Font dict
/// (`F-OCR`, or the first free `F-OCRn` name).
fn pick_font_name(
    doc: &Document,
    page_id: lopdf::ObjectId,
) -> std::result::Result<String, String> {
    let page = doc
        .get_object(page_id)
        .map_err(|e| format!("could not read the page: {e}"))?;
    let page_dict = page
        .as_dict()
        .map_err(|_| "the page is not a dictionary".to_string())?;
    let mut taken: Vec<Vec<u8>> = Vec::new();
    if let Ok(resources) = page_dict.get(b"Resources") {
        let font_dict_opt: Option<&Dictionary> = match resources {
            Object::Reference(res_id) => doc
                .get_object(*res_id)
                .ok()
                .and_then(|o| o.as_dict().ok())
                .and_then(|d| d.get(b"Font").ok())
                .and_then(|f| match f {
                    Object::Reference(font_id) => doc
                        .get_object(*font_id)
                        .ok()
                        .and_then(|o| o.as_dict().ok()),
                    Object::Dictionary(d) => Some(d),
                    _ => None,
                }),
            Object::Dictionary(d) => d
                .get(b"Font")
                .ok()
                .and_then(|f| match f {
                    Object::Reference(font_id) => doc
                        .get_object(*font_id)
                        .ok()
                        .and_then(|o| o.as_dict().ok()),
                    Object::Dictionary(d) => Some(d),
                    _ => None,
                }),
            _ => None,
        };
        if let Some(fd) = font_dict_opt {
            taken = fd.iter().map(|(k, _)| k.to_vec()).collect();
        }
    }
    let mut name = "F-OCR".to_string();
    let mut n = 2;
    while taken.iter().any(|k| k == name.as_bytes()) {
        name = format!("F-OCR{n}");
        n += 1;
    }
    Ok(name)
}

/// Add a hidden text layer to one page of an open document: a new
/// Helvetica font resource under `font_name` and a new content
/// stream appended to the page's `/Contents`. The page's existing
/// content is never touched — the new stream is appended, never
/// rewritten. Returns a plain reason when the page structure cannot
/// take a layer (the caller records a per-page failure and
/// continues).
fn add_hidden_text_layer(
    doc: &mut Document,
    page_id: lopdf::ObjectId,
    font_name: &str,
    content: Vec<u8>,
) -> std::result::Result<(), String> {
    // The font object first: a standard Type1 Helvetica with
    // WinAnsiEncoding needs no embedded font data.
    let mut font_dict = Dictionary::new();
    font_dict.set(b"Type", Object::Name(b"Font".to_vec()));
    font_dict.set(b"Subtype", Object::Name(b"Type1".to_vec()));
    font_dict.set(b"BaseFont", Object::Name(b"Helvetica".to_vec()));
    font_dict.set(b"Encoding", Object::Name(b"WinAnsiEncoding".to_vec()));
    let font_id = doc.add_object(Object::Dictionary(font_dict));
    let content_id = doc.add_object(Object::Stream(Stream::new(Dictionary::new(), content)));

    // Register the font in the page's Resources → Font dict,
    // creating Resources/Font when the page has none. A direct
    // (inline) Resources dictionary is first promoted to an indirect
    // object, so every mutation below touches one referenced dict
    // and no two mutable borrows of the document overlap.
    let resources_ref = {
        let page = doc
            .get_object(page_id)
            .map_err(|e| format!("could not read the page: {e}"))?;
        page.as_dict()
            .map_err(|_| "the page is not a dictionary".to_string())?
            .get(b"Resources")
            .ok()
            .cloned()
    };
    let res_id = match resources_ref {
        Some(Object::Reference(res_id)) => res_id,
        Some(Object::Dictionary(d)) => {
            let new_id = doc.add_object(Object::Dictionary(d));
            let page = doc
                .get_object_mut(page_id)
                .map_err(|e| format!("could not read the page: {e}"))?;
            let page_dict = page
                .as_dict_mut()
                .map_err(|_| "the page is not a dictionary".to_string())?;
            page_dict.set(b"Resources", Object::Reference(new_id));
            new_id
        }
        Some(_) => {
            return Err("the page resources are not a dictionary".to_string());
        }
        None => {
            let mut font_map = Dictionary::new();
            font_map.set(font_name.as_bytes(), Object::Reference(font_id));
            let mut res_dict = Dictionary::new();
            res_dict.set(b"Font", Object::Dictionary(font_map));
            let page = doc
                .get_object_mut(page_id)
                .map_err(|e| format!("could not read the page: {e}"))?;
            let page_dict = page
                .as_dict_mut()
                .map_err(|_| "the page is not a dictionary".to_string())?;
            page_dict.set(b"Resources", Object::Dictionary(res_dict));
            // The font is already registered; only /Contents
            // remains to be appended.
            return append_content_only(doc, page_id, content_id);
        }
    };
    add_font_to_resources(doc, res_id, font_name, font_id)?;

    // Append the new stream to /Contents, never rewriting the old.
    append_content_only(doc, page_id, content_id)
}

/// Set `Font/<font_name> = <font_id>` inside the Resources dict
/// `res_id`, creating the Font dict when missing (as a direct
/// dictionary). Reads the Font slot first, then mutates — never
/// both at once.
fn add_font_to_resources(
    doc: &mut Document,
    res_id: lopdf::ObjectId,
    font_name: &str,
    font_id: lopdf::ObjectId,
) -> std::result::Result<(), String> {
    enum FontSlot {
        Ref(lopdf::ObjectId),
        Direct,
        Missing,
        Bad,
    }
    let slot = {
        let res = doc
            .get_object(res_id)
            .map_err(|e| format!("could not read the page resources: {e}"))?;
        let res_dict = res
            .as_dict()
            .map_err(|_| "the page resources are not a dictionary".to_string())?;
        match res_dict.get(b"Font").ok().cloned() {
            Some(Object::Reference(font_dict_id)) => FontSlot::Ref(font_dict_id),
            Some(Object::Dictionary(_)) => FontSlot::Direct,
            Some(_) => FontSlot::Bad,
            None => FontSlot::Missing,
        }
    };
    match slot {
        FontSlot::Ref(font_dict_id) => {
            let font_dict = doc
                .get_object_mut(font_dict_id)
                .map_err(|e| format!("could not read the page fonts: {e}"))?;
            let fd = font_dict
                .as_dict_mut()
                .map_err(|_| "the page fonts are not a dictionary".to_string())?;
            fd.set(font_name.as_bytes(), Object::Reference(font_id));
        }
        FontSlot::Direct => {
            let res = doc
                .get_object_mut(res_id)
                .map_err(|e| format!("could not read the page resources: {e}"))?;
            let res_dict = res
                .as_dict_mut()
                .map_err(|_| "the page resources are not a dictionary".to_string())?;
            let fd = res_dict
                .get_mut(b"Font")
                .map_err(|_| "the page fonts are missing".to_string())?
                .as_dict_mut()
                .map_err(|_| "the page fonts are not a dictionary".to_string())?;
            fd.set(font_name.as_bytes(), Object::Reference(font_id));
        }
        FontSlot::Missing => {
            let mut font_map = Dictionary::new();
            font_map.set(font_name.as_bytes(), Object::Reference(font_id));
            let res = doc
                .get_object_mut(res_id)
                .map_err(|e| format!("could not read the page resources: {e}"))?;
            let res_dict = res
                .as_dict_mut()
                .map_err(|_| "the page resources are not a dictionary".to_string())?;
            res_dict.set(b"Font", Object::Dictionary(font_map));
        }
        FontSlot::Bad => {
            return Err("the page fonts are not a dictionary".to_string());
        }
    }
    Ok(())
}

/// Append `content_id` to a page's `/Contents`, never rewriting the
/// existing streams: a single reference becomes a two-item array,
/// an array gains the new stream, a missing `/Contents` becomes the
/// new stream.
fn append_content_only(
    doc: &mut Document,
    page_id: lopdf::ObjectId,
    content_id: lopdf::ObjectId,
) -> std::result::Result<(), String> {
    let page = doc
        .get_object_mut(page_id)
        .map_err(|e| format!("could not read the page: {e}"))?;
    let page_dict = page
        .as_dict_mut()
        .map_err(|_| "the page is not a dictionary".to_string())?;
    match page_dict.get(b"Contents").ok().cloned() {
        Some(Object::Reference(old)) => {
            page_dict.set(
                b"Contents",
                Object::Array(vec![Object::Reference(old), Object::Reference(content_id)]),
            );
        }
        Some(Object::Array(mut items)) => {
            items.push(Object::Reference(content_id));
            page_dict.set(b"Contents", Object::Array(items));
        }
        Some(_) => {
            return Err("the page contents are not a stream".to_string());
        }
        None => {
            page_dict.set(b"Contents", Object::Reference(content_id));
        }
    }
    Ok(())
}

/// What recognizing one page produced: its words, or a per-page
/// failure reason (the page is copied unchanged and the run
/// continues — rule 6).
enum RecognizeOutcome {
    Words(Vec<OcrWord>),
    PageFailed(String),
}

/// Run tesseract on one rendered page image and return its words.
/// A nonzero tesseract exit is a per-page failure (reason from its
/// stderr); a spawn failure is an engine failure for the whole run.
fn recognize_page(
    options: &OcrOptions,
    languages: &[String],
    png_path: &Path,
) -> std::result::Result<RecognizeOutcome, Error> {
    // M15: no console window for the child (see `process::no_window`).
    let mut cmd = Command::new(&options.tesseract_binary);
    no_window(&mut cmd);
    let output = cmd
        .arg(png_path)
        .arg("stdout")
        .arg("--psm")
        .arg("3")
        .arg("-l")
        .arg(languages.join("+"))
        .arg("tsv")
        .output()
        .map_err(|e| Error::EngineUnavailable {
            detail: format!("could not run tesseract: {e}"),
        })?;
    if !output.status.success() {
        let reason = String::from_utf8_lossy(&output.stderr)
            .lines()
            .next()
            .unwrap_or("tesseract failed")
            .trim()
            .to_string();
        return Ok(RecognizeOutcome::PageFailed(reason));
    }
    let tsv = String::from_utf8_lossy(&output.stdout);
    Ok(RecognizeOutcome::Words(parse_tsv(&tsv)))
}

/// OCR one PDF (T-OCR-01, M9f).
///
/// The output is written only after every page is processed; a
/// cancelled or failed run writes nothing. Pages with real text are
/// left untouched; pages with no recognizable words are copied
/// unchanged; a failed page is copied unchanged and recorded, and
/// the run continues (rules 3, 4, 6).
pub fn ocr_pdf(
    input: &Path,
    output: &Path,
    options: &OcrOptions,
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> std::result::Result<OcrOutcome, Error> {
    if options.dpi < MIN_OCR_DPI || options.dpi > MAX_OCR_DPI {
        return Err(Error::Unparseable {
            path: input.to_path_buf(),
            detail: format!(
                "OCR resolution must be between {} and {} dpi",
                MIN_OCR_DPI as i64, MAX_OCR_DPI as i64
            ),
        });
    }
    let languages = preflight(options)?;
    // E-06: an encrypted or damaged input fails before any
    // recognition, and no partial output is produced.
    let mut doc = load_validated_document(input)?;
    let pages = doc.get_pages();
    let page_count = pages.len();
    let mut outcome = OcrOutcome {
        page_count,
        ..Default::default()
    };
    let selected: Option<Vec<u32>> = match &options.selection {
        Some(sel) => Some(sel.resolve(page_count as u32, input)?),
        None => None,
    };
    let mut temp_pngs: Vec<PathBuf> = Vec::new();
    let mut result: std::result::Result<(), Error> = Ok(());
    for (page_no, page_id) in pages {
        if cancel.load(Ordering::SeqCst) {
            result = Err(Error::Cancelled);
            break;
        }
        if let Some(sel) = &selected {
            if !sel.contains(&page_no) {
                progress(page_no as usize, page_count);
                continue;
            }
        }
        // Rule 3: a page with a real text layer is left as it is.
        match page_text(input, page_no - 1) {
            Ok(text) if !text.trim().is_empty() => {
                outcome.skipped_text_pages.push(page_no as usize);
                progress(page_no as usize, page_count);
                continue;
            }
            Ok(_) => {}
            Err(e) => {
                outcome.failed_pages.push((
                    page_no as usize,
                    format!("could not read the page: {}", render_reason(&e)),
                ));
                progress(page_no as usize, page_count);
                continue;
            }
        }
        // Render the page and recognize it.
        let bitmap = match render_page_rgba(input, page_no - 1, options.dpi) {
            Ok(b) => b,
            Err(e) => {
                outcome.failed_pages.push((
                    page_no as usize,
                    format!("could not render the page: {}", render_reason(&e)),
                ));
                progress(page_no as usize, page_count);
                continue;
            }
        };
        let png_path = std::env::temp_dir().join(format!(
            "pdf-all-in-one-247-ocr-{}-{}.png",
            std::process::id(),
            page_no
        ));
        let png_bytes = {
            let mut buf = Vec::new();
            let encoder = PngEncoder::new(&mut buf);
            let encoded = encoder.write_image(
                &bitmap.rgba,
                bitmap.width,
                bitmap.height,
                image::ExtendedColorType::Rgba8,
            );
            match encoded {
                Ok(()) => buf,
                Err(e) => {
                    outcome.failed_pages.push((
                        page_no as usize,
                        format!("could not encode the page image: {e}"),
                    ));
                    progress(page_no as usize, page_count);
                    continue;
                }
            }
        };
        if let Err(e) = std::fs::write(&png_path, &png_bytes) {
            outcome.failed_pages.push((
                page_no as usize,
                format!("could not write the page image: {e}"),
            ));
            progress(page_no as usize, page_count);
            continue;
        }
        temp_pngs.push(png_path.clone());
        let words = match recognize_page(options, &languages, &png_path) {
            Ok(RecognizeOutcome::Words(words)) => words,
            Ok(RecognizeOutcome::PageFailed(reason)) => {
                outcome.failed_pages.push((page_no as usize, reason));
                progress(page_no as usize, page_count);
                continue;
            }
            Err(engine_err) => {
                result = Err(engine_err);
                break;
            }
        };
        // Rule 4: no recognizable words — the page is copied
        // unchanged and the run continues.
        if words.is_empty() {
            outcome.no_text_pages.push(page_no as usize);
            progress(page_no as usize, page_count);
            continue;
        }
        let page_height_pt = bitmap.height as f32 * 72.0 / options.dpi;
        let layer = match pick_font_name(&doc, page_id) {
            Ok(font_name) => {
                let content =
                    hidden_text_content(&words, page_height_pt, options.dpi, &font_name);
                add_hidden_text_layer(&mut doc, page_id, &font_name, content)
            }
            Err(reason) => Err(reason),
        };
        match layer {
            Ok(()) => {
                outcome.ocr_pages.push(page_no as usize);
                outcome.words += words.len();
            }
            Err(reason) => {
                outcome.failed_pages.push((page_no as usize, reason));
            }
        }
        progress(page_no as usize, page_count);
    }
    for png in &temp_pngs {
        std::fs::remove_file(png).ok();
    }
    result?;
    if cancel.load(Ordering::SeqCst) {
        return Err(Error::Cancelled);
    }
    // Write the output once, at the end, then verify it re-opens
    // with the same page count and the new layers extract.
    {
        let mut out = std::fs::File::create(output).map_err(Error::Io)?;
        doc.save_to(&mut out).map_err(Error::Io)?;
        out.flush().map_err(Error::Io)?;
    }
    let check = load_validated_document(output)?;
    if check.get_pages().len() != page_count {
        return Err(Error::Unparseable {
            path: output.to_path_buf(),
            detail: "the OCR output lost pages during verification".to_string(),
        });
    }
    for page_no in &outcome.ocr_pages {
        match page_text(output, (page_no - 1) as u32) {
            Ok(text) if !text.trim().is_empty() => {}
            Ok(_) => {
                return Err(Error::Unparseable {
                    path: output.to_path_buf(),
                    detail: format!("page {page_no} gained no searchable text during verification"),
                });
            }
            Err(e) => {
                return Err(map_render_error(output, e));
            }
        }
    }
    Ok(outcome)
}

/// Short plain reason for a render error (used in per-page failure
/// records — never a whole-run failure).
fn render_reason(e: &PdfCoreError) -> String {
    match e {
        PdfCoreError::Encrypted => "the page is encrypted".to_string(),
        PdfCoreError::InvalidPdf(detail) | PdfCoreError::Engine(detail) => detail.clone(),
        PdfCoreError::PageOutOfRange(page, count) => {
            format!("page {page} out of range (document has {count} pages)")
        }
        PdfCoreError::WrongPassword => "the password is wrong".to_string(),
        PdfCoreError::Io(e) => format!("I/O error: {e}"),
    }
}
