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

//! Compress a PDF (T-CMP-01..07, M9d).
//!
//! The shared implementation for Compress PDF (T-CMP-01) and its
//! target-size variants (T-CMP-02..07; T-CMP-07 targets 10 MB —
//! compress-optimize.md §15 U-1, resolved in M24 — see CHANGELOG
//! 2026-12-11). One quality run applies the chosen settings once;
//! one target run walks a ladder from mild to strong and stops at
//! the first setting that reaches the target.
//!
//! What the engine does, in order, per attempt (all in memory — the
//! output file is written once, at the end, so a failed or cancelled
//! run writes nothing):
//!
//! 1. Remove unused objects (`prune_objects`, when enabled).
//! 2. Deduplicate identical embedded images: pages that reference
//!    two image objects with identical decoded content are rewritten
//!    to reference one of them, and the orphan is pruned.
//! 3. Re-encode each remaining image as JPEG at the chosen quality,
//!    downsampled (Lanczos3) to the chosen maximum resolution —
//!    computed from the image's real displayed size on the page
//!    (parsed from the content stream's `cm` matrices), never from
//!    its pixel size alone. An image is only replaced when the new
//!    bytes are smaller than the old stream (compress-optimize.md
//!    §1 rule 3). Images the engine cannot decode (JPX, CCITT,
//!    indexed colour, 1/4/16 bpc, predictors, masks) are left
//!    untouched rather than risked.
//! 4. Re-pack streams (`Document::compress` — FlateDecode only where
//!    it saves space and the stream has no filter yet, so JPEG and
//!    already-compressed streams are never touched).
//! 5. Verify the output opens with the same page count before it is
//!    delivered.
//!
//! Quality numbers are an implementation detail (compress-optimize.md
//! §15 U-12): High = JPEG 85, Medium = JPEG 70, Low = JPEG 45.
//! The target ladder is: (80, 300 dpi) → (70, 150) → (55, 150) →
//! (40, 72) → (25, 72) — quality first, then resolution, then
//! stronger packing is already on at every step (rule 4's order).
//!
//! The output is never larger than the input (compress-optimize.md
//! §1 rule 8): when no setting shrinks the file, the input is
//! delivered as a copy and the outcome says no reduction was
//! possible. Text, annotations, bookmarks and form fields are
//! preserved — the engine never touches a content stream, only image
//! streams and resource references.

use std::collections::{HashMap, HashSet};
use std::io::Cursor;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use image::codecs::jpeg::JpegEncoder;
use image::DynamicImage;
use lopdf::content::Content;
use lopdf::{Dictionary, Document, Object, ObjectId, Stream};

use crate::document::load_validated_document;
use crate::error::Error;

/// Image quality level (T-CMP-01 options; default Medium).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CompressQuality {
    High,
    #[default]
    Medium,
    Low,
    /// A user-picked JPEG quality (10–100, M18 custom level).
    Custom(u8),
}

impl CompressQuality {
    /// JPEG quality for this level (implementation detail, U-12).
    fn jpeg_quality(self) -> u8 {
        match self {
            CompressQuality::High => 85,
            CompressQuality::Medium => 70,
            CompressQuality::Low => 45,
            CompressQuality::Custom(q) => q.clamp(10, 100),
        }
    }
}

/// Options for [`compress_pdf`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompressOptions {
    /// Image quality level. Default Medium.
    pub quality: CompressQuality,
    /// Maximum image resolution in dpi. Default 150. Images already
    /// below this resolution are left unchanged.
    pub max_dpi: u32,
    /// Remove unused objects. Default on.
    pub remove_unused_objects: bool,
    /// Keep document metadata (title, author, XMP). Default on.
    pub keep_metadata: bool,
    /// Keep embedded files. Default on.
    pub keep_attachments: bool,
}

impl Default for CompressOptions {
    fn default() -> Self {
        CompressOptions {
            quality: CompressQuality::Medium,
            max_dpi: 150,
            remove_unused_objects: true,
            keep_metadata: true,
            keep_attachments: true,
        }
    }
}

