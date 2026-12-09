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

//! Page stamping — Watermark (T-EDT-04), Page Numbers (T-ORG-25),
//! Crop (T-EDT-03) and Header & Footer (T-EDT-06), M19.
//!
//! The four tools share one mechanism: open the document once, add a
//! content stream (or a CropBox) to the chosen pages, save once. The
//! stamp is part of the page content in the output, never an
//! annotation. The original page content is never rewritten — a new
//! stream is appended (layer "over") or prepended (layer "under") to
//! the page's `/Contents`, exactly like the OCR text layer in
//! `ocr.rs`; the original text stays present and selectable.
//!
//! Fonts are the PDF base-14 fonts only (no font is embedded): the UI
//! font names map onto them — Arial / Verdana / Impact → Helvetica,
//! Times New Roman → Times-Roman, Courier → Courier. That mapping is
//! a team decision (the iLovePDF font list cannot be embedded, and
//! the spec does not fix the mapping); it is recorded in
//! CHANGELOG.md. Text is encoded WinAnsi, like the OCR layer: a
//! character with no WinAnsi mapping fails the run with a plain
//! reason instead of being silently replaced.
//!
//! Text width for centring is an estimate (0.5 em per character for
//! Helvetica/Times, 0.6 em for Courier, 0.278 em for a space) — the
//! base-14 fonts ship no width table in this build, and the stamp
//! only needs the width to centre itself. The estimate is recorded
//! in CHANGELOG.md; tests assert the text is present and its
//! alignment side, not the exact point coordinate.
//!
//! Stamp coordinates use the page's unrotated box (CropBox, else
//! MediaBox). A page whose stored `/Rotate` is 90°/270° keeps that
//! rotation, so the stamp sits in the page's own coordinate space
//! rather than in the displayed orientation — the spec does not
//! define the interaction, and this is recorded in CHANGELOG.md.

use std::collections::HashSet;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use image::codecs::jpeg::JpegEncoder;
use image::ImageReader;
use lopdf::{Dictionary, Document, Object, ObjectId, Stream};

use crate::document::load_validated_document;
use crate::error::Error;
use crate::pages::PageSelection;

/// Points per millimetre (72 pt per inch, 25.4 mm per inch).
pub const MM_TO_PT: f32 = 72.0 / 25.4;

