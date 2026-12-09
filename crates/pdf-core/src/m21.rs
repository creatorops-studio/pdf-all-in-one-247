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

//! M21 — Security / advanced tools: Redact (T-SEC-11), Compare PDFs
//! (T-VEW-02), Repair PDF (T-CMP-13), Scan to PDF (T-C2P-35, engine
//! only — see below), Edit PDF (T-EDT-01) and Sign PDF (T-EDT-07).
//!
//! Honest scope limits (boss order 9/12 18:33; see CHANGELOG M21):
//! - **Redact** removes matched text from the page content streams
//!   (the matched characters are replaced by spaces in the `Tj`/`TJ`
//!   strings, so the sensitive text is gone from the file bytes —
//!   not merely covered), paints a black rectangle over each match,
//!   and drops image XObjects whose placement falls fully inside a
//!   redaction rectangle. Smart redact (AI) is NOT done.
//! - **Compare** pairs pages by position, diffs text line by line
//!   and pixels at 100 dpi, and writes an overlay/side-by-side PDF
//!   plus a plain-text report. It never changes either input.
//! - **Repair** rebuilds a broken cross-reference table from the
//!   objects found in the file, strips garbage before `%PDF-` /
//!   after `%%EOF`, and salvages the pages that still read; the
//!   output is verified to open before it is delivered, and a file
//!   with nothing recoverable produces no output.
//! - **Scan to PDF** has no hardware path in this build: there is no
//!   WIA/TWAIN scanner API on the Linux build machine and no scanner
//!   to test against, so the tool is the checkable part — images in,
//!   page size (Fit/A4/US Letter), order and per-image rotation,
//!   one PDF out (the `ImagesToPdfOptions` engine from M18).
//!   Hardware scanning is recorded as NOT done in CHANGELOG M21.
//! - **Edit** only ADDS content / annotates (text, image, shapes,
//!   freehand, highlight, white-out, form fill), like the reference
//!   tool: the original text is never edited in place.
//! - **Sign** is a visible signature only (Type / Draw / Upload,
//!   plus Name/Initials/Date/Text fields). Invite-others and
//!   X.509 digital signatures are NOT done.
//! - No AI feature is built anywhere in M21 (AI was dropped from v1
//!   by the boss decision of 4/12).
//!
//! All coordinates the UI supplies are millimetres from the TOP-LEFT
//! of the page (the way a user points at a preview); the engine
//! converts to PDF points from the bottom-left using the page's box.

use std::collections::{HashMap, HashSet};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use image::codecs::jpeg::JpegEncoder;
use image::ImageReader;
use lopdf::content::{Content, Operation};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, StringFormat};

use crate::document::{load_validated_document, open_and_validate};
use crate::error::Error;
use crate::pages::{PageSelection, append_part, finish_merged};
use crate::render::{TextChar, page_text_chars, render_page_rgba};
use crate::stamp::BaseFont;

/// Points per millimetre (72 pt per inch, 25.4 mm per inch).
pub const MM_TO_PT: f32 = 72.0 / 25.4;

/// Format a point value for a content stream: up to 4 decimals,
/// trailing zeros trimmed.
pub(crate) fn fmt_num(value: f32) -> String {
    let s = format!("{value:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" {
        "0".to_string()
    } else {
        s.to_string()
    }
}

fn unparseable(path: &Path, detail: String) -> Error {
    Error::Unparseable {
        path: path.to_path_buf(),
        detail,
    }
}

// ---------------------------------------------------------------------------
// WinAnsi text encoding (same mapping as the stamp/OCR layers)
// ---------------------------------------------------------------------------

/// Windows-1252 byte for the 0x80..0x9F range (the bytes with no
/// Latin-1 character).
fn winansi_byte_to_char(b: u8) -> char {
    match b {
        0x80 => '\u{20AC}',
        0x82 => '\u{201A}',
        0x83 => '\u{0192}',
        0x84 => '\u{201E}',
        0x85 => '\u{2026}',
        0x86 => '\u{2020}',
        0x87 => '\u{2021}',
        0x88 => '\u{02C6}',
        0x89 => '\u{2030}',
        0x8A => '\u{0160}',
        0x8B => '\u{2039}',
        0x8C => '\u{0152}',
        0x8E => '\u{017D}',
        0x91 => '\u{2018}',
        0x92 => '\u{2019}',
        0x93 => '\u{201C}',
        0x94 => '\u{201D}',
        0x95 => '\u{2022}',
        0x96 => '\u{2013}',
        0x97 => '\u{2014}',
        0x98 => '\u{02DC}',
        0x99 => '\u{2122}',
        0x9A => '\u{0161}',
        0x9B => '\u{203A}',
        0x9C => '\u{0153}',
        0x9E => '\u{017E}',
        0x9F => '\u{0178}',
        _ => b as char,
    }
}

fn winansi_char_to_byte(c: char) -> Option<u8> {
    match c {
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
        c if c.is_ascii() => Some(c as u8),
        _ => None,
    }
}

/// Decode a PDF string's bytes: UTF-16BE when it starts with the BOM,
/// WinAnsi otherwise.
pub(crate) fn decode_pdf_string(bytes: &[u8]) -> String {
    if bytes.len() >= 2 && bytes[0] == 0xFE && bytes[1] == 0xFF {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        bytes.iter().map(|b| winansi_byte_to_char(*b)).collect()
    }
}

/// Encode text the way it was decoded: UTF-16BE with BOM when the
/// original bytes had the BOM, WinAnsi otherwise. Characters with no
/// WinAnsi mapping become `?` — they cannot occur for strings this
/// module decoded itself (the decode only produces mappable chars),
/// except when a caller-supplied replacement introduces one; `?`
/// keeps the stream valid instead of failing the run.
fn encode_pdf_string(text: &str, was_utf16: bool) -> Vec<u8> {
    if was_utf16 {
        let mut out = vec![0xFE, 0xFF];
        for unit in text.encode_utf16() {
            out.extend_from_slice(&unit.to_be_bytes());
        }
        out
    } else {
        text.chars()
            .map(|c| winansi_char_to_byte(c).unwrap_or(b'?'))
            .collect()
    }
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

/// Strip characters that cannot be drawn with the base-14 fonts from
/// report text written into a generated PDF (the `.txt` report keeps
/// the full text). Non-WinAnsi characters become `?`.
fn ascii_for_pdf(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_ascii() {
                c
            } else {
                winansi_char_to_byte(c).map(|_| c).unwrap_or('?')
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Page geometry + resource helpers (same patterns as stamp.rs)
// ---------------------------------------------------------------------------

/// Resolve an inheritable page attribute by walking up the page tree.
fn inherited_attr(doc: &Document, page_id: ObjectId, key: &[u8]) -> Option<Object> {
    let mut current = page_id;
    let mut seen = HashSet::new();
    loop {
        if !seen.insert(current) {
            return None;
        }
        let node = doc.get_dictionary(current).ok()?;
        if let Ok(value) = node.get(key) {
            match doc.dereference(value) {
                Ok((_, Object::Null)) => {}
                Ok(_) => return Some(value.clone()),
                Err(_) => {}
            }
        }
        match node.get(b"Parent") {
            Ok(parent) => match parent.as_reference() {
                Ok(id) => current = id,
                Err(_) => return None,
            },
            Err(_) => return None,
        }
    }
}

/// Read a four-number box (`[x0 y0 x1 y1]`) from an object value.
fn box_numbers(doc: &Document, value: &Object) -> Option<[f32; 4]> {
    let (_, obj) = doc.dereference(value).ok()?;
    let items = obj.as_array().ok()?;
    if items.len() != 4 {
        return None;
    }
    let mut out = [0f32; 4];
    for (i, item) in items.iter().enumerate() {
        out[i] = match item {
            Object::Integer(n) => *n as f32,
            Object::Real(r) => *r,
            _ => return None,
        };
    }
    Some(out)
}

/// Effective page box in points: the inherited CropBox when the page
/// has one, else the inherited MediaBox.
pub(crate) fn page_box(doc: &Document, page_id: ObjectId) -> Option<[f32; 4]> {
    inherited_attr(doc, page_id, b"CropBox")
        .and_then(|v| box_numbers(doc, &v))
        .or_else(|| inherited_attr(doc, page_id, b"MediaBox").and_then(|v| box_numbers(doc, &v)))
}

/// The page's Resources dictionary as an indirect object (direct
/// Resources are promoted first, as in stamp.rs).
pub(crate) fn ensure_resources(doc: &mut Document, page_id: ObjectId) -> std::result::Result<ObjectId, String> {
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
    match resources_ref {
        Some(Object::Reference(res_id)) => Ok(res_id),
        Some(Object::Dictionary(d)) => {
            let new_id = doc.add_object(Object::Dictionary(d));
            let page = doc
                .get_object_mut(page_id)
                .map_err(|e| format!("could not read the page: {e}"))?;
            let page_dict = page
                .as_dict_mut()
                .map_err(|_| "the page is not a dictionary".to_string())?;
            page_dict.set(b"Resources", Object::Reference(new_id));
            Ok(new_id)
        }
        Some(_) => Err("the page resources are not a dictionary".to_string()),
        None => {
            let res_id = doc.add_object(Object::Dictionary(Dictionary::new()));
            let page = doc
                .get_object_mut(page_id)
                .map_err(|e| format!("could not read the page: {e}"))?;
            let page_dict = page
                .as_dict_mut()
                .map_err(|_| "the page is not a dictionary".to_string())?;
            page_dict.set(b"Resources", Object::Reference(res_id));
            Ok(res_id)
        }
    }
}

/// Pick a resource name that is free in `dict_key` of the Resources
/// dict `res_id`, then set it to `object_id`.
fn add_named_resource(
    doc: &mut Document,
    res_id: ObjectId,
    dict_key: &[u8],
    prefix: &str,
    object_id: ObjectId,
) -> std::result::Result<String, String> {
    let taken: Vec<Vec<u8>> = {
        let res = doc
            .get_object(res_id)
            .map_err(|e| format!("could not read the page resources: {e}"))?;
        let res_dict = res
            .as_dict()
            .map_err(|_| "the page resources are not a dictionary".to_string())?;
        match res_dict.get(dict_key).ok().cloned() {
            Some(Object::Reference(dict_id)) => doc
                .get_object(dict_id)
                .ok()
                .and_then(|o| o.as_dict().ok())
                .map(|d| d.iter().map(|(k, _)| k.to_vec()).collect())
                .unwrap_or_default(),
            Some(Object::Dictionary(d)) => d.iter().map(|(k, _)| k.to_vec()).collect(),
            _ => Vec::new(),
        }
    };
    let mut name = prefix.to_string();
    let mut n = 2;
    while taken.iter().any(|k| k == name.as_bytes()) {
        name = format!("{prefix}{n}");
        n += 1;
    }
    let res = doc
        .get_object_mut(res_id)
        .map_err(|e| format!("could not read the page resources: {e}"))?;
    let res_dict = res
        .as_dict_mut()
        .map_err(|_| "the page resources are not a dictionary".to_string())?;
    match res_dict.get_mut(dict_key) {
        Ok(Object::Reference(dict_id)) => {
            let dict_id = *dict_id;
            let dict_obj = doc
                .get_object_mut(dict_id)
                .map_err(|e| format!("could not read the page resources: {e}"))?;
            let dict = dict_obj
                .as_dict_mut()
                .map_err(|_| "the page resources are not a dictionary".to_string())?;
            dict.set(name.as_bytes(), Object::Reference(object_id));
        }
        Ok(Object::Dictionary(_)) => {
            let res = doc
                .get_object_mut(res_id)
                .map_err(|e| format!("could not read the page resources: {e}"))?;
            let res_dict = res
                .as_dict_mut()
                .map_err(|_| "the page resources are not a dictionary".to_string())?;
            let dict = res_dict
                .get_mut(dict_key)
                .map_err(|_| "the page resources are missing".to_string())?
                .as_dict_mut()
                .map_err(|_| "the page resources are not a dictionary".to_string())?;
            dict.set(name.as_bytes(), Object::Reference(object_id));
        }
        _ => {
            let mut dict = Dictionary::new();
            dict.set(name.as_bytes(), Object::Reference(object_id));
            let res = doc
                .get_object_mut(res_id)
                .map_err(|e| format!("could not read the page resources: {e}"))?;
            let res_dict = res
                .as_dict_mut()
                .map_err(|_| "the page resources are not a dictionary".to_string())?;
            res_dict.set(dict_key, Object::Dictionary(dict));
        }
    }
    Ok(name)
}

/// Remove a named entry from a Resources sub-dictionary (used when a
/// redacted image XObject is dropped). Missing entries are fine.
fn remove_named_resource(doc: &mut Document, res_id: ObjectId, dict_key: &[u8], name: &str) {
    let Ok(res) = doc.get_object_mut(res_id) else {
        return;
    };
    let Ok(res_dict) = res.as_dict_mut() else {
        return;
    };
    match res_dict.get_mut(dict_key) {
        Ok(Object::Reference(dict_id)) => {
            let dict_id = *dict_id;
            if let Ok(dict_obj) = doc.get_object_mut(dict_id) {
                if let Ok(dict) = dict_obj.as_dict_mut() {
                    dict.remove(name.as_bytes());
                }
            }
        }
        Ok(Object::Dictionary(dict)) => {
            dict.remove(name.as_bytes());
        }
        _ => {}
    }
}

/// Add a base-14 font object for `pdf_name` (for example
/// "Helvetica", "Times-Italic") and return its object id.
pub(crate) fn add_base_font(doc: &mut Document, pdf_name: &str) -> ObjectId {
    let mut font_dict = Dictionary::new();
    font_dict.set(b"Type", Object::Name(b"Font".to_vec()));
    font_dict.set(b"Subtype", Object::Name(b"Type1".to_vec()));
    font_dict.set(b"BaseFont", Object::Name(pdf_name.as_bytes().to_vec()));
    font_dict.set(b"Encoding", Object::Name(b"WinAnsiEncoding".to_vec()));
    doc.add_object(Object::Dictionary(font_dict))
}

/// Add an ExtGState object with the given fill/stroke alpha and
/// return its object id.
fn add_extgstate(doc: &mut Document, alpha: f32) -> ObjectId {
    let mut gs_dict = Dictionary::new();
    gs_dict.set(b"Type", Object::Name(b"ExtGState".to_vec()));
    gs_dict.set(b"ca", Object::Real(alpha));
    gs_dict.set(b"CA", Object::Real(alpha));
    doc.add_object(Object::Dictionary(gs_dict))
}

/// Decode an image file and add it as a JPEG XObject; returns
/// `(object id, width px, height px)`.
fn add_image_xobject(
    doc: &mut Document,
    image_path: &Path,
) -> std::result::Result<(ObjectId, u32, u32), String> {
    let decoded = ImageReader::open(image_path)
        .map_err(|e| format!("image could not be read: {e}"))?
        .decode()
        .map_err(|e| format!("image is not a supported image: {e}"))?;
    let rgb = decoded.to_rgb8();
    let (w, h) = rgb.dimensions();
    if w == 0 || h == 0 {
        return Err("image has no pixels".to_string());
    }
    let mut buf = Cursor::new(Vec::new());
    let mut encoder = JpegEncoder::new_with_quality(&mut buf, 90);
    encoder
        .encode(rgb.as_raw(), w, h, image::ExtendedColorType::Rgb8)
        .map_err(|e| format!("image could not be encoded: {e}"))?;
    let mut dict = Dictionary::new();
    dict.set(b"Type", Object::Name(b"XObject".to_vec()));
    dict.set(b"Subtype", Object::Name(b"Image".to_vec()));
    dict.set(b"Width", Object::Integer(w as i64));
    dict.set(b"Height", Object::Integer(h as i64));
    dict.set(b"ColorSpace", Object::Name(b"DeviceRGB".to_vec()));
    dict.set(b"BitsPerComponent", Object::Integer(8));
    dict.set(b"Filter", Object::Name(b"DCTDecode".to_vec()));
    Ok((
        doc.add_object(Object::Stream(Stream::new(dict, buf.into_inner()))),
        w,
        h,
    ))
}

/// Add a JPEG XObject from already-encoded bytes (used by Compare,
/// which renders pages to bitmaps).
fn add_jpeg_xobject(doc: &mut Document, jpeg: Vec<u8>, w: u32, h: u32) -> ObjectId {
    let mut dict = Dictionary::new();
    dict.set(b"Type", Object::Name(b"XObject".to_vec()));
    dict.set(b"Subtype", Object::Name(b"Image".to_vec()));
    dict.set(b"Width", Object::Integer(w as i64));
    dict.set(b"Height", Object::Integer(h as i64));
    dict.set(b"ColorSpace", Object::Name(b"DeviceRGB".to_vec()));
    dict.set(b"BitsPerComponent", Object::Integer(8));
    dict.set(b"Filter", Object::Name(b"DCTDecode".to_vec()));
    doc.add_object(Object::Stream(Stream::new(dict, jpeg)))
}

/// Replace a page's `/Contents` with one new stream holding `bytes`.
/// The old content stream objects are removed from the document —
/// otherwise they stay in the file as orphan objects and (for
/// Redact) the removed text would still be recoverable from the
/// file bytes. An old stream shared with another page is kept.
fn replace_page_content(
    doc: &mut Document,
    page_id: ObjectId,
    bytes: Vec<u8>,
) -> std::result::Result<(), String> {
    // Which content objects does any OTHER page still reference?
    let mut shared: HashSet<ObjectId> = HashSet::new();
    for (_, other_id) in doc.get_pages() {
        if other_id == page_id {
            continue;
        }
        if let Ok(contents) = doc
            .get_dictionary(other_id)
            .and_then(|d| d.get(b"Contents"))
        {
            match contents {
                Object::Reference(id) => {
                    shared.insert(*id);
                }
                Object::Array(items) => {
                    for item in items {
                        if let Object::Reference(id) = item {
                            shared.insert(*id);
                        }
                    }
                }
                _ => {}
            }
        }
    }
    let old_ids: Vec<ObjectId> = {
        let page = doc
            .get_object(page_id)
            .map_err(|e| format!("could not read the page: {e}"))?;
        let page_dict = page
            .as_dict()
            .map_err(|_| "the page is not a dictionary".to_string())?;
        match page_dict.get(b"Contents").ok().cloned() {
            Some(Object::Reference(id)) => vec![id],
            Some(Object::Array(items)) => items
                .iter()
                .filter_map(|o| o.as_reference().ok())
                .collect(),
            _ => Vec::new(),
        }
    };
    let mut stream = Stream::new(Dictionary::new(), bytes);
    let _ = stream.compress();
    let content_id = doc.add_object(Object::Stream(stream));
    let page = doc
        .get_object_mut(page_id)
        .map_err(|e| format!("could not read the page: {e}"))?;
    let page_dict = page
        .as_dict_mut()
        .map_err(|_| "the page is not a dictionary".to_string())?;
    page_dict.set(b"Contents", Object::Reference(content_id));
    for id in old_ids {
        if !shared.contains(&id) {
            doc.objects.remove(&id);
        }
    }
    Ok(())
}

/// Append a content stream to a page's `/Contents` (never rewriting
/// the existing streams).
pub(crate) fn append_page_content(
    doc: &mut Document,
    page_id: ObjectId,
    bytes: Vec<u8>,
) -> std::result::Result<(), String> {
    let mut stream = Stream::new(Dictionary::new(), bytes);
    let _ = stream.compress();
    let content_id = doc.add_object(Object::Stream(stream));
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

/// Colour operator for an RGB triple (0.0–1.0).
pub(crate) fn color_ops(color: (f32, f32, f32)) -> String {
    format!(
        "{} {} {} rg",
        fmt_num(color.0),
        fmt_num(color.1),
        fmt_num(color.2)
    )
}

/// Stroke colour operator for an RGB triple (0.0–1.0).
fn stroke_color_ops(color: (f32, f32, f32)) -> String {
    format!(
        "{} {} {} RG",
        fmt_num(color.0),
        fmt_num(color.1),
        fmt_num(color.2)
    )
}

/// Parse a `#RRGGBB` (or `RRGGBB`) colour into 0.0–1.0 components.
pub fn parse_hex_color_m21(s: &str) -> Option<(f32, f32, f32)> {
    let hex = s.trim().strip_prefix('#').unwrap_or(s.trim());
    if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok().map(|v| v as f32 / 255.0);
    Some((channel(0)?, channel(2)?, channel(4)?))
}

/// Convert a UI rectangle (mm from the top-left of the page) to PDF
/// points (bottom-left origin) using the page box `[x0 y0 x1 y1]`.
pub(crate) fn mm_rect_to_pt(page_box: [f32; 4], x_mm: f32, y_mm: f32, w_mm: f32, h_mm: f32) -> [f32; 4] {
    let [x0, _y0, _x1, y1] = page_box;
    let x = x0 + x_mm * MM_TO_PT;
    let top = y1 - y_mm * MM_TO_PT;
    let w = w_mm * MM_TO_PT;
    let h = h_mm * MM_TO_PT;
    [x, top - h, x + w, top]
}

// ---------------------------------------------------------------------------
// Redact (T-SEC-11)
// ---------------------------------------------------------------------------

/// One redaction rectangle, in PDF points, bottom-left origin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RedactRect {
    /// 1-based page number.
    pub page: u32,
    /// Left edge, points.
    pub x0: f32,
    /// Bottom edge, points.
    pub y0: f32,
    /// Right edge, points.
    pub x1: f32,
    /// Top edge, points.
    pub y1: f32,
}

/// What a redaction match is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RedactKind {
    /// Matched the search text.
    Text,
    /// Matched the phone-number finder.
    Phone,
    /// Matched the email finder.
    Email,
    /// Covered by a hand-drawn rectangle.
    Manual,
    /// Whole page redacted.
    WholePage,
}

/// One found redaction, before the run commits it.
#[derive(Debug, Clone, PartialEq)]
pub struct RedactMatch {
    /// 1-based page number.
    pub page: u32,
    /// What matched.
    pub kind: RedactKind,
    /// The matched text (empty for a manual rectangle over an image).
    pub text: String,
    /// Bounding box in points, bottom-left origin.
    pub rect: [f32; 4],
}

/// Redact options (T-SEC-11).
#[derive(Debug, Clone)]
pub struct RedactOptions {
    /// Text to find and redact (empty = no text search).
    pub search_text: String,
    /// Whether the search is case-sensitive (default: insensitive).
    pub match_case: bool,
    /// Also find phone numbers.
    pub find_phone: bool,
    /// Also find email addresses.
    pub find_email: bool,
    /// Hand-drawn rectangles (points, bottom-left origin).
    pub rects: Vec<RedactRect>,
    /// 1-based pages to redact entirely.
    pub whole_pages: Vec<u32>,
    /// Pages to consider (default: all).
    pub selection: PageSelection,
    /// Also scrub document metadata (M22): the Info dictionary
    /// (Title, Author, Subject, Keywords, Creator, Producer, ...)
    /// and the XMP metadata stream. Default: off.
    pub redact_metadata: bool,
}

impl Default for RedactOptions {
    fn default() -> Self {
        Self {
            search_text: String::new(),
            match_case: false,
            find_phone: false,
            find_email: false,
            rects: Vec::new(),
            whole_pages: Vec::new(),
            selection: PageSelection::All,
            redact_metadata: false,
        }
    }
}

/// Outcome of a redact run.
#[derive(Debug, Clone)]
pub struct RedactOutcome {
    /// Every match that was redacted, in page order.
    pub matches: Vec<RedactMatch>,
    /// Pages that were touched, in order.
    pub pages_redacted: Vec<u32>,
    /// Text strings scrubbed out of content streams.
    pub strings_scrubbed: usize,
    /// Image XObjects removed from redacted areas.
    pub images_removed: usize,
    /// Rectangles that were painted black but whose text could not
    /// be matched to a content-stream string (the paint still hides
    /// it visually; the note names them so the run never claims
    /// more than it did).
    pub painted_only: Vec<String>,
    /// Metadata keys scrubbed when `redact_metadata` was on
    /// (M22); empty otherwise. `"XMP"` is listed when the XMP
    /// metadata stream was removed.
    pub metadata_removed: Vec<String>,
}

/// Find email addresses in `text`: `[A-Za-z0-9._%+-]+@...` with a
/// dotted domain. Returns char-index ranges plus the matched text.
/// Hand-written (no regex dependency in pdf-core).
fn find_emails(text: &str) -> Vec<(usize, usize, String)> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '@' {
            // Local part: walk back over allowed chars.
            let mut start = i;
            while start > 0 && is_email_local(chars[start - 1]) {
                start -= 1;
            }
            // Domain: walk forward over allowed chars, must contain
            // a dot with >= 2 letters after the last dot.
            let mut end = i + 1;
            while end < chars.len() && is_email_domain(chars[end]) {
                end += 1;
            }
            let domain: String = chars[i + 1..end].iter().collect();
            let local: String = chars[start..i].iter().collect();
            let valid = !local.is_empty()
                && !domain.is_empty()
                && domain.contains('.')
                && domain
                    .rsplit('.')
                    .next()
                    .is_some_and(|tld| tld.len() >= 2 && tld.chars().all(|c| c.is_ascii_alphabetic()))
                && !domain.starts_with('.')
                && !domain.ends_with('.');
            if valid {
                let matched: String = chars[start..end].iter().collect();
                out.push((start, end, matched));
                i = end;
                continue;
            }
        }
        i += 1;
    }
    out
}

fn is_email_local(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '%' | '+' | '-')
}