/// Target sizes (bytes) for the target-size variants (T-CMP-02..07).
/// T-CMP-07 (Compress for Email) targets 10 MB (10,485,760 bytes) —
/// U-1 resolved in M24 (see CHANGELOG 2026-12-11): 10 MB is the
/// largest size that fits every major mail provider (Gmail 25 MB and
/// Outlook 20 MB both count base64 overhead, so a 25 MB file would
/// already exceed Gmail; corporate Exchange is often 10 MB).
pub fn target_size_for_tool(tool_id: &str) -> Option<u64> {
    match tool_id {
        "T-CMP-02" => Some(100 * 1024),
        "T-CMP-03" => Some(200 * 1024),
        "T-CMP-04" => Some(500 * 1024),
        "T-CMP-05" => Some(1024 * 1024),
        "T-CMP-06" => Some(2 * 1024 * 1024),
        "T-CMP-07" => Some(10 * 1024 * 1024),
        _ => None,
    }
}

/// Outcome of a successful compression run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompressOutcome {
    /// Input file size in bytes.
    pub input_size: u64,
    /// Output file size in bytes.
    pub output_size: u64,
    /// Whether the target was reached — `None` for quality runs
    /// (T-CMP-01), `Some` for target runs (T-CMP-02..07).
    pub target_reached: Option<bool>,
    /// The target size, for target runs.
    pub target: Option<u64>,
    /// Plain-language note for the result panel, when the run has
    /// something to say ("no reduction was possible", "target not
    /// reached — target X, output Y", "target already met").
    pub note: Option<String>,
}

/// One ladder step for a target run: JPEG quality + max resolution.
#[derive(Debug, Clone, Copy)]
struct LadderStep {
    jpeg_quality: u8,
    max_dpi: u32,
}

/// Mild → strong (compress-optimize.md §1 rule 4).
const LADDER: [LadderStep; 5] = [
    LadderStep {
        jpeg_quality: 80,
        max_dpi: 300,
    },
    LadderStep {
        jpeg_quality: 70,
        max_dpi: 150,
    },
    LadderStep {
        jpeg_quality: 55,
        max_dpi: 150,
    },
    LadderStep {
        jpeg_quality: 40,
        max_dpi: 72,
    },
    LadderStep {
        jpeg_quality: 25,
        max_dpi: 72,
    },
];