/// Format a point value for a content stream: up to 4 decimals,
/// trailing zeros trimmed.
fn fmt_num(value: f32) -> String {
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
// WinAnsi text encoding (same mapping as the OCR layer in `ocr.rs`)
// ---------------------------------------------------------------------------

/// Map one character to its WinAnsi byte, or `None` when it has no
/// WinAnsi mapping.
fn winansi_char(c: char) -> Option<u8> {
    match c {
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

/// Encode text to WinAnsi bytes, or name the first character that
/// cannot be drawn with the built-in fonts.
fn winansi_bytes(text: &str) -> std::result::Result<Vec<u8>, char> {
    text.chars().map(winansi_char).collect::<Option<Vec<u8>>>()
        .ok_or_else(|| text.chars().find(|c| winansi_char(*c).is_none()).unwrap_or('?'))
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

// ---------------------------------------------------------------------------
// Base-14 fonts
// ---------------------------------------------------------------------------

/// A base-14 font the stamp can use without embedding anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BaseFont {
    Helvetica,
    TimesRoman,
    Courier,
}

impl BaseFont {
    /// The PDF base font name.
    pub fn pdf_name(self) -> &'static str {
        match self {
            BaseFont::Helvetica => "Helvetica",
            BaseFont::TimesRoman => "Times-Roman",
            BaseFont::Courier => "Courier",
        }
    }

    /// Estimated width of one character at 1 pt (see the module docs:
    /// an approximation used only to centre text).
    fn char_width(self, c: char) -> f32 {
        match self {
            BaseFont::Courier => 0.6,
            _ => {
                if c == ' ' {
                    0.278
                } else {
                    0.5
                }
            }
        }
    }

    /// Estimated width of `text` at `size` points.
    pub fn text_width(self, text: &str, size: f32) -> f32 {
        text.chars().map(|c| self.char_width(c)).sum::<f32>() * size
    }
}

/// Map a UI font name onto a base-14 font (M19 team decision, see
/// the module docs): Arial / Verdana / Impact → Helvetica, Times New
/// Roman → Times-Roman, Courier → Courier; anything else falls back
/// to Helvetica rather than failing the run.
pub fn base_font_from_name(name: &str) -> BaseFont {
    match name.trim().to_lowercase().as_str() {
        "times new roman" | "times-roman" | "times" | "serif" => BaseFont::TimesRoman,
        "courier" | "courier new" | "monospace" => BaseFont::Courier,
        _ => BaseFont::Helvetica,
    }
}

/// Parse a `#RRGGBB` (or `RRGGBB`) colour into 0.0–1.0 components.
pub fn parse_hex_color(s: &str) -> Option<(f32, f32, f32)> {
    let hex = s.trim().strip_prefix('#').unwrap_or(s.trim());
    if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok().map(|v| v as f32 / 255.0);
    Some((channel(0)?, channel(2)?, channel(4)?))
}

/// Format an RGB triple as a content-stream `r g b rg` operator.
fn color_ops(color: (f32, f32, f32)) -> String {
    format!(
        "{} {} {} rg",
        fmt_num(color.0),
        fmt_num(color.1),
        fmt_num(color.2)
    )
}

// ---------------------------------------------------------------------------
// Page geometry + resource helpers
// ---------------------------------------------------------------------------

/// Resolve an inheritable page attribute by walking up the page tree
/// (same walk as `document.rs` / `pages.rs`, local copy so this
/// module does not depend on their private helpers).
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
/// has one, else the inherited MediaBox (both `[x0 y0 x1 y1]`).
fn page_box(doc: &Document, page_id: ObjectId) -> Option<[f32; 4]> {
    inherited_attr(doc, page_id, b"CropBox")
        .and_then(|v| box_numbers(doc, &v))
        .or_else(|| inherited_attr(doc, page_id, b"MediaBox").and_then(|v| box_numbers(doc, &v)))
}

/// The page's Resources dictionary as an indirect object: a direct
/// Resources dictionary is first promoted to an indirect object, so
/// every mutation below touches one referenced dict (same pattern as
/// the OCR layer's `add_hidden_text_layer`).
fn ensure_resources(doc: &mut Document, page_id: ObjectId) -> std::result::Result<ObjectId, String> {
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
/// dict `res_id` (`prefix`, or the first free `prefix2`, `prefix3`,
/// …), then set it to `object_id`.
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

/// Append a content stream to a page's `/Contents`, never rewriting
/// the existing streams (same contract as the OCR layer's
/// `append_content_only`).
fn append_content(
    doc: &mut Document,
    page_id: ObjectId,
    content_id: ObjectId,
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

/// Prepend a content stream to a page's `/Contents` (layer "under":
/// the page's own content draws over the stamp).
fn prepend_content(
    doc: &mut Document,
    page_id: ObjectId,
    content_id: ObjectId,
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
                Object::Array(vec![Object::Reference(content_id), Object::Reference(old)]),
            );
        }
        Some(Object::Array(mut items)) => {
            items.insert(0, Object::Reference(content_id));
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

// ---------------------------------------------------------------------------
// Shared text drawing
// ---------------------------------------------------------------------------

/// Style of one stamped text run.
struct TextStyle<'a> {
    font_name: &'a str,
    font_size: f32,
    color: (f32, f32, f32),
    bg_color: Option<(f32, f32, f32)>,
    shadow: bool,
    gs_name: Option<&'a str>,
}

/// Full text drawing: optional shadow (same text, dark grey, offset
/// 2 pt down-right in page space, drawn first), optional background
/// rectangle in the rotated frame, then the text itself. The
/// background colour operator precedes the `re f` operator, so the
/// stream order is valid.
fn draw_text_ops_full(style: &TextStyle, font: BaseFont, text: &[u8], cx: f32, cy: f32, rotation_deg: u16) -> Vec<u8> {
    let width = font.text_width(&String::from_utf8_lossy(text), style.font_size);
    let rad = (rotation_deg as f32).to_radians();
    let (cos, sin) = (rad.cos(), rad.sin());
    let (ox, oy) = (width / 2.0, style.font_size * 0.35);
    let tx = cx - (cos * ox - sin * oy);
    let ty = cy - (sin * ox + cos * oy);
    let mut out = Vec::new();
    out.extend_from_slice(b"q\n");
    if let Some(gs) = style.gs_name {
        out.extend_from_slice(format!("/{gs} gs\n").as_bytes());
    }
    // Background rectangle, in the rotated frame centred on (cx, cy).
    if let Some(bg) = style.bg_color {
        out.extend_from_slice(color_ops(bg).as_bytes());
        out.extend_from_slice(b"\n");
        out.extend_from_slice(
            format!(
                "{} {} {} {} {} {} cm {} {} {} {} re f\n",
                fmt_num(cos),
                fmt_num(sin),
                fmt_num(-sin),
                fmt_num(cos),
                fmt_num(cx),
                fmt_num(cy),
                fmt_num(-width / 2.0 - 4.0),
                fmt_num(-style.font_size * 0.6),
                fmt_num(width + 8.0),
                fmt_num(style.font_size * 1.2),
            )
            .as_bytes(),
        );
    }
    // Shadow: the same text, dark grey, 2 pt down-right in page
    // space, drawn before the main text.
    if style.shadow {
        out.extend_from_slice(b"0.25 0.25 0.25 rg\n");
        out.extend_from_slice(
            format!(
                "BT /{} {} Tf {} {} {} {} {} {} Tm (",
                style.font_name,
                fmt_num(style.font_size),
                fmt_num(cos),
                fmt_num(sin),
                fmt_num(-sin),
                fmt_num(cos),
                fmt_num(tx + 2.0),
                fmt_num(ty - 2.0),
            )
            .as_bytes(),
        );
        out.extend_from_slice(&escape_pdf_string(text));
        out.extend_from_slice(b") Tj ET\n");
    }
    out.extend_from_slice(color_ops(style.color).as_bytes());
    out.extend_from_slice(b"\n");
    out.extend_from_slice(
        format!(
            "BT /{} {} Tf {} {} {} {} {} {} Tm (",
            style.font_name,
            fmt_num(style.font_size),
            fmt_num(cos),
            fmt_num(sin),
            fmt_num(-sin),
            fmt_num(cos),
            fmt_num(tx),
            fmt_num(ty),
        )
        .as_bytes(),
    );
    out.extend_from_slice(&escape_pdf_string(text));
    out.extend_from_slice(b") Tj ET\n");
    out.extend_from_slice(b"Q\n");
    out
}

/// Build the content-stream bytes that draw an image XObject
/// (`xobj_name`) centred on (`cx`, `cy`) at `w` × `h` points,
/// rotated `rotation_deg` clockwise about that centre.
fn draw_image_ops(gs_name: Option<&str>, xobj_name: &str, cx: f32, cy: f32, w: f32, h: f32, rotation_deg: u16) -> Vec<u8> {
    let rad = (rotation_deg as f32).to_radians();
    let (cos, sin) = (rad.cos(), rad.sin());
    let tx = cx - (cos * w / 2.0 - sin * h / 2.0);
    let ty = cy - (sin * w / 2.0 + cos * h / 2.0);
    let mut out = Vec::new();
    out.extend_from_slice(b"q\n");
    if let Some(gs) = gs_name {
        out.extend_from_slice(format!("/{gs} gs\n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "{} {} {} {} {} {} cm /{} Do\n",
            fmt_num(w * cos),
            fmt_num(w * sin),
            fmt_num(-h * sin),
            fmt_num(h * cos),
            fmt_num(tx),
            fmt_num(ty),
            xobj_name,
        )
        .as_bytes(),
    );
    out.extend_from_slice(b"Q\n");
    out
}

// ---------------------------------------------------------------------------
// Watermark (T-EDT-04)
// ---------------------------------------------------------------------------

/// Watermark content: typed text, or an image file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatermarkKind {
    Text,
    Image,
}

/// Where one watermark sits on the page (survey §13 items 10–11):
/// one cell of the 3×3 grid, or `Mosaic` (tiled across the page).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WatermarkPosition {
    TopLeft,
    TopCenter,
    TopRight,
    MiddleLeft,
    #[default]
    Center,
    MiddleRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
    Mosaic,
}

/// Which pages a watermark run stamps (spec §4.4 "Pages").
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum WatermarkScope {
    /// Every page.
    #[default]
    All,
    /// The pages a selection names.
    Pages(PageSelection),
    /// The first page only.
    FirstOnly,
    /// Every page except the first.
    AllButFirst,
}

/// Which side of the page content the watermark sits on (spec
/// §4.4 "Layer", survey §13 item 13). `Under` prepends the new
/// stream; `Over` appends it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WatermarkLayer {
    /// Behind the page content (the spec default).
    #[default]
    Under,
    /// In front of the page content.
    Over,
}

/// Options for [`watermark_pdf`] (T-EDT-04).
#[derive(Debug, Clone)]
pub struct WatermarkOptions {
    /// Text or image watermark.
    pub kind: WatermarkKind,
    /// The watermark text (Text only; must be non-empty).
    pub text: String,
    /// The watermark image file (Image only; must be set).
    pub image_path: Option<PathBuf>,
    /// UI font name, mapped by [`base_font_from_name`]
    /// (default "Arial" → Helvetica).
    pub font: String,
    /// Text size in points (default 48).
    pub font_size_pt: f32,
    /// Text colour as `#RRGGBB` (default grey `#808080`, the spec
    /// default).
    pub text_color: String,
    /// Background colour as `#RRGGBB`, or `None` for no background.
    pub bg_color: Option<String>,
    /// Draw a drop shadow behind the text.
    pub shadow: bool,
    /// Opacity 0.10–1.00 (spec default 0.30). The transparency
    /// preset (No / 75% / 50% / 25%) is the same number: the preset
    /// percentage IS the opacity (25% is the faintest), so a preset
    /// choice just sets this field.
    pub opacity: f32,
    /// Grid position, or Mosaic tiling.
    pub position: WatermarkPosition,
    /// Rotation in degrees: 0 / 45 / 90 / 180 / 270 (spec default
    /// 45° for text, 0° for image).
    pub rotation_deg: u16,
    /// Over or under the page content (spec default Under).
    pub layer: WatermarkLayer,
    /// Which pages to stamp (default All).
    pub scope: WatermarkScope,
    /// Image width as a percentage of the page width (spec default
    /// 50; height keeps the image's aspect ratio).
    pub image_width_pct: f32,
}

impl Default for WatermarkOptions {
    fn default() -> Self {
        WatermarkOptions {
            kind: WatermarkKind::Text,
            text: String::new(),
            image_path: None,
            font: "Arial".to_string(),
            font_size_pt: 48.0,
            text_color: "#808080".to_string(),
            bg_color: None,
            shadow: false,
            opacity: 0.30,
            position: WatermarkPosition::Center,
            rotation_deg: 45,
            layer: WatermarkLayer::Under,
            scope: WatermarkScope::All,
            image_width_pct: 50.0,
        }
    }
}

/// Outcome of a successful watermark run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatermarkOutcome {
    /// Number of pages in the output (= input page count).
    pub page_count: usize,
    /// Pages that were stamped, in document order.
    pub stamped: Vec<u32>,
}

