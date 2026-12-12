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

//! PDF → PDF/A (T-CMP-08, M20) — pure-Rust conversion with lopdf.
//!
//! Why not LibreOffice (verified 9/12/2026, LibreOffice 24.2.7.2):
//! `soffice --convert-to "pdf:writer_pdf_Export:SelectPdfVersion=1"`
//! (and the draw/impress filter spellings) produces a plain PDF 1.7
//! with **no XMP metadata stream and no `pdfaid` marker at all** —
//! the option is silently ignored by this build, so shipping it
//! would label ordinary PDFs as PDF/A. The converter below writes
//! the markers itself and verifies them after the save, so a file
//! that leaves here as "PDF/A-2b" really carries the PDF/A-2b
//! OutputIntent, XMP `pdfaid` record, and embedded fonts.
//!
//! What the converter does, per level:
//!
//! - **All levels:** reject encrypted input; strip JavaScript
//!   actions and XFA; embed every font that is not embedded yet
//!   (standard-14 Type1/TrueType fonts are replaced by metric-
//!   compatible Liberation faces — SIL OFL 1.1, vendored under
//!   `third-party/fonts/` — with widths computed from the font
//!   file and a generated WinAnsi ToUnicode map); add an sRGB
//!   OutputIntent (ICC profile from the `icc-profiles-free`
//!   Debian package, zlib licence, vendored as
//!   `third-party/srgb.icc`); add an XMP metadata stream carrying
//!   `pdfaid:part` / `pdfaid:conformance`; set the document
//!   language when missing. The result is re-opened and checked
//!   (OutputIntent + XMP + every font embedded) before success is
//!   reported.
//! - **Part 1 (`b`/`a`):** any transparency (ExtGState `/CA` or
//!   `/ca` below 1, or an `/SMask`) fails the level — PDF/A-1
//!   forbids it. Embedded files are stripped (parts 1 and 2
//!   forbid them; part 3 keeps them). The XMP packet mirrors the
//!   Info dictionary (Title/Author/Creator/Producer/CreationDate/
//!   ModDate) so the two stay equivalent, as ISO 19005-1
//!   cl. 6.7.3 requires; a field missing from Info is left out,
//!   never invented.
//! - **`u` levels:** every font must have a ToUnicode map after
//!   embedding (generated for WinAnsi-encoded fonts; otherwise the
//!   level fails).
//! - **`a` levels:** the input must already be tagged (a structure
//!   tree + `/Marked true`); the converter preserves tagging but
//!   does not invent structure for an untagged document.
//!
//! Honest limits (also in CHANGELOG §M20):
//!
//! - The output was **verified with veraPDF 1.30.4 on 2026-12-12:
//!   8/8 PASS** at the level actually produced (1b, 1a→1b, 2b, 2u,
//!   2a→2u, 3b, 3u, 3a→3u — 0 failed rules, 0 failed checks each).
//!   The built-in verification checks the markers above, not full
//!   conformance; users who need a certificate should still
//!   validate the file with veraPDF themselves.
//! - Only fonts stored as indirect objects are rewritten (true for
//!   every producer this app targets — LibreOffice, printpdf,
//!   lopdf itself). A CID-keyed (Type0) font without an embedded
//!   program cannot be rebuilt from a WinAnsi map, so that input
//!   fails with a clear reason instead of a silent downgrade.
//! - `allow_downgrade` walks the ladder `3a → 3u → 3b → 2a → 2u →
//!   2b → 1a → 1b` and reports the level actually produced.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use lopdf::{Dictionary, Document, Object, ObjectId, Stream, StringFormat};

use crate::error::Error;

/// One of the eight PDF/A levels the survey found (T-CMP-08).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PdfALevel {
    A1b,
    A1a,
    A2b,
    A2u,
    A2a,
    A3b,
    A3u,
    A3a,
}

impl PdfALevel {
    /// All eight levels, in the survey's order.
    pub fn all() -> [PdfALevel; 8] {
        [
            PdfALevel::A1b,
            PdfALevel::A1a,
            PdfALevel::A2b,
            PdfALevel::A2u,
            PdfALevel::A2a,
            PdfALevel::A3b,
            PdfALevel::A3u,
            PdfALevel::A3a,
        ]
    }

    /// The PDF/A part (1, 2 or 3).
    pub fn part(self) -> u8 {
        match self {
            PdfALevel::A1b | PdfALevel::A1a => 1,
            PdfALevel::A2b | PdfALevel::A2u | PdfALevel::A2a => 2,
            PdfALevel::A3b | PdfALevel::A3u | PdfALevel::A3a => 3,
        }
    }

    /// The conformance letter, UPPERCASE as ISO 19005-1/2/3
    /// require in the XMP `pdfaid:conformance` value: `B`
    /// (basic), `U` (Unicode), `A` (accessible). A lowercase
    /// letter here made veraPDF fail every level (M20 bug,
    /// fixed 12/12/2026 — see CHANGELOG).
    pub fn conformance(self) -> char {
        match self {
            PdfALevel::A1b | PdfALevel::A2b | PdfALevel::A3b => 'B',
            PdfALevel::A2u | PdfALevel::A3u => 'U',
            PdfALevel::A1a | PdfALevel::A2a | PdfALevel::A3a => 'A',
        }
    }

