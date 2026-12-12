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

//! PDF → PDF/A tests (M20, T-CMP-08).
//!
//! The fixture (`spike-b-base-2page.pdf`) uses an unembedded
//! Helvetica with no ToUnicode map and no structure tree — exactly
//! the hard case: the converter must embed a metric-compatible
//! Liberation face, generate the Unicode map, and still refuse
//! the `a` levels. Text checks need PDFium (`PDFIUM_LIB` set to
//! an absolute path); the marker checks use lopdf only.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{SystemTime, UNIX_EPOCH};

use lopdf::{Document, Object};
use pdf_core::{
    PdfALevel, PdfAOptions, convert_to_pdfa, unembedded_fonts, winansi_to_unicode,
};

fn fixture(name: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name);
    assert!(path.exists(), "fixture missing: {}", path.display());
    path
}

fn unique_temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "pdf-all-in-one-247-pdfa-{}-{}-{}",
        tag,
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn pdfium_available() -> bool {
    std::env::var("PDFIUM_LIB")
        .map(|v| Path::new(&v).is_absolute() && Path::new(&v).exists())
        .unwrap_or(false)
}

fn convert(level: PdfALevel, allow_downgrade: bool, tag: &str) -> (PathBuf, pdf_core::PdfAOutcome) {
    let dir = unique_temp_dir(tag);
    let out = dir.join("out.pdf");
    let outcome = convert_to_pdfa(
        &fixture("spike-b-base-2page.pdf"),
        &out,
        &PdfAOptions {
            level,
            allow_downgrade,
        },
        &mut |_, _| {},
        &AtomicBool::new(false),
    )
    .unwrap_or_else(|e| panic!("PDF/A {} must succeed: {e}", level.label()));
    (out, outcome)
}

/// The raw markers a PDF/A file must carry: the `pdfaid` XMP
/// record with the right part/conformance, an OutputIntent, and
/// XMP metadata on the catalogue.
fn assert_markers(bytes: &[u8], level: PdfALevel) {
    let text = String::from_utf8_lossy(bytes);
    assert!(
        text.contains(&format!("<pdfaid:part>{}</pdfaid:part>", level.part())),
        "missing pdfaid:part {}",
        level.part()
    );
    assert!(
        text.contains(&format!(
            "<pdfaid:conformance>{}</pdfaid:conformance>",
            level.conformance()
        )),
        "missing pdfaid:conformance {}",
        level.conformance()
    );
    assert!(text.contains("/OutputIntent"), "missing OutputIntent");
    assert!(text.contains("/GTS_PDFA1"), "missing GTS_PDFA1");
    assert!(text.contains("sRGB IEC61966-2.1"), "missing sRGB condition");
}

/// Every font in the file must be embedded (checked with lopdf,
/// the same inventory the converter uses).
fn assert_all_fonts_embedded(path: &Path) {
    let missing = unembedded_fonts(path).expect("read fonts of output");
    assert!(
        missing.is_empty(),
        "fonts still unembedded after conversion: {missing:?}"
    );
}

#[test]
fn level_labels_and_ladder() {
    assert_eq!(PdfALevel::all().len(), 8);
    for level in PdfALevel::all() {
        assert_eq!(PdfALevel::from_label(level.label()), Some(level));
    }
    assert_eq!(PdfALevel::from_label("PDF/A-9z"), None);
    assert_eq!(PdfALevel::A2b.part(), 2);
    assert_eq!(PdfALevel::A2b.conformance(), 'B');
    assert_eq!(PdfALevel::A3a.conformance(), 'A');
    // ISO 19005-1/2/3 require the conformance letter UPPERCASE
    // in the XMP pdfaid:conformance value (veraPDF failed all 8
    // levels on the lowercase letters, 11/12/2026).
    for level in PdfALevel::all() {
        assert!(
            level.conformance().is_ascii_uppercase(),
            "{} must report an uppercase conformance letter",
            level.label()
        );
    }
    assert_eq!(
        PdfALevel::A2b.downgrade_ladder(),
        vec![PdfALevel::A2b, PdfALevel::A1a, PdfALevel::A1b]
    );
    assert_eq!(PdfALevel::A3a.downgrade_ladder().len(), 8);
    assert_eq!(PdfALevel::A1b.downgrade_ladder(), vec![PdfALevel::A1b]);
}

#[test]
fn winansi_table_spot_checks() {
    assert_eq!(winansi_to_unicode(0x41), Some(0x41)); // 'A'
    assert_eq!(winansi_to_unicode(0x20), Some(0x20)); // space
    assert_eq!(winansi_to_unicode(0x80), Some(0x20AC)); // Euro
    assert_eq!(winansi_to_unicode(0x91), Some(0x2018)); // left quote
    assert_eq!(winansi_to_unicode(0xFF), Some(0xFF)); // ÿ
    assert_eq!(winansi_to_unicode(0x81), None); // undefined slot
    assert_eq!(winansi_to_unicode(0x9D), None); // undefined slot
}

