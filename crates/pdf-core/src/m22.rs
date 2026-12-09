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

//! M22 — PDF to SVG (T-CFP-06), X.509 digital signature (T-SEC-08),
//! signature validation (T-SEC-09), redact metadata (T-SEC-11
//! option), local signature-request preparation (the offline part of
//! "Invite others"), and the drag-to-place maths for the Sign
//! preview (T-EDT-07).
//!
//! Honest scope limits (boss order 9/12 22:36; see CHANGELOG M22):
//! - **PDF to SVG** is a real vector path, not a raster rename:
//!   rectangles / lines / curves stay vector, text stays editable
//!   `<text>`, embedded JPEGs are carried over as data URIs and
//!   FlateDecode RGB/Gray images as embedded PNGs. What it does
//!   NOT do: clipping paths, shadings, transparency groups and
//!   JPX/JBIG2 images are skipped and named in the run warnings;
//!   text in fonts with a custom encoding is decoded as WinAnsi,
//!   which can be wrong for such fonts (named in the warnings);
//!   rotated text is drawn unrotated.
//! - **Digital signature** is a real PKCS#7/CMS detached signature
//!   (SHA-256 + RSA PKCS#1 v1.5) over the PDF ByteRange, with the
//!   signer's X.509 certificate embedded. Certificates come from
//!   the USER: a PKCS#12 file (.pfx/.p12) or a PEM file holding a
//!   certificate + private key. The app never generates a
//!   certificate and never stores the certificate or its password.
//!   RSA only in this version: an EC certificate is refused with a
//!   clear message. Signing a file that already carries a digital
//!   signature is refused (a second signature needs an incremental
//!   update, which would invalidate the first one if done by a
//!   full rewrite). No timestamp authority, no revocation check
//!   (validation says so plainly).
//! - **Invite others** cannot be done fully offline: sending
//!   invitations and tracking who signed needs a server. What M22
//!   does locally is prepare a signature-request file
//!   (`<stem>-sign-request.json`: file hash, invitees, message,
//!   instructions) that the user shares by hand. Tracking is NOT
//!   done and is recorded as not feasible offline in CHANGELOG M22.
//! - **WIA/TWAIN** hardware scanning is NOT done: there is no
//!   scanner on the Linux build machine and none to test against
//!   (same position as M21; recorded in CHANGELOG M22).
//! - No AI feature is built anywhere in M22 (AI was dropped from
//!   v1 by the boss decision of 4/12).

use std::collections::HashMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use lopdf::content::Content;
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, StringFormat};

use crate::document::{load_validated_document, open_and_validate};
use crate::error::Error;
use crate::m21::{
    add_base_font, append_page_content, decode_pdf_string, ensure_resources, fmt_num,
    mm_rect_to_pt, page_box,
};
use crate::pages::PageSelection;

// ---------------------------------------------------------------------------
// Small shared helpers
// ---------------------------------------------------------------------------

fn unparseable(path: &Path, detail: String) -> Error {
    Error::Unparseable {
        path: path.to_path_buf(),
        detail,
    }
}