    /// Display label, e.g. `"PDF/A-2b"`.
    pub fn label(self) -> &'static str {
        match self {
            PdfALevel::A1b => "PDF/A-1b",
            PdfALevel::A1a => "PDF/A-1a",
            PdfALevel::A2b => "PDF/A-2b",
            PdfALevel::A2u => "PDF/A-2u",
            PdfALevel::A2a => "PDF/A-2a",
            PdfALevel::A3b => "PDF/A-3b",
            PdfALevel::A3u => "PDF/A-3u",
            PdfALevel::A3a => "PDF/A-3a",
        }
    }

    /// Parse a label back (`"PDF/A-2b"` → `A2b`).
    pub fn from_label(label: &str) -> Option<PdfALevel> {
        PdfALevel::all()
            .into_iter()
            .find(|level| level.label() == label)
    }

    /// The downgrade ladder starting at this level: the level
    /// itself, then every strictly lower level in the order
    /// `3a → 3u → 3b → 2a → 2u → 2b → 1a → 1b`.
    pub fn downgrade_ladder(self) -> Vec<PdfALevel> {
        let order = [
            PdfALevel::A3a,
            PdfALevel::A3u,
            PdfALevel::A3b,
            PdfALevel::A2a,
            PdfALevel::A2u,
            PdfALevel::A2b,
            PdfALevel::A1a,
            PdfALevel::A1b,
        ];
        let pos = order.iter().position(|l| *l == self).unwrap_or(0);
        order[pos..].to_vec()
    }
}

/// Options for PDF → PDF/A (T-CMP-08).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PdfAOptions {
    /// The level the user asked for.
    pub level: PdfALevel,
    /// When true and the requested level cannot be met, walk the
    /// downgrade ladder instead of failing.
    pub allow_downgrade: bool,
}

impl Default for PdfAOptions {
    fn default() -> Self {
        PdfAOptions {
            level: PdfALevel::A2b,
            allow_downgrade: false,
        }
    }
}

/// Outcome of a successful PDF/A conversion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdfAOutcome {
    /// The level actually produced (the requested one, or the
    /// downgraded one when `allow_downgrade` was on).
    pub level: PdfALevel,
    /// Fonts found in the document.
    pub fonts_total: usize,
    /// Fonts that ended up embedded (== `fonts_total` on success).
    pub fonts_embedded: usize,
    /// Pages in the output (same as the input).
    pub page_count: usize,
    /// Extra fact for the result panel (a downgrade, a stripped
    /// attachment, …). `None` when there is nothing to add.
    pub note: Option<String>,
}

// ---------------------------------------------------------------------------
// WinAnsi → Unicode (the reverse of the OCR layer's `winansi_char`):
// bytes 0x20–0x7E and 0xA0–0xFF map to the same code point; 0x80–
// 0x9F are the Windows punctuation block (the standard WinAnsi
// table, same values as `ocr.rs`).
// ---------------------------------------------------------------------------

/// Unicode code point for a WinAnsi byte (32..=255), or `None`
/// for the five undefined slots (0x81, 0x8D, 0x8F, 0x90, 0x9D).
pub fn winansi_to_unicode(byte: u8) -> Option<u16> {
    Some(match byte {
        0x20..=0x7E => byte as u16,
        0x80 => 0x20AC,
        0x82 => 0x201A,
        0x83 => 0x0192,
        0x84 => 0x201E,
        0x85 => 0x2026,
        0x86 => 0x2020,
        0x87 => 0x2021,
        0x88 => 0x02C6,
        0x89 => 0x2030,
        0x8A => 0x0160,
        0x8B => 0x2039,
        0x8C => 0x0152,
        0x8E => 0x017D,
        0x91 => 0x2018,
        0x92 => 0x2019,
        0x93 => 0x201C,
        0x94 => 0x201D,
        0x95 => 0x2022,
        0x96 => 0x2013,
        0x97 => 0x2014,
        0x98 => 0x02DC,
        0x99 => 0x2122,
        0x9A => 0x0161,
        0x9B => 0x203A,
        0x9C => 0x0153,
        0x9E => 0x017E,
        0x9F => 0x0178,
        0xA0..=0xFF => byte as u16,
        _ => return None,
    })
}

/// A ToUnicode CMap stream body mapping WinAnsi bytes 32–255 to
/// Unicode (bfchar entries, chunked at 100 per block).
fn winansi_tounicode_cmap() -> Vec<u8> {
    let mut out = String::from(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n1 begincodespacerange\n<20> <FF>\nendcodespacerange\n",
    );
    let mut entries: Vec<(u8, u16)> = Vec::new();
    for byte in 32u8..=255 {
        if let Some(uni) = winansi_to_unicode(byte) {
            entries.push((byte, uni));
        }
    }
    for chunk in entries.chunks(100) {
        out.push_str(&format!("{} beginbfchar\n", chunk.len()));
        for (byte, uni) in chunk {
            out.push_str(&format!("<{byte:02X}> <{uni:04X}>\n"));
        }
        out.push_str("endbfchar\n");
    }
    out.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    out.into_bytes()
}

// ---------------------------------------------------------------------------
// Minimal TrueType parsing (widths + metrics for font embedding).
// ---------------------------------------------------------------------------

fn be_u16(data: &[u8], off: usize) -> Option<u16> {
    data.get(off..off + 2)
        .map(|b| u16::from_be_bytes([b[0], b[1]]))
}

fn be_i16(data: &[u8], off: usize) -> Option<i16> {
    be_u16(data, off).map(|v| v as i16)
}