/// Resolve a [`WatermarkScope`] against a document with
/// `page_count` pages.
fn resolve_watermark_scope(
    scope: &WatermarkScope,
    page_count: u32,
    path: &Path,
) -> std::result::Result<Vec<u32>, Error> {
    match scope {
        WatermarkScope::All => Ok((1..=page_count).collect()),
        WatermarkScope::Pages(selection) => selection.resolve(page_count, path),
        WatermarkScope::FirstOnly => Ok(vec![1]),
        WatermarkScope::AllButFirst => Ok((2..=page_count).collect()),
    }
}

/// Stamp a text or image watermark onto the chosen pages of one PDF
/// (T-EDT-04, spec §4).
///
/// Validation is fail-fast, before anything is written: empty text
/// with Text chosen, no image with Image chosen, an unreadable
/// image, a rotation outside 0/45/90/180/270, an opacity outside
/// 10–100%, a bad colour, a character with no WinAnsi mapping, or a
/// page selection past the end of the document all fail the run and
/// write nothing. A text wider than 90% of the page is scaled down
/// to fit (spec §4.6: very small pages).
pub fn watermark_pdf(
    input: &Path,
    output: &Path,
    options: &WatermarkOptions,
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> std::result::Result<WatermarkOutcome, Error> {
    let info = crate::document::open_and_validate(input)?;
    let page_count = info.page_count as u32;
    let pages = resolve_watermark_scope(&options.scope, page_count, input)?;
    if !matches!(options.rotation_deg, 0 | 45 | 90 | 180 | 270) {
        return Err(unparseable(
            input,
            format!(
                "watermark rotation must be 0, 45, 90, 180 or 270 degrees, got {}",
                options.rotation_deg
            ),
        ));
    }
    if !(0.10..=1.0).contains(&options.opacity) {
        return Err(unparseable(
            input,
            format!(
                "watermark opacity must be between 10% and 100%, got {}%",
                (options.opacity * 100.0).round()
            ),
        ));
    }
    if options.font_size_pt <= 0.0 {
        return Err(unparseable(
            input,
            "watermark font size must be positive".to_string(),
        ));
    }
    let text_color = parse_hex_color(&options.text_color).ok_or_else(|| {
        unparseable(
            input,
            format!("watermark text colour {:?} is not a #RRGGBB colour", options.text_color),
        )
    })?;
    let bg_color = match &options.bg_color {
        Some(hex) => Some(parse_hex_color(hex).ok_or_else(|| {
            unparseable(
                input,
                format!("watermark background colour {hex:?} is not a #RRGGBB colour"),
            )
        })?),
        None => None,
    };
    // Validate the content before opening the document for writing.
    let text_bytes: Option<Vec<u8>> = match options.kind {
        WatermarkKind::Text => {
            if options.text.trim().is_empty() {
                return Err(unparseable(
                    input,
                    "watermark text is empty: type the text to stamp".to_string(),
                ));
            }
            match winansi_bytes(&options.text) {
                Ok(bytes) => Some(bytes),
                Err(c) => {
                    return Err(unparseable(
                        input,
                        format!(
                            "watermark text contains {c:?}, which cannot be drawn with the built-in fonts"
                        ),
                    ));
                }
            }
        }
        WatermarkKind::Image => {
            let Some(image_path) = &options.image_path else {
                return Err(unparseable(
                    input,
                    "no watermark image chosen: pick an image to stamp".to_string(),
                ));
            };
            if !image_path.exists() {
                return Err(Error::Io(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    format!("watermark image not found: {}", image_path.display()),
                )));
            }
            None
        }
    };
    // Decode + JPEG-encode the image once (same path as
    // `create.rs`: any supported image format, alpha flattened onto
    // white, quality 90).
    let image: Option<(Vec<u8>, u32, u32)> = match options.kind {
        WatermarkKind::Image => {
            let image_path = options.image_path.as_ref().expect("checked above");
            let decoded = ImageReader::open(image_path)
                .map_err(|e| {
                    unparseable(
                        input,
                        format!("watermark image could not be read: {e}"),
                    )
                })?
                .decode()
                .map_err(|e| {
                    unparseable(
                        input,
                        format!("watermark image is not a supported image: {e}"),
                    )
                })?;
            let rgb = decoded.to_rgb8();
            let (w, h) = rgb.dimensions();
            if w == 0 || h == 0 {
                return Err(unparseable(
                    input,
                    "watermark image has no pixels".to_string(),
                ));
            }
            let mut buf = Cursor::new(Vec::new());
            let mut encoder = JpegEncoder::new_with_quality(&mut buf, 90);
            encoder
                .encode(rgb.as_raw(), w, h, image::ExtendedColorType::Rgb8)
                .map_err(|e| {
                    unparseable(input, format!("watermark image could not be encoded: {e}"))
                })?;
            Some((buf.into_inner(), w, h))
        }
        WatermarkKind::Text => None,
    };
    if cancel.load(Ordering::SeqCst) {
        return Err(Error::Cancelled);
    }
    let mut doc = load_validated_document(input)?;
    let font = base_font_from_name(&options.font);
    // One shared font / ExtGState / image object for the run; each
    // page registers it under its own resource name.
    let font_id = {
        let mut font_dict = Dictionary::new();
        font_dict.set(b"Type", Object::Name(b"Font".to_vec()));
        font_dict.set(b"Subtype", Object::Name(b"Type1".to_vec()));
        font_dict.set(b"BaseFont", Object::Name(font.pdf_name().as_bytes().to_vec()));
        font_dict.set(b"Encoding", Object::Name(b"WinAnsiEncoding".to_vec()));
        doc.add_object(Object::Dictionary(font_dict))
    };
    let gs_id = if options.opacity < 1.0 {
        let mut gs_dict = Dictionary::new();
        gs_dict.set(b"Type", Object::Name(b"ExtGState".to_vec()));
        gs_dict.set(b"ca", Object::Real(options.opacity));
        gs_dict.set(b"CA", Object::Real(options.opacity));
        Some(doc.add_object(Object::Dictionary(gs_dict)))
    } else {
        None
    };
    let image_id = match &image {
        Some((jpeg, w, h)) => {
            let mut dict = Dictionary::new();
            dict.set(b"Type", Object::Name(b"XObject".to_vec()));
            dict.set(b"Subtype", Object::Name(b"Image".to_vec()));
            dict.set(b"Width", Object::Integer(*w as i64));
            dict.set(b"Height", Object::Integer(*h as i64));
            dict.set(b"ColorSpace", Object::Name(b"DeviceRGB".to_vec()));
            dict.set(b"BitsPerComponent", Object::Integer(8));
            dict.set(b"Filter", Object::Name(b"DCTDecode".to_vec()));
            Some((doc.add_object(Object::Stream(Stream::new(dict, jpeg.clone()))), *w, *h))
        }
        None => None,
    };
    let pages_map = doc.get_pages();
    let mut stamped = Vec::new();
    for (index, page) in (1..=page_count).enumerate() {
        if cancel.load(Ordering::SeqCst) {
            return Err(Error::Cancelled);
        }
        let page_id = pages_map[&page];
        if !pages.contains(&page) {
            progress(index + 1, page_count as usize);
            continue;
        }
        let Some(page_box) = page_box(&doc, page_id) else {
            return Err(unparseable(input, format!("page {page} has no readable page box")));
        };
        let [x0, y0, x1, y1] = page_box;
        let page_w = x1 - x0;
        let res_id = ensure_resources(&mut doc, page_id)
            .map_err(|detail| unparseable(input, detail))?;
        let font_name = add_named_resource(&mut doc, res_id, b"Font", "F-WM", font_id)
            .map_err(|detail| unparseable(input, detail))?;
        let gs_name = match gs_id {
            Some(id) => Some(
                add_named_resource(&mut doc, res_id, b"ExtGState", "GS-WM", id)
                    .map_err(|detail| unparseable(input, detail))?,
            ),
            None => None,
        };
        let mut content: Vec<u8> = Vec::new();
        match &options.kind {
            WatermarkKind::Text => {
                let bytes = text_bytes.as_ref().expect("checked above");
                // Scale the text down when it is wider than 90% of
                // the page (spec §4.6).
                let mut size = options.font_size_pt;
                let width = font.text_width(&options.text, size);
                if width > page_w * 0.9 && width > 0.0 {
                    size *= page_w * 0.9 / width;
                }
                let style = TextStyle {
                    font_name: &font_name,
                    font_size: size,
                    color: text_color,
                    bg_color,
                    shadow: options.shadow,
                    gs_name: gs_name.as_deref(),
                };
                let text_w = font.text_width(&options.text, size);
                let centres = watermark_centres(
                    options.position,
                    [x0, y0, x1, y1],
                    text_w,
                    size,
                );
                for (cx, cy) in centres {
                    content.extend_from_slice(&draw_text_ops_full(
                        &style,
                        font,
                        bytes,
                        cx,
                        cy,
                        options.rotation_deg,
                    ));
                }
            }
            WatermarkKind::Image => {
                let (id, iw, ih) = image_id.expect("checked above");
                let xobj_name = add_named_resource(&mut doc, res_id, b"XObject", "Im-WM", id)
                    .map_err(|detail| unparseable(input, detail))?;
                let draw_w = page_w * (options.image_width_pct.clamp(1.0, 100.0) / 100.0);
                let draw_h = draw_w * ih as f32 / iw as f32;
                let centres = watermark_centres(
                    options.position,
                    [x0, y0, x1, y1],
                    draw_w,
                    draw_h,
                );
                for (cx, cy) in centres {
                    content.extend_from_slice(&draw_image_ops(
                        gs_name.as_deref(),
                        &xobj_name,
                        cx,
                        cy,
                        draw_w,
                        draw_h,
                        options.rotation_deg,
                    ));
                }
            }
        }
        let content_id = doc.add_object(Object::Stream(Stream::new(Dictionary::new(), content)));
        let placed = match options.layer {
            WatermarkLayer::Over => append_content(&mut doc, page_id, content_id),
            WatermarkLayer::Under => prepend_content(&mut doc, page_id, content_id),
        };
        placed.map_err(|detail| unparseable(input, detail))?;
        stamped.push(page);
        progress(index + 1, page_count as usize);
    }
    doc.save(output).map_err(Error::Io)?;
    Ok(WatermarkOutcome {
        page_count: page_count as usize,
        stamped,
    })
}