#[test]
fn pdfa_2b_embeds_fonts_and_marks_file() {
    let (out, outcome) = convert(PdfALevel::A2b, false, "2b");
    assert_eq!(outcome.level, PdfALevel::A2b);
    assert_eq!(outcome.page_count, 2);
    assert!(outcome.fonts_total >= 1, "fixture must have a font");
    assert_eq!(outcome.fonts_embedded, outcome.fonts_total);
    let bytes = std::fs::read(&out).unwrap();
    assert_markers(&bytes, PdfALevel::A2b);
    assert_all_fonts_embedded(&out);
    // The embedded program is a real Liberation font.
    assert!(
        bytes.windows(14).any(|w| w == b"LiberationSans"),
        "embedded font must be named LiberationSans"
    );
}

#[test]
fn pdfa_1b_and_3b_carry_their_part() {
    for level in [PdfALevel::A1b, PdfALevel::A3b] {
        let (out, outcome) = convert(level, false, &format!("part{}", level.part()));
        assert_eq!(outcome.level, level);
        let bytes = std::fs::read(&out).unwrap();
        assert_markers(&bytes, level);
        assert_all_fonts_embedded(&out);
    }
}

#[test]
fn pdfa_1b_syncs_info_into_xmp() {
    // ISO 19005-1 cl. 6.7.3: the Info dictionary and the XMP
    // packet must be equivalent. The fixture's Info is:
    // Title "Spike B Second Document", Author "Spike B Author",
    // Creator "spike-b-gen", Producer "spike-b-gen 1.0",
    // CreationDate/ModDate D:20260101000000Z. veraPDF failed the
    // 1b output on all six before this sync (11/12/2026).
    let (out, outcome) = convert(PdfALevel::A1b, false, "1b-xmp-sync");
    assert_eq!(outcome.level, PdfALevel::A1b);
    let doc = Document::load(&out).expect("reload output");
    let cat_id = match doc.trailer.get(b"Root").expect("Root") {
        Object::Reference(id) => *id,
        _ => panic!("Root must be a reference"),
    };
    let cat = doc.get_dictionary(cat_id).expect("catalog");
    let meta_id = match cat.get(b"Metadata").expect("Metadata") {
        Object::Reference(id) => *id,
        _ => panic!("Metadata must be a reference"),
    };
    let stream = doc
        .get_object(meta_id)
        .expect("metadata object")
        .as_stream()
        .expect("metadata stream");
    let content = stream.decompressed_content().expect("decompress XMP");
    let xmp = String::from_utf8_lossy(&content);
    assert!(
        xmp.contains("<pdfaid:conformance>B</pdfaid:conformance>"),
        "conformance must be uppercase B: {xmp}"
    );
    assert!(
        xmp.contains("<dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">Spike B Second Document</rdf:li></rdf:Alt></dc:title>"),
        "XMP title must mirror Info Title: {xmp}"
    );
    assert!(
        xmp.contains("<dc:creator><rdf:Seq><rdf:li>Spike B Author</rdf:li></rdf:Seq></dc:creator>"),
        "XMP creator must mirror Info Author (exactly one entry): {xmp}"
    );
    assert!(
        xmp.contains("<xmp:CreatorTool>spike-b-gen</xmp:CreatorTool>"),
        "XMP CreatorTool must mirror Info Creator: {xmp}"
    );
    assert!(
        xmp.contains("<pdf:Producer>spike-b-gen 1.0</pdf:Producer>"),
        "XMP Producer must mirror Info Producer: {xmp}"
    );
    assert!(
        xmp.contains("<xmp:CreateDate>2026-01-01T00:00:00Z</xmp:CreateDate>"),
        "XMP CreateDate must mirror Info CreationDate: {xmp}"
    );
    assert!(
        xmp.contains("<xmp:ModifyDate>2026-01-01T00:00:00Z</xmp:ModifyDate>"),
        "XMP ModifyDate must mirror Info ModDate: {xmp}"
    );
}

#[test]
fn pdfa_2u_adds_unicode_maps() {
    let (out, outcome) = convert(PdfALevel::A2u, false, "2u");
    assert_eq!(outcome.level, PdfALevel::A2u);
    let bytes = std::fs::read(&out).unwrap();
    assert_markers(&bytes, PdfALevel::A2u);
    // Every font now has a ToUnicode map.
    let doc = Document::load(&out).expect("reload output");
    let mut fonts = 0;
    let mut with_map = 0;
    for (_, object) in doc.objects.iter() {
        let Ok(dict) = object.as_dict() else {
            continue;
        };
        let is_font = matches!(
            dict.get(b"Subtype"),
            Ok(Object::Name(n)) if n == b"TrueType" || n == b"Type1"
        ) && dict.get(b"BaseFont").is_ok();
        if is_font {
            fonts += 1;
            if dict.get(b"ToUnicode").is_ok() {
                with_map += 1;
            }
        }
    }
    assert!(fonts >= 1, "output must have a font");
    assert_eq!(with_map, fonts, "every font needs a ToUnicode map for 2u");
}

#[test]
fn pdfa_text_survives_conversion() {
    if !pdfium_available() {
        println!("SKIPPED: PDFIUM_LIB not set");
        return;
    }
    let (out, _) = convert(PdfALevel::A2b, false, "text");
    let dir = unique_temp_dir("text-check");
    let txt = dir.join("out.txt");
    pdf_core::pdf_to_text(
        &out,
        &pdf_core::PageSelection::All,
        &txt,
        &mut |_, _| {},
        &AtomicBool::new(false),
    )
    .expect("extract text from PDF/A output");
    let text = std::fs::read_to_string(&txt).unwrap();
    assert!(
        text.contains("Spike B page four delta"),
        "page 1 text missing: {text}"
    );
    assert!(
        text.contains("Spike B page five echo"),
        "page 2 text missing: {text}"
    );
}

#[test]
fn pdfa_2a_without_tagging_fails_then_downgrades() {
    let dir = unique_temp_dir("2a-fail");
    let out = dir.join("out.pdf");
    let err = convert_to_pdfa(
        &fixture("spike-b-base-2page.pdf"),
        &out,
        &PdfAOptions {
            level: PdfALevel::A2a,
            allow_downgrade: false,
        },
        &mut |_, _| {},
        &AtomicBool::new(false),
    )
    .expect_err("untagged input must not claim PDF/A-2a");
    assert!(
        err.to_string().contains("tagged"),
        "the error must say the document is not tagged: {err}"
    );
    assert!(!out.exists(), "a failed run must not leave output");
    // With the downgrade toggle the same file converts, one level
    // lower — and the outcome says so.
    let (out2, outcome) = convert(PdfALevel::A2a, true, "2a-down");
    assert_ne!(outcome.level, PdfALevel::A2a);
    assert!(
        outcome.note.as_deref().unwrap_or("").contains("PDF/A-2a"),
        "the note must name the requested level: {:?}",
        outcome.note
    );
    assert_markers(&std::fs::read(&out2).unwrap(), outcome.level);
}

#[test]
fn pdfa_transparency_blocks_1b_but_not_2b() {
    // Give the fixture a transparent graphics state: add an
    // ExtGState with /ca 0.5 to page 1 and use it in the content.
    let dir = unique_temp_dir("transparency");
    let src = dir.join("transparent.pdf");
    {
        let mut doc =
            Document::load(fixture("spike-b-base-2page.pdf")).expect("load fixture");
        let pages = doc.get_pages();
        let page_id = *pages.get(&1).expect("page 1");
        let mut gs = lopdf::Dictionary::new();
        gs.set("Type", Object::Name(b"ExtGState".to_vec()));
        gs.set("ca", Object::Real(0.5));
        gs.set("CA", Object::Real(0.5));
        let gs_id = doc.add_object(Object::Dictionary(gs));
        let page = doc
            .get_object_mut(page_id)
            .expect("page object")
            .as_dict_mut()
            .expect("page dict");
        let mut resources = match page.get(b"Resources") {
            Ok(o) => o.as_dict().ok().cloned().unwrap_or_default(),
            Err(_) => lopdf::Dictionary::new(),
        };
        let mut states = lopdf::Dictionary::new();
        states.set("GS0", Object::Reference(gs_id));
        resources.set("ExtGState", Object::Dictionary(states));
        page.set("Resources", Object::Dictionary(resources));
        let mut file = std::fs::File::create(&src).expect("create transparent fixture");
        doc.save_to(&mut file).expect("save transparent fixture");
    }
    let out1 = dir.join("out1.pdf");
    let err = convert_to_pdfa(
        &src,
        &out1,
        &PdfAOptions {
            level: PdfALevel::A1b,
            allow_downgrade: false,
        },
        &mut |_, _| {},
        &AtomicBool::new(false),
    )
    .expect_err("transparency must block PDF/A-1b");
    assert!(
        err.to_string().contains("transparency"),
        "the error must name transparency: {err}"
    );
    // The same file converts fine as 2b (transparency allowed).
    let out2 = dir.join("out2.pdf");
    let outcome = convert_to_pdfa(
        &src,
        &out2,
        &PdfAOptions {
            level: PdfALevel::A2b,
            allow_downgrade: false,
        },
        &mut |_, _| {},
        &AtomicBool::new(false),
    )
    .expect("2b must accept transparency");
    assert_eq!(outcome.level, PdfALevel::A2b);
}

#[test]
fn pdfa_encrypted_input_fails() {
    let dir = unique_temp_dir("encrypted");
    let locked = dir.join("locked.pdf");
    pdf_core::protect_pdf(
        &fixture("spike-b-base-2page.pdf"),
        "test-password",
        None,
        pdf_core::EncryptionStrength::Aes256,
        &pdf_core::ProtectRestrictions::default(),
        None,
        &locked,
        &mut |_, _| {},
        &AtomicBool::new(false),
    )
    .expect("protect fixture");
    let out = dir.join("out.pdf");
    let err = convert_to_pdfa(
        &locked,
        &out,
        &PdfAOptions::default(),
        &mut |_, _| {},
        &AtomicBool::new(false),
    )
    .expect_err("an encrypted input must fail");
    assert!(
        err.to_string().contains("encrypted"),
        "the error must say encrypted: {err}"
    );
    assert!(!out.exists());
}