fn is_email_domain(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '.' | '-')
}

/// Find phone numbers in `text`: runs of digits (7–15 of them)
/// allowing spaces, dashes, dots, parentheses and a leading `+`.
/// Returns char-index ranges plus the matched text.
fn find_phones(text: &str) -> Vec<(usize, usize, String)> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit() || (c == '+' && i + 1 < chars.len() && chars[i + 1].is_ascii_digit())
        {
            let start = i;
            let mut digits = 0usize;
            let mut end = i;
            while end < chars.len() {
                let d = chars[end];
                if d.is_ascii_digit() {
                    digits += 1;
                    end += 1;
                } else if matches!(d, ' ' | '-' | '.' | '(' | ')') {
                    // A separator only counts when a digit follows
                    // (otherwise it is trailing punctuation).
                    if end + 1 < chars.len() && chars[end + 1].is_ascii_digit() {
                        end += 1;
                    } else {
                        break;
                    }
                } else if d == '+' && end == start {
                    end += 1;
                } else {
                    break;
                }
            }
            // Trim trailing separators (the loop above already stops
            // before them, but a leading '(' is trimmed here too).
            let mut s = start;
            while s < end && !chars[s].is_ascii_digit() && chars[s] != '+' {
                s += 1;
            }
            if digits >= 7 && digits <= 15 && end > s {
                let matched: String = chars[s..end].iter().collect();
                out.push((s, end, matched));
                i = end;
                continue;
            }
            i = end.max(i + 1);
        } else {
            i += 1;
        }
    }
    out
}

/// Find all occurrences of `needle` in `haystack` (char-index
/// ranges). Case-insensitive when `match_case` is false; the
/// returned ranges index the ORIGINAL string.
fn find_all_occurrences(haystack: &str, needle: &str, match_case: bool) -> Vec<(usize, usize)> {
    if needle.is_empty() {
        return Vec::new();
    }
    let hay_chars: Vec<char> = haystack.chars().collect();
    let ndl_chars: Vec<char> = needle.chars().collect();
    let (hay_cmp, ndl_cmp): (Vec<char>, Vec<char>) = if match_case {
        (hay_chars.clone(), ndl_chars.clone())
    } else {
        (
            hay_chars.iter().flat_map(|c| c.to_lowercase()).collect(),
            ndl_chars.iter().flat_map(|c| c.to_lowercase()).collect(),
        )
    };
    // Map compared-char index back to original-char index (lowercase
    // can change the char count, e.g. 'İ'; map via a parallel scan).
    let mut out = Vec::new();
    if ndl_cmp.is_empty() || hay_cmp.len() < ndl_cmp.len() {
        return out;
    }
    // Build the original index of each compared char by walking the
    // original chars and their lowercases in order.
    let mut cmp_to_orig: Vec<usize> = Vec::with_capacity(hay_cmp.len());
    for (oi, c) in hay_chars.iter().enumerate() {
        for _ in c.to_lowercase() {
            cmp_to_orig.push(oi);
        }
    }
    if !match_case && cmp_to_orig.len() != hay_cmp.len() {
        // Defensive: if the mapping ever disagrees, fall back to a
        // plain case-sensitive search on the original text.
        return find_all_occurrences(haystack, needle, true);
    }
    let mut i = 0;
    while i + ndl_cmp.len() <= hay_cmp.len() {
        if hay_cmp[i..i + ndl_cmp.len()] == ndl_cmp[..] {
            let start = if match_case { i } else { cmp_to_orig[i] };
            let end_cmp = i + ndl_cmp.len();
            let end = if match_case {
                end_cmp
            } else if end_cmp >= cmp_to_orig.len() {
                hay_chars.len()
            } else {
                cmp_to_orig[end_cmp]
            };
            out.push((start, end));
            i = end_cmp;
        } else {
            i += 1;
        }
    }
    out
}

/// Union the bounds of `chars[a..b]` into one rectangle, expanded
/// by `pad` points.
fn chars_rect(chars: &[TextChar], a: usize, b: usize, pad: f32) -> [f32; 4] {
    let slice = &chars[a..b.min(chars.len())];
    if slice.is_empty() {
        return [0.0, 0.0, 0.0, 0.0];
    }
    let mut x0 = f32::MAX;
    let mut y0 = f32::MAX;
    let mut x1 = f32::MIN;
    let mut y1 = f32::MIN;
    for c in slice {
        x0 = x0.min(c.left);
        y0 = y0.min(c.bottom);
        x1 = x1.max(c.right);
        y1 = y1.max(c.top);
    }
    [x0 - pad, y0 - pad, x1 + pad, y1 + pad]
}

/// Compute the matches for one page (the preview path and the run
/// share this, so the preview shows exactly what the run will do).
fn matches_for_page(
    page: u32,
    text: &str,
    chars: &[TextChar],
    page_box: [f32; 4],
    options: &RedactOptions,
) -> Vec<RedactMatch> {
    let mut matches = Vec::new();
    if !options.search_text.is_empty() {
        for (a, b) in find_all_occurrences(text, &options.search_text, options.match_case) {
            matches.push(RedactMatch {
                page,
                kind: RedactKind::Text,
                text: chars[a..b].iter().map(|c| c.ch).collect(),
                rect: chars_rect(chars, a, b, 1.0),
            });
        }
    }
    if options.find_email {
        for (a, b, matched) in find_emails(text) {
            matches.push(RedactMatch {
                page,
                kind: RedactKind::Email,
                text: matched,
                rect: chars_rect(chars, a, b, 1.0),
            });
        }
    }
    if options.find_phone {
        for (a, b, matched) in find_phones(text) {
            matches.push(RedactMatch {
                page,
                kind: RedactKind::Phone,
                text: matched,
                rect: chars_rect(chars, a, b, 1.0),
            });
        }
    }
    for rect in &options.rects {
        if rect.page != page {
            continue;
        }
        // Characters whose centre falls inside the rectangle.
        let mut inside: Vec<usize> = Vec::new();
        for (idx, c) in chars.iter().enumerate() {
            let cx = (c.left + c.right) / 2.0;
            let cy = (c.bottom + c.top) / 2.0;
            if cx >= rect.x0 && cx <= rect.x1 && cy >= rect.y0 && cy <= rect.y1 {
                inside.push(idx);
            }
        }
        // Group consecutive indices into one match each.
        let mut run: Vec<usize> = Vec::new();
        let mut flush = |run: &mut Vec<usize>, matches: &mut Vec<RedactMatch>| {
            if run.is_empty() {
                return;
            }
            let a = run[0];
            let b = run[run.len() - 1] + 1;
            matches.push(RedactMatch {
                page,
                kind: RedactKind::Manual,
                text: chars[a..b].iter().map(|c| c.ch).collect(),
                rect: chars_rect(chars, a, b, 1.0),
            });
            run.clear();
        };
        for idx in inside {
            if let Some(last) = run.last() {
                if idx != *last + 1 {
                    flush(&mut run, &mut matches);
                }
            }
            run.push(idx);
        }
        flush(&mut run, &mut matches);
    }
    if options.whole_pages.contains(&page) {
        let preview: String = chars.iter().take(40).map(|c| c.ch).collect();
        matches.push(RedactMatch {
            page,
            kind: RedactKind::WholePage,
            text: preview,
            rect: page_box,
        });
    }
    matches.sort_by_key(|m| (m.page, m.rect[1] as i32, m.rect[0] as i32));
    matches
}