/// Centres at which one watermark is drawn for `position`: a single
/// centre for a grid cell, or the tiled centres for `Mosaic` (step =
/// watermark size + gap, alternate rows offset by half a step).
fn watermark_centres(
    position: WatermarkPosition,
    page_box: [f32; 4],
    width: f32,
    height: f32,
) -> Vec<(f32, f32)> {
    let [x0, y0, x1, y1] = page_box;
    const MARGIN: f32 = 36.0;
    let (cx_mid, cy_mid) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let single = |x: f32, y: f32| vec![(x, y)];
    match position {
        WatermarkPosition::TopLeft => single(x0 + MARGIN + width / 2.0, y1 - MARGIN - height / 2.0),
        WatermarkPosition::TopCenter => single(cx_mid, y1 - MARGIN - height / 2.0),
        WatermarkPosition::TopRight => single(x1 - MARGIN - width / 2.0, y1 - MARGIN - height / 2.0),
        WatermarkPosition::MiddleLeft => single(x0 + MARGIN + width / 2.0, cy_mid),
        WatermarkPosition::Center => single(cx_mid, cy_mid),
        WatermarkPosition::MiddleRight => single(x1 - MARGIN - width / 2.0, cy_mid),
        WatermarkPosition::BottomLeft => single(x0 + MARGIN + width / 2.0, y0 + MARGIN + height / 2.0),
        WatermarkPosition::BottomCenter => single(cx_mid, y0 + MARGIN + height / 2.0),
        WatermarkPosition::BottomRight => {
            single(x1 - MARGIN - width / 2.0, y0 + MARGIN + height / 2.0)
        }
        WatermarkPosition::Mosaic => {
            let step_x = width + 72.0;
            let step_y = height * 2.0 + 24.0;
            let mut out = Vec::new();
            let mut row = 0;
            let mut y = y0 + step_y / 2.0;
            while y <= y1 {
                let offset = if row % 2 == 1 { step_x / 2.0 } else { 0.0 };
                let mut x = x0 + step_x / 2.0 + offset;
                while x <= x1 {
                    out.push((x, y));
                    x += step_x;
                }
                y += step_y;
                row += 1;
            }
            if out.is_empty() {
                out.push((cx_mid, cy_mid));
            }
            out
        }
    }
}