fn be_u32(data: &[u8], off: usize) -> Option<u32> {
    data.get(off..off + 4)
        .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

fn be_fixed(data: &[u8], off: usize) -> Option<f32> {
    be_u32(data, off).map(|v| (v as i32 as f32) / 65536.0)
}

/// One parsed TrueType font: the metrics PDF/A embedding needs.
#[derive(Debug, Clone)]
struct TtfMetrics {
    units_per_em: u16,
    bbox: [i16; 4],
    ascent: i16,
    descent: i16,
    cap_height: i16,
    italic_angle: f32,
    /// Advance widths in 1000-unit space, for WinAnsi bytes
    /// 32–255 in order.
    widths: [u16; 224],
}

fn table_offset(data: &[u8], tag: &[u8; 4]) -> Option<usize> {
    let count = be_u16(data, 4)? as usize;
    for i in 0..count {
        let off = 12 + i * 16;
        if data.get(off..off + 4)? == tag {
            return be_u32(data, off + 8).map(|v| v as usize);
        }
    }
    None
}

fn glyph_for_unicode(data: &[u8], cmap_off: usize, code: u32) -> Option<u32> {
    let format = be_u16(data, cmap_off)?;
    match format {
        4 => {
            let seg_count = (be_u16(data, cmap_off + 6)? as usize) / 2;
            let end_base = cmap_off + 14;
            let start_base = end_base + seg_count * 2 + 2;
            let delta_base = start_base + seg_count * 2;
            let range_base = delta_base + seg_count * 2;
            for i in 0..seg_count {
                let end = be_u16(data, end_base + i * 2)? as u32;
                let start = be_u16(data, start_base + i * 2)? as u32;
                if code < start || code > end {
                    continue;
                }
                let delta = be_i16(data, delta_base + i * 2)? as i32;
                let range_off = be_u16(data, range_base + i * 2)? as usize;
                if range_off == 0 {
                    return Some(((code as i32 + delta) & 0xFFFF) as u32);
                }
                let glyph_index_off =
                    range_base + i * 2 + range_off + ((code - start) as usize) * 2;
                let glyph = be_u16(data, glyph_index_off)? as i32;
                if glyph == 0 {
                    return Some(0);
                }
                return Some(((glyph + delta) & 0xFFFF) as u32);
            }
            Some(0)
        }
        12 => {
            let groups = be_u32(data, cmap_off + 12)? as usize;
            for i in 0..groups {
                let off = cmap_off + 16 + i * 12;
                let start = be_u32(data, off)?;
                let end = be_u32(data, off + 4)?;
                let base = be_u32(data, off + 8)?;
                if code >= start && code <= end {
                    return Some(base + (code - start));
                }
            }
            Some(0)
        }
        _ => None,
    }
}

fn parse_ttf(data: &[u8]) -> Option<TtfMetrics> {
    let head = table_offset(data, b"head")?;
    let hhea = table_offset(data, b"hhea")?;
    let maxp = table_offset(data, b"maxp")?;
    let hmtx = table_offset(data, b"hmtx")?;
    let cmap = table_offset(data, b"cmap")?;
    let units_per_em = be_u16(data, head + 18)?;
    let bbox = [
        be_i16(data, head + 36)?,
        be_i16(data, head + 38)?,
        be_i16(data, head + 40)?,
        be_i16(data, head + 42)?,
    ];
    let ascent = be_i16(data, hhea + 4)?;
    let descent = be_i16(data, hhea + 6)?;
    let num_hmetrics = be_u16(data, hhea + 34)? as usize;
    let num_glyphs = be_u16(data, maxp + 4)? as usize;
    // Cap height from OS/2 (offset 88, version >= 2), else 700.
    let mut cap_height: i16 = 700;
    if let Some(os2) = table_offset(data, b"OS/2") {
        if be_u16(data, os2).unwrap_or(0) >= 2 {
            if let Some(v) = be_i16(data, os2 + 88) {
                if v > 0 {
                    cap_height = v;
                }
            }
        }
    }
    // Italic angle from the `post` table (Fixed 16.16 at +4).
    let mut italic_angle = 0.0f32;
    if let Some(post) = table_offset(data, b"post") {
        if let Some(v) = be_fixed(data, post + 4) {
            italic_angle = v;
        }
    }
    // Pick the best cmap subtable: prefer Unicode full (3,10) /
    // (0,4) format 12, then (3,1) format 4.
    let num_subtables = be_u16(data, cmap + 2)? as usize;
    let mut best: Option<(u32, usize)> = None; // (score, offset)
    for i in 0..num_subtables {
        let off = cmap + 4 + i * 8;
        let platform = be_u16(data, off)?;
        let encoding = be_u16(data, off + 2)?;
        let sub_off = cmap + be_u32(data, off + 4)? as usize;
        let format = be_u16(data, sub_off)?;
        let score = match (platform, encoding, format) {
            (3, 10, 12) | (0, 4, 12) => 3,
            (3, 1, 4) | (0, 3, 4) => 2,
            (3, 0, 4) => 1,
            _ => 0,
        };
        if score > 0 && best.map(|(s, _)| score > s).unwrap_or(true) {
            best = Some((score, sub_off));
        }
    }
    let cmap_off = best?.1;
    let scale = 1000.0f32 / units_per_em as f32;
    let mut widths = [0u16; 224];
    let last_advance = if num_hmetrics > 0 {
        be_u16(data, hmtx + (num_hmetrics - 1) * 4).unwrap_or(600)
    } else {
        600
    };
    for (i, byte) in (32u8..=255).enumerate() {
        let uni = winansi_to_unicode(byte).unwrap_or(0xFFFD) as u32;
        let glyph = glyph_for_unicode(data, cmap_off, uni).unwrap_or(0) as usize;
        let advance = if glyph < num_hmetrics {
            be_u16(data, hmtx + glyph * 4).unwrap_or(last_advance)
        } else if num_glyphs > 0 {
            last_advance
        } else {
            600
        };
        widths[i] = ((advance as f32) * scale).round() as u16;
    }
    Some(TtfMetrics {
        units_per_em,
        bbox,
        ascent,
        descent,
        cap_height,
        italic_angle,
        widths,
    })
}

// ---------------------------------------------------------------------------
// Liberation faces (metric-compatible with Arial / Times / Courier).
// ---------------------------------------------------------------------------

struct LiberationFace {
    bytes: &'static [u8],
    ps_name: &'static str,
}

macro_rules! face {
    ($file:literal, $ps:literal) => {
        LiberationFace {
            bytes: include_bytes!(concat!("../third-party/fonts/", $file)),
            ps_name: $ps,
        }
    };
}

fn liberation_for(base_font: &str) -> LiberationFace {
    let lower = base_font.to_ascii_lowercase();
    let bold = lower.contains("bold");
    let italic = lower.contains("italic") || lower.contains("oblique");
    if lower.contains("courier") {
        match (bold, italic) {
            (false, false) => face!("LiberationMono-Regular.ttf", "LiberationMono"),
            (true, false) => face!("LiberationMono-Bold.ttf", "LiberationMono-Bold"),
            (false, true) => face!("LiberationMono-Italic.ttf", "LiberationMono-Italic"),
            (true, true) => {
                face!("LiberationMono-BoldItalic.ttf", "LiberationMono-BoldItalic")
            }
        }
    } else if lower.contains("times") {
        match (bold, italic) {
            (false, false) => face!("LiberationSerif-Regular.ttf", "LiberationSerif"),
            (true, false) => face!("LiberationSerif-Bold.ttf", "LiberationSerif-Bold"),
            (false, true) => face!("LiberationSerif-Italic.ttf", "LiberationSerif-Italic"),
            (true, true) => {
                face!("LiberationSerif-BoldItalic.ttf", "LiberationSerif-BoldItalic")
            }
        }
    } else {
        match (bold, italic) {
            (false, false) => face!("LiberationSans-Regular.ttf", "LiberationSans"),
            (true, false) => face!("LiberationSans-Bold.ttf", "LiberationSans-Bold"),
            (false, true) => face!("LiberationSans-Italic.ttf", "LiberationSans-Italic"),
            (true, true) => {
                face!("LiberationSans-BoldItalic.ttf", "LiberationSans-BoldItalic")
            }
        }
    }
}

/// The sRGB output-intent profile (icc-profiles-free, zlib licence).
const SRGB_ICC: &[u8] = include_bytes!("../third-party/srgb.icc");

// ---------------------------------------------------------------------------
// Font inventory + embedding.
// ---------------------------------------------------------------------------

struct FontInfo {
    id: ObjectId,
    base_font: String,
    subtype: String,
    embedded: bool,
    has_tounicode: bool,
    descriptor_id: Option<ObjectId>,
    descendant_descriptor_id: Option<ObjectId>,
}

fn dict_name(dict: &Dictionary, key: &[u8]) -> Option<String> {
    match dict.get(key) {
        Ok(Object::Name(name)) => Some(String::from_utf8_lossy(name).to_string()),
        _ => None,
    }
}

fn dict_ref(dict: &Dictionary, key: &[u8]) -> Option<ObjectId> {
    match dict.get(key) {
        Ok(Object::Reference(id)) => Some(*id),
        _ => None,
    }
}

fn resolve_dict<'a>(doc: &'a Document, id: ObjectId) -> Option<&'a Dictionary> {
    match doc.get_object(id) {
        Ok(Object::Dictionary(d)) => Some(d),
        Ok(Object::Stream(s)) => Some(&s.dict),
        _ => None,
    }
}