/// Preview the matches a redact run would make, without writing
/// anything (the "review before you commit" step).
pub fn find_redact_matches(
    input: &Path,
    options: &RedactOptions,
) -> std::result::Result<Vec<RedactMatch>, Error> {
    let info = open_and_validate(input)?;
    let pages = options
        .selection
        .resolve(info.page_count as u32, input)?;
    let mut all = Vec::new();
    for page in pages {
        let (text, chars) = page_text_chars(input, page - 1)
            .map_err(|e| crate::export::map_render_error(input, e))?;
        let doc = load_validated_document(input)?;
        let pages_map = doc.get_pages();
        let page_id = pages_map[&page];
        let pbox = page_box(&doc, page_id).unwrap_or([0.0, 0.0, 612.0, 792.0]);
        all.extend(matches_for_page(page, &text, &chars, pbox, options));
    }
    Ok(all)
}

/// Blank the characters at `ranges` (char-index ranges into `text`)
/// by replacing them with spaces, keeping the length.
fn blank_ranges(text: &str, ranges: &[(usize, usize)]) -> String {
    let mut chars: Vec<char> = text.chars().collect();
    for (a, b) in ranges {
        for idx in *a..(*b).min(chars.len()) {
            if !chars[idx].is_whitespace() {
                chars[idx] = ' ';
            }
        }
    }
    chars.into_iter().collect()
}

/// Scrub one decoded content-string: blank every occurrence of the
/// search text / phone / email matches and of the manual-rect
/// substrings found on this page. Returns the scrubbed string and
/// whether anything was blanked.
fn scrub_string(
    decoded: &str,
    page_matches: &[RedactMatch],
    whole_page: bool,
    search_text: &str,
    match_case: bool,
) -> (String, bool) {
    if whole_page {
        let blanked: String = decoded
            .chars()
            .map(|c| if c.is_whitespace() { c } else { ' ' })
            .collect();
        return (blanked, !decoded.trim().is_empty());
    }
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    if !search_text.is_empty() {
        ranges.extend(find_all_occurrences(decoded, search_text, match_case));
    }
    for m in page_matches {
        match m.kind {
            RedactKind::Email => {
                for (a, b, _) in find_emails(decoded) {
                    ranges.push((a, b));
                }
            }
            RedactKind::Phone => {
                for (a, b, _) in find_phones(decoded) {
                    ranges.push((a, b));
                }
            }
            RedactKind::Manual if !m.text.trim().is_empty() => {
                ranges.extend(find_all_occurrences(decoded, &m.text, true));
            }
            _ => {}
        }
    }
    if ranges.is_empty() {
        return (decoded.to_string(), false);
    }
    (blank_ranges(decoded, &ranges), true)
}

/// Redact a PDF (T-SEC-11): find the matches, scrub them out of the
/// content streams, paint black rectangles over them, drop images
/// fully inside a redaction rectangle, and save. The input file is
/// never modified.
pub fn redact_pdf(
    input: &Path,
    options: &RedactOptions,
    output: &Path,
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> std::result::Result<RedactOutcome, Error> {
    let info = open_and_validate(input)?;
    let pages = options
        .selection
        .resolve(info.page_count as u32, input)?;
    if pages.is_empty() {
        return Err(unparseable(input, "no pages selected".to_string()));
    }
    let has_work = !options.search_text.is_empty()
        || options.find_phone
        || options.find_email
        || !options.rects.is_empty()
        || !options.whole_pages.is_empty()
        || options.redact_metadata;
    if !has_work {
        return Err(unparseable(
            input,
            "nothing to redact — enter text to find, turn on phone/email, draw a rectangle, or turn on metadata redaction".to_string(),
        ));
    }
    // 1. Find all matches first (PDFium text + bounds per page).
    let mut per_page: HashMap<u32, (String, Vec<TextChar>, [f32; 4], Vec<RedactMatch>)> =
        HashMap::new();
    let mut all_matches = Vec::new();
    for page in &pages {
        if cancel.load(Ordering::SeqCst) {
            return Err(Error::Cancelled);
        }
        let (text, chars) = page_text_chars(input, page - 1)
            .map_err(|e| crate::export::map_render_error(input, e))?;
        let doc = load_validated_document(input)?;
        let pages_map = doc.get_pages();
        let page_id = pages_map[page];
        let pbox = page_box(&doc, page_id).unwrap_or([0.0, 0.0, 612.0, 792.0]);
        let ms = matches_for_page(*page, &text, &chars, pbox, options);
        all_matches.extend(ms.clone());
        per_page.insert(*page, (text, chars, pbox, ms));
    }
    // Rectangles to paint: every match rect, plus every manual rect
    // and whole page (even when they cover only images / blank space).
    let mut paint_rects: HashMap<u32, Vec<[f32; 4]>> = HashMap::new();
    for m in &all_matches {
        paint_rects.entry(m.page).or_default().push(m.rect);
    }
    for rect in &options.rects {
        if pages.contains(&rect.page) {
            paint_rects
                .entry(rect.page)
                .or_default()
                .push([rect.x0, rect.y0, rect.x1, rect.y1]);
        }
    }
    for page in &options.whole_pages {
        if pages.contains(page) {
            if let Some((_, _, pbox, _)) = per_page.get(page) {
                paint_rects.entry(*page).or_default().push(*pbox);
            }
        }
    }

    // 2. Scrub the content streams page by page.
    let mut doc = load_validated_document(input)?;
    let pages_map = doc.get_pages();
    let mut strings_scrubbed = 0usize;
    let mut images_removed = 0usize;
    let mut painted_only: Vec<String> = Vec::new();
    let mut pages_redacted: Vec<u32> = Vec::new();
    for (index, page) in pages.iter().enumerate() {
        if cancel.load(Ordering::SeqCst) {
            return Err(Error::Cancelled);
        }
        let page_id = pages_map[page];
        let (_, _, _, page_matches) = per_page
            .get(page)
            .cloned()
            .unwrap_or_else(|| (String::new(), Vec::new(), [0.0, 0.0, 612.0, 792.0], Vec::new()));
        let whole = options.whole_pages.contains(page);
        let rects_here = paint_rects.get(page).cloned().unwrap_or_default();
        let touched = whole || !page_matches.is_empty() || !rects_here.is_empty();
        if !touched {
            progress(index + 1, pages.len());
            continue;
        }
        pages_redacted.push(*page);
        let content_bytes = doc.get_page_content(page_id);
        // Keep the ORIGINAL bytes: the painted-only note must be
        // decided against what the file held before scrubbing, not
        // after the matched text was already blanked out.
        let original_bytes = content_bytes.clone();
        // Image XObjects on this page (name -> object id), for the
        // Do-tracking removal below.
        let res_id = ensure_resources(&mut doc, page_id)
            .map_err(|detail| unparseable(input, detail))?;
        let image_xobjects = image_xobject_names(&doc, res_id);
        let mut removed_names: Vec<String> = Vec::new();
        let mut new_content: Vec<u8> = Vec::new();
        match Content::decode(&content_bytes) {
            Ok(content) => {
                let mut ops: Vec<Operation> = Vec::with_capacity(content.operations.len());
                // Graphics-state stack for the CTM (q/Q/cm only —
                // text-matrix ops do not move images).
                let mut ctm_stack: Vec<[f32; 6]> = Vec::new();
                let mut ctm: [f32; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
                for op in content.operations {
                    match op.operator.as_str() {
                        "q" => {
                            ctm_stack.push(ctm);
                            ops.push(op);
                        }
                        "Q" => {
                            if let Some(prev) = ctm_stack.pop() {
                                ctm = prev;
                            }
                            ops.push(op);
                        }
                        "cm" => {
                            if op.operands.len() == 6 {
                                let m: Vec<f32> = op
                                    .operands
                                    .iter()
                                    .map(|o| match o {
                                        Object::Integer(n) => *n as f32,
                                        Object::Real(r) => *r,
                                        _ => 0.0,
                                    })
                                    .collect();
                                ctm = multiply_ctm(ctm, [m[0], m[1], m[2], m[3], m[4], m[5]]);
                            }
                            ops.push(op);
                        }
                        "Tj" | "'" => {
                            if let Some(Object::String(bytes, format)) =
                                op.operands.first().cloned()
                            {
                                let was_utf16 =
                                    bytes.len() >= 2 && bytes[0] == 0xFE && bytes[1] == 0xFF;
                                let decoded = decode_pdf_string(&bytes);
                                let (scrubbed, changed) = scrub_string(
                                    &decoded,
                                    &page_matches,
                                    whole,
                                    &options.search_text,
                                    options.match_case,
                                );
                                if changed {
                                    strings_scrubbed += 1;
                                }
                                let reencoded = encode_pdf_string(&scrubbed, was_utf16);
                                let mut new_op = op.clone();
                                new_op.operands[0] =
                                    Object::String(reencoded, format);
                                ops.push(new_op);
                            } else {
                                ops.push(op);
                            }
                        }
                        "TJ" => {
                            if let Some(Object::Array(items)) = op.operands.first().cloned() {
                                let mut new_items = items.clone();
                                let mut changed_any = false;
                                for item in new_items.iter_mut() {
                                    if let Object::String(bytes, format) = item {
                                        let was_utf16 = bytes.len() >= 2
                                            && bytes[0] == 0xFE
                                            && bytes[1] == 0xFF;
                                        let decoded = decode_pdf_string(bytes);
                                        let (scrubbed, changed) = scrub_string(
                                            &decoded,
                                            &page_matches,
                                            whole,
                                            &options.search_text,
                                            options.match_case,
                                        );
                                        if changed {
                                            changed_any = true;
                                            *bytes =
                                                encode_pdf_string(&scrubbed, was_utf16);
                                            let _ = format;
                                        }
                                    }
                                }
                                if changed_any {
                                    strings_scrubbed += 1;
                                }
                                let mut new_op = op.clone();
                                new_op.operands[0] = Object::Array(new_items);
                                ops.push(new_op);
                            } else {
                                ops.push(op);
                            }
                        }
                        "\"" => {
                            // (aw ac string) " — the string is operand 2.
                            if op.operands.len() == 3 {
                                if let Object::String(bytes, format) =
                                    op.operands[2].clone()
                                {
                                    let was_utf16 = bytes.len() >= 2
                                        && bytes[0] == 0xFE
                                        && bytes[1] == 0xFF;
                                    let decoded = decode_pdf_string(&bytes);
                                    let (scrubbed, changed) = scrub_string(
                                        &decoded,
                                        &page_matches,
                                        whole,
                                        &options.search_text,
                                        options.match_case,
                                    );
                                    if changed {
                                        strings_scrubbed += 1;
                                    }
                                    let mut new_op = op.clone();
                                    new_op.operands[2] = Object::String(
                                        encode_pdf_string(&scrubbed, was_utf16),
                                        format,
                                    );
                                    ops.push(new_op);
                                    continue;
                                }
                            }
                            ops.push(op);
                        }
                        "Do" => {
                            let mut drop = whole;
                            if !drop {
                                if let Some(Object::Name(name)) = op.operands.first() {
                                    let name_str = String::from_utf8_lossy(name).to_string();
                                    if image_xobjects.contains_key(&name_str) {
                                        // Image placement in page space:
                                        // the unit square under the CTM.
                                        let placed = transform_unit_square(ctm);
                                        if rects_here.iter().any(|r| {
                                            rect_contains(*r, placed)
                                        }) {
                                            drop = true;
                                            removed_names.push(name_str);
                                        }
                                    }
                                }
                            }
                            if drop {
                                images_removed += 1;
                            } else {
                                ops.push(op);
                            }
                        }
                        _ => ops.push(op),
                    }
                }
                let scrubbed_content = Content { operations: ops };
                match scrubbed_content.encode() {
                    Ok(bytes) => new_content.extend_from_slice(&bytes),
                    Err(_) => {
                        // Encoding failed: keep the original bytes
                        // (the paint below still hides the area).
                        new_content.extend_from_slice(&content_bytes);
                        painted_only.push(format!(
                            "page {page}: content could not be re-encoded; matches painted only"
                        ));
                    }
                }
            }
            Err(_) => {
                // Unparseable content: keep the original bytes and
                // rely on the paint below.
                new_content.extend_from_slice(&content_bytes);
                painted_only.push(format!(
                    "page {page}: content stream could not be parsed; matches painted only"
                ));
            }
        }
        // Paint black rectangles over every match on this page.
        for r in &rects_here {
            new_content.extend_from_slice(
                format!(
                    "q 0 0 0 rg {} {} {} {} re f Q\n",
                    fmt_num(r[0]),
                    fmt_num(r[1]),
                    fmt_num(r[2] - r[0]),
                    fmt_num(r[3] - r[1]),
                )
                .as_bytes(),
            );
        }
        replace_page_content(&mut doc, page_id, new_content)
            .map_err(|detail| unparseable(input, detail))?;
        for name in &removed_names {
            remove_named_resource(&mut doc, res_id, b"XObject", name);
        }
        // Manual rectangles whose text never appeared in any content
        // string: the paint hides it, but say so plainly.
        for m in &page_matches {
            if m.kind == RedactKind::Manual && !m.text.trim().is_empty() {
                let needle = winansi_encode_text(&m.text);
                let found = !needle.is_empty()
                    && original_bytes
                        .windows(needle.len())
                        .any(|w| w == needle.as_slice());
                if !found {
                    painted_only.push(format!(
                        "page {page}: \"{}\" painted over but not found in a text string",
                        m.text.chars().take(24).collect::<String>()
                    ));
                }
            }
        }
        progress(index + 1, pages.len());
    }
    // M22: scrub document metadata when asked (Info dictionary +
    // XMP stream), before the save so the output never carries it.
    let metadata_removed = if options.redact_metadata {
        crate::m22::scrub_document_metadata(&mut doc)
    } else {
        Vec::new()
    };
    doc.save(output).map_err(Error::Io)?;
    // Verify the output opens before it is delivered.
    let _ = open_and_validate(output)?;
    Ok(RedactOutcome {
        matches: all_matches,
        pages_redacted,
        strings_scrubbed,
        images_removed,
        painted_only,
        metadata_removed,
    })
}

/// Image XObjects on a page: name -> object id.
fn image_xobject_names(doc: &Document, res_id: ObjectId) -> HashMap<String, ObjectId> {
    let mut out = HashMap::new();
    let Ok(res) = doc.get_object(res_id) else {
        return out;
    };
    let Ok(res_dict) = res.as_dict() else {
        return out;
    };
    let Some(xobjects) = res_dict.get(b"XObject").ok().cloned() else {
        return out;
    };
    let dict_id = match xobjects {
        Object::Reference(id) => Some(id),
        Object::Dictionary(_) => None,
        _ => None,
    };
    let dict_obj = match dict_id {
        Some(id) => doc.get_object(id).ok().cloned(),
        None => Some(xobjects),
    };
    let Some(Object::Dictionary(d)) = dict_obj else {
        return out;
    };
    for (name_bytes, value) in d.iter() {
        let name = String::from_utf8_lossy(name_bytes).to_string();
        let Ok((_, obj)) = doc.dereference(value) else {
            continue;
        };
        if let Ok(xdict) = obj.as_dict() {
            if let Ok(Object::Name(subtype)) = xdict.get(b"Subtype") {
                if subtype == b"Image" {
                    if let Ok(id) = value.as_reference() {
                        out.insert(name, id);
                    }
                }
            }
        }
    }
    out
}

/// Multiply two CTMs (a then b): result = b ∘ a in PDF's
/// row-vector convention — `new = a * b` where the matrix is
/// [a b c d e f].
fn multiply_ctm(a: [f32; 6], b: [f32; 6]) -> [f32; 6] {
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}

/// The unit square [0,0,1,1] transformed by `ctm`, as [x0 y0 x1 y1].
fn transform_unit_square(ctm: [f32; 6]) -> [f32; 4] {
    let corners = [
        (0.0, 0.0),
        (1.0, 0.0),
        (0.0, 1.0),
        (1.0, 1.0),
    ];
    let mut x0 = f32::MAX;
    let mut y0 = f32::MAX;
    let mut x1 = f32::MIN;
    let mut y1 = f32::MIN;
    for (x, y) in corners {
        let px = ctm[0] * x + ctm[2] * y + ctm[4];
        let py = ctm[1] * x + ctm[3] * y + ctm[5];
        x0 = x0.min(px);
        y0 = y0.min(py);
        x1 = x1.max(px);
        y1 = y1.max(py);
    }
    [x0, y0, x1, y1]
}

/// Whether `inner` lies fully inside `outer` (1 pt tolerance).
fn rect_contains(outer: [f32; 4], inner: [f32; 4]) -> bool {
    inner[0] >= outer[0] - 1.0
        && inner[1] >= outer[1] - 1.0
        && inner[2] <= outer[2] + 1.0
        && inner[3] <= outer[3] + 1.0
}

// ---------------------------------------------------------------------------
// Compare PDFs (T-VEW-02)
// ---------------------------------------------------------------------------

/// How the comparison overlay PDF shows a differing page pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CompareMode {
    /// Old page left, new page right, differences boxed in red.
    #[default]
    SideBySide,
    /// New page with the changed regions boxed in red.
    Overlay,
}

/// Compare options (T-VEW-02).
#[derive(Debug, Clone)]
pub struct CompareOptions {
    /// How differing pages are drawn in the overlay PDF.
    pub mode: CompareMode,
    /// 0–100: higher means more sensitive (a smaller change still
    /// counts). Default 50 — a page counts as visually different
    /// when at least 1% of its pixels differ.
    pub sensitivity: u8,
}

impl Default for CompareOptions {
    fn default() -> Self {
        Self {
            mode: CompareMode::SideBySide,
            sensitivity: 50,
        }
    }
}

/// What kind of difference a page pair has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompareChangeKind {
    /// The pair is identical.
    Identical,
    /// Only the text differs.
    TextOnly,
    /// Only the rendering differs.
    VisualOnly,
    /// Text and rendering both differ.
    Both,
    /// The page exists only in the new file.
    AddedPage,
    /// The page exists only in the old file.
    RemovedPage,
}