// ---------------------------------------------------------------------------
// Page Numbers (T-ORG-25)
// ---------------------------------------------------------------------------

/// Single-sided or facing-pages numbering (survey §14 item 1).
/// Facing mirrors the left/right position on even pages (the
/// left/right swap is a team decision: the survey says only that
/// even/odd numbers sit on opposite sides, without fixing which
/// side is which — recorded in CHANGELOG.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PageNumberMode {
    #[default]
    Single,
    Facing,
}

/// Top or bottom of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StampVAlign {
    Top,
    #[default]
    Bottom,
}

/// Left, centre or right of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StampHAlign {
    Left,
    #[default]
    Center,
    Right,
}

/// Distance from the page number to the page edge (survey §14 item
/// 4: Small / Recommended / Big). The point values are a team
/// decision — 36 / 54 / 72 pt — because the iLovePDF values could
/// not be measured from public observation; recorded in CHANGELOG.md.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NumberMargin {
    Small,
    #[default]
    Recommended,
    Big,
}

impl NumberMargin {
    pub fn points(self) -> f32 {
        match self {
            NumberMargin::Small => 36.0,
            NumberMargin::Recommended => 54.0,
            NumberMargin::Big => 72.0,
        }
    }
}

/// How the number is shown (survey §14 item 7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NumberFormat {
    /// Plain digits (`1`, `2`, …).
    #[default]
    Digits,
    /// `Page {n}`.
    PageN,
    /// `Page {n} of {p}`.
    PageNOfP,
    /// The user's own text, with `{n}` / `{p}` placeholders.
    Custom,
}

/// Font size for stamped numbers (spec §T-ORG-25: Small / Medium /
/// Large, exact point sizes a UI decision). Team decision: 10 / 12 /
/// 16 pt, recorded in CHANGELOG.md.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StampFontSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl StampFontSize {
    pub fn points(self) -> f32 {
        match self {
            StampFontSize::Small => 10.0,
            StampFontSize::Medium => 12.0,
            StampFontSize::Large => 16.0,
        }
    }
}

/// Options for [`page_numbers_pdf`] (T-ORG-25).
#[derive(Debug, Clone)]
pub struct PageNumberOptions {
    /// Single or facing pages.
    pub mode: PageNumberMode,
    /// The first page is a cover: it gets no number and consumes
    /// none (survey §14 item 2).
    pub cover_first: bool,
    /// Top or bottom (default Bottom, the spec default).
    pub valign: StampVAlign,
    /// Left, centre or right (default Centre, the spec default).
    pub halign: StampHAlign,
    /// Margin from the edge.
    pub margin: NumberMargin,
    /// Which pages are numbered (default All).
    pub selection: PageSelection,
    /// The number the first numbered page shows (default 1).
    pub start: u32,
    /// How the number is shown.
    pub format: NumberFormat,
    /// Custom text, used only when `format` is `Custom` (must be
    /// non-empty then; may use `{n}` and `{p}`).
    pub custom_text: String,
    /// UI font name, mapped by [`base_font_from_name`]
    /// (default "Arial" → Helvetica).
    pub font: String,
    /// Font size.
    pub font_size: StampFontSize,
    /// Text colour as `#RRGGBB` (default black).
    pub text_color: String,
    /// Background colour as `#RRGGBB`, or `None` for no background.
    pub bg_color: Option<String>,
    /// Draw a drop shadow behind the number.
    pub shadow: bool,
    /// Opacity 0.10–1.00 (default 1.00: fully opaque).
    pub opacity: f32,
}

impl Default for PageNumberOptions {
    fn default() -> Self {
        PageNumberOptions {
            mode: PageNumberMode::Single,
            cover_first: false,
            valign: StampVAlign::Bottom,
            halign: StampHAlign::Center,
            margin: NumberMargin::Recommended,
            selection: PageSelection::All,
            start: 1,
            format: NumberFormat::Digits,
            custom_text: String::new(),
            font: "Arial".to_string(),
            font_size: StampFontSize::Medium,
            text_color: "#000000".to_string(),
            bg_color: None,
            shadow: false,
            opacity: 1.0,
        }
    }
}

/// Outcome of a successful page-number run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageNumberOutcome {
    /// Number of pages in the output (= input page count).
    pub page_count: usize,
    /// Pages that were numbered, in document order.
    pub numbered: Vec<u32>,
}