/// Is the font program embedded in this FontDescriptor?
fn descriptor_embedded(doc: &Document, descriptor_id: ObjectId) -> bool {
    let Some(dict) = resolve_dict(doc, descriptor_id) else {
        return false;
    };
    dict.get(b"FontFile").is_ok() || dict.get(b"FontFile2").is_ok() || dict.get(b"FontFile3").is_ok()
}

/// All font dictionaries stored as indirect objects, with their
/// embedding state. (Direct font dictionaries inside a Resources
/// dict are not rewritten — see the module docs.)
fn collect_fonts(doc: &Document) -> Vec<FontInfo> {
    let mut fonts = Vec::new();
    for (id, object) in doc.objects.iter() {
        let Ok(dict) = object.as_dict() else {
            continue;
        };
        let Some(subtype) = dict_name(dict, b"Subtype") else {
            continue;
        };
        if !matches!(
            subtype.as_str(),
            "Type1" | "TrueType" | "Type0" | "MMType1"
        ) {
            continue;
        }
        let Some(base_font) = dict_name(dict, b"BaseFont") else {
            continue;
        };
        let has_tounicode = dict.get(b"ToUnicode").is_ok();
        let (embedded, descriptor_id, descendant_descriptor_id) = if subtype == "Type0" {
            // Descendant CIDFont carries the descriptor.
            let mut embedded = false;
            let mut desc = None;
            if let Ok(Object::Array(kids)) = dict.get(b"DescendantFonts") {
                if let Some(Object::Reference(kid)) = kids.first() {
                    if let Some(kid_dict) = resolve_dict(doc, *kid) {
                        if let Some(d) = dict_ref(kid_dict, b"FontDescriptor") {
                            embedded = descriptor_embedded(doc, d);
                            desc = Some(d);
                        }
                    }
                }
            }
            (embedded, None, desc)
        } else {
            let d = dict_ref(dict, b"FontDescriptor");
            let embedded = d.map(|id| descriptor_embedded(doc, id)).unwrap_or(false);
            (embedded, d, None)
        };
        fonts.push(FontInfo {
            id: *id,
            base_font,
            subtype,
            embedded,
            has_tounicode,
            descriptor_id,
            descendant_descriptor_id,
        });
    }
    fonts
}

/// Scale a font metric from font units to the 1000-unit space.
fn scaled(value: i16, units_per_em: u16) -> i16 {
    ((value as f32) * 1000.0 / units_per_em as f32).round() as i16
}