/// One page pair's comparison result.
#[derive(Debug, Clone)]
pub struct PageChange {
    /// 1-based page number (position in the old file; for an added
    /// page, the position in the new file).
    pub page: u32,
    /// What changed.
    pub kind: CompareChangeKind,
    /// Text lines added in the new version (page text diff).
    pub added: Vec<String>,
    /// Text lines removed from the old version.
    pub removed: Vec<String>,
    /// Percentage of pixels that differ (0 for text-only pages).
    pub visual_diff_pct: f32,
    /// Changed regions in points, bottom-left origin, on the NEW
    /// page's coordinate space (empty when nothing visual changed).
    /// Each entry is [x0 y0 x1 y1 ratio]: the fifth element is the
    /// fraction of the cell's pixels that differ.
    pub diff_cells: Vec<[f32; 5]>,
}

/// Outcome of a compare run.
#[derive(Debug, Clone)]
pub struct CompareOutcome {
    /// One entry per page pair (plus added/removed pages), in order.
    pub pages: Vec<PageChange>,
    /// Pages that are identical.
    pub identical_pages: usize,
    /// Pages that differ (including added/removed pages).
    pub different_pages: usize,
    /// The overlay/side-by-side PDF that was written.
    pub overlay_path: PathBuf,
    /// The plain-text report that was written.
    pub report_path: PathBuf,
}

/// Visual comparison renders at this DPI (spec: pixel-by-pixel on
/// the renderings; 100 dpi keeps a 200-page run fast while a
/// one-word change still moves far more than 1% of a cell).
const COMPARE_DPI: f32 = 100.0;

/// Pixel channel tolerance: a pixel counts as different when any
/// channel differs by more than this (kills one-pixel font
/// rasterisation noise, spec rule 11).
const COMPARE_PIXEL_TOLERANCE: i32 = 12;

/// A 24×24 px cell counts as changed when more than this fraction
/// of its pixels differ.
const COMPARE_CELL_THRESHOLD: f32 = 0.05;

/// Normalise one text line for comparison (spec rule 12: whitespace
/// differences alone do not count).
fn normalise_line(line: &str) -> String {
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Line diff by longest common subsequence: returns
/// (added lines, removed lines) in document order.
fn diff_lines(old: &[String], new: &[String]) -> (Vec<String>, Vec<String>) {
    let n = old.len();
    let m = new.len();
    // LCS lengths table (pages are short; the O(n*m) table is fine).
    let mut dp = vec![vec![0usize; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[i][j] = if old[i] == new[j] {
                dp[i + 1][j + 1] + 1
            } else {
                dp[i + 1][j].max(dp[i][j + 1])
            };
        }
    }
    let mut added = Vec::new();
    let mut removed = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if old[i] == new[j] {
            i += 1;
            j += 1;
        } else if dp[i + 1][j] >= dp[i][j + 1] {
            removed.push(old[i].clone());
            i += 1;
        } else {
            added.push(new[j].clone());
            j += 1;
        }
    }
    while i < n {
        removed.push(old[i].clone());
        i += 1;
    }
    while j < m {
        added.push(new[j].clone());
        j += 1;
    }
    (added, removed)
}