/// Render one page-number label: `{n}` is the running number, `{p}`
/// the document's total page count.
fn render_number_label(format: NumberFormat, custom: &str, n: u32, total: u32) -> String {
    match format {
        NumberFormat::Digits => format!("{n}"),
        NumberFormat::PageN => format!("Page {n}"),
        NumberFormat::PageNOfP => format!("Page {n} of {total}"),
        NumberFormat::Custom => custom
            .replace("{n}", &n.to_string())
            .replace("{p}", &total.to_string()),
    }
}

/// Stamp page numbers onto the chosen pages of one PDF (T-ORG-25,
/// spec §T-ORG-25).
///
/// Pages are numbered in document order from `start`, one more per
/// numbered page; pages that are not numbered consume no number
/// (spec rule 1). The stamp is page content, not an annotation
/// (rule 3). Validation is fail-fast: an empty custom text, a bad
/// colour, an opacity outside 10–100%, or a selection past the end
/// of the document fails the run and writes nothing.
pub fn page_numbers_pdf(
    input: &Path,
    output: &Path,
    options: &PageNumberOptions,
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> std::result::Result<PageNumberOutcome, Error> {
    let info = crate::document::open_and_validate(input)?;
    let page_count = info.page_count as u32;
    let selected = options.selection.resolve(page_count, input)?;
    if options.format == NumberFormat::Custom && options.custom_text.trim().is_empty() {
        return Err(unparseable(
            input,
            "custom number text is empty: type the text to stamp".to_string(),
        ));
    }
    if !(0.10..=1.0).contains(&options.opacity) {
        return Err(unparseable(
            input,
            format!(
                "page number opacity must be between 10% and 100%, got {}%",
                (options.opacity * 100.0).round()
            ),
        ));
    }
    let text_color = parse_hex_color(&options.text_color).ok_or_else(|| {
        unparseable(
            input,
            format!("page number colour {:?} is not a #RRGGBB colour", options.text_color),
        )
    })?;
    let bg_color = match &options.bg_color {
        Some(hex) => Some(parse_hex_color(hex).ok_or_else(|| {
            unparseable(
                input,
                format!("page number background colour {hex:?} is not a #RRGGBB colour"),
            )
        })?),
        None => None,
    };
    // Every label, up front: a character with no WinAnsi mapping
    // fails the run before anything is written.
    let mut labels: Vec<Option<String>> = Vec::with_capacity(page_count as usize);
    let mut running = options.start;
    for page in 1..=page_count {
        let numbered = selected.contains(&page) && !(options.cover_first && page == 1);
        if numbered {
            let label = render_number_label(options.format, &options.custom_text, running, page_count);
            if let Err(c) = winansi_bytes(&label) {
                return Err(unparseable(
                    input,
                    format!(
                        "page number text contains {c:?}, which cannot be drawn with the built-in fonts"
                    ),
                ));
            }
            labels.push(Some(label));
            running = running.saturating_add(1);
        } else {
            labels.push(None);
        }
    }
    if cancel.load(Ordering::SeqCst) {
        return Err(Error::Cancelled);
    }
    let mut doc = load_validated_document(input)?;
    let font = base_font_from_name(&options.font);
    let font_id = {
        let mut font_dict = Dictionary::new();
        font_dict.set(b"Type", Object::Name(b"Font".to_vec()));
        font_dict.set(b"Subtype", Object::Name(b"Type1".to_vec()));
        font_dict.set(b"BaseFont", Object::Name(font.pdf_name().as_bytes().to_vec()));
        font_dict.set(b"Encoding", Object::Name(b"WinAnsiEncoding".to_vec()));
        doc.add_object(Object::Dictionary(font_dict))
    };
    let gs_id = if options.opacity < 1.0 {
        let mut gs_dict = Dictionary::new();
        gs_dict.set(b"Type", Object::Name(b"ExtGState".to_vec()));
        gs_dict.set(b"ca", Object::Real(options.opacity));
        gs_dict.set(b"CA", Object::Real(options.opacity));
        Some(doc.add_object(Object::Dictionary(gs_dict)))
    } else {
        None
    };
    let size = options.font_size.points();
    let margin = options.margin.points();
    let pages_map = doc.get_pages();
    let mut numbered = Vec::new();
    for (index, page) in (1..=page_count).enumerate() {
        if cancel.load(Ordering::SeqCst) {
            return Err(Error::Cancelled);
        }
        let Some(label) = &labels[index] else {
            progress(index + 1, page_count as usize);
            continue;
        };
        let page_id = pages_map[&page];
        let Some(page_box) = page_box(&doc, page_id) else {
            return Err(unparseable(input, format!("page {page} has no readable page box")));
        };
        let [x0, y0, x1, y1] = page_box;
        let res_id = ensure_resources(&mut doc, page_id)
            .map_err(|detail| unparseable(input, detail))?;
        let font_name = add_named_resource(&mut doc, res_id, b"Font", "F-PN", font_id)
            .map_err(|detail| unparseable(input, detail))?;
        let gs_name = match gs_id {
            Some(id) => Some(
                add_named_resource(&mut doc, res_id, b"ExtGState", "GS-PN", id)
                    .map_err(|detail| unparseable(input, detail))?,
            ),
            None => None,
        };
        let bytes = winansi_bytes(label).expect("validated above");
        let width = font.text_width(label, size);
        // Facing pages mirror left/right on even pages (see the
        // `PageNumberMode` docs); centre and top/bottom are
        // unaffected.
        let halign = match (options.mode, page % 2 == 0) {
            (PageNumberMode::Facing, true) => match options.halign {
                StampHAlign::Left => StampHAlign::Right,
                StampHAlign::Right => StampHAlign::Left,
                other => other,
            },
            _ => options.halign,
        };
        let cx = match halign {
            StampHAlign::Left => x0 + margin + width / 2.0,
            StampHAlign::Center => (x0 + x1) / 2.0,
            StampHAlign::Right => x1 - margin - width / 2.0,
        };
        let cy = match options.valign {
            StampVAlign::Bottom => y0 + margin,
            StampVAlign::Top => y1 - margin - size * 0.35,
        };
        let style = TextStyle {
            font_name: &font_name,
            font_size: size,
            color: text_color,
            bg_color,
            shadow: options.shadow,
            gs_name: gs_name.as_deref(),
        };
        let content = draw_text_ops_full(&style, font, &bytes, cx, cy, 0);
        let content_id = doc.add_object(Object::Stream(Stream::new(Dictionary::new(), content)));
        append_content(&mut doc, page_id, content_id)
            .map_err(|detail| unparseable(input, detail))?;
        numbered.push(page);
        progress(index + 1, page_count as usize);
    }
    doc.save(output).map_err(Error::Io)?;
    Ok(PageNumberOutcome {
        page_count: page_count as usize,
        numbered,
    })
}

// ---------------------------------------------------------------------------
// Crop (T-EDT-03)
// ---------------------------------------------------------------------------

/// Crop margins in millimetres (spec §3.4: the default unit is mm).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CropMarginsMm {
    pub top: f32,
    pub bottom: f32,
    pub left: f32,
    pub right: f32,
}