/// Embed one non-embedded Type1/TrueType font: build the
/// FontFile2 stream, FontDescriptor, ToUnicode map and a new font
/// dictionary, and replace the old font object in place (same
/// ObjectId, so every reference keeps working). Returns the new
/// descriptor's ObjectId for the caller to drop the old one from
/// the count, or an error when the font cannot be embedded.
fn embed_font(doc: &mut Document, font: &FontInfo) -> Result<(), Error> {
    let face = liberation_for(&font.base_font);
    let metrics = parse_ttf(face.bytes).ok_or_else(|| Error::Unparseable {
        path: PathBuf::new(),
        detail: format!("could not read the embedded font data for {}", font.base_font),
    })?;
    // FontFile2 stream (full program — subsetting is out of scope).
    let mut file_dict = Dictionary::new();
    file_dict.set("Length", Object::Integer(face.bytes.len() as i64));
    file_dict.set("Length1", Object::Integer(face.bytes.len() as i64));
    let file_stream = Stream::new(file_dict, face.bytes.to_vec());
    let file_id = doc.add_object(Object::Stream(file_stream));
    // FontDescriptor.
    let flags: i64 = (if font.base_font.to_ascii_lowercase().contains("courier") {
        1
    } else {
        0
    }) + (if font.base_font.to_ascii_lowercase().contains("times") {
        2
    } else {
        0
    }) + 32
        + (if metrics.italic_angle != 0.0 { 64 } else { 0 });
    let mut desc = Dictionary::new();
    desc.set("Type", Object::Name(b"FontDescriptor".to_vec()));
    desc.set("FontName", Object::Name(face.ps_name.as_bytes().to_vec()));
    desc.set("Flags", Object::Integer(flags));
    desc.set(
        "FontBBox",
        Object::Array(
            metrics
                .bbox
                .iter()
                .map(|v| Object::Integer(*v as i64))
                .collect(),
        ),
    );
    desc.set("ItalicAngle", Object::Real(metrics.italic_angle));
    desc.set(
        "Ascent",
        Object::Integer(scaled(metrics.ascent, metrics.units_per_em) as i64),
    );
    desc.set(
        "Descent",
        Object::Integer(scaled(metrics.descent, metrics.units_per_em) as i64),
    );
    desc.set(
        "CapHeight",
        Object::Integer(scaled(metrics.cap_height, metrics.units_per_em) as i64),
    );
    desc.set("StemV", Object::Integer(80));
    desc.set("FontFile2", Object::Reference(file_id));
    let desc_id = doc.add_object(Object::Dictionary(desc));
    // ToUnicode map.
    let mut cmap_dict = Dictionary::new();
    cmap_dict.set("Length", Object::Integer(winansi_tounicode_cmap().len() as i64));
    let cmap_stream = Stream::new(cmap_dict, winansi_tounicode_cmap());
    let cmap_id = doc.add_object(Object::Stream(cmap_stream));
    // New font dictionary (TrueType, WinAnsi).
    let mut new_font = Dictionary::new();
    new_font.set("Type", Object::Name(b"Font".to_vec()));
    new_font.set("Subtype", Object::Name(b"TrueType".to_vec()));
    new_font.set(
        "BaseFont",
        Object::Name(face.ps_name.as_bytes().to_vec()),
    );
    new_font.set("FirstChar", Object::Integer(32));
    new_font.set("LastChar", Object::Integer(255));
    new_font.set(
        "Widths",
        Object::Array(
            metrics
                .widths
                .iter()
                .map(|w| Object::Integer(*w as i64))
                .collect(),
        ),
    );
    new_font.set("Encoding", Object::Name(b"WinAnsiEncoding".to_vec()));
    new_font.set("FontDescriptor", Object::Reference(desc_id));
    new_font.set("ToUnicode", Object::Reference(cmap_id));
    doc.objects.insert(font.id, Object::Dictionary(new_font));
    Ok(())
}

/// Attach a generated WinAnsi ToUnicode map to an already-embedded
/// font that lacks one (only valid when its Encoding is WinAnsi).
fn attach_tounicode(doc: &mut Document, font: &FontInfo) -> Result<bool, Error> {
    let Some(dict) = resolve_dict(doc, font.id).cloned() else {
        return Ok(false);
    };
    if dict_name(&dict, b"Encoding").as_deref() != Some("WinAnsiEncoding") {
        return Ok(false);
    }
    let mut cmap_dict = Dictionary::new();
    cmap_dict.set("Length", Object::Integer(winansi_tounicode_cmap().len() as i64));
    let cmap_stream = Stream::new(cmap_dict, winansi_tounicode_cmap());
    let cmap_id = doc.add_object(Object::Stream(cmap_stream));
    let mut new_dict = dict;
    new_dict.set("ToUnicode", Object::Reference(cmap_id));
    doc.objects.insert(font.id, Object::Dictionary(new_dict));
    Ok(true)
}

// ---------------------------------------------------------------------------
// Conversion.
// ---------------------------------------------------------------------------

fn current_xmp_date() -> String {
    // Civil date from Unix time, no chrono dependency.
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86400) as i64;
    let secs_of_day = secs % 86400;
    let (h, m, s) = (
        secs_of_day / 3600,
        (secs_of_day % 3600) / 60,
        secs_of_day % 60,
    );
    // Howard Hinnant's civil-from-days.
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if mo <= 2 { y + 1 } else { y };
    format!("{y:04}-{mo:02}-{d:02}T{h:02}:{m:02}:{s:02}Z")
}

/// Document-information entries copied into the XMP packet so
/// the two stay equivalent (ISO 19005-1 cl. 6.7.3, Part 1 only).
/// Every field is optional: a missing Info entry is simply left
/// out of the XMP, never invented.
#[derive(Default)]
struct InfoMeta {
    title: Option<String>,
    author: Option<String>,
    creator: Option<String>,
    producer: Option<String>,
    creation_date: Option<String>,
    mod_date: Option<String>,
}

/// Decode an Info-dictionary string: UTF-16BE when it carries
/// the `FE FF` BOM, otherwise the raw bytes as text (ASCII and
/// PDFDocEncoding agree on the printable range).
fn decode_info_string(bytes: &[u8]) -> String {
    if bytes.len() >= 2 && bytes[0] == 0xFE && bytes[1] == 0xFF {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    }
}

/// Read the Info-dictionary entries the XMP packet mirrors for
/// Part 1. A document without an Info dictionary simply yields
/// all-`None` (the XMP then falls back to the conversion time,
/// as before).
fn read_info_meta(doc: &Document) -> InfoMeta {
    let mut meta = InfoMeta::default();
    let Ok(Object::Reference(info_id)) = doc.trailer.get(b"Info").cloned() else {
        return meta;
    };
    let Some(info) = resolve_dict(doc, info_id) else {
        return meta;
    };
    let text = |key: &[u8]| -> Option<String> {
        match info.get(key) {
            Ok(Object::String(bytes, _)) => Some(decode_info_string(bytes)),
            _ => None,
        }
    };
    meta.title = text(b"Title");
    meta.author = text(b"Author");
    meta.creator = text(b"Creator");
    meta.producer = text(b"Producer");
    meta.creation_date = text(b"CreationDate");
    meta.mod_date = text(b"ModDate");
    meta
}