/// Compare two PDFs (T-VEW-02). Writes the overlay PDF to
/// `output_dir/<stem>-compare.pdf` and the report to
/// `output_dir/<stem>-compare-report.txt`. Neither input is changed.
pub fn compare_pdfs(
    old_path: &Path,
    new_path: &Path,
    options: &CompareOptions,
    output_dir: &Path,
    output_stem: &str,
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> std::result::Result<CompareOutcome, Error> {
    let old_info = open_and_validate(old_path)?;
    let new_info = open_and_validate(new_path)?;
    let old_count = old_info.page_count as u32;
    let new_count = new_info.page_count as u32;
    let paired = old_count.min(new_count);
    let total = paired as usize + (old_count.max(new_count) - paired) as usize;
    // Visual threshold from the sensitivity: 50 -> 1.0% of pixels,
    // 0 -> 2.0%, 100 -> ~0%.
    let visual_threshold_pct = (100u32.saturating_sub(options.sensitivity as u32)) as f32 * 0.02;
    let mut changes: Vec<PageChange> = Vec::new();
    // Renders kept for the overlay PDF (only differing pairs).
    let mut renders: HashMap<u32, (Vec<u8>, u32, u32, Vec<u8>, u32, u32, (f32, f32))> =
        HashMap::new();
    for page in 1..=paired {
        if cancel.load(Ordering::SeqCst) {
            return Err(Error::Cancelled);
        }
        let (old_text, _) = page_text_chars(old_path, page - 1)
            .map_err(|e| crate::export::map_render_error(old_path, e))?;
        let (new_text, _) = page_text_chars(new_path, page - 1)
            .map_err(|e| crate::export::map_render_error(new_path, e))?;
        let old_lines: Vec<String> = old_text
            .lines()
            .map(normalise_line)
            .filter(|l| !l.is_empty())
            .collect();
        let new_lines: Vec<String> = new_text
            .lines()
            .map(normalise_line)
            .filter(|l| !l.is_empty())
            .collect();
        let (added, removed) = diff_lines(&old_lines, &new_lines);
        let text_changed = !added.is_empty() || !removed.is_empty();
        // Visual comparison at COMPARE_DPI.
        let old_bmp = render_page_rgba(old_path, page - 1, COMPARE_DPI)
            .map_err(|e| crate::export::map_render_error(old_path, e))?;
        let new_bmp = render_page_rgba(new_path, page - 1, COMPARE_DPI)
            .map_err(|e| crate::export::map_render_error(new_path, e))?;
        let (diff_pct, cells) = diff_bitmaps(&old_bmp, &new_bmp);
        // A page counts as visually different when a large share of
        // its pixels changed OR when any one 24 px cell changed
        // strongly: a one-word change moves few pixels overall
        // (a 24→40 pt resize moves ~0.6% of the page) but rewrites
        // its own cells almost completely, while one-pixel font
        // rasterisation noise never reaches a strong cell.
        let strong_cell = cells.iter().any(|c| cell_strong(c));
        let visual_changed = (diff_pct >= visual_threshold_pct && diff_pct > 0.0) || strong_cell;
        let kind = match (text_changed, visual_changed) {
            (false, false) => CompareChangeKind::Identical,
            (true, false) => CompareChangeKind::TextOnly,
            (false, true) => CompareChangeKind::VisualOnly,
            (true, true) => CompareChangeKind::Both,
        };
        if kind != CompareChangeKind::Identical {
            // Keep the renders for the overlay PDF.
            let old_jpeg = bitmap_to_jpeg(&old_bmp);
            let new_jpeg = bitmap_to_jpeg(&new_bmp);
            let (w_pt, h_pt) = crate::document::page_size_pt(new_path, page)
                .unwrap_or((new_bmp.width as f32 * 72.0 / COMPARE_DPI, new_bmp.height as f32 * 72.0 / COMPARE_DPI));
            renders.insert(
                page,
                (
                    old_jpeg,
                    old_bmp.width,
                    old_bmp.height,
                    new_jpeg,
                    new_bmp.width,
                    new_bmp.height,
                    (w_pt, h_pt),
                ),
            );
        }
        changes.push(PageChange {
            page,
            kind,
            added,
            removed,
            visual_diff_pct: if visual_changed { diff_pct } else { 0.0 },
            diff_cells: if visual_changed { cells } else { Vec::new() },
        });
        progress(page as usize, total.max(1));
    }
    // Pages that exist in only one file (spec rule 7).
    if new_count > old_count {
        for page in old_count + 1..=new_count {
            if cancel.load(Ordering::SeqCst) {
                return Err(Error::Cancelled);
            }
            let (new_text, _) = page_text_chars(new_path, page - 1)
                .map_err(|e| crate::export::map_render_error(new_path, e))?;
            let lines: Vec<String> = new_text
                .lines()
                .map(normalise_line)
                .filter(|l| !l.is_empty())
                .collect();
            changes.push(PageChange {
                page,
                kind: CompareChangeKind::AddedPage,
                added: lines,
                removed: Vec::new(),
                visual_diff_pct: 0.0,
                diff_cells: Vec::new(),
            });
            progress(page as usize, total.max(1));
        }
    } else if old_count > new_count {
        for page in new_count + 1..=old_count {
            if cancel.load(Ordering::SeqCst) {
                return Err(Error::Cancelled);
            }
            let (old_text, _) = page_text_chars(old_path, page - 1)
                .map_err(|e| crate::export::map_render_error(old_path, e))?;
            let lines: Vec<String> = old_text
                .lines()
                .map(normalise_line)
                .filter(|l| !l.is_empty())
                .collect();
            changes.push(PageChange {
                page,
                kind: CompareChangeKind::RemovedPage,
                added: Vec::new(),
                removed: lines,
                visual_diff_pct: 0.0,
                diff_cells: Vec::new(),
            });
            progress(page as usize, total.max(1));
        }
    }
    let identical_pages = changes
        .iter()
        .filter(|c| c.kind == CompareChangeKind::Identical)
        .count();
    let different_pages = changes.len() - identical_pages;
    let overlay_path = output_dir.join(format!("{output_stem}-compare.pdf"));
    let report_path = output_dir.join(format!("{output_stem}-compare-report.txt"));
    write_compare_report(
        &report_path,
        old_path,
        new_path,
        old_count,
        new_count,
        &changes,
        options,
    )?;
    write_compare_overlay(
        &overlay_path,
        old_path,
        new_path,
        &changes,
        &renders,
        options,
    )?;
    Ok(CompareOutcome {
        pages: changes,
        identical_pages,
        different_pages,
        overlay_path,
        report_path,
    })
}

/// Pixel-diff two renders of the same size: returns the percentage
/// of differing pixels and the changed 24 px cells as rectangles in
/// PDF points (bottom-left origin, new page's size). A cell is
/// encoded as [x0 y0 x1 y1 ratio] — the fifth element is the
/// fraction of the cell's pixels that differ, so the caller can tell
/// a strongly-changed cell from a noisy one.
fn diff_bitmaps(
    old: &crate::render::PageBitmap,
    new: &crate::render::PageBitmap,
) -> (f32, Vec<[f32; 5]>) {
    let w = old.width.min(new.width);
    let h = old.height.min(new.height);
    if w == 0 || h == 0 {
        return (100.0, Vec::new());
    }
    let size_differs = old.width != new.width || old.height != new.height;
    let mut diff_pixels = 0usize;
    let cell = 24u32;
    let cols = (w + cell - 1) / cell;
    let rows = (h + cell - 1) / cell;
    let mut cell_diff = vec![0usize; (cols * rows) as usize];
    let mut cell_total = vec![0usize; (cols * rows) as usize];
    for y in 0..h {
        for x in 0..w {
            let idx = ((y * old.width + x) * 4) as usize;
            let nidx = ((y * new.width + x) * 4) as usize;
            let same = (0..3).all(|c| {
                (old.rgba[idx + c] as i32 - new.rgba[nidx + c] as i32).abs()
                    <= COMPARE_PIXEL_TOLERANCE
            });
            let ci = ((y / cell) * cols + (x / cell)) as usize;
            cell_total[ci] += 1;
            if !same {
                diff_pixels += 1;
                cell_diff[ci] += 1;
            }
        }
    }
    let total = (w as usize) * (h as usize);
    let mut pct = diff_pixels as f32 * 100.0 / total as f32;
    if size_differs {
        pct = 100.0;
    }
    // Cells in points: x from the left, y flipped (bitmaps are
    // top-down, PDF is bottom-up).
    let pt_per_px = 72.0 / COMPARE_DPI;
    let page_h_pt = h as f32 * pt_per_px;
    let mut cells = Vec::new();
    for row in 0..rows {
        for col in 0..cols {
            let ci = (row * cols + col) as usize;
            if cell_total[ci] == 0 {
                continue;
            }
            if cell_diff[ci] as f32 / cell_total[ci] as f32 > COMPARE_CELL_THRESHOLD {
                let x0 = col as f32 * cell as f32 * pt_per_px;
                let x1 = ((col + 1) * cell).min(w) as f32 * pt_per_px;
                let top = row as f32 * cell as f32 * pt_per_px;
                let bottom = ((row + 1) * cell).min(h) as f32 * pt_per_px;
                let ratio = cell_diff[ci] as f32 / cell_total[ci] as f32;
                cells.push([x0, page_h_pt - bottom, x1, page_h_pt - top, ratio]);
            }
        }
    }
    if size_differs && cells.is_empty() {
        cells.push([0.0, 0.0, w as f32 * pt_per_px, page_h_pt, 1.0]);
    }
    (pct, cells)
}

/// Whether a diff cell changed strongly: more than 10% of its
/// pixels differ (a real redrawn region; rasterisation noise stays
/// far below this in a 24 px cell).
fn cell_strong(cell: &[f32; 5]) -> bool {
    cell[4] > 0.10
}

/// Encode an RGBA bitmap as a JPEG (RGB, quality 85).
fn bitmap_to_jpeg(bmp: &crate::render::PageBitmap) -> Vec<u8> {
    let mut rgb = Vec::with_capacity((bmp.width * bmp.height * 3) as usize);
    for px in bmp.rgba.chunks_exact(4) {
        rgb.push(px[0]);
        rgb.push(px[1]);
        rgb.push(px[2]);
    }
    let mut buf = Cursor::new(Vec::new());
    let mut encoder = JpegEncoder::new_with_quality(&mut buf, 85);
    let _ = encoder.encode(&rgb, bmp.width, bmp.height, image::ExtendedColorType::Rgb8);
    buf.into_inner()
}

/// Write the plain-text comparison report.
fn write_compare_report(
    path: &Path,
    old_path: &Path,
    new_path: &Path,
    old_count: u32,
    new_count: u32,
    changes: &[PageChange],
    options: &CompareOptions,
) -> std::result::Result<(), Error> {
    let mut out = String::new();
    out.push_str("PDF comparison report\n");
    out.push_str(&format!(
        "Old: {} ({} pages)\n",
        old_path.display(),
        old_count
    ));
    out.push_str(&format!(
        "New: {} ({} pages)\n",
        new_path.display(),
        new_count
    ));
    out.push_str(&format!(
        "Mode: {}\n",
        match options.mode {
            CompareMode::SideBySide => "side-by-side",
            CompareMode::Overlay => "content overlay",
        }
    ));
    let identical = changes
        .iter()
        .filter(|c| c.kind == CompareChangeKind::Identical)
        .count();
    out.push_str(&format!(
        "Result: {} of {} page pairs identical, {} different\n\n",
        identical,
        changes.len(),
        changes.len() - identical
    ));
    for change in changes {
        let kind = match change.kind {
            CompareChangeKind::Identical => "identical",
            CompareChangeKind::TextOnly => "text changed",
            CompareChangeKind::VisualOnly => "visually changed",
            CompareChangeKind::Both => "text and visually changed",
            CompareChangeKind::AddedPage => "page added in the new file",
            CompareChangeKind::RemovedPage => "page removed from the old file",
        };
        out.push_str(&format!("Page {}: {}\n", change.page, kind));
        if change.visual_diff_pct > 0.0 {
            out.push_str(&format!(
                "  Visual difference: {:.1}% of pixels, {} changed regions\n",
                change.visual_diff_pct,
                change.diff_cells.len()
            ));
        }
        for line in &change.removed {
            out.push_str(&format!("  - {line}\n"));
        }
        for line in &change.added {
            out.push_str(&format!("  + {line}\n"));
        }
    }
    std::fs::write(path, out.as_bytes()).map_err(Error::Io)?;
    Ok(())
}

/// Write the overlay PDF: a summary page, then one page per
/// differing pair (side-by-side or overlay, differences boxed red).
#[allow(clippy::too_many_arguments)]
fn write_compare_overlay(
    path: &Path,
    old_path: &Path,
    new_path: &Path,
    changes: &[PageChange],
    renders: &HashMap<u32, (Vec<u8>, u32, u32, Vec<u8>, u32, u32, (f32, f32))>,
    options: &CompareOptions,
) -> std::result::Result<(), Error> {
    let mut doc = Document::with_version("1.7");
    let font_id = add_base_font(&mut doc, "Helvetica");
    let mut page_ids: Vec<ObjectId> = Vec::new();
    // Summary page (A4 portrait).
    let differing: Vec<&PageChange> = changes
        .iter()
        .filter(|c| c.kind != CompareChangeKind::Identical)
        .collect();
    let mut summary = String::new();
    summary.push_str("BT /F-SUM 14 Tf 36 800 Td (PDF comparison) Tj ET\n");
    summary.push_str(&format!(
        "BT /F-SUM 10 Tf 36 780 Td (Old: {}) Tj ET\n",
        escape_ascii(old_path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default())
    ));
    summary.push_str(&format!(
        "BT /F-SUM 10 Tf 36 764 Td (New: {}) Tj ET\n",
        escape_ascii(new_path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default())
    ));
    summary.push_str(&format!(
        "BT /F-SUM 10 Tf 36 748 Td ({} of {} page pairs identical, {} different) Tj ET\n",
        changes.len() - differing.len(),
        changes.len(),
        differing.len()
    ));
    if differing.is_empty() {
        summary.push_str("BT /F-SUM 10 Tf 36 720 Td (No differences found.) Tj ET\n");
    }
    let mut y = 716.0f32;
    for change in &differing {
        if y < 60.0 {
            break;
        }
        let kind = match change.kind {
            CompareChangeKind::TextOnly => "text changed",
            CompareChangeKind::VisualOnly => "visually changed",
            CompareChangeKind::Both => "text and visually changed",
            CompareChangeKind::AddedPage => "page added in the new file",
            CompareChangeKind::RemovedPage => "page removed from the old file",
            CompareChangeKind::Identical => "identical",
        };
        summary.push_str(&format!(
            "BT /F-SUM 10 Tf 36 {} Td (Page {}: {}) Tj ET\n",
            fmt_num(y),
            change.page,
            escape_ascii(kind.to_string())
        ));
        y -= 16.0;
    }
    page_ids.push(add_text_page(&mut doc, font_id, "F-SUM", 595.0, 842.0, &summary));
    // One page per differing pair that has renders.
    for change in &differing {
        let Some((old_jpeg, ow, oh, new_jpeg, nw, nh, (w_pt, h_pt))) = renders.get(&change.page)
        else {
            continue;
        };
        let (page_w, page_h, left_x, right_x, draw_w, draw_h) = match options.mode {
            CompareMode::SideBySide => {
                let draw_w = w_pt / 2.0 - 12.0;
                let draw_h = draw_w * (*nh as f32) / (*nw as f32);
                let page_h = draw_h + 24.0;
                (w_pt + 24.0, page_h, 12.0, w_pt / 2.0 + 12.0, draw_w, draw_h)
            }
            CompareMode::Overlay => (*w_pt + 24.0, *h_pt + 24.0, 12.0, 12.0, *w_pt, *h_pt),
        };
        let _ = (ow, oh);
        let old_id = add_jpeg_xobject(&mut doc, old_jpeg.clone(), *ow, *oh);
        let new_id = add_jpeg_xobject(&mut doc, new_jpeg.clone(), *nw, *nh);
        let mut content = String::new();
        // Labels.
        match options.mode {
            CompareMode::SideBySide => {
                content.push_str(&format!(
                    "BT /F-SUM 10 Tf {} {} Td (OLD - page {}) Tj ET\n",
                    fmt_num(left_x),
                    fmt_num(page_h - 14.0),
                    change.page
                ));
                content.push_str(&format!(
                    "BT /F-SUM 10 Tf {} {} Td (NEW - page {}) Tj ET\n",
                    fmt_num(right_x),
                    fmt_num(page_h - 14.0),
                    change.page
                ));
                content.push_str(&format!(
                    "q {} 0 0 {} {} {} cm /Im-OLD Do Q\n",
                    fmt_num(draw_w),
                    fmt_num(draw_h),
                    fmt_num(left_x),
                    fmt_num(12.0),
                ));
                content.push_str(&format!(
                    "q {} 0 0 {} {} {} cm /Im-NEW Do Q\n",
                    fmt_num(draw_w),
                    fmt_num(draw_h),
                    fmt_num(right_x),
                    fmt_num(12.0),
                ));
                // Red boxes on both sides (cells are in new-page
                // points; scale them to the drawn half-width).
                let scale = draw_w / w_pt;
                for cell in &change.diff_cells {
                    let (cx0, cy0, cx1, cy1) = (
                        left_x + cell[0] * scale,
                        12.0 + cell[1] * scale,
                        left_x + cell[2] * scale,
                        12.0 + cell[3] * scale,
                    );
                    content.push_str(&format!(
                        "q 1 0 0 RG 2 w {} {} {} {} re S Q\n",
                        fmt_num(cx0),
                        fmt_num(cy0),
                        fmt_num(cx1 - cx0),
                        fmt_num(cy1 - cy0),
                    ));
                    let (nx0, ny0, nx1, ny1) = (
                        right_x + cell[0] * scale,
                        12.0 + cell[1] * scale,
                        right_x + cell[2] * scale,
                        12.0 + cell[3] * scale,
                    );
                    content.push_str(&format!(
                        "q 1 0 0 RG 2 w {} {} {} {} re S Q\n",
                        fmt_num(nx0),
                        fmt_num(ny0),
                        fmt_num(nx1 - nx0),
                        fmt_num(ny1 - ny0),
                    ));
                }
            }
            CompareMode::Overlay => {
                content.push_str(&format!(
                    "BT /F-SUM 10 Tf {} {} Td (NEW - page {}, changes in red) Tj ET\n",
                    fmt_num(left_x),
                    fmt_num(page_h - 14.0),
                    change.page
                ));
                content.push_str(&format!(
                    "q {} 0 0 {} {} {} cm /Im-NEW Do Q\n",
                    fmt_num(draw_w),
                    fmt_num(draw_h),
                    fmt_num(left_x),
                    fmt_num(12.0),
                ));
                for cell in &change.diff_cells {
                    content.push_str(&format!(
                        "q 1 0 0 RG 2 w {} {} {} {} re S Q\n",
                        fmt_num(left_x + cell[0]),
                        fmt_num(12.0 + cell[1]),
                        fmt_num(cell[2] - cell[0]),
                        fmt_num(cell[3] - cell[1]),
                    ));
                }
            }
        }
        let mut resources = Dictionary::new();
        let mut fonts = Dictionary::new();
        fonts.set(b"F-SUM", Object::Reference(font_id));
        resources.set(b"Font", Object::Dictionary(fonts));
        let mut xobjects = Dictionary::new();
        xobjects.set(b"Im-OLD", Object::Reference(old_id));
        xobjects.set(b"Im-NEW", Object::Reference(new_id));
        resources.set(b"XObject", Object::Dictionary(xobjects));
        let mut stream = Stream::new(Dictionary::new(), content.into_bytes());
        let _ = stream.compress();
        let content_id = doc.add_object(Object::Stream(stream));
        let page_id = doc.add_object(Object::Dictionary({
            let mut d = Dictionary::new();
            d.set(b"Type", Object::Name(b"Page".to_vec()));
            d.set(
                b"MediaBox",
                Object::Array(vec![
                    Object::Integer(0),
                    Object::Integer(0),
                    Object::Real(page_w),
                    Object::Real(page_h),
                ]),
            );
            d.set(b"Resources", Object::Dictionary(resources));
            d.set(b"Contents", Object::Reference(content_id));
            d
        }));
        page_ids.push(page_id);
    }
    finish_overlay_doc(&mut doc, page_ids, path)?;
    Ok(())
}

/// Escape text for a literal PDF string inside the overlay summary
/// (ASCII only — the report file keeps the full text).
fn escape_ascii(text: String) -> String {
    let clean = ascii_for_pdf(&text);
    String::from_utf8_lossy(&escape_pdf_string(clean.as_bytes())).into_owned()
}

/// Add one text-only page to a document under construction.
fn add_text_page(
    doc: &mut Document,
    font_id: ObjectId,
    font_name: &str,
    page_w: f32,
    page_h: f32,
    content: &str,
) -> ObjectId {
    let mut resources = Dictionary::new();
    let mut fonts = Dictionary::new();
    fonts.set(font_name.as_bytes(), Object::Reference(font_id));
    resources.set(b"Font", Object::Dictionary(fonts));
    let mut stream = Stream::new(Dictionary::new(), content.as_bytes().to_vec());
    let _ = stream.compress();
    let content_id = doc.add_object(Object::Stream(stream));
    doc.add_object(Object::Dictionary({
        let mut d = Dictionary::new();
        d.set(b"Type", Object::Name(b"Page".to_vec()));
        d.set(
            b"MediaBox",
            Object::Array(vec![
                Object::Integer(0),
                Object::Integer(0),
                Object::Real(page_w),
                Object::Real(page_h),
            ]),
        );
        d.set(b"Resources", Object::Dictionary(resources));
        d.set(b"Contents", Object::Reference(content_id));
        d
    }))
}

/// Finish a from-scratch document: page tree + catalog + save.
fn finish_overlay_doc(
    doc: &mut Document,
    page_ids: Vec<ObjectId>,
    output: &Path,
) -> std::result::Result<(), Error> {
    doc.max_id = doc.objects.keys().map(|(n, _)| *n).max().unwrap_or(0);
    let pages_id = doc.add_object(Object::Dictionary({
        let mut d = Dictionary::new();
        d.set(b"Type", Object::Name(b"Pages".to_vec()));
        d.set(
            b"Kids",
            Object::Array(page_ids.iter().map(|id| Object::Reference(*id)).collect()),
        );
        d.set(b"Count", Object::Integer(page_ids.len() as i64));
        d
    }));
    for pid in &page_ids {
        if let Ok(page) = doc.get_dictionary_mut(*pid) {
            page.set(b"Parent", Object::Reference(pages_id));
        }
    }
    let catalog_id = doc.add_object(Object::Dictionary({
        let mut d = Dictionary::new();
        d.set(b"Type", Object::Name(b"Catalog".to_vec()));
        d.set(b"Pages", Object::Reference(pages_id));
        d
    }));
    doc.trailer.set(b"Root", Object::Reference(catalog_id));
    doc.max_id = doc.objects.keys().map(|(n, _)| *n).max().unwrap_or(0);
    doc.save(output).map_err(Error::Io)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Repair PDF (T-CMP-13)
// ---------------------------------------------------------------------------

/// Outcome of a repair run.
#[derive(Debug, Clone)]
pub struct RepairOutcome {
    /// Pages recovered into the output.
    pub pages_recovered: usize,
    /// Pages the damaged file claimed to have (0 when the claim
    /// itself could not be read).
    pub pages_claimed: usize,
    /// Pages that were lost (by number, in the damaged file's
    /// numbering).
    pub pages_lost: Vec<u32>,
    /// What damage was found, in plain language.
    pub damage_found: Vec<String>,
    /// The output was verified to open after the repair.
    pub verified: bool,
}

/// Repair a damaged PDF (T-CMP-13). The input file is never
/// modified. The output is verified to open before it is returned;
/// a file with nothing recoverable produces no output and an error.
pub fn repair_pdf(
    input: &Path,
    output: &Path,
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> std::result::Result<RepairOutcome, Error> {
    let raw = std::fs::read(input).map_err(Error::Io)?;
    if cancel.load(Ordering::SeqCst) {
        return Err(Error::Cancelled);
    }
    let mut damage: Vec<String> = Vec::new();
    // 0. Not a PDF at all.
    let Some(header_at) = find_subslice(&raw, b"%PDF-") else {
        return Err(unparseable(
            input,
            "nothing could be recovered — the file is not a PDF".to_string(),
        ));
    };
    let mut bytes: Vec<u8> = raw.clone();
    if header_at > 0 {
        damage.push(format!(
            "garbage before the PDF header ({header_at} bytes) was stripped"
        ));
        bytes = bytes[header_at..].to_vec();
    }
    // Trailing garbage after the last %%EOF is stripped (lopdf
    // tolerates some of it, but a clean tail makes the xref rebuild
    // below deterministic).
    if let Some(eof_at) = find_last_subslice(&bytes, b"%%EOF") {
        let tail = &bytes[eof_at + 5..];
        if tail.iter().any(|b| !b.is_ascii_whitespace()) {
            damage.push("trailing garbage after the last %%EOF was stripped".to_string());
            bytes.truncate(eof_at + 5);
        }
    }
    progress(1, 4);
    // 1. Straight load: a file whose damage is only in the trailer
    // or whose xref lopdf already tolerates.
    if let Ok(tmp) = write_temp_bytes(&bytes) {
        if let Ok(info) = open_and_validate(&tmp) {
            let _ = std::fs::remove_file(&tmp);
            let mut doc = load_validated_document(&tmp)
                .or_else(|_| Document::load(&tmp).map_err(|e| Error::Lopdf(e)));
            if let Ok(doc) = &mut doc {
                doc.save(output).map_err(Error::Io)?;
                let _ = open_and_validate(output)?;
                if damage.is_empty() {
                    damage.push(
                        "the file opened, but its cross-reference table was rebuilt on save"
                            .to_string(),
                    );
                }
                progress(4, 4);
                return Ok(RepairOutcome {
                    pages_recovered: info.page_count,
                    pages_claimed: info.page_count,
                    pages_lost: Vec::new(),
                    damage_found: damage,
                    verified: true,
                });
            }
        }
        let _ = std::fs::remove_file(&tmp);
    }
    if cancel.load(Ordering::SeqCst) {
        return Err(Error::Cancelled);
    }
    progress(2, 4);
    // 2. Rebuild the cross-reference table from the objects found in
    // the file, then load that.
    let rebuilt = rebuild_xref(&bytes);
    let rebuilt_path = write_temp_bytes(&rebuilt)?;
    let mut outcome = try_load_and_save(&rebuilt_path, output, &mut damage);
    if outcome.is_err() {
        // 3. Salvage: rebuild a fresh document from the complete
        // objects still in the file (the catalog is usually gone).
        outcome = salvage_pages(&bytes, output, &mut damage);
    }
    let _ = std::fs::remove_file(&rebuilt_path);
    progress(4, 4);
    match outcome {
        Ok(o) => Ok(o),
        Err(_) => Err(unparseable(
            input,
            "nothing could be recovered — no readable page was found in the file".to_string(),
        )),
    }
}

/// Load `path` (a repaired candidate) and save it as `output`.
/// Returns the recovered page count on success.
fn try_load_and_save(
    path: &Path,
    output: &Path,
    damage: &mut Vec<String>,
) -> std::result::Result<RepairOutcome, Error> {
    let info = open_and_validate(path)?;
    let mut doc = Document::load(path).map_err(Error::Lopdf)?;
    doc.save(output).map_err(Error::Io)?;
    let _ = open_and_validate(output)?;
    if damage.iter().all(|d| !d.contains("cross-reference")) {
        damage.push("the cross-reference table was rebuilt from the objects found".to_string());
    }
    Ok(RepairOutcome {
        pages_recovered: info.page_count,
        pages_claimed: info.page_count,
        pages_lost: Vec::new(),
        damage_found: damage.clone(),
        verified: true,
    })
}

/// Salvage the pages that still read, straight from the damaged
/// bytes: scan for complete `N G obj ... endobj` objects, keep the
/// page dictionaries whose MediaBox and content stream both
/// survived, and rebuild a fresh document around them with a
/// SYNTHESISED catalog + Pages root (the original catalog is
/// usually past the truncation point, so it cannot be recovered —
/// only the pages can). Pages are numbered by their position among
/// the recovered page objects, which is the document order for the
/// files this tool can repair.
fn salvage_pages(
    bytes: &[u8],
    output: &Path,
    damage: &mut Vec<String>,
) -> std::result::Result<RepairOutcome, Error> {
    let objects = scan_objects(bytes);
    if objects.is_empty() {
        return Err(Error::EmptyDocument {
            path: output.to_path_buf(),
        });
    }
    // How many pages did the file claim? Count the page dicts found
    // plus the /Count of any recovered Pages node, falling back to
    // the page-dict count.
    let page_objs: Vec<(u32, u32)> = objects
        .iter()
        .filter(|(_, _, body)| is_page_dict(body))
        .map(|(n, g, _)| (*n, *g))
        .collect();
    if page_objs.is_empty() {
        return Err(Error::EmptyDocument {
            path: output.to_path_buf(),
        });
    }
    let claimed = objects
        .iter()
        .filter(|(_, _, body)| is_pages_node(body))
        .filter_map(|(_, _, body)| pages_count(body))
        .max()
        .unwrap_or(page_objs.len() as u32)
        .max(page_objs.len() as u32);
    let synthetic = build_synthetic_doc(bytes, &objects, &page_objs);
    let synth_path = write_temp_bytes(&synthetic)?;
    let result = salvage_from_synthetic(&synth_path, output, damage, claimed, page_objs.len());
    let _ = std::fs::remove_file(&synth_path);
    result
}

/// One complete object found in damaged bytes: (number, generation,
/// body bytes between `obj` and `endobj`, exclusive).
fn scan_objects(bytes: &[u8]) -> Vec<(u32, u32, Vec<u8>)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + 3 < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            let mut num: u32 = 0;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                num = num.saturating_mul(10).saturating_add((bytes[i] - b'0') as u32);
                i += 1;
            }
            if i < bytes.len() && bytes[i] == b' ' {
                i += 1;
                let mut gen_no: u32 = 0;
                let mut has_gen = false;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    gen_no = gen_no
                        .saturating_mul(10)
                        .saturating_add((bytes[i] - b'0') as u32);
                    i += 1;
                    has_gen = true;
                }
                if has_gen && i + 4 <= bytes.len() && &bytes[i..i + 4] == b" obj" {
                    let body_start = i + 4;
                    if let Some(end) = find_subslice(&bytes[body_start..], b"endobj") {
                        let body = bytes[body_start..body_start + end].to_vec();
                        out.push((num, gen_no, body));
                        i = body_start + end + 6;
                        continue;
                    }
                }
            }
            i = start + 1;
        } else {
            i += 1;
        }
    }
    out
}