/// Options for [`crop_pdf`] (T-EDT-03). One crop applies to every
/// selected page (spec rule 2); per-page crops are a later
/// milestone, recorded in CHANGELOG.md.
#[derive(Debug, Clone, PartialEq)]
pub struct CropOptions {
    pub margins_mm: CropMarginsMm,
    pub selection: PageSelection,
}

impl Default for CropOptions {
    fn default() -> Self {
        CropOptions {
            margins_mm: CropMarginsMm::default(),
            selection: PageSelection::All,
        }
    }
}

/// Outcome of a successful crop run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CropOutcome {
    /// Number of pages in the output (= input page count).
    pub page_count: usize,
    /// Pages that were cropped, in document order.
    pub cropped: Vec<u32>,
}

/// Validate a crop against the input without writing anything: the
/// selection must resolve, every margin must be >= 0, and every
/// selected page must keep a positive width and height after the
/// crop (spec §3.6: a zero-width or zero-height crop is rejected).
pub fn crop_check(input: &Path, options: &CropOptions) -> std::result::Result<Vec<u32>, Error> {
    let info = crate::document::open_and_validate(input)?;
    let page_count = info.page_count as u32;
    let pages = options.selection.resolve(page_count, input)?;
    for (name, value) in [
        ("top", options.margins_mm.top),
        ("bottom", options.margins_mm.bottom),
        ("left", options.margins_mm.left),
        ("right", options.margins_mm.right),
    ] {
        if !value.is_finite() || value < 0.0 {
            return Err(unparseable(
                input,
                format!("crop {name} margin must be 0 or larger, got {value}"),
            ));
        }
    }
    let doc = load_validated_document(input)?;
    let pages_map = doc.get_pages();
    for page in &pages {
        let page_id = pages_map[page];
        let Some(page_box) = page_box(&doc, page_id) else {
            return Err(unparseable(input, format!("page {page} has no readable page box")));
        };
        let [x0, y0, x1, y1] = page_box;
        let (w, h) = (x1 - x0, y1 - y0);
        let crop_w = w - (options.margins_mm.left + options.margins_mm.right) * MM_TO_PT;
        let crop_h = h - (options.margins_mm.top + options.margins_mm.bottom) * MM_TO_PT;
        if crop_w <= 0.0 || crop_h <= 0.0 {
            return Err(unparseable(
                input,
                format!(
                    "page {page} would have no size left after cropping ({crop_w:.1} x {crop_h:.1} pt)"
                ),
            ));
        }
    }
    Ok(pages)
}

/// Crop the selected pages of one PDF (T-EDT-03, spec §3): set each
/// page's CropBox, keeping its MediaBox — content outside the kept
/// region is hidden, not deleted (spec rule 5). The page count and
/// the content are unchanged; only the visible area shrinks (rule
/// 6). The same crop applies to every selected page, clipped per
/// page to its own box (spec §3.6: pages of different sizes).
pub fn crop_pdf(
    input: &Path,
    output: &Path,
    options: &CropOptions,
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> std::result::Result<CropOutcome, Error> {
    let pages = crop_check(input, options)?;
    let info = crate::document::open_and_validate(input)?;
    let page_count = info.page_count as u32;
    if cancel.load(Ordering::SeqCst) {
        return Err(Error::Cancelled);
    }
    let mut doc = load_validated_document(input)?;
    let pages_map = doc.get_pages();
    let mut cropped = Vec::new();
    for (index, page) in (1..=page_count).enumerate() {
        if cancel.load(Ordering::SeqCst) {
            return Err(Error::Cancelled);
        }
        if !pages.contains(&page) {
            progress(index + 1, page_count as usize);
            continue;
        }
        let page_id = pages_map[&page];
        let Some(page_box) = page_box(&doc, page_id) else {
            return Err(unparseable(input, format!("page {page} has no readable page box")));
        };
        let [x0, y0, x1, y1] = page_box;
        // Inset by the margins, then clip to the current box so a
        // margin larger than the page can never invert the box
        // (crop_check already rejected the zero-size case).
        let nx0 = (x0 + options.margins_mm.left * MM_TO_PT).min(x1);
        let ny0 = (y0 + options.margins_mm.bottom * MM_TO_PT).min(y1);
        let nx1 = (x1 - options.margins_mm.right * MM_TO_PT).max(nx0);
        let ny1 = (y1 - options.margins_mm.top * MM_TO_PT).max(ny0);
        let dict = doc
            .get_dictionary_mut(page_id)
            .map_err(|e| unparseable(input, format!("page {page} has no readable page dictionary: {e}")))?;
        dict.set(
            b"CropBox",
            Object::Array(vec![
                Object::Real(nx0),
                Object::Real(ny0),
                Object::Real(nx1),
                Object::Real(ny1),
            ]),
        );
        cropped.push(page);
        progress(index + 1, page_count as usize);
    }
    doc.save(output).map_err(Error::Io)?;
    Ok(CropOutcome {
        page_count: page_count as usize,
        cropped,
    })
}

// ---------------------------------------------------------------------------
// Header & Footer (T-EDT-06)
// ---------------------------------------------------------------------------

/// Options for [`header_footer_pdf`] (T-EDT-06).
#[derive(Debug, Clone, PartialEq)]
pub struct HeaderFooterOptions {
    /// Header text (may use `{n}` / `{p}` placeholders).
    pub header: String,
    /// Footer text (may use `{n}` / `{p}` placeholders).
    pub footer: String,
    /// Header position (default Top-centre, the spec default).
    pub header_align: StampHAlign,
    /// Footer position (default Bottom-centre, the spec default).
    pub footer_align: StampHAlign,
    /// Font size (default Small, the spec default).
    pub font_size: StampFontSize,
    /// Text colour as `#RRGGBB` (default black, the spec default).
    pub color: String,
    /// Margin from the edge in millimetres (default 10).
    pub margin_mm: f32,
    /// Which pages get a header/footer (default All).
    pub selection: PageSelection,
    /// When on, the first page gets no header or footer (spec rule
    /// 2 — the "different text" variant is undetermined, so this
    /// build only supports omitting it).
    pub different_first: bool,
}

impl Default for HeaderFooterOptions {
    fn default() -> Self {
        HeaderFooterOptions {
            header: String::new(),
            footer: String::new(),
            header_align: StampHAlign::Center,
            footer_align: StampHAlign::Center,
            font_size: StampFontSize::Small,
            color: "#000000".to_string(),
            margin_mm: 10.0,
            selection: PageSelection::All,
            different_first: false,
        }
    }
}

/// Outcome of a successful header/footer run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeaderFooterOutcome {
    /// Number of pages in the output (= input page count).
    pub page_count: usize,
    /// Pages that got a header/footer, in document order.
    pub stamped: Vec<u32>,
}