/// Convert a PDF date string (`D:20260101000000Z`,
/// `D:20260101000000+07'00'`) to the XMP/ISO-8601 form
/// (`2026-01-01T00:00:00Z`). Returns `None` when the value does
/// not parse, so the caller can fall back to the conversion time
/// instead of emitting a malformed date.
fn pdf_date_to_xmp(raw: &str) -> Option<String> {
    let s = raw.strip_prefix("D:").unwrap_or(raw);
    let digits: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.len() < 4 {
        return None;
    }
    let num = |i: usize, len: usize| -> Option<u32> {
        digits.get(i..i + len)?.parse().ok()
    };
    let year = num(0, 4)?;
    let month = num(4, 2).unwrap_or(1);
    let day = num(6, 2).unwrap_or(1);
    let hour = num(8, 2).unwrap_or(0);
    let minute = num(10, 2).unwrap_or(0);
    let second = num(12, 2).unwrap_or(0);
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 59
    {
        return None;
    }
    let rest = &s[digits.len()..];
    let offset = if rest.starts_with('Z') || rest.is_empty() {
        "Z".to_string()
    } else if rest.starts_with(['+', '-']) {
        let sign = &rest[..1];
        let odigits: String = rest[1..]
            .chars()
            .filter(|c| c.is_ascii_digit())
            .collect();
        if odigits.len() < 2 {
            return None;
        }
        let oh = odigits.get(0..2).unwrap_or("00");
        let om = odigits.get(2..4).unwrap_or("00");
        format!("{sign}{oh}:{om}")
    } else {
        return None;
    };
    Some(format!(
        "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}{offset}"
    ))
}

/// Escape text for insertion into the XMP packet.
fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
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

fn xmp_packet(level: PdfALevel, info: &InfoMeta) -> Vec<u8> {
    let now = current_xmp_date();
    // Part 1 only (ISO 19005-1 cl. 6.7.3): mirror the Info
    // dictionary into the XMP — Title/Author/Creator/Producer
    // and both dates. A field missing from Info is left out of
    // the XMP; a date that does not parse falls back to the
    // conversion time. Parts 2/3 keep the previous packet (they
    // already passed every veraPDF check except the conformance
    // letter).
    let (create_date, modify_date) = if level.part() == 1 {
        (
            info.creation_date
                .as_deref()
                .and_then(pdf_date_to_xmp)
                .unwrap_or_else(|| now.clone()),
            info.mod_date
                .as_deref()
                .and_then(pdf_date_to_xmp)
                .unwrap_or_else(|| now.clone()),
        )
    } else {
        (now.clone(), now.clone())
    };
    let mut packet = String::new();
    packet.push_str("<?xpacket begin=\"\u{FEFF}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n<x:xmpmeta xmlns:x=\"adobe:ns:meta/\" x:xmptk=\"PDF All in One 247\">\n<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n<rdf:Description rdf:about=\"\" xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\">\n");
    packet.push_str(&format!(
        "<pdfaid:part>{}</pdfaid:part>\n<pdfaid:conformance>{}</pdfaid:conformance>\n</rdf:Description>\n",
        level.part(),
        level.conformance()
    ));
    packet.push_str("<rdf:Description rdf:about=\"\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n<dc:format>application/pdf</dc:format>\n");
    if level.part() == 1 {
        if let Some(title) = &info.title {
            packet.push_str(&format!(
                "<dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">{}</rdf:li></rdf:Alt></dc:title>\n",
                xml_escape(title)
            ));
        }
        if let Some(author) = &info.author {
            packet.push_str(&format!(
                "<dc:creator><rdf:Seq><rdf:li>{}</rdf:li></rdf:Seq></dc:creator>\n",
                xml_escape(author)
            ));
        }
    }
    packet.push_str("</rdf:Description>\n<rdf:Description rdf:about=\"\" xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\">\n");
    if level.part() == 1 {
        if let Some(creator) = &info.creator {
            packet.push_str(&format!(
                "<xmp:CreatorTool>{}</xmp:CreatorTool>\n",
                xml_escape(creator)
            ));
        }
    }
    packet.push_str(&format!(
        "<xmp:CreateDate>{create_date}</xmp:CreateDate>\n<xmp:ModifyDate>{modify_date}</xmp:ModifyDate>\n</rdf:Description>\n"
    ));
    if level.part() == 1 {
        if let Some(producer) = &info.producer {
            packet.push_str(&format!(
                "<rdf:Description rdf:about=\"\" xmlns:pdf=\"http://ns.adobe.com/pdf/1.3/\">\n<pdf:Producer>{}</pdf:Producer>\n</rdf:Description>\n",
                xml_escape(producer)
            ));
        }
    }
    packet.push_str("</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>\n");
    packet.into_bytes()
}

/// The catalogue's ObjectId (from the trailer `/Root` reference),
/// so the catalogue dictionary can be replaced after mutation.
fn catalog_id(doc: &Document) -> Result<ObjectId, Error> {
    match doc.trailer.get(b"Root") {
        Ok(Object::Reference(id)) => Ok(*id),
        _ => Err(Error::Unparseable {
            path: PathBuf::new(),
            detail: "the document has no catalogue".to_string(),
        }),
    }
}