/// Whether an object body is a page dictionary (`/Type /Page`,
/// but not `/Type /Pages`).
fn is_page_dict(body: &[u8]) -> bool {
    let text = String::from_utf8_lossy(body);
    text.contains("/Type") && text.contains("/Page") && !text.contains("/Pages")
}

/// Whether an object body is a Pages node.
fn is_pages_node(body: &[u8]) -> bool {
    String::from_utf8_lossy(body).contains("/Type /Pages")
        || String::from_utf8_lossy(body).contains("/Type/Pages")
}

/// The `/Count` of a Pages node, if it parses.
fn pages_count(body: &[u8]) -> Option<u32> {
    let text = String::from_utf8_lossy(body);
    let pos = text.find("/Count")?;
    text[pos + 6..]
        .split(|c: char| !c.is_ascii_digit())
        .find(|s| !s.is_empty())
        .and_then(|s| s.parse::<u32>().ok())
}

/// Build a loadable PDF from the recovered objects plus a
/// synthesised Pages root (all recovered page dicts as Kids) and
/// catalog, with a fresh xref table.
fn build_synthetic_doc(
    _bytes: &[u8],
    objects: &[(u32, u32, Vec<u8>)],
    page_objs: &[(u32, u32)],
) -> Vec<u8> {
    let max_num = objects.iter().map(|(n, _, _)| *n).max().unwrap_or(0);
    let pages_num = max_num + 1;
    let catalog_num = max_num + 2;
    let mut out: Vec<u8> = b"%PDF-1.7\n".to_vec();
    let mut offsets: HashMap<u32, usize> = HashMap::new();
    for (num, _gen_no, body) in objects {
        offsets.insert(*num, out.len());
        out.extend_from_slice(format!("{num} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        if !body.ends_with(b"\n") {
            out.push(b'\n');
        }
        out.extend_from_slice(b"endobj\n");
    }
    let kids: Vec<String> = page_objs
        .iter()
        .map(|(n, g)| format!("{n} {g} R"))
        .collect();
    offsets.insert(pages_num, out.len());
    out.extend_from_slice(
        format!(
            "{pages_num} 0 obj\n<< /Type /Pages /Kids [{}] /Count {} >>\nendobj\n",
            kids.join(" "),
            page_objs.len()
        )
        .as_bytes(),
    );
    offsets.insert(catalog_num, out.len());
    out.extend_from_slice(
        format!("{catalog_num} 0 obj\n<< /Type /Catalog /Pages {pages_num} 0 R >>\nendobj\n")
            .as_bytes(),
    );
    let size = catalog_num + 1;
    let xref_at = out.len();
    let mut xref = format!("xref\n0 {size}\n0000000000 65535 f \n").into_bytes();
    for n in 1..=max_num + 2 {
        match offsets.get(&n) {
            Some(off) => xref.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes()),
            None => xref.extend_from_slice(b"0000000000 00000 f \n"),
        }
    }
    out.extend_from_slice(&xref);
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {size} /Root {catalog_num} 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
        )
        .as_bytes(),
    );
    out
}

/// Load a synthesised document, keep the pages that still read, and
/// assemble them into the output.
fn salvage_from_synthetic(
    synth_path: &Path,
    output: &Path,
    damage: &mut Vec<String>,
    claimed: u32,
    found_pages: usize,
) -> std::result::Result<RepairOutcome, Error> {
    let mut doc = Document::load(synth_path).map_err(Error::Lopdf)?;
    let pages = doc.get_pages();
    if pages.is_empty() {
        return Err(Error::EmptyDocument {
            path: synth_path.to_path_buf(),
        });
    }
    let mut good: Vec<u32> = Vec::new();
    let mut lost: Vec<u32> = Vec::new();
    for (number, page_id) in &pages {
        if page_readable(&doc, *page_id) {
            good.push(*number);
        } else {
            lost.push(*number);
        }
    }
    if good.is_empty() {
        return Err(Error::EmptyDocument {
            path: synth_path.to_path_buf(),
        });
    }
    // Pages lost = claimed pages that are not among the recovered
    // ones (the file may also have lost page dicts entirely — those
    // count as lost too).
    let mut lost_all: Vec<u32> = lost.clone();
    if claimed as usize > found_pages {
        for n in (found_pages as u32 + 1)..=claimed {
            if !lost_all.contains(&n) {
                lost_all.push(n);
            }
        }
    }
    lost_all.sort_unstable();
    let mut merged = Document::with_version("1.7");
    let mut max_id: u32 = 1;
    let mut all_pages: Vec<ObjectId> = Vec::new();
    let mut first_catalog: Option<(ObjectId, Object)> = None;
    append_part(
        &mut merged,
        &mut doc,
        synth_path,
        &good,
        &mut max_id,
        &mut all_pages,
        &mut first_catalog,
    )?;
    finish_merged(&mut merged, &all_pages, first_catalog, output)?;
    merged.save(output).map_err(Error::Io)?;
    let _ = open_and_validate(output)?;
    damage.push(format!(
        "{} of {claimed} pages recovered; pages {} were lost",
        good.len(),
        lost_all
            .iter()
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    ));
    Ok(RepairOutcome {
        pages_recovered: good.len(),
        pages_claimed: claimed as usize,
        pages_lost: lost_all,
        damage_found: damage.clone(),
        verified: true,
    })
}

/// Whether one page of a damaged document still reads: a readable
/// page dictionary, a MediaBox (own or inherited), and — when it
/// declares `/Contents` — a non-empty content stream. A page with no
/// `/Contents` is a blank page and counts as readable.
fn page_readable(doc: &Document, page_id: ObjectId) -> bool {
    if doc.get_dictionary(page_id).is_err() {
        return false;
    }
    if page_box(doc, page_id).is_none() {
        return false;
    }
    let declares = doc
        .get_dictionary(page_id)
        .map(|d| d.get(b"Contents").is_ok())
        .unwrap_or(false);
    !declares || !doc.get_page_content(page_id).is_empty()
}

/// Find the first occurrence of `needle` in `haystack`.
fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|w| w == needle)
}

/// Find the last occurrence of `needle` in `haystack`.
fn find_last_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .rposition(|w| w == needle)
}

/// Write bytes to a temporary file and return its path (the caller
/// removes it).
fn write_temp_bytes(bytes: &[u8]) -> std::result::Result<PathBuf, Error> {
    let path = std::env::temp_dir().join(format!(
        "pdf-all-in-one-247-repair-{}.pdf",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::write(&path, bytes).map_err(Error::Io)?;
    Ok(path)
}

/// Rebuild a PDF's cross-reference table from the objects found in
/// `bytes`: scan for every `N G obj` header, record its byte offset,
/// keep everything up to the last `endobj`, and append a fresh xref
/// table + trailer. The `/Root` reference is recovered from any
/// trailer dictionary in the file; without it the rebuild cannot
/// name a catalog and fails (the caller then tries salvage).
fn rebuild_xref(bytes: &[u8]) -> Vec<u8> {
    // Object offsets: (object number, generation, byte offset).
    let mut objects: Vec<(u32, u32, usize)> = Vec::new();
    let mut i = 0;
    while i + 3 < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            let mut num: u32 = 0;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                num = num.saturating_mul(10).saturating_add((bytes[i] - b'0') as u32);
                i += 1;
            }
            if i < bytes.len() && bytes[i] == b' ' {
                i += 1;
                let mut gen_no: u32 = 0;
                let mut has_gen = false;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    gen_no = gen_no.saturating_mul(10).saturating_add((bytes[i] - b'0') as u32);
                    i += 1;
                    has_gen = true;
                }
                if has_gen && i + 3 < bytes.len() && &bytes[i..i + 4] == b" obj" {
                    objects.push((num, gen_no, start));
                    i += 4;
                    continue;
                }
            }
            i = start + 1;
        } else {
            i += 1;
        }
    }
    if objects.is_empty() {
        return bytes.to_vec();
    }
    // Keep the file up to the end of the last complete object.
    let mut body_end = bytes.len();
    if let Some(last_endobj) = find_last_subslice(bytes, b"endobj") {
        body_end = last_endobj + 6;
    }
    let mut out: Vec<u8> = bytes[..body_end].to_vec();
    if !out.ends_with(b"\n") {
        out.push(b'\n');
    }
    let max_num = objects.iter().map(|(n, _, _)| *n).max().unwrap_or(0);
    let size = max_num + 1;
    // The /Root reference, from any trailer in the file.
    let root = find_root_ref(bytes).unwrap_or((1, 0));
    // Fresh xref: one free entry (object 0) + one entry per object
    // number 1..=max_num (missing numbers are free entries).
    let mut by_num: HashMap<u32, (u32, usize)> = HashMap::new();
    for (num, gen_no, off) in &objects {
        by_num.entry(*num).or_insert((*gen_no, *off));
    }
    let xref_at = out.len();
    let mut xref = format!("xref\n0 {size}\n0000000000 65535 f \n").into_bytes();
    for n in 1..=max_num {
        match by_num.get(&n) {
            Some((gen_no, off)) => {
                xref.extend_from_slice(format!("{off:010} {gen_no:05} n \n").as_bytes());
            }
            None => {
                xref.extend_from_slice(b"0000000000 00000 f \n");
            }
        }
    }
    out.extend_from_slice(&xref);
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {size} /Root {root_num} {root_gen} R >>\nstartxref\n{xref_at}\n%%EOF\n",
            root_num = root.0,
            root_gen = root.1
        )
        .as_bytes(),
    );
    out
}

/// Find `/Root N G R` in any trailer dictionary in the file.
fn find_root_ref(bytes: &[u8]) -> Option<(u32, u32)> {
    let text = String::from_utf8_lossy(bytes);
    let mut search_from = 0;
    while let Some(pos) = text[search_from..].find("/Root") {
        let rest = &text[search_from + pos + 5..];
        let mut nums = rest
            .split(|c: char| !c.is_ascii_digit())
            .filter(|s| !s.is_empty())
            .take(2);
        if let (Some(a), Some(b)) = (nums.next(), nums.next()) {
            if let (Ok(n), Ok(g)) = (a.parse::<u32>(), b.parse::<u32>()) {
                return Some((n, g));
            }
        }
        search_from += pos + 5;
    }
    None
}

// ---------------------------------------------------------------------------
// Edit PDF (T-EDT-01) — add / annotate only, never edit original text
// ---------------------------------------------------------------------------

/// One thing to add to a page. All positions are millimetres from
/// the TOP-LEFT of the page.
#[derive(Debug, Clone)]
pub enum EditItem {
    /// Text at (x, y) — the TOP-LEFT of the text.
    Text {
        page: u32,
        x_mm: f32,
        y_mm: f32,
        text: String,
        font: String,
        size_pt: f32,
        color: (f32, f32, f32),
    },
    /// An image, drawn at (x, y) with the given size.
    Image {
        page: u32,
        x_mm: f32,
        y_mm: f32,
        w_mm: f32,
        h_mm: f32,
        path: PathBuf,
    },
    /// An outlined (or filled) rectangle.
    Rect {
        page: u32,
        x_mm: f32,
        y_mm: f32,
        w_mm: f32,
        h_mm: f32,
        color: (f32, f32, f32),
        fill: bool,
        width_pt: f32,
    },
    /// An outlined (or filled) ellipse in the given box.
    Ellipse {
        page: u32,
        x_mm: f32,
        y_mm: f32,
        w_mm: f32,
        h_mm: f32,
        color: (f32, f32, f32),
        fill: bool,
        width_pt: f32,
    },
    /// A straight line.
    Line {
        page: u32,
        x1_mm: f32,
        y1_mm: f32,
        x2_mm: f32,
        y2_mm: f32,
        color: (f32, f32, f32),
        width_pt: f32,
    },
    /// A line with an arrow head at its end.
    Arrow {
        page: u32,
        x1_mm: f32,
        y1_mm: f32,
        x2_mm: f32,
        y2_mm: f32,
        color: (f32, f32, f32),
        width_pt: f32,
    },
    /// A freehand stroke (points in mm from the page top-left).
    Freehand {
        page: u32,
        points_mm: Vec<(f32, f32)>,
        color: (f32, f32, f32),
        width_pt: f32,
    },
    /// A translucent highlight rectangle.
    Highlight {
        page: u32,
        x_mm: f32,
        y_mm: f32,
        w_mm: f32,
        h_mm: f32,
        color: (f32, f32, f32),
    },
    /// An opaque white rectangle (white-out).
    WhiteOut {
        page: u32,
        x_mm: f32,
        y_mm: f32,
        w_mm: f32,
        h_mm: f32,
    },
}