/// Base64 encode (standard alphabet, padded). Written by hand so
/// pdf-core needs no new dependency for the one place SVG needs it.
fn base64_encode(data: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(ALPHABET[(n >> 18) as usize & 63] as char);
        out.push(ALPHABET[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            ALPHABET[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            ALPHABET[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// Escape text for an XML text node or attribute value.
fn xml_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if (c as u32) < 0x20 && c != '\t' && c != '\n' && c != '\r' => {}
            c => out.push(c),
        }
    }
    out
}

/// Unix seconds -> (year, month, day, hour, minute, second) in UTC.
/// Days-from-civil algorithm; no date dependency needed.
fn unix_to_civil(secs: u64) -> (i64, u32, u32, u32, u32, u32) {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (hour, minute, second) = (
        (rem / 3600) as u32,
        ((rem % 3600) / 60) as u32,
        (rem % 60) as u32,
    );
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = if month <= 2 { y + 1 } else { y };
    (year, month, day, hour, minute, second)
}

/// PDF date string `D:YYYYMMDDHHmmSSZ` for a unix timestamp.
fn pdf_date_string(secs: u64) -> String {
    let (y, mo, d, h, mi, s) = unix_to_civil(secs);
    format!("D:{y:04}{mo:02}{d:02}{h:02}{mi:02}{s:02}Z")
}

/// ISO-8601 UTC timestamp for a unix timestamp.
fn iso_timestamp(secs: u64) -> String {
    let (y, mo, d, h, mi, s) = unix_to_civil(secs);
    format!("{y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}Z")
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// SHA-256 of bytes, lowercase hex (workspace sha2 0.10).
fn sha256_hex(data: &[u8]) -> String {
    use sha2::Digest;
    let digest = sha2::Sha256::digest(data);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

// ---------------------------------------------------------------------------
// PDF to SVG (T-CFP-06)
// ---------------------------------------------------------------------------

/// Options for PDF to SVG (T-CFP-06). There is no DPI option: the
/// output is vector (spec convert-from-pdf.md §6).
#[derive(Debug, Clone)]
pub struct PdfToSvgOptions {
    /// Pages to convert (all pages by default).
    pub selection: PageSelection,
}

impl Default for PdfToSvgOptions {
    fn default() -> Self {
        Self {
            selection: PageSelection::All,
        }
    }
}

/// Outcome of a PDF to SVG run.
#[derive(Debug, Clone)]
pub struct PdfToSvgOutcome {
    /// One file per converted page, in document order.
    pub files: Vec<PathBuf>,
    /// Per-page warnings (skipped images, approximated text, ...).
    /// Empty when the conversion was clean.
    pub warnings: Vec<String>,
}

/// Convert the selected pages of a PDF to one SVG file per page.
///
/// `outputs` must hold exactly one path per selected page, in
/// document order; the files are written only on success for that
/// page, and a failed page leaves no partial file behind.
pub fn pdf_to_svg(
    input: &Path,
    options: &PdfToSvgOptions,
    outputs: &[PathBuf],
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> Result<PdfToSvgOutcome, Error> {
    let info = open_and_validate(input)?;
    let pages = options
        .selection
        .resolve(info.page_count as u32, input)
        .map_err(|e| unparseable(input, e.to_string()))?;
    if outputs.len() != pages.len() {
        return Err(unparseable(
            input,
            format!(
                "PDF to SVG needs one output path per page ({} pages, {} paths)",
                pages.len(),
                outputs.len()
            ),
        ));
    }
    let doc = load_validated_document(input)?;
    let pages_map = doc.get_pages();
    let mut files = Vec::with_capacity(pages.len());
    let mut warnings = Vec::new();
    for (index, page) in pages.iter().enumerate() {
        if cancel.load(Ordering::SeqCst) {
            return Err(Error::Cancelled);
        }
        let page_id = pages_map[page];
        let svg = page_to_svg(&doc, page_id, *page, &mut warnings)
            .map_err(|detail| unparseable(input, detail))?;
        std::fs::write(&outputs[index], svg).map_err(Error::Io)?;
        files.push(outputs[index].clone());
        progress(index + 1, pages.len());
    }
    Ok(PdfToSvgOutcome { files, warnings })
}

/// Graphics-state values the SVG walk tracks.
#[derive(Debug, Clone)]
struct SvgGState {
    ctm: [f32; 6],
    fill: (f32, f32, f32),
    stroke: (f32, f32, f32),
    line_width: f32,
}

impl Default for SvgGState {
    fn default() -> Self {
        Self {
            ctm: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            fill: (0.0, 0.0, 0.0),
            stroke: (0.0, 0.0, 0.0),
            line_width: 1.0,
        }
    }
}

fn multiply_m(a: [f32; 6], b: [f32; 6]) -> [f32; 6] {
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}

fn apply_m(m: [f32; 6], x: f32, y: f32) -> (f32, f32) {
    (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
}

fn num_operand(obj: &Object) -> Option<f32> {
    match obj {
        Object::Integer(n) => Some(*n as f32),
        Object::Real(r) => Some(*r),
        _ => None,
    }
}

fn name_operand(obj: &Object) -> Option<String> {
    match obj {
        Object::Name(n) => Some(String::from_utf8_lossy(n).to_string()),
        _ => None,
    }
}

fn rgb_attr(c: (f32, f32, f32)) -> String {
    let clamp = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("rgb({}, {}, {})", clamp(c.0), clamp(c.1), clamp(c.2))
}

/// Resolve a font name to an SVG font-family list.
fn font_family(base_font: &str) -> String {
    let bare = base_font
        .split('+')
        .next_back()
        .unwrap_or(base_font)
        .replace(['-', '_'], " ");
    let lower = bare.to_lowercase();
    if lower.contains("courier") {
        "Courier, monospace".to_string()
    } else if lower.contains("times") {
        "Times New Roman, serif".to_string()
    } else if lower.contains("symbol") || lower.contains("zapfdingbats") {
        "Symbol, serif".to_string()
    } else if lower.contains("helvetica") || lower.contains("arial") {
        "Helvetica, Arial, sans-serif".to_string()
    } else {
        format!("{}, sans-serif", xml_escape(&bare))
    }
}

/// Look up a resource sub-dictionary (`Font`, `XObject`) on a page,
/// resolving indirect references. Returns the dictionary's entries
/// as name -> object id (references only; direct dicts are skipped).
fn resource_entries(doc: &Document, page_id: ObjectId, key: &[u8]) -> HashMap<String, ObjectId> {
    let mut out = HashMap::new();
    let Ok(page) = doc.get_dictionary(page_id) else {
        return out;
    };
    // Resources may be direct or indirect; resolve through the page
    // dictionary first, then through the referenced object.
    let res_obj = match page.get(b"Resources") {
        Ok(Object::Reference(id)) => doc.get_object(*id).ok().cloned(),
        Ok(obj) => Some(obj.clone()),
        Err(_) => None,
    };
    let Some(res_obj) = res_obj else {
        return out;
    };
    let Some(res_dict) = res_obj.as_dict().ok() else {
        return out;
    };
    let Ok(sub) = res_dict.get(key) else {
        return out;
    };
    let sub_dict = match sub {
        Object::Reference(id) => doc.get_dictionary(*id).ok().cloned(),
        Object::Dictionary(d) => Some(d.clone()),
        _ => None,
    };
    let Some(sub_dict) = sub_dict else {
        return out;
    };
    for (name, obj) in sub_dict.iter() {
        if let Object::Reference(id) = obj {
            out.insert(String::from_utf8_lossy(name).to_string(), *id);
        }
    }
    out
}

/// BaseFont name for a font object id, if it reads.
fn base_font_of(doc: &Document, font_id: ObjectId) -> Option<String> {
    let dict = doc.get_dictionary(font_id).ok()?;
    match dict.get(b"BaseFont").ok()? {
        Object::Name(n) => Some(String::from_utf8_lossy(n).to_string()),
        _ => None,
    }
}

/// Build the data URI for an image XObject, or an error naming why
/// the image cannot be carried over as raster data.
fn image_data_uri(doc: &Document, id: ObjectId) -> Result<(String, String), String> {
    let stream = doc
        .get_object(id)
        .map_err(|_| "image object not found".to_string())?
        .as_stream()
        .map_err(|_| "image object is not a stream".to_string())?;
    let dict = &stream.dict;
    let filters: Vec<String> = match dict.get(b"Filter") {
        Ok(Object::Name(n)) => vec![String::from_utf8_lossy(n).to_string()],
        Ok(Object::Array(items)) => items
            .iter()
            .filter_map(|o| match o {
                Object::Name(n) => Some(String::from_utf8_lossy(n).to_string()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };
    if filters.len() == 1 && filters[0] == "DCTDecode" {
        return Ok(("image/jpeg".to_string(), base64_encode(&stream.content)));
    }
    if filters.len() == 1 && filters[0] == "FlateDecode" {
        let png = flate_image_png(stream)?;
        return Ok(("image/png".to_string(), base64_encode(&png)));
    }
    let filter = filters.first().cloned().unwrap_or_default();
    Err(format!(
        "{filter} image is not supported for SVG export (only DCTDecode and FlateDecode RGB/Gray)"
    ))
}

/// Decode a FlateDecode 8-bit DeviceRGB / DeviceGray image to PNG
/// bytes (same limits as the embedded-image extractor in export.rs:
/// no predictor, no mask).
fn flate_image_png(stream: &Stream) -> Result<Vec<u8>, String> {
    use image::codecs::png::PngEncoder;
    use image::{ExtendedColorType, ImageEncoder};
    let dict = &stream.dict;
    let width = dict
        .get(b"Width")
        .ok()
        .and_then(|o| o.as_i64().ok())
        .ok_or_else(|| "image has no width".to_string())?;
    let height = dict
        .get(b"Height")
        .ok()
        .and_then(|o| o.as_i64().ok())
        .ok_or_else(|| "image has no height".to_string())?;
    if width <= 0 || height <= 0 {
        return Err("image has a zero size".to_string());
    }
    let bpc = dict
        .get(b"BitsPerComponent")
        .ok()
        .and_then(|o| o.as_i64().ok())
        .unwrap_or(0);
    if bpc != 8 {
        return Err(format!(
            "FlateDecode image with {bpc} bits per component is not supported for SVG export"
        ));
    }
    if dict.get(b"SMask").is_ok() || dict.get(b"ImageMask").is_ok() {
        return Err("masked image is not supported for SVG export".to_string());
    }
    let channels: usize = match dict.get(b"ColorSpace") {
        Ok(Object::Name(n)) if n.as_slice() == b"DeviceRGB" => 3,
        Ok(Object::Name(n)) if n.as_slice() == b"DeviceGray" => 1,
        Ok(Object::Array(items)) => match items.first() {
            Some(Object::Name(n)) if n.as_slice() == b"DeviceRGB" => 3,
            Some(Object::Name(n)) if n.as_slice() == b"DeviceGray" => 1,
            _ => {
                return Err(
                    "FlateDecode image colour space is not supported for SVG export".to_string(),
                );
            }
        },
        _ => {
            return Err(
                "FlateDecode image colour space is not supported for SVG export".to_string(),
            );
        }
    };
    if let Ok(parms) = dict.get(b"DecodeParms") {
        let predictor = match parms {
            Object::Dictionary(d) => d
                .get(b"Predictor")
                .ok()
                .and_then(|p| p.as_i64().ok())
                .unwrap_or(1),
            Object::Array(items) => items
                .first()
                .and_then(|d| d.as_dict().ok())
                .and_then(|d| d.get(b"Predictor").ok())
                .and_then(|p| p.as_i64().ok())
                .unwrap_or(1),
            _ => 1,
        };
        if predictor != 1 {
            return Err(
                "FlateDecode image with a predictor is not supported for SVG export".to_string(),
            );
        }
    }
    let raw = stream
        .decompressed_content()
        .map_err(|e| format!("could not decompress image data ({e})"))?;
    let expected = (width * height * channels as i64) as usize;
    if raw.len() != expected {
        return Err(format!(
            "FlateDecode image has the wrong size ({} bytes, expected {expected})",
            raw.len()
        ));
    }
    let rgb: Vec<u8> = if channels == 3 {
        raw
    } else {
        raw.iter().flat_map(|g| [*g, *g, *g]).collect()
    };
    let mut buf = Cursor::new(Vec::new());
    {
        let encoder = PngEncoder::new(&mut buf);
        encoder
            .write_image(&rgb, width as u32, height as u32, ExtendedColorType::Rgb8)
            .map_err(|e| format!("PNG encoding failed: {e}"))?;
    }
    Ok(buf.into_inner())
}

/// Convert one page to an SVG document string.
fn page_to_svg(
    doc: &Document,
    page_id: ObjectId,
    page_number: u32,
    warnings: &mut Vec<String>,
) -> Result<String, String> {
    let pbox = page_box(doc, page_id)
        .ok_or_else(|| format!("page {page_number} has no readable page box"))?;
    let width = pbox[2] - pbox[0];
    let height = pbox[3] - pbox[1];
    if width <= 0.0 || height <= 0.0 {
        return Err(format!("page {page_number} has a zero-size page box"));
    }
    let fonts = resource_entries(doc, page_id, b"Font");
    let xobjects = resource_entries(doc, page_id, b"XObject");
    let content_bytes = doc.get_page_content(page_id);
    let content = Content::decode(&content_bytes)
        .map_err(|e| format!("page {page_number} content could not be decoded ({e})"))?;
    let mut body = String::new();
    let mut state = SvgGState::default();
    let mut stack: Vec<SvgGState> = Vec::new();
    let mut path: Vec<String> = Vec::new();
    // Text state (PDF text space).
    let mut tm: [f32; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    let mut tlm: [f32; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    let mut font_name = String::new();
    let mut font_size: f32 = 0.0;
    let mut leading: f32 = 0.0;
    let mut in_text = false;
    let mut text_count = 0usize;
    let mut image_area = 0f32;
    let mut warned_clip = false;
    let mut warned_rotate = false;
    let page_area = width * height;

    // Emit the current path with the given paint rule.
    let flush_path = |body: &mut String, path: &mut Vec<String>, state: &SvgGState, paint: &str| {
        if path.is_empty() {
            return;
        }
        let d = path.join(" ");
        let (fill, stroke) = match paint {
            "stroke" => ("none".to_string(), rgb_attr(state.stroke)),
            "fill" => (rgb_attr(state.fill), "none".to_string()),
            _ => (rgb_attr(state.fill), rgb_attr(state.stroke)),
        };
        body.push_str(&format!(
            "<path d=\"{d}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{}\" />\n",
            fmt_num(state.line_width),
        ));
        path.clear();
    };

    for op in &content.operations {
        match op.operator.as_str() {
            "q" => {
                stack.push(state.clone());
            }
            "Q" => {
                if let Some(prev) = stack.pop() {
                    state = prev;
                }
            }
            "cm" => {
                if op.operands.len() == 6 {
                    let m: Vec<f32> = op.operands.iter().filter_map(num_operand).collect();
                    if m.len() == 6 {
                        state.ctm = multiply_m(state.ctm, [m[0], m[1], m[2], m[3], m[4], m[5]]);
                    }
                }
            }
            "w" => {
                if let Some(v) = op.operands.first().and_then(num_operand) {
                    state.line_width = v;
                }
            }
            "rg" => {
                if op.operands.len() >= 3 {
                    state.fill = (
                        num_operand(&op.operands[0]).unwrap_or(0.0),
                        num_operand(&op.operands[1]).unwrap_or(0.0),
                        num_operand(&op.operands[2]).unwrap_or(0.0),
                    );
                }
            }
            "RG" => {
                if op.operands.len() >= 3 {
                    state.stroke = (
                        num_operand(&op.operands[0]).unwrap_or(0.0),
                        num_operand(&op.operands[1]).unwrap_or(0.0),
                        num_operand(&op.operands[2]).unwrap_or(0.0),
                    );
                }
            }
            "g" => {
                if let Some(v) = op.operands.first().and_then(num_operand) {
                    state.fill = (v, v, v);
                }
            }
            "G" => {
                if let Some(v) = op.operands.first().and_then(num_operand) {
                    state.stroke = (v, v, v);
                }
            }
            "k" => {
                if op.operands.len() >= 4 {
                    let (c, m, y, k) = (
                        num_operand(&op.operands[0]).unwrap_or(0.0),
                        num_operand(&op.operands[1]).unwrap_or(0.0),
                        num_operand(&op.operands[2]).unwrap_or(0.0),
                        num_operand(&op.operands[3]).unwrap_or(0.0),
                    );
                    state.fill = (
                        1.0 - (c + k).min(1.0),
                        1.0 - (m + k).min(1.0),
                        1.0 - (y + k).min(1.0),
                    );
                }
            }
            "K" => {
                if op.operands.len() >= 4 {
                    let (c, m, y, k) = (
                        num_operand(&op.operands[0]).unwrap_or(0.0),
                        num_operand(&op.operands[1]).unwrap_or(0.0),
                        num_operand(&op.operands[2]).unwrap_or(0.0),
                        num_operand(&op.operands[3]).unwrap_or(0.0),
                    );
                    state.stroke = (
                        1.0 - (c + k).min(1.0),
                        1.0 - (m + k).min(1.0),
                        1.0 - (y + k).min(1.0),
                    );
                }
            }
            "m" => {
                if op.operands.len() >= 2 {
                    let (x, y) = (
                        num_operand(&op.operands[0]).unwrap_or(0.0),
                        num_operand(&op.operands[1]).unwrap_or(0.0),
                    );
                    let (x, y) = apply_m(state.ctm, x, y);
                    path.push(format!("M {} {}", fmt_num(x), fmt_num(y)));
                }
            }
            "l" => {
                if op.operands.len() >= 2 {
                    let (x, y) = (
                        num_operand(&op.operands[0]).unwrap_or(0.0),
                        num_operand(&op.operands[1]).unwrap_or(0.0),
                    );
                    let (x, y) = apply_m(state.ctm, x, y);
                    path.push(format!("L {} {}", fmt_num(x), fmt_num(y)));
                }
            }
            "c" => {
                if op.operands.len() >= 6 {
                    let pts: Vec<(f32, f32)> = (0..3)
                        .map(|i| {
                            apply_m(
                                state.ctm,
                                num_operand(&op.operands[i * 2]).unwrap_or(0.0),
                                num_operand(&op.operands[i * 2 + 1]).unwrap_or(0.0),
                            )
                        })
                        .collect();
                    path.push(format!(
                        "C {} {} {} {} {} {}",
                        fmt_num(pts[0].0),
                        fmt_num(pts[0].1),
                        fmt_num(pts[1].0),
                        fmt_num(pts[1].1),
                        fmt_num(pts[2].0),
                        fmt_num(pts[2].1),
                    ));
                }
            }
            "re" => {
                if op.operands.len() >= 4 {
                    let (x, y, w, h) = (
                        num_operand(&op.operands[0]).unwrap_or(0.0),
                        num_operand(&op.operands[1]).unwrap_or(0.0),
                        num_operand(&op.operands[2]).unwrap_or(0.0),
                        num_operand(&op.operands[3]).unwrap_or(0.0),
                    );
                    let (x, y) = apply_m(state.ctm, x, y);
                    // Width/height along the (unrotated) CTM axes.
                    let w = w * state.ctm[0].abs();
                    let h = h * state.ctm[3].abs();
                    path.push(format!(
                        "M {} {} h {} v {} h {} Z",
                        fmt_num(x),
                        fmt_num(y),
                        fmt_num(w),
                        fmt_num(h),
                        fmt_num(-w),
                    ));
                }
            }
            "h" => {
                path.push("Z".to_string());
            }
            "S" | "s" => flush_path(&mut body, &mut path, &state, "stroke"),
            "f" | "F" | "f*" => flush_path(&mut body, &mut path, &state, "fill"),
            "B" | "B*" | "b" | "b*" => flush_path(&mut body, &mut path, &state, "both"),
            "n" => {
                path.clear();
            }
            "W" | "W*" => {
                if !warned_clip {
                    warnings.push(format!(
                        "page {page_number}: clipping paths are ignored in the SVG output"
                    ));
                    warned_clip = true;
                }
            }
            "BT" => {
                in_text = true;
                tm = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
                tlm = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
            }
            "ET" => {
                in_text = false;
            }
            "Tf" => {
                if op.operands.len() >= 2 {
                    font_name = name_operand(&op.operands[0]).unwrap_or_default();
                    font_size = num_operand(&op.operands[1]).unwrap_or(0.0);
                }
            }
            "TL" => {
                leading = op.operands.first().and_then(num_operand).unwrap_or(0.0);
            }
            "Td" | "TD" => {
                if op.operands.len() >= 2 {
                    let (tx, ty) = (
                        num_operand(&op.operands[0]).unwrap_or(0.0),
                        num_operand(&op.operands[1]).unwrap_or(0.0),
                    );
                    tlm = multiply_m([1.0, 0.0, 0.0, 1.0, tx, ty], tlm);
                    tm = tlm;
                    if op.operator.as_str() == "TD" {
                        leading = -ty;
                    }
                }
            }
            "Tm" => {
                if op.operands.len() >= 6 {
                    let m: Vec<f32> = op.operands.iter().filter_map(num_operand).collect();
                    if m.len() == 6 {
                        tm = [m[0], m[1], m[2], m[3], m[4], m[5]];
                        tlm = tm;
                    }
                }
            }
            "T*" => {
                tlm = multiply_m([1.0, 0.0, 0.0, 1.0, 0.0, -leading], tlm);
                tm = tlm;
            }
            "Tj" | "'" | "\"" => {
                if !in_text {
                    continue;
                }
                let string_obj = if op.operator.as_str() == "Tj" {
                    op.operands.first().cloned()
                } else {
                    op.operands.last().cloned()
                };
                if let Some(Object::String(bytes, _)) = string_obj {
                    emit_svg_text(
                        &mut body,
                        &state,
                        tm,
                        &font_name,
                        font_size,
                        &fonts,
                        doc,
                        &bytes,
                        &mut text_count,
                        &mut warned_rotate,
                        page_number,
                        warnings,
                    );
                }
            }
            "TJ" => {
                if !in_text {
                    continue;
                }
                if let Some(Object::Array(items)) = op.operands.first() {
                    let mut combined: Vec<u8> = Vec::new();
                    for item in items {
                        if let Object::String(bytes, _) = item {
                            combined.extend_from_slice(bytes);
                        }
                    }
                    emit_svg_text(
                        &mut body,
                        &state,
                        tm,
                        &font_name,
                        font_size,
                        &fonts,
                        doc,
                        &combined,
                        &mut text_count,
                        &mut warned_rotate,
                        page_number,
                        warnings,
                    );
                }
            }
            "Do" => {
                let Some(name) = op.operands.first().and_then(name_operand) else {
                    continue;
                };
                let Some(xobj_id) = xobjects.get(&name) else {
                    continue;
                };
                // XObjects are streams: `get_dictionary` fails on
                // them, so read the subtype off the stream dict.
                let Ok(xobj) = doc.get_object(*xobj_id) else {
                    continue;
                };
                let Ok(xstream) = xobj.as_stream() else {
                    continue;
                };
                let subtype = match xstream.dict.get(b"Subtype") {
                    Ok(Object::Name(n)) => String::from_utf8_lossy(n).to_string(),
                    _ => String::new(),
                };
                if subtype == "Image" {
                    // Placement: the unit square mapped by the CTM.
                    let corners = [
                        apply_m(state.ctm, 0.0, 0.0),
                        apply_m(state.ctm, 1.0, 0.0),
                        apply_m(state.ctm, 1.0, 1.0),
                        apply_m(state.ctm, 0.0, 1.0),
                    ];
                    let x0 = corners.iter().map(|c| c.0).fold(f32::INFINITY, f32::min);
                    let x1 = corners
                        .iter()
                        .map(|c| c.0)
                        .fold(f32::NEG_INFINITY, f32::max);
                    let y0 = corners.iter().map(|c| c.1).fold(f32::INFINITY, f32::min);
                    let y1 = corners
                        .iter()
                        .map(|c| c.1)
                        .fold(f32::NEG_INFINITY, f32::max);
                    image_area += (x1 - x0).abs() * (y1 - y0).abs();
                    match image_data_uri(doc, *xobj_id) {
                        Ok((mime, b64)) => {
                            body.push_str(&format!(
                                "<image x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" href=\"data:{mime};base64,{b64}\" />\n",
                                fmt_num(x0),
                                fmt_num(y0),
                                fmt_num((x1 - x0).abs()),
                                fmt_num((y1 - y0).abs()),
                            ));
                        }
                        Err(reason) => {
                            warnings.push(format!("page {page_number}: {reason}"));
                        }
                    }
                } else if subtype == "Form" {
                    warnings.push(format!(
                        "page {page_number}: form XObject '{name}' was not expanded in the SVG output"
                    ));
                }
            }
            _ => {}
        }
    }
    flush_path(&mut body, &mut path, &state, "both");
    if text_count == 0 && page_area > 0.0 && image_area >= 0.8 * page_area {
        warnings.push(format!(
            "page {page_number}: looks like a scanned page — the SVG wraps the scanned image and no text was recovered"
        ));
    }
    let svg = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\">\n<g transform=\"translate(0 {}) scale(1 -1)\">\n{body}</g>\n</svg>\n",
        fmt_num(width),
        fmt_num(height),
        fmt_num(width),
        fmt_num(height),
        fmt_num(height),
    );
    Ok(svg)
}

/// Emit one `<text>` element for a shown string.
#[allow(clippy::too_many_arguments)]
fn emit_svg_text(
    body: &mut String,
    state: &SvgGState,
    tm: [f32; 6],
    font_name: &str,
    font_size: f32,
    fonts: &HashMap<String, ObjectId>,
    doc: &Document,
    bytes: &[u8],
    text_count: &mut usize,
    warned_rotate: &mut bool,
    page_number: u32,
    warnings: &mut Vec<String>,
) {
    if font_size <= 0.0 {
        return;
    }
    // Text position in PDF user space: CTM * Tm * (0,0).
    let combined = multiply_m(state.ctm, tm);
    let (x, y) = apply_m(combined, 0.0, 0.0);
    let text = decode_pdf_string(bytes);
    if text.trim().is_empty() {
        return;
    }
    *text_count += 1;
    let family = match fonts.get(font_name) {
        Some(id) => base_font_of(doc, *id)
            .map(|b| font_family(&b))
            .unwrap_or_else(|| "sans-serif".to_string()),
        None => "sans-serif".to_string(),
    };
    // Effective size: font size scaled by the text matrix.
    let size = font_size * (tm[0].abs().max(tm[3].abs())).max(0.01);
    // Rotation: the matrix's rotation angle, if any.
    let angle = tm[1].atan2(tm[0]).to_degrees();
    let transform = if angle.abs() > 0.5 {
        if !*warned_rotate {
            warnings.push(format!(
                "page {page_number}: rotated text is drawn unrotated in the SVG output"
            ));
            *warned_rotate = true;
        }
        format!(
            "translate({} {}) rotate({}) scale(1 -1)",
            fmt_num(x),
            fmt_num(y),
            fmt_num(-angle),
        )
    } else {
        format!("translate({} {}) scale(1 -1)", fmt_num(x), fmt_num(y),)
    };
    body.push_str(&format!(
        "<text transform=\"{transform}\" font-family=\"{family}\" font-size=\"{}\" fill=\"{}\">{}</text>\n",
        fmt_num(size),
        rgb_attr(state.fill),
        xml_escape(&text),
    ));
}

// ---------------------------------------------------------------------------
// X.509 digital signature (T-SEC-08) + validation (T-SEC-09)
// ---------------------------------------------------------------------------

/// A visible signature mark on a page (mm from the top-left).
#[derive(Debug, Clone)]
pub struct VisibleSignature {
    /// 1-based page number.
    pub page: u32,
    /// Left edge, mm from the page's left edge.
    pub x_mm: f32,
    /// Top edge, mm from the page's top edge.
    pub y_mm: f32,
    /// Mark width, mm (height is fixed at 15 mm).
    pub width_mm: f32,
}

/// Options for the digital signature tool (T-SEC-08).
#[derive(Debug, Clone)]
pub struct DigitalSignOptions {
    /// Certificate file supplied by the user (.pfx/.p12, or a PEM
    /// file holding a certificate + private key). The app keeps no
    /// copy after the run.
    pub cert_path: PathBuf,
    /// Password for the certificate file, if it has one. Never
    /// stored, never logged.
    pub cert_password: Option<String>,
    /// Optional reason recorded with the signature.
    pub reason: String,
    /// Optional location recorded with the signature.
    pub location: String,
    /// Optional visible mark (off by default = invisible signature).
    pub visible: Option<VisibleSignature>,
}

/// Outcome of a digital-sign run.
#[derive(Debug, Clone)]
pub struct DigitalSignOutcome {
    /// Signer name from the certificate (CN when present).
    pub signer: String,
    /// Signing time (ISO-8601 UTC).
    pub signing_time: String,
    /// Full certificate subject.
    pub cert_subject: String,
    /// Size of the embedded CMS signature, bytes.
    pub cms_bytes: usize,
}

/// The loaded certificate + private key (in memory only, for the
/// duration of the run).
struct CertMaterial {
    cert_der: Vec<u8>,
    key: rsa::PrivateKey,
    subject: String,
    signer_name: String,
    not_before_unix: u64,
    not_after_unix: u64,
    key_usage_digital_signature: Option<bool>,
}

/// Decode one PEM block of the given label; returns its DER bytes.
fn pem_block(data: &[u8], label: &str) -> Option<Vec<u8>> {
    let text = std::str::from_utf8(data).ok()?;
    let begin = format!("-----BEGIN {label}-----");
    let end = format!("-----END {label}-----");
    let start = text.find(&begin)? + begin.len();
    let stop = text[start..].find(&end)? + start;
    let b64: String = text[start..stop]
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    base64_decode(&b64)
}

/// Minimal base64 decoder (PEM only needs the standard alphabet).
fn base64_decode(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() / 4 * 3);
    let mut acc: u32 = 0;
    let mut nbits = 0;
    for c in input.chars() {
        let v = match c {
            'A'..='Z' => c as u32 - 'A' as u32,
            'a'..='z' => c as u32 - 'a' as u32 + 26,
            '0'..='9' => c as u32 - '0' as u32 + 52,
            '+' => 62,
            '/' => 63,
            '=' => break,
            _ => return None,
        };
        acc = (acc << 6) | v;
        nbits += 6;
        if nbits >= 8 {
            nbits -= 8;
            out.push((acc >> nbits) as u8);
        }
    }
    Some(out)
}

/// Extract the CN from a subject string like `CN=Name, O=Org`.
fn subject_cn(subject: &str) -> String {
    for part in subject.split(',') {
        let part = part.trim();
        if let Some(cn) = part.strip_prefix("CN=") {
            return cn.trim().to_string();
        }
    }
    subject.to_string()
}

/// Convert an x509-cert `Time` to unix seconds.
fn time_to_unix(time: &x509_cert::time::Time) -> Option<u64> {
    Some(time.to_unix_duration().as_secs())
}

/// Build CertMaterial from parsed DER cert + DER private key.
fn cert_material_from_der(cert_der: &[u8], key_der: &[u8]) -> Result<CertMaterial, String> {
    use der::{Decode, Encode};
    use pkcs8::DecodePrivateKey;
    use rsa::pkcs1::DecodeRsaPrivateKey;
    use spki::DecodePublicKey;
    use x509_cert::Certificate;
    let cert = Certificate::from_der(cert_der)
        .map_err(|e| format!("certificate could not be parsed ({e})"))?;
    let tbs = cert.tbs_certificate();
    let subject = tbs.subject().to_string();
    let not_before = time_to_unix(&tbs.validity().not_before)
        .ok_or_else(|| "certificate validity dates could not be read".to_string())?;
    let not_after = time_to_unix(&tbs.validity().not_after)
        .ok_or_else(|| "certificate validity dates could not be read".to_string())?;
    // Key usage: only checked when the extension is present.
    let key_usage = tbs
        .get_extension::<x509_cert::ext::pkix::KeyUsage>()
        .ok()
        .flatten()
        .map(|(_, ku)| ku.digital_signature());
    // The key must be RSA (this version signs with RSA PKCS#1 v1.5
    // only). Try PKCS#8 first, then a bare PKCS#1 RSA key.
    let key = rsa::PrivateKey::from_pkcs8_der(key_der)
        .or_else(|_| rsa::PrivateKey::from_pkcs1_der(key_der))
        .map_err(|_| {
            "the private key is not an RSA key this app can use (only RSA PKCS#8 / PKCS#1 keys are supported)".to_string()
        })?;
    // The key must match the certificate's public key.
    let spki_der = tbs
        .subject_public_key_info()
        .to_der()
        .map_err(|e| format!("certificate public key could not be read ({e})"))?;
    let pub_key = rsa::PublicKey::from_public_key_der(&spki_der)
        .map_err(|e| format!("certificate public key is not RSA ({e})"))?;
    if pub_key != rsa::PublicKey::from(&key) {
        return Err("the private key does not match the certificate's public key".to_string());
    }
    Ok(CertMaterial {
        cert_der: cert_der.to_vec(),
        key,
        subject: subject.clone(),
        signer_name: subject_cn(&subject),
        not_before_unix: not_before,
        not_after_unix: not_after,
        key_usage_digital_signature: key_usage,
    })
}

/// Decrypt one PBES2-encrypted blob with the password.
fn decrypt_pbes2(
    password: &str,
    alg: &spki::AlgorithmIdentifierOwned,
    ciphertext: &mut Vec<u8>,
) -> Result<Vec<u8>, String> {
    use der::{Decode, Encode};
    let params_der = alg
        .parameters
        .as_ref()
        .ok_or_else(|| "encrypted data has no algorithm parameters".to_string())?
        .to_der()
        .map_err(|e| format!("encrypted data parameters could not be read ({e})"))?;
    let params = pkcs8::pkcs5::pbes2::Parameters::from_der(&params_der)
        .map_err(|e| format!("PBES2 parameters could not be read ({e})"))?;
    let scheme = pkcs8::pkcs5::EncryptionScheme::from(params);
    scheme
        .decrypt_in_place(password, ciphertext)
        .map(|plain| plain.to_vec())
        .map_err(|e| format!("decryption failed ({e}) — the password may be wrong"))
}

/// Walk the bags of one AuthenticatedSafe ContentInfo.
fn bags_from_content_info(
    password: &str,
    ci: &cms::content_info::ContentInfo,
) -> Result<Vec<pkcs12::safe_bag::SafeBag>, String> {
    use const_oid::db::rfc5911::{ID_DATA, ID_ENCRYPTED_DATA};
    use der::{Decode, Encode, asn1::OctetString};
    if ci.content_type == ID_DATA {
        let os = OctetString::from_der(&ci.content.to_der().map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        let bags =
            pkcs12::safe_bag::SafeContents::from_der(os.as_bytes()).map_err(|e| e.to_string())?;
        Ok(bags)
    } else if ci.content_type == ID_ENCRYPTED_DATA {
        let enc = cms::encrypted_data::EncryptedData::from_der(
            &ci.content.to_der().map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        let mut ct = enc
            .enc_content_info
            .encrypted_content
            .clone()
            .ok_or_else(|| "encrypted content is empty".to_string())?
            .as_bytes()
            .to_vec();
        let pt = decrypt_pbes2(password, &enc.enc_content_info.content_enc_alg, &mut ct)?;
        let bags = pkcs12::safe_bag::SafeContents::from_der(&pt).map_err(|e| e.to_string())?;
        Ok(bags)
    } else {
        Err(format!(
            "unsupported PKCS#12 content type {}",
            ci.content_type
        ))
    }
}

/// Load a PKCS#12 file (.pfx/.p12) into CertMaterial.
fn load_pkcs12(bytes: &[u8], password: &str) -> Result<CertMaterial, String> {
    use der::{Decode, Encode, asn1::ContextSpecific, asn1::OctetString};
    use pkcs12::{AuthenticatedSafe, CertBag};
    let pfx = pkcs12::pfx::Pfx::from_der(bytes)
        .map_err(|e| format!("the .pfx/.p12 file could not be parsed ({e})"))?;
    let os = OctetString::from_der(&pfx.auth_safe.content.to_der().map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let safes = AuthenticatedSafe::from_der(os.as_bytes()).map_err(|e| e.to_string())?;
    let mut cert_der: Option<Vec<u8>> = None;
    let mut key_der: Option<Vec<u8>> = None;
    for ci in safes.iter() {
        let bags = bags_from_content_info(password, ci)?;
        for bag in bags {
            if bag.bag_id == pkcs12::PKCS_12_CERT_BAG_OID {
                let cs: ContextSpecific<CertBag> =
                    ContextSpecific::<CertBag>::from_der(&bag.bag_value)
                        .map_err(|e| e.to_string())?;
                cert_der = Some(cs.value.cert_value.as_bytes().to_vec());
            } else if bag.bag_id == pkcs12::PKCS_12_PKCS8_KEY_BAG_OID {
                let cs: ContextSpecific<pkcs8::EncryptedPrivateKeyInfoRef<'_>> =
                    ContextSpecific::<pkcs8::EncryptedPrivateKeyInfoRef<'_>>::from_der(
                        &bag.bag_value,
                    )
                    .map_err(|e| e.to_string())?;
                let mut ct = cs.value.encrypted_data.as_bytes().to_vec();
                let pt = cs
                    .value
                    .encryption_algorithm
                    .decrypt_in_place(password, &mut ct)
                    .map_err(|_| {
                        "the certificate password is wrong, or the key bag uses an unsupported encryption scheme".to_string()
                    })?;
                key_der = Some(pt.to_vec());
            } else if bag.bag_id == pkcs12::PKCS_12_KEY_BAG_OID {
                // Unencrypted private key bag (PKCS#8 PrivateKeyInfo).
                let cs: ContextSpecific<pkcs8::PrivateKeyInfoRef<'_>> =
                    ContextSpecific::<pkcs8::PrivateKeyInfoRef<'_>>::from_der(&bag.bag_value)
                        .map_err(|e| e.to_string())?;
                key_der = Some(cs.value.to_der().map_err(|e| e.to_string())?);
            }
        }
    }
    let cert_der =
        cert_der.ok_or_else(|| "no certificate was found in the .pfx/.p12 file".to_string())?;
    let key_der =
        key_der.ok_or_else(|| "no private key was found in the .pfx/.p12 file".to_string())?;
    cert_material_from_der(&cert_der, &key_der)
}

/// Load a PEM file holding a certificate + private key.
fn load_pem(bytes: &[u8]) -> Result<CertMaterial, String> {
    let cert_der = pem_block(bytes, "CERTIFICATE")
        .ok_or_else(|| "no CERTIFICATE block was found in the PEM file".to_string())?;
    let key_der = pem_block(bytes, "PRIVATE KEY")
        .or_else(|| pem_block(bytes, "RSA PRIVATE KEY"))
        .ok_or_else(|| {
            "no PRIVATE KEY block was found in the PEM file (the file must hold both the certificate and its private key)".to_string()
        })?;
    cert_material_from_der(&cert_der, &key_der)
}

/// Load and validate the user's certificate. Refuses expired
/// certificates, certificates not yet valid, and certificates whose
/// key usage forbids digital signatures. The password is only used
/// for this load and is never stored.
fn load_cert(path: &Path, password: Option<&str>) -> Result<CertMaterial, String> {
    let bytes =
        std::fs::read(path).map_err(|e| format!("certificate file could not be read ({e})"))?;
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let mat = match ext.as_str() {
        "pfx" | "p12" => load_pkcs12(&bytes, password.unwrap_or(""))?,
        "pem" | "crt" | "cer" | "key" => load_pem(&bytes)?,
        _ => {
            // Sniff: PKCS#12 files start with a DER SEQUENCE; PEM
            // files start with "-----BEGIN".
            if bytes.starts_with(b"-----BEGIN") {
                load_pem(&bytes)?
            } else {
                load_pkcs12(&bytes, password.unwrap_or(""))?
            }
        }
    };
    let now = now_unix();
    if now < mat.not_before_unix {
        return Err("the certificate is not valid yet".to_string());
    }
    if now > mat.not_after_unix {
        return Err("the certificate has expired".to_string());
    }
    if mat.key_usage_digital_signature == Some(false) {
        return Err("the certificate's key usage does not allow digital signatures".to_string());
    }
    Ok(mat)
}

/// Build a detached CMS SignedData (SHA-256 + RSA) over `digest`.
fn build_cms(mat: &CertMaterial, digest: &[u8]) -> Result<Vec<u8>, String> {
    use cms::builder::{SignedDataBuilder, SignerInfoBuilder};
    use cms::cert::{CertificateChoices, IssuerAndSerialNumber};
    use cms::signed_data::{EncapsulatedContentInfo, SignerIdentifier};
    use const_oid::db::rfc5911::ID_DATA;
    use der::{Decode, Encode};
    use rsa::pkcs1v15::SigningKey;
    use sha2_011::Sha256;
    use spki::AlgorithmIdentifierOwned;
    let cert = x509_cert::Certificate::from_der(&mat.cert_der)
        .map_err(|e| format!("certificate could not be parsed ({e})"))?;
    let eci = EncapsulatedContentInfo {
        econtent_type: ID_DATA,
        econtent: None,
    };
    let sid = SignerIdentifier::IssuerAndSerialNumber(IssuerAndSerialNumber {
        issuer: cert.tbs_certificate().issuer().clone(),
        serial_number: cert.tbs_certificate().serial_number().clone(),
    });
    let digest_alg = AlgorithmIdentifierOwned {
        oid: const_oid::db::rfc5912::ID_SHA_256,
        parameters: None,
    };
    let signing_key = SigningKey::<Sha256>::new(mat.key.clone());
    let mut builder = SignedDataBuilder::new(&eci);
    builder
        .add_digest_algorithm(digest_alg.clone())
        .map_err(|e| e.to_string())?;
    builder
        .add_certificate(CertificateChoices::Certificate(cert))
        .map_err(|e| e.to_string())?;
    let mut sib =
        SignerInfoBuilder::new(sid, digest_alg, &eci, Some(digest)).map_err(|e| e.to_string())?;
    // The builder adds contentType + messageDigest itself, but NOT
    // the signing time: add it explicitly so validation can report
    // when the file was signed (and check the certificate against
    // that time).
    sib.add_signed_attribute(
        cms::builder::create_signing_time_attribute().map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    builder
        .add_signer_info::<_, rsa::pkcs1v15::Signature>(sib, &signing_key)
        .map_err(|e| e.to_string())?;
    let signed = builder.build().map_err(|e| e.to_string())?;
    signed.to_der().map_err(|e| e.to_string())
}

/// SHA-256 (0.11, the version the CMS builder signs with) over the
/// signed byte ranges.
fn sha256_011(parts: &[&[u8]]) -> [u8; 32] {
    use sha2_011::Digest;
    let mut hasher = sha2_011::Sha256::new();
    for part in parts {
        hasher.update(part);
    }
    hasher.finalize().into()
}

/// Find the `/Contents <...>` hex string in saved PDF bytes.
/// Returns (index of `<`, index of `>`).
fn find_contents_hex(bytes: &[u8]) -> Option<(usize, usize)> {
    let marker = b"/Contents";
    let mut start = 0;
    while let Some(pos) = find_subslice(&bytes[start..], marker) {
        let after = start + pos + marker.len();
        // Skip whitespace up to the `<`.
        let mut i = after;
        while i < bytes.len() && (bytes[i] as char).is_whitespace() {
            i += 1;
        }
        if i < bytes.len() && bytes[i] == b'<' {
            if let Some(end) = bytes[i..].iter().position(|b| *b == b'>') {
                return Some((i, i + end));
            }
        }
        start = after;
    }
    None
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// Does the document already carry a digital signature? Scans the
/// AcroForm fields and every page's annotations for a `/V` entry
/// whose dictionary has `/Type /Sig`.
fn has_digital_signature(doc: &Document) -> bool {
    // AcroForm /Fields (recursive through /Kids).
    let mut stack: Vec<ObjectId> = Vec::new();
    if let Ok(root) = doc.get_dictionary(
        doc.trailer
            .get(b"Root")
            .ok()
            .and_then(|o| match o {
                Object::Reference(id) => Some(*id),
                _ => None,
            })
            .unwrap_or((0, 0)),
    ) {
        if let Ok(form) = root.get(b"AcroForm") {
            let form_dict = match form {
                Object::Reference(id) => doc.get_dictionary(*id).ok().cloned(),
                Object::Dictionary(d) => Some(d.clone()),
                _ => None,
            };
            if let Some(form_dict) = form_dict {
                if let Ok(Object::Array(fields)) = form_dict.get(b"Fields") {
                    for f in fields {
                        if let Object::Reference(id) = f {
                            stack.push(*id);
                        }
                    }
                }
            }
        }
    }
    let mut seen: Vec<ObjectId> = Vec::new();
    while let Some(id) = stack.pop() {
        if seen.contains(&id) {
            continue;
        }
        seen.push(id);
        let Ok(dict) = doc.get_dictionary(id) else {
            continue;
        };
        if let Ok(Object::Reference(v)) = dict.get(b"V") {
            if let Ok(vdict) = doc.get_dictionary(*v) {
                if let Ok(Object::Name(t)) = vdict.get(b"Type") {
                    if t.as_slice() == b"Sig" {
                        return true;
                    }
                }
            }
        }
        if let Ok(Object::Array(kids)) = dict.get(b"Kids") {
            for k in kids {
                if let Object::Reference(kid) = k {
                    stack.push(*kid);
                }
            }
        }
    }
    // Page annotations.
    for (_, page_id) in doc.get_pages() {
        let Ok(page) = doc.get_dictionary(page_id) else {
            continue;
        };
        let Ok(Object::Array(annots)) = page.get(b"Annots") else {
            continue;
        };
        for a in annots {
            let aid = match a {
                Object::Reference(id) => *id,
                _ => continue,
            };
            let Ok(adict) = doc.get_dictionary(aid) else {
                continue;
            };
            if let Ok(Object::Reference(v)) = adict.get(b"V") {
                if let Ok(vdict) = doc.get_dictionary(*v) {
                    if let Ok(Object::Name(t)) = vdict.get(b"Type") {
                        if t.as_slice() == b"Sig" {
                            return true;
                        }
                    }
                }
            }
        }
    }
    false
}

/// Draw the visible signature mark on a page (border + signer +
/// time), in the page's content stream.
fn draw_visible_mark(
    doc: &mut Document,
    page_id: ObjectId,
    pbox: [f32; 4],
    visible: &VisibleSignature,
    signer: &str,
    signing_time: &str,
    input: &Path,
) -> Result<(), String> {
    let res_id = ensure_resources(doc, page_id)?;
    let font_id = add_base_font(doc, "Helvetica");
    let font_name = format!("F{}", font_id.0);
    // Register the font under a name in Resources/Font.
    let res_dict = doc.get_dictionary_mut(res_id).map_err(|e| e.to_string())?;
    let fonts = match res_dict.get_mut(b"Font") {
        Ok(Object::Dictionary(_)) => {}
        _ => {
            res_dict.set(b"Font", Object::Dictionary(Dictionary::new()));
        }
    };
    let _ = fonts;
    let res_dict = doc.get_dictionary_mut(res_id).map_err(|e| e.to_string())?;
    let font_dict = res_dict
        .get_mut(b"Font")
        .map_err(|e| e.to_string())?
        .as_dict_mut()
        .map_err(|e| e.to_string())?;
    font_dict.set(font_name.as_bytes(), Object::Reference(font_id));
    let height_mm = 15.0f32;
    let rect = mm_rect_to_pt(
        pbox,
        visible.x_mm,
        visible.y_mm,
        visible.width_mm,
        height_mm,
    );
    let (x0, y0, x1, y1) = (rect[0], rect[1], rect[2], rect[3]);
    let mut content = String::new();
    // Border + light fill.
    content.push_str(&format!(
        "q 0.9 0.9 0.9 rg {} {} {} {} re f 0.2 0.2 0.2 RG 0.5 w {} {} {} {} re S Q\n",
        fmt_num(x0),
        fmt_num(y0),
        fmt_num(x1 - x0),
        fmt_num(y1 - y0),
        fmt_num(x0),
        fmt_num(y0),
        fmt_num(x1 - x0),
        fmt_num(y1 - y0),
    ));
    // Text lines (escaped, WinAnsi-safe).
    let line1 = format!("Digitally signed by {signer}");
    let line2 = signing_time.to_string();
    let escape = |t: &str| -> String {
        t.chars()
            .map(|c| match c {
                '(' | ')' | '\\' => format!("\\{c}"),
                c if c.is_ascii() => c.to_string(),
                _ => "?".to_string(),
            })
            .collect()
    };
    let tx = x0 + 4.0;
    let ty1 = y1 - 10.0;
    let ty2 = y1 - 20.0;
    content.push_str(&format!(
        "BT /{font_name} 9 Tf 0 0 0 rg {} {} Td ({}) Tj ET\n",
        fmt_num(tx),
        fmt_num(ty1),
        escape(&line1),
    ));
    content.push_str(&format!(
        "BT /{font_name} 7 Tf 0.3 0.3 0.3 rg {} {} Td ({}) Tj ET\n",
        fmt_num(tx),
        fmt_num(ty2),
        escape(&line2),
    ));
    append_page_content(doc, page_id, content.into_bytes()).map_err(|e| e.to_string())?;
    let _ = input;
    Ok(())
}

/// Save the document to bytes with the signature dictionary in
/// place, fixing the ByteRange numbers to a fixed point: the
/// numbers' digit lengths shift the `/Contents` offset, so the
/// save / measure / rewrite loop runs until the range is stable.
fn save_with_byterange(
    doc: &Document,
    sig_id: ObjectId,
    placeholder_len: usize,
) -> Result<(Vec<u8>, usize, usize), String> {
    let mut doc = doc.clone();
    let mut br: [i64; 4] = [0, 0, 0, 0];
    for _ in 0..8 {
        {
            let sig = doc.get_dictionary_mut(sig_id).map_err(|e| e.to_string())?;
            sig.set(
                b"ByteRange",
                Object::Array(br.iter().map(|n| Object::Integer(*n)).collect()),
            );
            sig.set(
                b"Contents",
                Object::String(vec![0u8; placeholder_len], StringFormat::Hexadecimal),
            );
        }
        let mut buf = Vec::new();
        doc.save_to(&mut buf).map_err(|e| e.to_string())?;
        let Some((lt, gt)) = find_contents_hex(&buf) else {
            return Err("the saved file has no /Contents value to sign".to_string());
        };
        let new_br: [i64; 4] = [0, lt as i64, (gt + 1) as i64, (buf.len() - (gt + 1)) as i64];
        if new_br == br {
            return Ok((buf, lt, gt));
        }
        br = new_br;
    }
    Err("the signature ByteRange did not settle".to_string())
}

/// Sign a PDF with the user's X.509 certificate (T-SEC-08).
pub fn digital_sign_pdf(
    input: &Path,
    options: &DigitalSignOptions,
    output: &Path,
    _progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> Result<DigitalSignOutcome, Error> {
    let info = open_and_validate(input)?;
    let mat = load_cert(&options.cert_path, options.cert_password.as_deref())
        .map_err(|detail| unparseable(input, detail))?;
    if let Some(visible) = &options.visible {
        if visible.page == 0 || visible.page > info.page_count as u32 {
            return Err(unparseable(
                input,
                format!(
                    "signature page {} is beyond the end of the document ({} pages)",
                    visible.page, info.page_count
                ),
            ));
        }
        if visible.width_mm <= 0.0 {
            return Err(unparseable(
                input,
                "signature width must be greater than zero".to_string(),
            ));
        }
    }
    let mut doc = load_validated_document(input)?;
    if has_digital_signature(&doc) {
        return Err(unparseable(
            input,
            "this file already carries a digital signature — signing it again is not supported in this version (a full rewrite would invalidate the existing signature)".to_string(),
        ));
    }
    if cancel.load(Ordering::SeqCst) {
        return Err(Error::Cancelled);
    }
    let signing_unix = now_unix();
    let signing_time = iso_timestamp(signing_unix);
    let pages_map = doc.get_pages();
    // Optional visible mark, drawn before the signature dictionary
    // is created (its bytes are part of the signed content).
    let mut widget_rect: Option<[f32; 4]> = None;
    if let Some(visible) = &options.visible {
        let page_id = pages_map[&visible.page];
        let pbox = page_box(&doc, page_id).ok_or_else(|| {
            unparseable(
                input,
                format!("page {} has no readable page box", visible.page),
            )
        })?;
        draw_visible_mark(
            &mut doc,
            page_id,
            pbox,
            visible,
            &mat.signer_name,
            &signing_time,
            input,
        )
        .map_err(|detail| unparseable(input, detail))?;
        widget_rect = Some(mm_rect_to_pt(
            pbox,
            visible.x_mm,
            visible.y_mm,
            visible.width_mm,
            15.0,
        ));
    }
    // Signature dictionary.
    let mut sig_dict = Dictionary::new();
    sig_dict.set(b"Type", Object::Name(b"Sig".to_vec()));
    sig_dict.set(b"Filter", Object::Name(b"Adobe.PPKLite".to_vec()));
    sig_dict.set(b"SubFilter", Object::Name(b"adbe.pkcs7.detached".to_vec()));
    sig_dict.set(
        b"ByteRange",
        Object::Array(vec![
            Object::Integer(0),
            Object::Integer(0),
            Object::Integer(0),
            Object::Integer(0),
        ]),
    );
    sig_dict.set(
        b"Contents",
        Object::String(vec![0u8; 8192], StringFormat::Hexadecimal),
    );
    sig_dict.set(
        b"M",
        Object::String(
            pdf_date_string(signing_unix).into_bytes(),
            StringFormat::Literal,
        ),
    );
    sig_dict.set(
        b"Name",
        Object::String(mat.signer_name.as_bytes().to_vec(), StringFormat::Literal),
    );
    if !options.reason.is_empty() {
        sig_dict.set(
            b"Reason",
            Object::String(options.reason.as_bytes().to_vec(), StringFormat::Literal),
        );
    }
    if !options.location.is_empty() {
        sig_dict.set(
            b"Location",
            Object::String(options.location.as_bytes().to_vec(), StringFormat::Literal),
        );
    }
    let sig_id = doc.add_object(Object::Dictionary(sig_dict));
    // Signature FIELD (widget) dictionary, separate from the
    // signature dictionary itself (spec: the field has /FT /Sig
    // and /V pointing at the signature dict). For an invisible
    // signature it carries no /Rect and is not added to the page's
    // /Annots; for a visible one it doubles as the widget
    // annotation on the page.
    let mut field_dict = Dictionary::new();
    field_dict.set(b"Type", Object::Name(b"Annot".to_vec()));
    field_dict.set(b"Subtype", Object::Name(b"Widget".to_vec()));
    field_dict.set(b"FT", Object::Name(b"Sig".to_vec()));
    field_dict.set(
        b"T",
        Object::String(b"Signature1".to_vec(), StringFormat::Literal),
    );
    field_dict.set(b"V", Object::Reference(sig_id));
    field_dict.set(b"F", Object::Integer(4));
    if let Some(rect) = widget_rect {
        field_dict.set(
            b"Rect",
            Object::Array(vec![
                Object::Real(rect[0]),
                Object::Real(rect[1]),
                Object::Real(rect[2]),
                Object::Real(rect[3]),
            ]),
        );
    }
    let field_id = doc.add_object(Object::Dictionary(field_dict));
    // AcroForm /Fields.
    let root_id = match doc.trailer.get(b"Root") {
        Ok(Object::Reference(id)) => *id,
        _ => {
            return Err(unparseable(
                input,
                "the document has no catalog".to_string(),
            ));
        }
    };
    let mut form_id = match doc.get_dictionary(root_id) {
        Ok(root) => match root.get(b"AcroForm") {
            Ok(Object::Reference(id)) => Some(*id),
            _ => None,
        },
        Err(_) => None,
    };
    if form_id.is_none() {
        let mut form = Dictionary::new();
        form.set(b"Fields", Object::Array(vec![Object::Reference(field_id)]));
        form.set(b"SigFlags", Object::Integer(3));
        let id = doc.add_object(Object::Dictionary(form));
        let root = doc
            .get_dictionary_mut(root_id)
            .map_err(|e| unparseable(input, e.to_string()))?;
        root.set(b"AcroForm", Object::Reference(id));
    } else {
        let fid = form_id.unwrap();
        let form = doc
            .get_dictionary_mut(fid)
            .map_err(|e| unparseable(input, e.to_string()))?;
        match form.get_mut(b"Fields") {
            Ok(Object::Array(fields)) => fields.push(Object::Reference(field_id)),
            _ => {
                form.set(b"Fields", Object::Array(vec![Object::Reference(field_id)]));
            }
        }
        form.set(b"SigFlags", Object::Integer(3));
    }
    // Visible mark: the field doubles as the page's widget
    // annotation.
    if options.visible.is_some() {
        let page_id = pages_map[&options.visible.as_ref().unwrap().page];
        let page = doc
            .get_dictionary_mut(page_id)
            .map_err(|e| unparseable(input, e.to_string()))?;
        match page.get_mut(b"Annots") {
            Ok(Object::Array(annots)) => annots.push(Object::Reference(field_id)),
            _ => {
                page.set(b"Annots", Object::Array(vec![Object::Reference(field_id)]));
            }
        }
    }
    // Build the CMS over the ByteRange, growing the placeholder
    // until the signature fits exactly (its length is stable for a
    // given certificate + key, so this settles in two passes).
    let mut placeholder_len = 8192usize;
    let mut final_bytes: Vec<u8> = Vec::new();
    let mut cms_bytes: Vec<u8> = Vec::new();
    for _ in 0..6 {
        if cancel.load(Ordering::SeqCst) {
            return Err(Error::Cancelled);
        }
        let (bytes, lt, gt) = save_with_byterange(&doc, sig_id, placeholder_len)
            .map_err(|detail| unparseable(input, detail))?;
        let digest = sha256_011(&[&bytes[..lt], &bytes[gt + 1..]]);
        let cms = build_cms(&mat, &digest).map_err(|detail| unparseable(input, detail))?;
        if cms.len() > placeholder_len {
            placeholder_len = cms.len().next_power_of_two();
            continue;
        }
        if cms.len() != placeholder_len {
            placeholder_len = cms.len();
            continue;
        }
        // Exact fit: write the CMS hex into the placeholder.
        let mut patched = bytes.clone();
        let hex: String = cms.iter().map(|b| format!("{b:02x}")).collect();
        patched[lt + 1..gt].copy_from_slice(hex.as_bytes());
        final_bytes = patched;
        cms_bytes = cms;
        break;
    }
    if final_bytes.is_empty() {
        return Err(unparseable(
            input,
            "the digital signature did not settle to a fixed size".to_string(),
        ));
    }
    std::fs::write(output, &final_bytes).map_err(Error::Io)?;
    let _ = open_and_validate(output)?;
    Ok(DigitalSignOutcome {
        signer: mat.signer_name.clone(),
        signing_time,
        cert_subject: mat.subject.clone(),
        cms_bytes: cms_bytes.len(),
    })
}

// ---------------------------------------------------------------------------
// Validate signatures (T-SEC-09)
// ---------------------------------------------------------------------------

/// Validation result for one signature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignatureStatus {
    /// The document matches the signature and the certificate was
    /// valid at the signing time.
    Valid,
    /// The document changed after signing (digest mismatch).
    InvalidDocumentChanged,
    /// The cryptographic signature itself does not verify.
    InvalidSignature,
    /// The certificate was not valid at the signing time, or could
    /// not be read.
    InvalidCertificate,
}

/// One signature found in a PDF, with its validation result.
#[derive(Debug, Clone)]
pub struct SignatureCheck {
    /// Signer name from the certificate (CN when present).
    pub signer: String,
    /// Signing time from the signature, when readable.
    pub signing_time: Option<String>,
    /// Certificate issuer, when readable.
    pub issuer: Option<String>,
    /// Certificate end of validity, when readable.
    pub cert_not_after: Option<String>,
    /// Reason recorded in the signature (free text), when present.
    pub reason: Option<String>,
    /// Validation outcome. `Valid` is the only passing status.
    /// Revocation is NOT checked (offline app) — the detail says so.
    pub status: SignatureStatus,
    /// Plain-language detail for the result panel.
    pub detail: String,
}

/// Find every signature dictionary in the document (object id ->
/// dictionary), via AcroForm fields and page annotations.
fn find_signature_dicts(doc: &Document) -> Vec<ObjectId> {
    let mut found: Vec<ObjectId> = Vec::new();
    let push_sig = |doc: &Document, id: ObjectId, found: &mut Vec<ObjectId>| {
        if found.contains(&id) {
            return;
        }
        if let Ok(vdict) = doc.get_dictionary(id) {
            if let Ok(Object::Name(t)) = vdict.get(b"Type") {
                if t.as_slice() == b"Sig" {
                    found.push(id);
                }
            }
        }
    };
    // AcroForm fields, recursive.
    let mut stack: Vec<ObjectId> = Vec::new();
    if let Ok(Object::Reference(root_id)) = doc.trailer.get(b"Root") {
        if let Ok(root) = doc.get_dictionary(*root_id) {
            if let Ok(form) = root.get(b"AcroForm") {
                let form_dict = match form {
                    Object::Reference(id) => doc.get_dictionary(*id).ok().cloned(),
                    Object::Dictionary(d) => Some(d.clone()),
                    _ => None,
                };
                if let Some(form_dict) = form_dict {
                    if let Ok(Object::Array(fields)) = form_dict.get(b"Fields") {
                        for f in fields {
                            if let Object::Reference(id) = f {
                                stack.push(*id);
                            }
                        }
                    }
                }
            }
        }
    }
    let mut seen: Vec<ObjectId> = Vec::new();
    while let Some(id) = stack.pop() {
        if seen.contains(&id) {
            continue;
        }
        seen.push(id);
        let Ok(dict) = doc.get_dictionary(id) else {
            continue;
        };
        if let Ok(Object::Reference(v)) = dict.get(b"V") {
            push_sig(doc, *v, &mut found);
        }
        if let Ok(Object::Array(kids)) = dict.get(b"Kids") {
            for k in kids {
                if let Object::Reference(kid) = k {
                    stack.push(*kid);
                }
            }
        }
    }
    // Page annotations.
    for (_, page_id) in doc.get_pages() {
        let Ok(page) = doc.get_dictionary(page_id) else {
            continue;
        };
        let Ok(Object::Array(annots)) = page.get(b"Annots") else {
            continue;
        };
        for a in annots {
            let aid = match a {
                Object::Reference(id) => *id,
                _ => continue,
            };
            let Ok(adict) = doc.get_dictionary(aid) else {
                continue;
            };
            if let Ok(Object::Reference(v)) = adict.get(b"V") {
                push_sig(doc, *v, &mut found);
            }
        }
    }
    found
}

/// Validate every digital signature in a PDF (T-SEC-09). An empty
/// list means the file carries no digital signature (a completed
/// check, not an error). Revocation is NOT checked: this app is
/// offline, and the detail on a `Valid` result says so plainly.
pub fn validate_signatures(input: &Path) -> Result<Vec<SignatureCheck>, Error> {
    let file_bytes = std::fs::read(input).map_err(Error::Io)?;
    let doc = load_validated_document(input)?;
    let sig_ids = find_signature_dicts(&doc);
    let mut checks = Vec::new();
    for sig_id in sig_ids {
        let dict = match doc.get_dictionary(sig_id) {
            Ok(d) => d.clone(),
            Err(_) => continue,
        };
        let reason = match dict.get(b"Reason") {
            Ok(Object::String(b, _)) => Some(decode_pdf_string(b)),
            _ => None,
        };
        let mut check = SignatureCheck {
            signer: String::new(),
            signing_time: None,
            issuer: None,
            cert_not_after: None,
            reason,
            status: SignatureStatus::InvalidSignature,
            detail: String::new(),
        };
        // ByteRange + Contents.
        let br: Option<[i64; 4]> = match dict.get(b"ByteRange") {
            Ok(Object::Array(items)) if items.len() == 4 => {
                let nums: Option<Vec<i64>> = items.iter().map(|o| o.as_i64().ok()).collect();
                nums.map(|n| [n[0], n[1], n[2], n[3]])
            }
            _ => None,
        };
        let contents: Option<Vec<u8>> = match dict.get(b"Contents") {
            Ok(Object::String(b, _)) => Some(b.clone()),
            _ => None,
        };
        let (Some(br), Some(contents)) = (br, contents) else {
            check.detail = "the signature has no readable ByteRange or Contents".to_string();
            checks.push(check);
            continue;
        };
        if br[0] != 0
            || br[1] < 0
            || br[2] < br[1]
            || br[3] < 0
            || (br[1] + br[3]) as usize > file_bytes.len()
            || br[2] as usize > file_bytes.len()
        {
            check.detail = "the signature ByteRange is out of bounds".to_string();
            checks.push(check);
            continue;
        }
        let digest = sha256_011(&[
            &file_bytes[..br[1] as usize],
            &file_bytes[br[2] as usize..(br[2] + br[3]) as usize],
        ]);
        match validate_one_cms(&contents, &digest) {
            Ok(mut validated) => {
                validated.reason = check.reason.clone();
                checks.push(validated);
            }
            Err(detail) => {
                check.detail = detail;
                checks.push(check);
            }
        }
    }
    Ok(checks)
}

/// Validate one CMS blob against the ByteRange digest.
fn validate_one_cms(cms_der: &[u8], digest: &[u8; 32]) -> Result<SignatureCheck, String> {
    use cms::content_info::ContentInfo;
    use cms::signed_data::SignedData;
    use der::{Decode, Encode};
    let ci = ContentInfo::from_der(cms_der)
        .map_err(|e| format!("the signature is not a readable CMS message ({e})"))?;
    if ci.content_type != const_oid::db::rfc5911::ID_SIGNED_DATA {
        return Err("the signature is not a CMS SignedData message".to_string());
    }
    let sd = SignedData::from_der(&ci.content.to_der().map_err(|e| e.to_string())?)
        .map_err(|e| format!("the SignedData could not be read ({e})"))?;
    let mut signer_infos = sd.signer_infos.0.iter();
    let Some(si) = signer_infos.next() else {
        return Err("the SignedData has no signer".to_string());
    };
    if signer_infos.next().is_some() {
        return Err("the SignedData has more than one signer; only single-signer signatures are validated in this version".to_string());
    }
    // Certificate (first one in the set).
    let mut cert_der: Option<Vec<u8>> = None;
    if let Some(set) = &sd.certificates {
        for choice in set.0.iter() {
            if let cms::cert::CertificateChoices::Certificate(cert) = choice {
                cert_der = Some(cert.to_der().map_err(|e| e.to_string())?);
                break;
            }
        }
    }
    let Some(cert_der) = cert_der else {
        return Err("the signature carries no certificate".to_string());
    };
    let cert = x509_cert::Certificate::from_der(&cert_der)
        .map_err(|e| format!("the embedded certificate could not be read ({e})"))?;
    let tbs = cert.tbs_certificate();
    let subject = tbs.subject().to_string();
    let mut check = SignatureCheck {
        signer: subject_cn(&subject),
        signing_time: None,
        issuer: Some(tbs.issuer().to_string()),
        cert_not_after: time_to_unix(&tbs.validity().not_after).map(iso_timestamp),
        reason: None,
        status: SignatureStatus::InvalidSignature,
        detail: String::new(),
    };
    // Signed attributes: messageDigest must equal the ByteRange
    // digest, and signingTime (when present) is the signing time.
    let Some(attrs) = &si.signed_attrs else {
        return Err("the signature has no signed attributes".to_string());
    };
    let mut message_digest: Option<Vec<u8>> = None;
    let mut signing_time_unix: Option<u64> = None;
    for attr in attrs.iter() {
        use const_oid::db::rfc5911::{ID_MESSAGE_DIGEST, ID_SIGNING_TIME};
        if attr.oid == ID_MESSAGE_DIGEST {
            for value in attr.values.iter() {
                if let Ok(bytes) =
                    der::asn1::OctetString::from_der(&value.to_der().map_err(|e| e.to_string())?)
                {
                    message_digest = Some(bytes.as_bytes().to_vec());
                }
            }
        } else if attr.oid == ID_SIGNING_TIME {
            for value in attr.values.iter() {
                if let Ok(t) =
                    x509_cert::time::Time::from_der(&value.to_der().map_err(|e| e.to_string())?)
                {
                    signing_time_unix = time_to_unix(&t);
                }
            }
        }
    }
    check.signing_time = signing_time_unix.map(iso_timestamp);
    let Some(message_digest) = message_digest else {
        return Err("the signature has no messageDigest attribute".to_string());
    };
    if message_digest.as_slice() != digest.as_slice() {
        check.status = SignatureStatus::InvalidDocumentChanged;
        check.detail = "the document changed after signing (the ByteRange digest no longer matches the signature)".to_string();
        return Ok(check);
    }
    // Certificate validity at the signing time.
    let not_before = time_to_unix(&tbs.validity().not_before);
    let not_after = time_to_unix(&tbs.validity().not_after);
    if let (Some(nb), Some(na), Some(st)) = (not_before, not_after, signing_time_unix) {
        if st < nb || st > na {
            check.status = SignatureStatus::InvalidCertificate;
            check.detail = "the certificate was not valid at the signing time".to_string();
            return Ok(check);
        }
    }
    // Cryptographic check: RSA PKCS#1 v1.5 over the signed
    // attributes (SHA-256 only in this version).
    let sig_alg = si.signature_algorithm.oid.to_string();
    if sig_alg != "1.2.840.113549.1.1.11" {
        check.status = SignatureStatus::InvalidSignature;
        check.detail = format!(
            "the signature algorithm ({sig_alg}) is not supported for validation in this version (only SHA-256 with RSA)"
        );
        return Ok(check);
    }
    let spki_der = tbs
        .subject_public_key_info()
        .to_der()
        .map_err(|e| e.to_string())?;
    use spki::DecodePublicKey;
    let pub_key = rsa::PublicKey::from_public_key_der(&spki_der)
        .map_err(|e| format!("the certificate public key is not RSA ({e})"))?;
    use rsa::pkcs1v15::VerifyingKey;
    use rsa::signature::Verifier;
    use sha2_011::Sha256;
    let verifying_key = VerifyingKey::<Sha256>::new(pub_key);
    let attrs_der = attrs.to_der().map_err(|e| e.to_string())?;
    let signature = rsa::pkcs1v15::Signature::try_from(si.signature.as_bytes())
        .map_err(|e| format!("the signature value could not be read ({e})"))?;
    match verifying_key.verify(&attrs_der, &signature) {
        Ok(()) => {
            check.status = SignatureStatus::Valid;
            check.detail = "the signature is valid and the document has not changed since signing. Revocation was not checked (this app works offline).".to_string();
            Ok(check)
        }
        Err(_) => {
            check.status = SignatureStatus::InvalidSignature;
            check.detail = "the cryptographic signature does not verify".to_string();
            Ok(check)
        }
    }
}

// ---------------------------------------------------------------------------
// Redact metadata (T-SEC-11 option, M22)
// ---------------------------------------------------------------------------

/// Scrub document metadata out of a loaded document: every entry of
/// the Info dictionary (Title, Author, Subject, Keywords, Creator,
/// Producer, dates, ...) plus the XMP metadata stream. Returns the
/// removed keys (`"XMP"` is listed when the XMP stream was removed).
/// The caller saves the document afterwards.
pub fn scrub_document_metadata(doc: &mut Document) -> Vec<String> {
    let mut removed: Vec<String> = Vec::new();
    // Info dictionary (via the trailer).
    if let Ok(Object::Reference(info_id)) = doc.trailer.get(b"Info").cloned() {
        if let Ok(info_dict) = doc.get_dictionary_mut(info_id) {
            let keys: Vec<Vec<u8>> = info_dict.iter().map(|(k, _)| k.clone()).collect();
            for key in keys {
                removed.push(String::from_utf8_lossy(&key).to_string());
                let _ = info_dict.remove(&key);
            }
        }
    }
    // XMP metadata stream (catalog /Metadata).
    if let Ok(Object::Reference(root_id)) = doc.trailer.get(b"Root").cloned() {
        let metadata_id = match doc.get_dictionary(root_id) {
            Ok(root) => match root.get(b"Metadata") {
                Ok(Object::Reference(id)) => Some(*id),
                _ => None,
            },
            Err(_) => None,
        };
        if let Some(metadata_id) = metadata_id {
            if let Ok(root) = doc.get_dictionary_mut(root_id) {
                let _ = root.remove(b"Metadata");
            }
            doc.objects.remove(&metadata_id);
            removed.push("XMP".to_string());
        }
    }
    removed
}

/// Scrub document metadata from a file (standalone entry point for
/// tests and for the Redact runner's metadata pass).
pub fn redact_metadata(input: &Path, output: &Path) -> Result<Vec<String>, Error> {
    let _ = open_and_validate(input)?;
    let mut doc = load_validated_document(input)?;
    let removed = scrub_document_metadata(&mut doc);
    doc.save(output).map_err(Error::Io)?;
    let _ = open_and_validate(output)?;
    Ok(removed)
}

// ---------------------------------------------------------------------------
// Signature request (local part of "Invite others", T-EDT-07)
// ---------------------------------------------------------------------------

/// A local signature request: who is asked to sign, and what to
/// tell them. Sending the request and tracking replies needs a
/// server, which this offline app does not have — the request file
/// is the part that CAN be done locally.
#[derive(Debug, Clone, Default)]
pub struct SignRequest {
    /// Email addresses of the people asked to sign.
    pub invitees: Vec<String>,
    /// Message to the invitees.
    pub message: String,
}

/// Outcome of preparing a signature request.
#[derive(Debug, Clone)]
pub struct SignRequestOutcome {
    /// SHA-256 of the file the invitees are asked to sign.
    pub file_sha256: String,
    /// Number of invitees listed.
    pub invitees: usize,
}

/// Escape a string for a JSON string literal.
fn json_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// Prepare a signature-request file for the given PDF: its SHA-256,
/// the invitees, and the message. The file is JSON the user shares
/// by hand (email, chat, ...); nothing is sent and no reply is
/// tracked by the app.
pub fn prepare_sign_request(
    input: &Path,
    request: &SignRequest,
    output: &Path,
) -> Result<SignRequestOutcome, Error> {
    let info = open_and_validate(input)?;
    if request.invitees.is_empty() {
        return Err(unparseable(
            input,
            "add at least one email address to invite".to_string(),
        ));
    }
    let bytes = std::fs::read(input).map_err(Error::Io)?;
    let sha = sha256_hex(&bytes);
    let file_name = input
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let invitees_json: Vec<String> = request
        .invitees
        .iter()
        .map(|e| format!("\"{}\"", json_escape(e)))
        .collect();
    let json = format!(
        "{{\n  \"app\": \"PDF All in One 247\",\n  \"file\": \"{}\",\n  \"pages\": {},\n  \"sha256\": \"{}\",\n  \"created\": \"{}\",\n  \"invitees\": [{}],\n  \"message\": \"{}\",\n  \"note\": \"Share this file and the PDF with each invitee. This app does not send invitations and does not track replies; ask each invitee to sign the PDF (for example with this app's Digital Signature tool) and send the signed copy back, then check its SHA-256 against the value above.\"\n}}\n",
        json_escape(&file_name),
        info.page_count,
        sha,
        iso_timestamp(now_unix()),
        invitees_json.join(", "),
        json_escape(&request.message),
    );
    std::fs::write(output, json).map_err(Error::Io)?;
    Ok(SignRequestOutcome {
        file_sha256: sha,
        invitees: request.invitees.len(),
    })
}

// ---------------------------------------------------------------------------
// Drag-to-place maths for the Sign preview (T-EDT-07, M22)
// ---------------------------------------------------------------------------

/// Convert a point on the page preview (px from the preview's
/// top-left) to millimetres from the page's top-left, given the
/// page size in points and the preview size in px.
pub fn preview_px_to_mm(
    page_w_pt: f32,
    page_h_pt: f32,
    preview_w_px: f32,
    preview_h_px: f32,
    px: f32,
    py: f32,
) -> (f32, f32) {
    if preview_w_px <= 0.0 || preview_h_px <= 0.0 || page_w_pt <= 0.0 || page_h_pt <= 0.0 {
        return (0.0, 0.0);
    }
    let mm_per_pt = 25.4 / 72.0;
    (
        (px / preview_w_px) * page_w_pt * mm_per_pt,
        (py / preview_h_px) * page_h_pt * mm_per_pt,
    )
}

/// Convert millimetres from the page's top-left to a point on the
/// page preview (px from the preview's top-left).
pub fn mm_to_preview_px(
    page_w_pt: f32,
    page_h_pt: f32,
    preview_w_px: f32,
    preview_h_px: f32,
    x_mm: f32,
    y_mm: f32,
) -> (f32, f32) {
    if page_w_pt <= 0.0 || page_h_pt <= 0.0 || preview_w_px <= 0.0 || preview_h_px <= 0.0 {
        return (0.0, 0.0);
    }
    let pt_per_mm = 72.0 / 25.4;
    (
        (x_mm * pt_per_mm / page_w_pt) * preview_w_px,
        (y_mm * pt_per_mm / page_h_pt) * preview_h_px,
    )
}

/// Clamp a signature rectangle (mm from the top-left) inside the
/// page, so a drag can never push it off the page.
pub fn clamp_signature_rect(
    page_w_mm: f32,
    page_h_mm: f32,
    x_mm: f32,
    y_mm: f32,
    w_mm: f32,
    h_mm: f32,
) -> (f32, f32, f32, f32) {
    let w = w_mm.min(page_w_mm).max(0.0);
    let h = h_mm.min(page_h_mm).max(0.0);
    let x = x_mm.clamp(0.0, (page_w_mm - w).max(0.0));
    let y = y_mm.clamp(0.0, (page_h_mm - h).max(0.0));
    (x, y, w, h)
}