/// One conversion attempt at a single level. `input_bytes` is the
/// original file (reloaded fresh per attempt so a failed attempt
/// leaves nothing behind). On success the converted bytes are
/// returned; on failure a plain-language reason.
fn attempt_level(input_bytes: &[u8], level: PdfALevel) -> Result<(Vec<u8>, PdfAOutcome), Error> {
    let mut doc = Document::load_mem(input_bytes).map_err(|e| Error::Unparseable {
        path: PathBuf::new(),
        detail: format!("could not parse the PDF: {e}"),
    })?;
    // Encrypted input cannot become PDF/A.
    if doc.is_encrypted() {
        return Err(Error::EncryptedNoPassword {
            path: PathBuf::new(),
        });
    }
    let page_count = doc.get_pages().len();
    if page_count == 0 {
        return Err(Error::EmptyDocument {
            path: PathBuf::new(),
        });
    }
    let mut notes: Vec<String> = Vec::new();
    // 1. Fonts: embed what is not embedded.
    let fonts = collect_fonts(&doc);
    let fonts_total = fonts.len();
    let mut fonts_embedded = 0usize;
    for font in &fonts {
        if font.embedded {
            fonts_embedded += 1;
            continue;
        }
        if font.subtype == "Type0" {
            return Err(Error::Unparseable {
                path: PathBuf::new(),
                detail: format!(
                    "the font {} is a CID-keyed font without an embedded program, and it cannot be rebuilt for PDF/A",
                    font.base_font
                ),
            });
        }
        embed_font(&mut doc, font)?;
        fonts_embedded += 1;
    }
    // 2. `u`/`a` levels need a ToUnicode map on every font.
    if level.conformance() != 'B' {
        let fonts = collect_fonts(&doc);
        for font in &fonts {
            if !font.has_tounicode {
                if !attach_tounicode(&mut doc, font)? {
                    return Err(Error::Unparseable {
                        path: PathBuf::new(),
                        detail: format!(
                            "the font {} has no Unicode map, which {} requires",
                            font.base_font,
                            level.label()
                        ),
                    });
                }
            }
        }
    }
    // 3. `a` levels need an existing structure tree.
    let cat_id = catalog_id(&doc)?;
    if level.conformance() == 'A' {
        let Some(catalog) = resolve_dict(&doc, cat_id) else {
            return Err(Error::Unparseable {
                path: PathBuf::new(),
                detail: "the document has no catalogue".to_string(),
            });
        };
        if catalog.get(b"StructTreeRoot").is_err() {
            return Err(Error::Unparseable {
                path: PathBuf::new(),
                detail: format!(
                    "the document is not tagged, which {} requires (structure cannot be invented after the fact)",
                    level.label()
                ),
            });
        }
    }
    // 4. Part 1 forbids transparency.
    if level.part() == 1 {
        for (_, object) in doc.objects.iter() {
            let Ok(dict) = object.as_dict() else {
                continue;
            };
            let transparent = |dict: &Dictionary| -> bool {
                for key in [b"CA".as_slice(), b"ca".as_slice()] {
                    if let Ok(Object::Real(v)) = dict.get(key) {
                        if *v < 1.0 {
                            return true;
                        }
                    }
                    if let Ok(Object::Integer(v)) = dict.get(key) {
                        if *v < 1 {
                            return true;
                        }
                    }
                }
                dict.get(b"SMask").is_ok()
            };
            if transparent(dict) {
                return Err(Error::Unparseable {
                    path: PathBuf::new(),
                    detail: format!(
                        "{} forbids transparency, but this document uses it",
                        level.label()
                    ),
                });
            }
        }
    }
    // 5. Strip what PDF/A forbids: JavaScript actions, XFA, and
    // (parts 1–2) embedded files.
    {
        let Some(catalog) = resolve_dict(&doc, cat_id).cloned() else {
            return Err(Error::Unparseable {
                path: PathBuf::new(),
                detail: "the document has no catalogue".to_string(),
            });
        };
        let mut catalog = catalog;
        catalog.remove(b"AA");
        if let Ok(Object::Dictionary(action)) = catalog.get(b"OpenAction") {
            if dict_name(action, b"S").as_deref() == Some("JavaScript") {
                catalog.remove(b"OpenAction");
            }
        }
        if level.part() != 3 {
            if let Ok(Object::Dictionary(names)) = catalog.get(b"Names").cloned() {
                let mut names = names;
                if names.remove(b"EmbeddedFiles").is_some() {
                    catalog.set("Names", Object::Dictionary(names));
                    notes.push("embedded files were removed (they are not allowed in this level)".to_string());
                }
            }
        }
        if let Ok(Object::Dictionary(acro)) = catalog.get(b"AcroForm").cloned() {
            let mut acro = acro;
            if acro.remove(b"XFA").is_some() {
                catalog.set("AcroForm", Object::Dictionary(acro));
            }
        }
        doc.objects.insert(cat_id, Object::Dictionary(catalog));
        for (_, page_id) in doc.get_pages() {
            if let Some(page) = resolve_dict(&doc, page_id).cloned() {
                let mut page = page;
                if page.remove(b"AA").is_some() {
                    doc.objects.insert(page_id, Object::Dictionary(page));
                }
            }
        }
    }
    // 6. sRGB OutputIntent.
    let mut icc_dict = Dictionary::new();
    icc_dict.set("N", Object::Integer(3));
    icc_dict.set("Alternate", Object::Name(b"DeviceRGB".to_vec()));
    let icc_stream = Stream::new(icc_dict, SRGB_ICC.to_vec());
    let icc_id = doc.add_object(Object::Stream(icc_stream));
    let mut intent = Dictionary::new();
    intent.set("Type", Object::Name(b"OutputIntent".to_vec()));
    intent.set("S", Object::Name(b"GTS_PDFA1".to_vec()));
    intent.set(
        "OutputConditionIdentifier",
        Object::String(b"sRGB IEC61966-2.1".to_vec(), StringFormat::Literal),
    );
    intent.set(
        "OutputCondition",
        Object::String(b"sRGB IEC61966-2.1".to_vec(), StringFormat::Literal),
    );
    intent.set(
        "Info",
        Object::String(b"sRGB IEC61966-2.1".to_vec(), StringFormat::Literal),
    );
    intent.set("DestOutputProfile", Object::Reference(icc_id));
    intent.set(
        "RegistryName",
        Object::String(b"http://www.color.org".to_vec(), StringFormat::Literal),
    );
    let intent_id = doc.add_object(Object::Dictionary(intent));
    // 7. XMP metadata stream (Part 1: mirrored from the Info
    // dictionary so the two stay equivalent, ISO 19005-1
    // cl. 6.7.3).
    let info = read_info_meta(&doc);
    let packet = xmp_packet(level, &info);
    let mut meta_dict = Dictionary::new();
    meta_dict.set("Type", Object::Name(b"Metadata".to_vec()));
    meta_dict.set("Subtype", Object::Name(b"XML".to_vec()));
    meta_dict.set("Length", Object::Integer(packet.len() as i64));
    let meta_stream = Stream::new(meta_dict, packet);
    let meta_id = doc.add_object(Object::Stream(meta_stream));
    // 8. Catalogue: OutputIntent + Metadata + language (+ Marked
    // for `a` levels, the input already being tagged).
    {
        let Some(catalog) = resolve_dict(&doc, cat_id).cloned() else {
            return Err(Error::Unparseable {
                path: PathBuf::new(),
                detail: "the document has no catalogue".to_string(),
            });
        };
        let mut catalog = catalog;
        catalog.set(
            "OutputIntents",
            Object::Array(vec![Object::Reference(intent_id)]),
        );
        catalog.set("Metadata", Object::Reference(meta_id));
        if catalog.get(b"Lang").is_err() {
            catalog.set(
                "Lang",
                Object::String(b"en-US".to_vec(), StringFormat::Literal),
            );
        }
        if level.conformance() == 'A' {
            let mut mark = Dictionary::new();
            mark.set("Marked", Object::Boolean(true));
            catalog.set("MarkInfo", Object::Dictionary(mark));
        }
        doc.objects.insert(cat_id, Object::Dictionary(catalog));
    }
    // 9. Save and verify the markers.
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).map_err(|e| Error::Unparseable {
        path: PathBuf::new(),
        detail: format!("could not write the PDF/A file: {e}"),
    })?;
    let check = Document::load_mem(&bytes).map_err(|e| Error::Unparseable {
        path: PathBuf::new(),
        detail: format!("the converted file could not be re-read: {e}"),
    })?;
    let check_catalog_id = catalog_id(&check)?;
    let Some(check_cat) = resolve_dict(&check, check_catalog_id) else {
        return Err(Error::Unparseable {
            path: PathBuf::new(),
            detail: "the converted file has no catalogue".to_string(),
        });
    };
    if check_cat.get(b"Metadata").is_err() || check_cat.get(b"OutputIntents").is_err() {
        return Err(Error::Unparseable {
            path: PathBuf::new(),
            detail: "the converted file is missing its PDF/A markers".to_string(),
        });
    }
    let check_fonts = collect_fonts(&check);
    let embedded = check_fonts.iter().filter(|f| f.embedded).count();
    if embedded != check_fonts.len() {
        return Err(Error::Unparseable {
            path: PathBuf::new(),
            detail: "not every font ended up embedded".to_string(),
        });
    }
    let xmp_ok = (|| {
        let Some(meta_ref) = check_cat.get(b"Metadata").ok() else {
            return false;
        };
        let Object::Reference(meta_id) = meta_ref else {
            return false;
        };
        let Ok(Object::Stream(stream)) = check.get_object(*meta_id) else {
            return false;
        };
        let Ok(content) = stream.decompressed_content() else {
            return false;
        };
        let text = String::from_utf8_lossy(&content);
        text.contains(&format!("<pdfaid:part>{}</pdfaid:part>", level.part()))
            && text.contains(&format!(
                "<pdfaid:conformance>{}</pdfaid:conformance>",
                level.conformance()
            ))
    })();
    if !xmp_ok {
        return Err(Error::Unparseable {
            path: PathBuf::new(),
            detail: "the converted file is missing its PDF/A identifier".to_string(),
        });
    }
    Ok((
        bytes,
        PdfAOutcome {
            level,
            fonts_total,
            fonts_embedded: embedded,
            page_count,
            note: if notes.is_empty() {
                None
            } else {
                Some(notes.join(" "))
            },
        },
    ))
}