/// Edit options (T-EDT-01).
#[derive(Debug, Clone, Default)]
pub struct EditOptions {
    /// Items to add, in z-order (later items draw over earlier ones).
    pub items: Vec<EditItem>,
    /// Form values: (field name, value) for text fields found in
    /// the document's AcroForm.
    pub form_values: Vec<(String, String)>,
}

/// Outcome of an edit run.
#[derive(Debug, Clone)]
pub struct EditOutcome {
    /// Items drawn.
    pub items_applied: usize,
    /// Form fields that were filled.
    pub fields_filled: Vec<String>,
    /// Requested field names that do not exist in the document.
    pub fields_missing: Vec<String>,
}

/// List the text-field names in a PDF's AcroForm (empty when the
/// document has no form). Used by the UI so the user can fill in
/// exactly the fields that exist.
pub fn list_form_fields(input: &Path) -> std::result::Result<Vec<String>, Error> {
    let doc = load_validated_document(input)?;
    let mut names = Vec::new();
    collect_form_fields(&doc, &mut names);
    names.sort();
    names.dedup();
    Ok(names)
}

fn collect_form_fields(doc: &Document, names: &mut Vec<String>) {
    let Ok(catalog) = doc.catalog() else {
        return;
    };
    let Some(acro) = catalog.get(b"AcroForm").ok().cloned() else {
        return;
    };
    let Ok((_, acro_obj)) = doc.dereference(&acro) else {
        return;
    };
    let Ok(acro_dict) = acro_obj.as_dict() else {
        return;
    };
    let Ok(fields) = acro_dict.get(b"Fields") else {
        return;
    };
    let Ok((_, fields_obj)) = doc.dereference(fields) else {
        return;
    };
    let Ok(items) = fields_obj.as_array() else {
        return;
    };
    for item in items {
        walk_field(doc, item, names, None);
    }
}

fn walk_field(doc: &Document, item: &Object, names: &mut Vec<String>, prefix: Option<String>) {
    let Ok((_, obj)) = doc.dereference(item) else {
        return;
    };
    let Ok(dict) = obj.as_dict() else {
        return;
    };
    // A field's full name is its ancestors' /T values joined with
    // dots; this walk carries the prefix down through /Kids.
    let own = match dict.get(b"T") {
        Ok(Object::String(bytes, _)) => Some(decode_pdf_string(bytes)),
        _ => None,
    };
    let full = match (&prefix, &own) {
        (Some(p), Some(o)) => format!("{p}.{o}"),
        (None, Some(o)) => o.clone(),
        (Some(p), None) => p.clone(),
        (None, None) => String::new(),
    };
    let is_text = matches!(dict.get(b"FT"), Ok(Object::Name(ft)) if ft == b"Tx");
    if is_text && !full.is_empty() {
        names.push(full.clone());
    }
    if let Ok(kids) = dict.get(b"Kids") {
        if let Ok((_, kids_obj)) = doc.dereference(kids) {
            if let Ok(kids_arr) = kids_obj.as_array() {
                for kid in kids_arr {
                    walk_field(doc, kid, names, Some(full.clone()));
                }
            }
        }
    }
}

/// Edit a PDF (T-EDT-01): add the items as new content streams and
/// fill the requested form fields. The original content is never
/// rewritten — items are appended, and form values are set on the
/// field dictionaries with `/NeedAppearances` so viewers render them.
pub fn edit_pdf(
    input: &Path,
    options: &EditOptions,
    output: &Path,
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> std::result::Result<EditOutcome, Error> {
    let info = open_and_validate(input)?;
    if options.items.is_empty() && options.form_values.is_empty() {
        return Err(unparseable(
            input,
            "nothing to add — add text, an image, a shape or a form value first".to_string(),
        ));
    }
    // Validate pages up front so a bad page number fails before any
    // work is written.
    for item in &options.items {
        let page = item_page(item);
        if page == 0 || page > info.page_count as u32 {
            return Err(unparseable(
                input,
                format!(
                    "page {page} is beyond the end of the document ({} pages)",
                    info.page_count
                ),
            ));
        }
    }
    let mut doc = load_validated_document(input)?;
    let pages_map = doc.get_pages();
    // Group items by page, keeping the user's z-order within a page.
    let mut by_page: HashMap<u32, Vec<&EditItem>> = HashMap::new();
    for item in &options.items {
        by_page.entry(item_page(item)).or_default().push(item);
    }
    let mut items_applied = 0usize;
    let total = by_page.len().max(1);
    let mut done = 0usize;
    for (page, items) in &by_page {
        if cancel.load(Ordering::SeqCst) {
            return Err(Error::Cancelled);
        }
        let page_id = pages_map[page];
        let pbox = page_box(&doc, page_id)
            .ok_or_else(|| unparseable(input, format!("page {page} has no readable page box")))?;
        let res_id = ensure_resources(&mut doc, page_id)
            .map_err(|detail| unparseable(input, detail))?;
        let mut content: Vec<u8> = Vec::new();
        let mut font_ids: HashMap<String, ObjectId> = HashMap::new();
        let mut gs_id: Option<ObjectId> = None;
        for item in items {
            match item {
                EditItem::Text {
                    text,
                    font,
                    size_pt,
                    color,
                    x_mm,
                    y_mm,
                    ..
                } => {
                    let base = crate::stamp::base_font_from_name(font);
                    let font_id = *font_ids.entry(base.pdf_name().to_string()).or_insert_with(
                        || add_base_font(&mut doc, base.pdf_name()),
                    );
                    let font_name = add_named_resource(&mut doc, res_id, b"Font", "F-ED", font_id)
                        .map_err(|detail| unparseable(input, detail))?;
                    let bytes = winansi_encode_text(text);
                    let (x, top) = (pbox[0] + x_mm * MM_TO_PT, pbox[3] - y_mm * MM_TO_PT);
                    content.extend_from_slice(b"q\n");
                    content.extend_from_slice(color_ops(*color).as_bytes());
                    content.extend_from_slice(b"\n");
                    content.extend_from_slice(
                        format!(
                            "BT /{} {} Tf {} {} Td (",
                            font_name,
                            fmt_num(*size_pt),
                            fmt_num(x),
                            fmt_num(top - size_pt),
                        )
                        .as_bytes(),
                    );
                    content.extend_from_slice(&escape_pdf_string(&bytes));
                    content.extend_from_slice(b") Tj ET\nQ\n");
                    items_applied += 1;
                }
                EditItem::Image {
                    x_mm,
                    y_mm,
                    w_mm,
                    h_mm,
                    path,
                    ..
                } => {
                    let (id, iw, ih) = add_image_xobject(&mut doc, path)
                        .map_err(|detail| unparseable(input, detail))?;
                    let xobj = add_named_resource(&mut doc, res_id, b"XObject", "Im-ED", id)
                        .map_err(|detail| unparseable(input, detail))?;
                    let (x, top) = (pbox[0] + x_mm * MM_TO_PT, pbox[3] - y_mm * MM_TO_PT);
                    let w = w_mm * MM_TO_PT;
                    let h = h_mm * MM_TO_PT;
                    let _ = (iw, ih);
                    content.extend_from_slice(
                        format!(
                            "q {} 0 0 {} {} {} cm /{} Do Q\n",
                            fmt_num(w),
                            fmt_num(h),
                            fmt_num(x),
                            fmt_num(top - h),
                            xobj,
                        )
                        .as_bytes(),
                    );
                    items_applied += 1;
                }
                EditItem::Rect {
                    x_mm,
                    y_mm,
                    w_mm,
                    h_mm,
                    color,
                    fill,
                    width_pt,
                    ..
                } => {
                    let [x, y, x1, y1] = mm_rect_to_pt(pbox, *x_mm, *y_mm, *w_mm, *h_mm);
                    content.extend_from_slice(b"q\n");
                    content.extend_from_slice(color_ops(*color).as_bytes());
                    content.extend_from_slice(b"\n");
                    content.extend_from_slice(stroke_color_ops(*color).as_bytes());
                    content.extend_from_slice(b"\n");
                    content.extend_from_slice(
                        format!(
                            "{} w {} {} {} {} re {}\nQ\n",
                            fmt_num(*width_pt),
                            fmt_num(x),
                            fmt_num(y),
                            fmt_num(x1 - x),
                            fmt_num(y1 - y),
                            if *fill { "B" } else { "S" },
                        )
                        .as_bytes(),
                    );
                    items_applied += 1;
                }
                EditItem::Ellipse {
                    x_mm,
                    y_mm,
                    w_mm,
                    h_mm,
                    color,
                    fill,
                    width_pt,
                    ..
                } => {
                    let [x, y, x1, y1] = mm_rect_to_pt(pbox, *x_mm, *y_mm, *w_mm, *h_mm);
                    content.extend_from_slice(b"q\n");
                    content.extend_from_slice(color_ops(*color).as_bytes());
                    content.extend_from_slice(b"\n");
                    content.extend_from_slice(stroke_color_ops(*color).as_bytes());
                    content.extend_from_slice(b"\n");
                    content.extend_from_slice(
                        ellipse_ops(x, y, x1, y1, *width_pt, *fill).as_bytes(),
                    );
                    content.extend_from_slice(b"Q\n");
                    items_applied += 1;
                }
                EditItem::Line {
                    x1_mm,
                    y1_mm,
                    x2_mm,
                    y2_mm,
                    color,
                    width_pt,
                    ..
                } => {
                    let (ax, ay) = (pbox[0] + x1_mm * MM_TO_PT, pbox[3] - y1_mm * MM_TO_PT);
                    let (bx, by) = (pbox[0] + x2_mm * MM_TO_PT, pbox[3] - y2_mm * MM_TO_PT);
                    content.extend_from_slice(b"q\n");
                    content.extend_from_slice(stroke_color_ops(*color).as_bytes());
                    content.extend_from_slice(b"\n");
                    content.extend_from_slice(
                        format!(
                            "{} w {} {} m {} {} l S\nQ\n",
                            fmt_num(*width_pt),
                            fmt_num(ax),
                            fmt_num(ay),
                            fmt_num(bx),
                            fmt_num(by),
                        )
                        .as_bytes(),
                    );
                    items_applied += 1;
                }
                EditItem::Arrow {
                    x1_mm,
                    y1_mm,
                    x2_mm,
                    y2_mm,
                    color,
                    width_pt,
                    ..
                } => {
                    let (ax, ay) = (pbox[0] + x1_mm * MM_TO_PT, pbox[3] - y1_mm * MM_TO_PT);
                    let (bx, by) = (pbox[0] + x2_mm * MM_TO_PT, pbox[3] - y2_mm * MM_TO_PT);
                    content.extend_from_slice(b"q\n");
                    content.extend_from_slice(stroke_color_ops(*color).as_bytes());
                    content.extend_from_slice(b"\n");
                    content.extend_from_slice(color_ops(*color).as_bytes());
                    content.extend_from_slice(b"\n");
                    content.extend_from_slice(
                        arrow_ops(ax, ay, bx, by, *width_pt).as_bytes(),
                    );
                    content.extend_from_slice(b"Q\n");
                    items_applied += 1;
                }
                EditItem::Freehand {
                    points_mm,
                    color,
                    width_pt,
                    ..
                } => {
                    if points_mm.len() >= 2 {
                        content.extend_from_slice(b"q\n");
                        content.extend_from_slice(stroke_color_ops(*color).as_bytes());
                        content.extend_from_slice(b"\n");
                        content.extend_from_slice(
                            format!("{} w 1 J 1 j\n", fmt_num(*width_pt)).as_bytes(),
                        );
                        for (i, (px, py)) in points_mm.iter().enumerate() {
                            let (x, y) = (pbox[0] + px * MM_TO_PT, pbox[3] - py * MM_TO_PT);
                            content.extend_from_slice(
                                format!(
                                    "{} {} {}\n",
                                    fmt_num(x),
                                    fmt_num(y),
                                    if i == 0 { "m" } else { "l" },
                                )
                                .as_bytes(),
                            );
                        }
                        content.extend_from_slice(b"S\nQ\n");
                        items_applied += 1;
                    }
                }
                EditItem::Highlight {
                    x_mm,
                    y_mm,
                    w_mm,
                    h_mm,
                    color,
                    ..
                } => {
                    let gs = match gs_id {
                        Some(id) => id,
                        None => {
                            let id = add_extgstate(&mut doc, 0.4);
                            gs_id = Some(id);
                            id
                        }
                    };
                    let gs_name = add_named_resource(&mut doc, res_id, b"ExtGState", "GS-ED", gs)
                        .map_err(|detail| unparseable(input, detail))?;
                    let [x, y, x1, y1] = mm_rect_to_pt(pbox, *x_mm, *y_mm, *w_mm, *h_mm);
                    content.extend_from_slice(b"q\n");
                    content.extend_from_slice(
                        format!("/{gs_name} gs\n").as_bytes(),
                    );
                    content.extend_from_slice(color_ops(*color).as_bytes());
                    content.extend_from_slice(b"\n");
                    content.extend_from_slice(
                        format!(
                            "{} {} {} {} re f\nQ\n",
                            fmt_num(x),
                            fmt_num(y),
                            fmt_num(x1 - x),
                            fmt_num(y1 - y),
                        )
                        .as_bytes(),
                    );
                    items_applied += 1;
                }
                EditItem::WhiteOut {
                    x_mm, y_mm, w_mm, h_mm, ..
                } => {
                    let [x, y, x1, y1] = mm_rect_to_pt(pbox, *x_mm, *y_mm, *w_mm, *h_mm);
                    content.extend_from_slice(
                        format!(
                            "q 1 1 1 rg {} {} {} {} re f Q\n",
                            fmt_num(x),
                            fmt_num(y),
                            fmt_num(x1 - x),
                            fmt_num(y1 - y),
                        )
                        .as_bytes(),
                    );
                    items_applied += 1;
                }
            }
        }
        append_page_content(&mut doc, page_id, content)
            .map_err(|detail| unparseable(input, detail))?;
        done += 1;
        progress(done, total);
    }
    // Form fill.
    let (filled, missing) = fill_form_fields(&mut doc, &options.form_values, input)?;
    doc.save(output).map_err(Error::Io)?;
    let _ = open_and_validate(output)?;
    Ok(EditOutcome {
        items_applied,
        fields_filled: filled,
        fields_missing: missing,
    })
}

fn item_page(item: &EditItem) -> u32 {
    match item {
        EditItem::Text { page, .. }
        | EditItem::Image { page, .. }
        | EditItem::Rect { page, .. }
        | EditItem::Ellipse { page, .. }
        | EditItem::Line { page, .. }
        | EditItem::Arrow { page, .. }
        | EditItem::Freehand { page, .. }
        | EditItem::Highlight { page, .. }
        | EditItem::WhiteOut { page, .. } => *page,
    }
}

/// Encode text for a content stream: WinAnsi bytes, with characters
/// that have no WinAnsi mapping replaced by `?` (the run reports
/// nothing silently — a `?` in the output is visible, and the UI
/// warns about WinAnsi-only text in the panel note).
fn winansi_encode_text(text: &str) -> Vec<u8> {
    text.chars()
        .map(|c| winansi_char_to_byte(c).unwrap_or(b'?'))
        .collect()
}

/// Path operators for an ellipse in the box [x0 y0 x1 y1] (four
/// cubic Bezier curves, kappa = 0.5523), stroked (or filled+stroked)
/// at `width_pt`.
fn ellipse_ops(x0: f32, y0: f32, x1: f32, y1: f32, width_pt: f32, fill: bool) -> String {
    let cx = (x0 + x1) / 2.0;
    let cy = (y0 + y1) / 2.0;
    let rx = (x1 - x0) / 2.0;
    let ry = (y1 - y0) / 2.0;
    let k = 0.5523;
    let (kx, ky) = (rx * k, ry * k);
    let op = if fill { "B" } else { "S" };
    format!(
        "{} w {} {} m {} {} {} {} {} {} c {} {} {} {} {} {} c {} {} {} {} {} {} c {} {} {} {} {} {} c {}\n",
        fmt_num(width_pt),
        fmt_num(x1),
        fmt_num(cy),
        fmt_num(x1),
        fmt_num(cy + ky),
        fmt_num(cx + kx),
        fmt_num(y1),
        fmt_num(cx),
        fmt_num(y1),
        fmt_num(cx - kx),
        fmt_num(y1),
        fmt_num(x0),
        fmt_num(cy + ky),
        fmt_num(x0),
        fmt_num(cy),
        fmt_num(x0),
        fmt_num(cy - ky),
        fmt_num(cx - kx),
        fmt_num(y0),
        fmt_num(cx),
        fmt_num(y0),
        fmt_num(cx + kx),
        fmt_num(y0),
        fmt_num(x1),
        fmt_num(cy - ky),
        fmt_num(x1),
        fmt_num(cy),
        op,
    )
}

/// Path operators for an arrow from (ax, ay) to (bx, by): the shaft
/// plus a filled triangular head (25° half-angle, 10 pt long).
fn arrow_ops(ax: f32, ay: f32, bx: f32, by: f32, width_pt: f32) -> String {
    let dx = bx - ax;
    let dy = by - ay;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 0.5 {
        return format!("{} w {} {} m {} {} l S\n", fmt_num(width_pt), fmt_num(ax), fmt_num(ay), fmt_num(bx), fmt_num(by));
    }
    let (ux, uy) = (dx / len, dy / len);
    let head_len = 10.0f32.min(len / 2.0);
    let half_angle = 25.0f32.to_radians();
    let (ca, sa) = (half_angle.cos(), half_angle.sin());
    // Base corners: tip - head_len * rotated unit vector.
    let bx1 = bx - head_len * (ux * ca - uy * sa);
    let by1 = by - head_len * (ux * sa + uy * ca);
    let bx2 = bx - head_len * (ux * ca + uy * sa);
    let by2 = by - head_len * (-ux * sa + uy * ca);
    format!(
        "{} w {} {} m {} {} l S {} {} m {} {} l {} {} l h f\n",
        fmt_num(width_pt),
        fmt_num(ax),
        fmt_num(ay),
        fmt_num(bx),
        fmt_num(by),
        fmt_num(bx),
        fmt_num(by),
        fmt_num(bx1),
        fmt_num(by1),
        fmt_num(bx2),
        fmt_num(by2),
    )
}

/// Fill AcroForm text fields: set `/V` on each named field and
/// `/NeedAppearances` on the form so viewers render the values.
/// Returns (filled names, missing names).
fn fill_form_fields(
    doc: &mut Document,
    values: &[(String, String)],
    input: &Path,
) -> std::result::Result<(Vec<String>, Vec<String>), Error> {
    if values.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    let mut filled = Vec::new();
    let mut missing = Vec::new();
    for (name, value) in values {
        if set_field_value(doc, name, value) {
            filled.push(name.clone());
        } else {
            missing.push(name.clone());
        }
    }
    if !filled.is_empty() {
        // /NeedAppearances: viewers regenerate appearances from /V.
        if let Ok(catalog) = doc.catalog() {
            if let Ok(acro) = catalog.get(b"AcroForm") {
                if let Ok((Some(acro_id), _)) = doc.dereference(acro) {
                    if let Ok(acro_obj) = doc.get_object_mut(acro_id) {
                        if let Ok(acro_dict) = acro_obj.as_dict_mut() {
                            acro_dict.set(b"NeedAppearances", Object::Boolean(true));
                        }
                    }
                }
            }
        }
    }
    let _ = input;
    Ok((filled, missing))
}

/// Set `/V` on the field whose full name is `name`; true when found.
fn set_field_value(doc: &mut Document, name: &str, value: &str) -> bool {
    let Ok(catalog) = doc.catalog() else {
        return false;
    };
    let Some(acro) = catalog.get(b"AcroForm").ok().cloned() else {
        return false;
    };
    let Ok((_, acro_obj)) = doc.dereference(&acro) else {
        return false;
    };
    let Ok(acro_dict) = acro_obj.as_dict() else {
        return false;
    };
    let Some(fields) = acro_dict.get(b"Fields").ok().cloned() else {
        return false;
    };
    let Ok((_, fields_obj)) = doc.dereference(&fields) else {
        return false;
    };
    let Ok(items) = fields_obj.as_array() else {
        return false;
    };
    let items = items.clone();
    for item in &items {
        if set_field_value_in(doc, item, name, value, None) {
            return true;
        }
    }
    false
}

fn set_field_value_in(
    doc: &mut Document,
    item: &Object,
    name: &str,
    value: &str,
    prefix: Option<String>,
) -> bool {
    let Ok((Some(id), _)) = doc.dereference(item) else {
        return false;
    };
    let Ok(dict) = doc.get_dictionary(id) else {
        return false;
    };
    let dict = dict.clone();
    let own = match dict.get(b"T") {
        Ok(Object::String(bytes, _)) => Some(decode_pdf_string(bytes)),
        _ => None,
    };
    let full = match (&prefix, &own) {
        (Some(p), Some(o)) => format!("{p}.{o}"),
        (None, Some(o)) => o.clone(),
        (Some(p), None) => p.clone(),
        (None, None) => String::new(),
    };
    if full == name {
        if let Ok(field) = doc.get_dictionary_mut(id) {
            let bytes = value.as_bytes().to_vec();
            field.set(b"V", Object::String(bytes, StringFormat::Literal));
        }
        return true;
    }
    if let Ok(kids) = dict.get(b"Kids").cloned() {
        if let Ok((_, kids_obj)) = doc.dereference(&kids) {
            if let Ok(kids_arr) = kids_obj.as_array() {
                let kids_arr = kids_arr.clone();
                for kid in &kids_arr {
                    if set_field_value_in(doc, kid, name, value, Some(full.clone())) {
                        return true;
                    }
                }
            }
        }
    }
    false
}

// ---------------------------------------------------------------------------
// Sign PDF (T-EDT-07) — visible signature only
// ---------------------------------------------------------------------------

/// A handwriting-style font for a typed signature (base-14, so no
/// font is embedded).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SignatureFont {
    /// Times-Italic — a flowing script look.
    #[default]
    Script,
    /// Helvetica-Oblique.
    Cursive,
    /// Helvetica — plain print.
    Print,
}