/// Add a repeated header and/or footer to the chosen pages of one
/// PDF (T-EDT-06, spec §6).
///
/// `{n}` is the page number, `{p}` the total page count (the exact
/// placeholder syntax is undetermined in the spec §17; `{n}`/`{p}`
/// is the team decision, matching the Page Numbers custom format —
/// recorded in CHANGELOG.md). At least one of header/footer must be
/// non-empty (spec §6.6). The stamp is page content, not an
/// annotation (rule 4). Validation is fail-fast: both texts empty, a
/// bad colour, a negative margin, or a selection past the end of the
/// document fails the run and writes nothing.
pub fn header_footer_pdf(
    input: &Path,
    output: &Path,
    options: &HeaderFooterOptions,
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> std::result::Result<HeaderFooterOutcome, Error> {
    let info = crate::document::open_and_validate(input)?;
    let page_count = info.page_count as u32;
    let selected = options.selection.resolve(page_count, input)?;
    if options.header.trim().is_empty() && options.footer.trim().is_empty() {
        return Err(unparseable(
            input,
            "header and footer are both empty: type a header or footer text".to_string(),
        ));
    }
    if !options.margin_mm.is_finite() || options.margin_mm < 0.0 {
        return Err(unparseable(
            input,
            format!("header/footer margin must be 0 or larger, got {}", options.margin_mm),
        ));
    }
    let color = parse_hex_color(&options.color).ok_or_else(|| {
        unparseable(
            input,
            format!("header/footer colour {:?} is not a #RRGGBB colour", options.color),
        )
    })?;
    // Expand the placeholders and validate every label up front.
    let mut labels: Vec<(Option<String>, Option<String>)> = Vec::with_capacity(page_count as usize);
    for page in 1..=page_count {
        let stamped = selected.contains(&page) && !(options.different_first && page == 1);
        if !stamped {
            labels.push((None, None));
            continue;
        }
        let expand = |text: &str| {
            text.replace("{n}", &page.to_string())
                .replace("{p}", &page_count.to_string())
        };
        let header = if options.header.trim().is_empty() {
            None
        } else {
            Some(expand(&options.header))
        };
        let footer = if options.footer.trim().is_empty() {
            None
        } else {
            Some(expand(&options.footer))
        };
        for label in [&header, &footer].into_iter().flatten() {
            if let Err(c) = winansi_bytes(label) {
                return Err(unparseable(
                    input,
                    format!(
                        "header/footer text contains {c:?}, which cannot be drawn with the built-in fonts"
                    ),
                ));
            }
        }
        labels.push((header, footer));
    }
    if cancel.load(Ordering::SeqCst) {
        return Err(Error::Cancelled);
    }
    let mut doc = load_validated_document(input)?;
    let font = BaseFont::Helvetica;
    let font_id = {
        let mut font_dict = Dictionary::new();
        font_dict.set(b"Type", Object::Name(b"Font".to_vec()));
        font_dict.set(b"Subtype", Object::Name(b"Type1".to_vec()));
        font_dict.set(b"BaseFont", Object::Name(b"Helvetica".to_vec()));
        font_dict.set(b"Encoding", Object::Name(b"WinAnsiEncoding".to_vec()));
        doc.add_object(Object::Dictionary(font_dict))
    };
    let size = options.font_size.points();
    let margin = options.margin_mm * MM_TO_PT;
    let pages_map = doc.get_pages();
    let mut stamped = Vec::new();
    for (index, page) in (1..=page_count).enumerate() {
        if cancel.load(Ordering::SeqCst) {
            return Err(Error::Cancelled);
        }
        let (header, footer) = &labels[index];
        if header.is_none() && footer.is_none() {
            progress(index + 1, page_count as usize);
            continue;
        }
        let page_id = pages_map[&page];
        let Some(page_box) = page_box(&doc, page_id) else {
            return Err(unparseable(input, format!("page {page} has no readable page box")));
        };
        let [x0, y0, x1, y1] = page_box;
        let res_id = ensure_resources(&mut doc, page_id)
            .map_err(|detail| unparseable(input, detail))?;
        let font_name = add_named_resource(&mut doc, res_id, b"Font", "F-HF", font_id)
            .map_err(|detail| unparseable(input, detail))?;
        let style = TextStyle {
            font_name: &font_name,
            font_size: size,
            color,
            bg_color: None,
            shadow: false,
            gs_name: None,
        };
        let mut content: Vec<u8> = Vec::new();
        let place = |text: &str, align: StampHAlign, cy: f32, content: &mut Vec<u8>| {
            let width = font.text_width(text, size);
            let cx = match align {
                StampHAlign::Left => x0 + margin + width / 2.0,
                StampHAlign::Center => (x0 + x1) / 2.0,
                StampHAlign::Right => x1 - margin - width / 2.0,
            };
            let bytes = winansi_bytes(text).expect("validated above");
            content.extend_from_slice(&draw_text_ops_full(&style, font, &bytes, cx, cy, 0));
        };
        if let Some(header) = header {
            place(header, options.header_align, y1 - margin, &mut content);
        }
        if let Some(footer) = footer {
            place(footer, options.footer_align, y0 + margin, &mut content);
        }
        let content_id = doc.add_object(Object::Stream(Stream::new(Dictionary::new(), content)));
        append_content(&mut doc, page_id, content_id)
            .map_err(|detail| unparseable(input, detail))?;
        stamped.push(page);
        progress(index + 1, page_count as usize);
    }
    doc.save(output).map_err(Error::Io)?;
    Ok(HeaderFooterOutcome {
        page_count: page_count as usize,
        stamped,
    })
}