/// Compress one PDF at a quality level (T-CMP-01).
///
/// Applies the chosen settings once, writes one output PDF with the
/// same pages, order and dimensions, and reports the sizes. The
/// output is never larger than the input: when nothing shrinks the
/// file, the input is delivered as a copy with a note.
pub fn compress_pdf(
    input: &Path,
    options: &CompressOptions,
    output: &Path,
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> std::result::Result<CompressOutcome, Error> {
    let info = crate::document::open_and_validate(input)?;
    let input_size = std::fs::metadata(input).map_err(Error::Io)?.len();
    let bytes = compress_attempt(
        input,
        options.jpeg_quality(),
        options.max_dpi,
        options,
        info.page_count,
        progress,
        cancel,
        0,
        1,
    )?;
    finish(input, bytes, input_size, None, None, output)
}

/// Compress one PDF to a target size (T-CMP-02..07).
///
/// Walks the ladder mild → strong and stops at the first setting
/// that reaches the target. If the input is already at or below the
/// target, a copy is delivered and the target is reported met. If
/// no setting reaches the target, the smallest output is delivered
/// with a note stating the target and the actual size — never a
/// failure without output when a smaller output was achievable.
pub fn compress_pdf_to_target(
    input: &Path,
    target: u64,
    output: &Path,
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> std::result::Result<CompressOutcome, Error> {
    let info = crate::document::open_and_validate(input)?;
    let input_size = std::fs::metadata(input).map_err(Error::Io)?.len();
    if input_size <= target {
        let bytes = std::fs::read(input).map_err(Error::Io)?;
        return finish(
            input,
            bytes,
            input_size,
            Some(target),
            Some(true),
            output,
        )
        .map(|mut outcome| {
            outcome.note = Some(format!(
                "already at or below the target ({} bytes).",
                target
            ));
            outcome
        });
    }
    let options = CompressOptions::default();
    let mut best: Option<Vec<u8>> = None;
    for (index, step) in LADDER.iter().enumerate() {
        if cancel.load(Ordering::SeqCst) {
            return Err(Error::Cancelled);
        }
        let bytes = compress_attempt(
            input,
            step.jpeg_quality,
            step.max_dpi,
            &options,
            info.page_count,
            progress,
            cancel,
            index,
            LADDER.len(),
        )?;
        let reached = (bytes.len() as u64) <= target;
        if best.as_ref().map(|b| b.len()).unwrap_or(usize::MAX) > bytes.len() {
            best = Some(bytes);
        }
        if reached {
            let bytes = best.take().expect("just set");
            return finish(input, bytes, input_size, Some(target), Some(true), output).map(
                |mut outcome| {
                    outcome.note = Some(format!("target of {target} bytes reached."));
                    outcome
                },
            );
        }
    }
    let bytes = best.expect("ladder is non-empty");
    finish(input, bytes, input_size, Some(target), Some(false), output).map(
        |mut outcome| {
            outcome.note = Some(format!(
                "target of {} bytes was not reached — smallest output is {} bytes.",
                target, outcome.output_size
            ));
            outcome
        },
    )
}

/// Deliver `bytes` as the output file, applying the never-larger
/// rule (§1 rule 8): when the compressed bytes are not smaller than
/// the input, the input itself is delivered as a copy.
fn finish(
    input: &Path,
    bytes: Vec<u8>,
    input_size: u64,
    target: Option<u64>,
    target_reached: Option<bool>,
    output: &Path,
) -> std::result::Result<CompressOutcome, Error> {
    let (final_bytes, note) = if (bytes.len() as u64) < input_size {
        (bytes, None)
    } else {
        (
            std::fs::read(input).map_err(Error::Io)?,
            Some("no reduction was possible — the output is a copy of the input.".to_string()),
        )
    };
    let output_size = final_bytes.len() as u64;
    std::fs::write(output, &final_bytes).map_err(Error::Io)?;
    Ok(CompressOutcome {
        input_size,
        output_size,
        target_reached,
        target,
        note,
    })
}

impl CompressOptions {
    fn jpeg_quality(&self) -> u8 {
        self.quality.jpeg_quality()
    }
}

/// One compression attempt from a fresh load of the input.
///
/// `attempt` / `attempts` scale the progress callback across the
/// target ladder (a single quality run is attempt 0 of 1).
fn compress_attempt(
    input: &Path,
    jpeg_quality: u8,
    max_dpi: u32,
    options: &CompressOptions,
    page_count: usize,
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
    attempt: usize,
    attempts: usize,
) -> std::result::Result<Vec<u8>, Error> {
    let mut doc = load_validated_document(input)?;
    if options.remove_unused_objects {
        doc.prune_objects();
    }
    let pages: Vec<(u32, ObjectId)> = doc.get_pages().into_iter().collect();
    // Largest displayed size (points) per image object, from the
    // content streams — the downsample decision needs it.
    let mut displayed: HashMap<ObjectId, (f32, f32)> = HashMap::new();
    for (number, page_id) in &pages {
        if cancel.load(Ordering::SeqCst) {
            return Err(Error::Cancelled);
        }
        let placements = image_placements(&doc, *page_id);
        for (id, w_pt, h_pt) in placements {
            let entry = displayed.entry(id).or_insert((0.0, 0.0));
            entry.0 = entry.0.max(w_pt);
            entry.1 = entry.1.max(h_pt);
        }
        progress(attempt * page_count + (*number as usize - 1), attempts * page_count);
    }
    if cancel.load(Ordering::SeqCst) {
        return Err(Error::Cancelled);
    }
    // Deduplicate identical images (by decoded pixels), then
    // re-encode the survivors.
    let mut images = collect_images(&doc, &pages);
    dedupe_images(&mut doc, &mut images);
    for image in &images {
        if cancel.load(Ordering::SeqCst) {
            return Err(Error::Cancelled);
        }
        reencode_image(&mut doc, image, jpeg_quality, max_dpi, &displayed);
    }
    if !options.keep_metadata {
        drop_metadata(&mut doc);
    }
    if !options.keep_attachments {
        drop_attachments(&mut doc);
    }
    if options.remove_unused_objects {
        doc.prune_objects();
    }
    doc.compress();
    let mut out = Cursor::new(Vec::new());
    doc.save_to(&mut out).map_err(Error::Io)?;
    let bytes = out.into_inner();
    // Verify the output opens with the same page count before it is
    // delivered (T-CMP-02..07 rule 4).
    let check = Document::load_mem(&bytes).map_err(|e| Error::Unparseable {
        path: input.to_path_buf(),
        detail: format!("compressed output failed to reload: {e}"),
    })?;
    if check.get_pages().len() != page_count {
        return Err(Error::Unparseable {
            path: input.to_path_buf(),
            detail: format!(
                "compressed output has {} pages, input has {page_count}",
                check.get_pages().len()
            ),
        });
    }
    progress((attempt + 1) * page_count, attempts * page_count);
    Ok(bytes)
}

/// One embedded image found in the document.
#[derive(Debug, Clone)]
struct FoundImage {
    id: ObjectId,
    width: i64,
    height: i64,
    /// Decoded pixels (RGB8 or L8), when the image could be decoded.
    pixels: Option<DecodedPixels>,
    /// Raw stream length, for the "only when it reduces size" rule.
    raw_len: usize,
}

/// Decoded image pixels plus their colour model.
#[derive(Debug, Clone)]
struct DecodedPixels {
    rgb: bool,
    data: Vec<u8>,
}

/// All image XObjects in the document, in page order.
fn collect_images(doc: &Document, pages: &[(u32, ObjectId)]) -> Vec<FoundImage> {
    let mut images = Vec::new();
    let mut seen: HashSet<ObjectId> = HashSet::new();
    for (_, page_id) in pages {
        let Ok(list) = doc.get_page_images(*page_id) else {
            continue;
        };
        for image in list {
            if !seen.insert(image.id) {
                continue;
            }
            let pixels = decode_image(doc, &image);
            let raw_len = doc
                .get_object(image.id)
                .ok()
                .and_then(|o| o.as_stream().ok())
                .map(|s| s.content.len())
                .unwrap_or(0);
            images.push(FoundImage {
                id: image.id,
                width: image.width,
                height: image.height,
                pixels,
                raw_len,
            });
        }
    }
    images
}

/// Decode an image XObject to raw pixels, when the engine can do so
/// safely. Returns `None` for anything it must leave untouched:
/// masked images, non-8-bit data, indexed/JPX/CCITT data, and
/// Flate streams with a predictor other than none.
fn decode_image(doc: &Document, image: &lopdf::xobject::PdfImage) -> Option<DecodedPixels> {
    let dict = image.origin_dict;
    if dict.get(b"SMask").is_ok() || dict.get(b"ImageMask").is_ok() {
        return None;
    }
    if image.bits_per_component != Some(8) || image.width <= 0 || image.height <= 0 {
        return None;
    }
    let filters = image.filters.clone().unwrap_or_default();
    let rgb = match image.color_space.as_deref() {
        Some("DeviceRGB") => true,
        Some("DeviceGray") => false,
        _ => return None,
    };
    if filters.len() == 1 && filters[0] == "DCTDecode" {
        let decoded = image::load_from_memory(image.content).ok()?;
        let (is_rgb, data) = match decoded {
            DynamicImage::ImageRgb8(img) => (true, img.into_raw()),
            DynamicImage::ImageLuma8(img) => (false, img.into_raw()),
            other => (true, other.to_rgb8().into_raw()),
        };
        return Some(DecodedPixels {
            rgb: is_rgb,
            data,
        });
    }
    if filters.len() == 1 && filters[0] == "FlateDecode" {
        // Predictor other than none (1) is not decoded here.
        if let Ok(parms) = dict.get(b"DecodeParms") {
            let predictor = match parms {
                Object::Dictionary(d) => d
                    .get(b"Predictor")
                    .and_then(|p| p.as_i64())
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
                return None;
            }
        }
        let stream = doc.get_object(image.id).ok()?.as_stream().ok()?;
        let raw = stream.decompressed_content().ok()?;
        let channels = if rgb { 3 } else { 1 };
        if raw.len() != (image.width * image.height * channels) as usize {
            return None;
        }
        return Some(DecodedPixels { rgb, data: raw });
    }
    None
}

/// Rewrite resource references so duplicate images share one object.
///
/// Images with identical decoded pixels (same size and colour model)
/// are grouped by a hash of their pixels; every group keeps its
/// first object and the rest are re-pointed to it in every page's
/// XObject dictionary. The orphaned objects are removed by the
/// caller's `prune_objects`. (A 64-bit hash is used, not the pixels
/// themselves, so a large photo PDF does not double its memory.)
fn dedupe_images(doc: &mut Document, images: &mut Vec<FoundImage>) {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut canonical: HashMap<u64, ObjectId> = HashMap::new();
    let mut remap: HashMap<ObjectId, ObjectId> = HashMap::new();
    for image in images.iter() {
        let Some(pixels) = &image.pixels else {
            continue;
        };
        let mut hasher = DefaultHasher::new();
        image.width.hash(&mut hasher);
        image.height.hash(&mut hasher);
        pixels.rgb.hash(&mut hasher);
        pixels.data.hash(&mut hasher);
        let key = hasher.finish();
        match canonical.get(&key) {
            Some(first) => {
                remap.insert(image.id, *first);
            }
            None => {
                canonical.insert(key, image.id);
            }
        }
    }
    if remap.is_empty() {
        return;
    }
    let pages: Vec<ObjectId> = doc.get_pages().values().copied().collect();
    for page_id in pages {
        if let Some(loc) = find_xobject_loc(doc, page_id) {
            rewrite_xobject_refs(doc, &loc, &remap);
        }
    }
    images.retain(|image| !remap.contains_key(&image.id));
}

/// Where a page's XObject dictionary lives, for rewriting entries.
enum XObjectLoc {
    /// The XObject dictionary is its own object.
    Object(ObjectId),
    /// Inline in the Resources dictionary, which is its own object.
    InResources(ObjectId),
    /// Inline in the Resources dictionary, inline in the page dictionary.
    InPageResources(ObjectId),
}

/// Locate a page's XObject dictionary (following references and the
/// page-tree inheritance for Resources).
fn find_xobject_loc(doc: &Document, page_id: ObjectId) -> Option<XObjectLoc> {
    let mut current = page_id;
    let mut seen = HashSet::new();
    loop {
        if !seen.insert(current) {
            return None;
        }
        let node = doc.get_dictionary(current).ok()?;
        if let Ok(resources) = node.get(b"Resources") {
            let (res_holder, res_dict) = match resources {
                Object::Reference(id) => {
                    let dict = doc.get_dictionary(*id).ok()?;
                    (Some(*id), dict)
                }
                Object::Dictionary(dict) => (None, dict),
                _ => return None,
            };
            if let Ok(xobject) = res_dict.get(b"XObject") {
                return match xobject {
                    Object::Reference(id) => Some(XObjectLoc::Object(*id)),
                    Object::Dictionary(_) => match res_holder {
                        Some(id) => Some(XObjectLoc::InResources(id)),
                        None => Some(XObjectLoc::InPageResources(page_id)),
                    },
                    _ => None,
                };
            }
            return None;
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

/// Rewrite duplicate XObject references to their canonical object.
fn rewrite_xobject_refs(
    doc: &mut Document,
    loc: &XObjectLoc,
    remap: &HashMap<ObjectId, ObjectId>,
) {
    let set_in = |dict: &mut Dictionary| {
        let names: Vec<Vec<u8>> = dict
            .iter()
            .filter_map(|(name, value)| match value.as_reference() {
                Ok(id) if remap.contains_key(&id) => Some(name.clone()),
                _ => None,
            })
            .collect();
        for name in names {
            let old = dict.get(&name).and_then(|v| v.as_reference());
            if let Ok(old_id) = old {
                dict.set(name, Object::Reference(remap[&old_id]));
            }
        }
    };
    match loc {
        XObjectLoc::Object(id) => {
            if let Ok(dict) = doc.get_dictionary_mut(*id) {
                set_in(dict);
            }
        }
        XObjectLoc::InResources(id) => {
            if let Ok(dict) = doc.get_dictionary_mut(*id) {
                if let Ok(xobject) = dict.get_mut(b"XObject") {
                    if let Ok(inner) = xobject.as_dict_mut() {
                        set_in(inner);
                    }
                }
            }
        }
        XObjectLoc::InPageResources(page_id) => {
            if let Ok(dict) = doc.get_dictionary_mut(*page_id) {
                if let Ok(resources) = dict.get_mut(b"Resources") {
                    if let Ok(res_dict) = resources.as_dict_mut() {
                        if let Ok(xobject) = res_dict.get_mut(b"XObject") {
                            if let Ok(inner) = xobject.as_dict_mut() {
                                set_in(inner);
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Re-encode one image as JPEG at the given quality, downsampled to
/// the maximum resolution — only when the new bytes are smaller than
/// the old stream (compress-optimize.md §1 rule 3).
fn reencode_image(
    doc: &mut Document,
    image: &FoundImage,
    jpeg_quality: u8,
    max_dpi: u32,
    displayed: &HashMap<ObjectId, (f32, f32)>,
) {
    let Some(pixels) = &image.pixels else {
        return;
    };
    if image.width <= 0 || image.height <= 0 {
        return;
    }
    // Target pixel size from the largest displayed size: never
    // upscale, never downsample below the chosen resolution.
    let (mut new_w, mut new_h) = (image.width as u32, image.height as u32);
    if let Some((w_pt, h_pt)) = displayed.get(&image.id) {
        let target_w = (*w_pt / 72.0 * max_dpi as f32).max(1.0) as u32;
        let target_h = (*h_pt / 72.0 * max_dpi as f32).max(1.0) as u32;
        if target_w < new_w || target_h < new_h {
            let scale = (target_w as f32 / new_w as f32).min(target_h as f32 / new_h as f32);
            new_w = ((new_w as f32 * scale).round() as u32).max(1);
            new_h = ((new_h as f32 * scale).round() as u32).max(1);
        }
    }
    let dynamic: DynamicImage = if pixels.rgb {
        let Some(buf) = image::ImageBuffer::from_raw(
            image.width as u32,
            image.height as u32,
            pixels.data.clone(),
        ) else {
            return;
        };
        DynamicImage::ImageRgb8(buf)
    } else {
        let Some(buf) = image::ImageBuffer::from_raw(
            image.width as u32,
            image.height as u32,
            pixels.data.clone(),
        ) else {
            return;
        };
        DynamicImage::ImageLuma8(buf)
    };
    let resized = if new_w != image.width as u32 || new_h != image.height as u32 {
        dynamic.resize_exact(new_w, new_h, image::imageops::FilterType::Lanczos3)
    } else {
        dynamic
    };
    // Gray stays gray (a gray JPEG is far smaller than an RGB one);
    // colour stays colour.
    let mut jpeg = Cursor::new(Vec::new());
    {
        let mut encoder = JpegEncoder::new_with_quality(&mut jpeg, jpeg_quality);
        let result = if pixels.rgb {
            let rgb = resized.to_rgb8();
            encoder.encode(
                &rgb,
                resized.width(),
                resized.height(),
                image::ExtendedColorType::Rgb8,
            )
        } else {
            let gray = resized.to_luma8();
            encoder.encode(
                &gray,
                resized.width(),
                resized.height(),
                image::ExtendedColorType::L8,
            )
        };
        if result.is_err() {
            return;
        }
    }
    let jpeg_bytes = jpeg.into_inner();
    if jpeg_bytes.len() >= image.raw_len {
        return;
    }
    let mut dict = Dictionary::new();
    dict.set(b"Type", Object::Name(b"XObject".to_vec()));
    dict.set(b"Subtype", Object::Name(b"Image".to_vec()));
    dict.set(b"Width", Object::Integer(resized.width() as i64));
    dict.set(b"Height", Object::Integer(resized.height() as i64));
    dict.set(
        b"ColorSpace",
        Object::Name(if pixels.rgb {
            b"DeviceRGB".to_vec()
        } else {
            b"DeviceGray".to_vec()
        }),
    );
    dict.set(b"BitsPerComponent", Object::Integer(8));
    dict.set(b"Filter", Object::Name(b"DCTDecode".to_vec()));
    let stream = Stream::new(dict, jpeg_bytes);
    doc.objects.insert(image.id, Object::Stream(stream));
}

/// Drop document metadata: the trailer Info dictionary and the
/// catalog's XMP Metadata stream.
fn drop_metadata(doc: &mut Document) {
    doc.trailer.remove(b"Info");
    if let Ok(catalog) = doc.catalog_mut() {
        catalog.remove(b"Metadata");
    }
}

/// Drop embedded files (the catalog's /Names /EmbeddedFiles tree).
fn drop_attachments(doc: &mut Document) {
    let Ok(catalog) = doc.catalog_mut() else {
        return;
    };
    if let Ok(names) = catalog.get_mut(b"Names") {
        if let Ok(names_dict) = names.as_dict_mut() {
            names_dict.remove(b"EmbeddedFiles");
        }
    }
}

/// Image placements on one page: (image object id, displayed width
/// pt, displayed height pt), from the content stream's `cm` matrices.
///
/// Tracks the graphics-state stack (`q`/`Q`) and the current
/// transformation matrix; a `Do` records the named XObject at the
/// current matrix. Form XObjects are not descended into — only
/// images drawn directly on the page count.
fn image_placements(doc: &Document, page_id: ObjectId) -> Vec<(ObjectId, f32, f32)> {
    let mut out = Vec::new();
    let Some(name_to_id) = page_xobjects(doc, page_id) else {
        return out;
    };
    let bytes = doc.get_page_content(page_id);
    if bytes.is_empty() {
        return out;
    }
    let Ok(content) = Content::decode(&bytes) else {
        return out;
    };
    // CTM as [a b c d e f]; identity at the start.
    let mut ctm = [1.0f32, 0.0, 0.0, 1.0, 0.0, 0.0];
    let mut stack: Vec<[f32; 6]> = Vec::new();
    for op in &content.operations {
        match op.operator.as_str() {
            "q" => stack.push(ctm),
            "Q" => {
                if let Some(prev) = stack.pop() {
                    ctm = prev;
                }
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
                    // PDF concatenates the new matrix onto the CTM:
                    // CTM' = M x CTM (the new matrix applies first).
                    ctm = multiply_ctm([m[0], m[1], m[2], m[3], m[4], m[5]], ctm);
                }
            }
            "Do" => {
                if let Some(Object::Name(name)) = op.operands.first() {
                    if let Some(id) = name_to_id.get(name.as_slice()) {
                        let w = (ctm[0] * ctm[0] + ctm[1] * ctm[1]).sqrt().abs();
                        let h = (ctm[2] * ctm[2] + ctm[3] * ctm[3]).sqrt().abs();
                        out.push((*id, w, h));
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// Multiply two CTMs in row-vector convention: `multiply_ctm(a, b)`
/// is A x B — a point is transformed by A first, then by B.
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

/// Name → object id for a page's XObject dictionary (inherited
/// Resources included).
fn page_xobjects(doc: &Document, page_id: ObjectId) -> Option<HashMap<Vec<u8>, ObjectId>> {
    let mut current = page_id;
    let mut seen = HashSet::new();
    loop {
        if !seen.insert(current) {
            return None;
        }
        let node = doc.get_dictionary(current).ok()?;
        if let Ok(resources) = node.get(b"Resources") {
            let res_dict = match doc.dereference(resources) {
                Ok((_, Object::Dictionary(d))) => Some(d.clone()),
                _ => None,
            }?;
            let xobject = match res_dict.get(b"XObject") {
                Ok(x) => match doc.dereference(x) {
                    Ok((_, Object::Dictionary(d))) => d.clone(),
                    _ => return None,
                },
                Err(_) => return None,
            };
            let mut map = HashMap::new();
            for (name, value) in xobject.iter() {
                if let Ok(id) = value.as_reference() {
                    map.insert(name.clone(), id);
                }
            }
            return Some(map);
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