/// Convert a PDF to PDF/A (T-CMP-08). Tries the requested level
/// first; with `allow_downgrade`, walks the ladder down until one
/// succeeds. The output is written only on success.
pub fn convert_to_pdfa(
    input: &Path,
    output: &Path,
    options: &PdfAOptions,
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> Result<PdfAOutcome, Error> {
    let bytes = std::fs::read(input).map_err(Error::Io)?;
    let levels = if options.allow_downgrade {
        options.level.downgrade_ladder()
    } else {
        vec![options.level]
    };
    let mut first_error: Option<Error> = None;
    for (index, level) in levels.iter().enumerate() {
        if cancel.load(Ordering::SeqCst) {
            return Err(Error::Cancelled);
        }
        progress(index, levels.len());
        match attempt_level(&bytes, *level) {
            Ok((out_bytes, mut outcome)) => {
                if *level != options.level {
                    let downgrade = format!(
                        "{} could not be met, so the file was produced as {} instead.",
                        options.level.label(),
                        level.label()
                    );
                    outcome.note = Some(match outcome.note {
                        Some(n) => format!("{downgrade} {n}"),
                        None => downgrade,
                    });
                }
                std::fs::write(output, &out_bytes).map_err(Error::Io)?;
                progress(levels.len(), levels.len());
                return Ok(outcome);
            }
            Err(e) => {
                if first_error.is_none() {
                    first_error = Some(e);
                }
            }
        }
    }
    Err(first_error.unwrap_or_else(|| Error::Unparseable {
        path: input.to_path_buf(),
        detail: "the PDF/A conversion failed".to_string(),
    }))
}

/// All fonts in a document that are not embedded (for the result
/// note / diagnostics). Returns `(base_font, subtype)` pairs.
pub fn unembedded_fonts(input: &Path) -> Result<Vec<(String, String)>, Error> {
    let doc = Document::load(input).map_err(|e| Error::Unparseable {
        path: input.to_path_buf(),
        detail: format!("could not parse the PDF: {e}"),
    })?;
    Ok(collect_fonts(&doc)
        .into_iter()
        .filter(|f| !f.embedded)
        .map(|f| (f.base_font, f.subtype))
        .collect())
}