impl SignatureFont {
    /// The base-14 font name.
    pub fn pdf_name(self) -> &'static str {
        match self {
            SignatureFont::Script => "Times-Italic",
            SignatureFont::Cursive => "Helvetica-Oblique",
            SignatureFont::Print => "Helvetica",
        }
    }
}

/// How the signature itself is made.
#[derive(Debug, Clone)]
pub enum SignatureKind {
    /// Typed name, drawn in a handwriting font.
    Typed {
        text: String,
        font: SignatureFont,
    },
    /// Drawn strokes: each stroke is points in 0.0–1.0 coordinates
    /// inside the signature box (x across, y down from the top).
    Drawn {
        strokes: Vec<Vec<(f32, f32)>>,
    },
    /// An uploaded signature image.
    Image {
        path: PathBuf,
    },
}

/// Where one signature goes (mm from the page top-left).
#[derive(Debug, Clone)]
pub struct SignaturePlacement {
    /// 1-based page number.
    pub page: u32,
    /// Left edge, mm from the page's left edge.
    pub x_mm: f32,
    /// Top edge, mm from the page's top edge.
    pub y_mm: f32,
    /// Signature width, mm (height follows a 3:1 aspect for typed /
    /// drawn signatures, the image's own aspect for uploads).
    pub width_mm: f32,
    /// How the signature is made.
    pub kind: SignatureKind,
    /// Ink colour.
    pub color: (f32, f32, f32),
}

/// A field placed next to a signature (Name / Initials / Date /
/// Text).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignFieldKind {
    Name,
    Initials,
    Date,
    Text,
}

/// One placed field (mm from the page top-left).
#[derive(Debug, Clone)]
pub struct SignField {
    pub kind: SignFieldKind,
    pub page: u32,
    pub x_mm: f32,
    pub y_mm: f32,
    pub width_mm: f32,
    pub text: String,
}

/// Sign options (T-EDT-07).
#[derive(Debug, Clone, Default)]
pub struct SignOptions {
    /// The signature itself (None = fields only).
    pub signature: Option<SignaturePlacement>,
    /// Fields placed on the document.
    pub fields: Vec<SignField>,
}

/// Outcome of a sign run.
#[derive(Debug, Clone)]
pub struct SignOutcome {
    /// Whether a signature was placed.
    pub placed: bool,
    /// Fields placed.
    pub fields_placed: usize,
}

/// Sign a PDF (T-EDT-07): draw the visible signature and fields as
/// new content on the chosen pages. This is a visible signature
/// only — it is NOT a cryptographic / X.509 digital signature.
pub fn sign_pdf(
    input: &Path,
    options: &SignOptions,
    output: &Path,
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> std::result::Result<SignOutcome, Error> {
    let info = open_and_validate(input)?;
    if options.signature.is_none() && options.fields.is_empty() {
        return Err(unparseable(
            input,
            "nothing to sign — create a signature or add a field first".to_string(),
        ));
    }
    if let Some(sig) = &options.signature {
        if sig.page == 0 || sig.page > info.page_count as u32 {
            return Err(unparseable(
                input,
                format!(
                    "signature page {} is beyond the end of the document ({} pages)",
                    sig.page, info.page_count
                ),
            ));
        }
        if sig.width_mm <= 0.0 {
            return Err(unparseable(
                input,
                "signature width must be greater than zero".to_string(),
            ));
        }
        if let SignatureKind::Typed { text, .. } = &sig.kind {
            if text.trim().is_empty() {
                return Err(unparseable(
                    input,
                    "type a name for the signature first".to_string(),
                ));
            }
        }
    }
    for field in &options.fields {
        if field.page == 0 || field.page > info.page_count as u32 {
            return Err(unparseable(
                input,
                format!(
                    "field page {} is beyond the end of the document ({} pages)",
                    field.page, info.page_count
                ),
            ));
        }
    }
    let mut doc = load_validated_document(input)?;
    let pages_map = doc.get_pages();
    let mut placed = false;
    let mut fields_placed = 0usize;
    // Group the drawing work by page: the signature and any fields
    // on the same page share one appended content stream.
    let mut pages_touched: Vec<u32> = Vec::new();
    if let Some(sig) = &options.signature {
        if !pages_touched.contains(&sig.page) {
            pages_touched.push(sig.page);
        }
    }
    for field in &options.fields {
        if !pages_touched.contains(&field.page) {
            pages_touched.push(field.page);
        }
    }
    pages_touched.sort_unstable();
    let total = pages_touched.len().max(1);
    for (index, page) in pages_touched.iter().enumerate() {
        if cancel.load(Ordering::SeqCst) {
            return Err(Error::Cancelled);
        }
        let page_id = pages_map[page];
        let pbox = page_box(&doc, page_id)
            .ok_or_else(|| unparseable(input, format!("page {page} has no readable page box")))?;
        let res_id = ensure_resources(&mut doc, page_id)
            .map_err(|detail| unparseable(input, detail))?;
        let mut content: Vec<u8> = Vec::new();
        if let Some(sig) = &options.signature {
            if sig.page == *page {
                draw_signature(&mut doc, res_id, pbox, sig, &mut content, input)?;
                placed = true;
            }
        }
        for field in options.fields.iter().filter(|f| f.page == *page) {
            draw_sign_field(&mut doc, res_id, pbox, field, &mut content, input)?;
            fields_placed += 1;
        }
        append_page_content(&mut doc, page_id, content)
            .map_err(|detail| unparseable(input, detail))?;
        progress(index + 1, total);
    }
    doc.save(output).map_err(Error::Io)?;
    let _ = open_and_validate(output)?;
    Ok(SignOutcome {
        placed,
        fields_placed,
    })
}

/// Draw one signature into the page's new content stream.
fn draw_signature(
    doc: &mut Document,
    res_id: ObjectId,
    pbox: [f32; 4],
    sig: &SignaturePlacement,
    content: &mut Vec<u8>,
    input: &Path,
) -> std::result::Result<(), Error> {
    let w_pt = sig.width_mm * MM_TO_PT;
    let x_pt = pbox[0] + sig.x_mm * MM_TO_PT;
    let top_pt = pbox[3] - sig.y_mm * MM_TO_PT;
    match &sig.kind {
        SignatureKind::Typed { text, font } => {
            let h_pt = w_pt / 3.0;
            let font_id = add_base_font(doc, font.pdf_name());
            let font_name = add_named_resource(doc, res_id, b"Font", "F-SG", font_id)
                .map_err(|detail| unparseable(input, detail))?;
            // Scale the text to fit the box width.
            let base = BaseFont::Helvetica;
            let mut size = h_pt * 0.8;
            let width = base.text_width(text, size);
            if width > w_pt && width > 0.0 {
                size *= w_pt / width;
            }
            let bytes = winansi_encode_text(text);
            content.extend_from_slice(b"q\n");
            content.extend_from_slice(color_ops(sig.color).as_bytes());
            content.extend_from_slice(b"\n");
            content.extend_from_slice(
                format!(
                    "BT /{} {} Tf {} {} Td (",
                    font_name,
                    fmt_num(size),
                    fmt_num(x_pt),
                    fmt_num(top_pt - h_pt + size * 0.2),
                )
                .as_bytes(),
            );
            content.extend_from_slice(&escape_pdf_string(&bytes));
            content.extend_from_slice(b") Tj ET\nQ\n");
        }
        SignatureKind::Drawn { strokes } => {
            let h_pt = w_pt / 3.0;
            content.extend_from_slice(b"q\n");
            content.extend_from_slice(stroke_color_ops(sig.color).as_bytes());
            content.extend_from_slice(b"\n");
            content.extend_from_slice(b"2 w 1 J 1 j\n");
            for stroke in strokes {
                if stroke.len() < 2 {
                    continue;
                }
                for (i, (nx, ny)) in stroke.iter().enumerate() {
                    let px = x_pt + nx.clamp(0.0, 1.0) * w_pt;
                    let py = top_pt - ny.clamp(0.0, 1.0) * h_pt;
                    content.extend_from_slice(
                        format!(
                            "{} {} {}\n",
                            fmt_num(px),
                            fmt_num(py),
                            if i == 0 { "m" } else { "l" },
                        )
                        .as_bytes(),
                    );
                }
                content.extend_from_slice(b"S\n");
            }
            content.extend_from_slice(b"Q\n");
        }
        SignatureKind::Image { path } => {
            let (id, iw, ih) = add_image_xobject(doc, path)
                .map_err(|detail| unparseable(input, detail))?;
            let xobj = add_named_resource(doc, res_id, b"XObject", "Im-SG", id)
                .map_err(|detail| unparseable(input, detail))?;
            let h_pt = w_pt * ih as f32 / iw as f32;
            content.extend_from_slice(
                format!(
                    "q {} 0 0 {} {} {} cm /{} Do Q\n",
                    fmt_num(w_pt),
                    fmt_num(h_pt),
                    fmt_num(x_pt),
                    fmt_num(top_pt - h_pt),
                    xobj,
                )
                .as_bytes(),
            );
        }
    }
    Ok(())
}

/// Draw one Name / Initials / Date / Text field.
fn draw_sign_field(
    doc: &mut Document,
    res_id: ObjectId,
    pbox: [f32; 4],
    field: &SignField,
    content: &mut Vec<u8>,
    input: &Path,
) -> std::result::Result<(), Error> {
    let font_id = add_base_font(doc, "Helvetica");
    let font_name = add_named_resource(doc, res_id, b"Font", "F-SG", font_id)
        .map_err(|detail| unparseable(input, detail))?;
    let x_pt = pbox[0] + field.x_mm * MM_TO_PT;
    let top_pt = pbox[3] - field.y_mm * MM_TO_PT;
    let size = 11.0f32;
    let bytes = winansi_encode_text(&field.text);
    content.extend_from_slice(b"q\n");
    content.extend_from_slice(b"0 0 0 rg\n");
    content.extend_from_slice(
        format!(
            "BT /{} {} Tf {} {} Td (",
            font_name,
            fmt_num(size),
            fmt_num(x_pt),
            fmt_num(top_pt - size),
        )
        .as_bytes(),
    );
    content.extend_from_slice(&escape_pdf_string(&bytes));
    content.extend_from_slice(b") Tj ET\nQ\n");
    let _ = field.kind;
    Ok(())
}
