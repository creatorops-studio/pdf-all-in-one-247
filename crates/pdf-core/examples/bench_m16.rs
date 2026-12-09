// M16 profiling bench: find the real bottleneck in Rotate (manual +
// Auto) and in the thumbnail path, with wall-clock timings on the
// fixtures. Run: `PDFIUM_LIB=spikes/spike-d-pdfium/pdfium/lib/libpdfium.so
// cargo run --release -p pdf-core --example bench_m16`.
// This is a measurement tool, not a shipped feature.
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Instant;

fn fixture(name: &str) -> PathBuf {
    // Examples run with the pdf-core package dir as manifest dir,
    // so fixtures live two levels up at the workspace root.
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name)
}

fn tmp_out(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("pdf247-bench-m16-{name}"))
}

fn main() {
    let cancel = AtomicBool::new(false);
    let big = fixture("spike-b-big-200page.pdf");
    let four = fixture("text-4rot.pdf");
    let scan6 = fixture("scan-real-boss-6page.pdf");

    // --- lopdf parse cost: open_and_validate loads the whole doc ---
    let t = Instant::now();
    let info = pdf_core::open_and_validate(&big).expect("validate 200p");
    let validate_ms = t.elapsed().as_millis();
    println!("200p open_and_validate (lopdf parse #1): {validate_ms} ms, pages={}", info.page_count);
    // (parse #2 — load_validated_document — is pub(crate); the manual
    // rotate total below includes both parses + save.)

    // --- manual rotate, 200 pages, all pages CW90 ---
    let out = tmp_out("manual-200p.pdf");
    let t = Instant::now();
    let mut last_progress = Instant::now();
    let mut progress_gaps: Vec<u128> = Vec::new();
    let res = pdf_core::rotate_pdf(
        &big,
        &out,
        pdf_core::Rotation::Cw90,
        &pdf_core::PageSelection::All,
        pdf_core::RotatePageFilter::All,
        &mut |_done, _total| {
            progress_gaps.push(last_progress.elapsed().as_millis());
            last_progress = Instant::now();
        },
        &cancel,
    );
    println!("manual rotate 200p CW90: {} ms, result={res:?}", t.elapsed().as_millis());
    println!("  per-page progress gaps: max={} ms, mean={:.1} ms",
        progress_gaps.iter().max().copied().unwrap_or(0),
        progress_gaps.iter().sum::<u128>() as f64 / progress_gaps.len().max(1) as f64);

    // --- manual rotate, small file (4 pages) ---
    let out4 = tmp_out("manual-4p.pdf");
    let t = Instant::now();
    let _ = pdf_core::rotate_pdf(&four, &out4, pdf_core::Rotation::Cw90,
        &pdf_core::PageSelection::All, pdf_core::RotatePageFilter::All, &mut |_, _| {}, &cancel);
    println!("manual rotate 4p CW90: {} ms", t.elapsed().as_millis());

    // --- auto detect, text pages (text-vote path) ---
    let t = Instant::now();
    let res = pdf_core::detect_rotations(&four, &mut |_, _| {}, &cancel);
    println!("auto detect 4p text-4rot: {} ms, result={res:?}", t.elapsed().as_millis());

    // --- auto detect, scanned pages (OSD path: render 150dpi + tesseract per page) ---
    let t = Instant::now();
    let res = pdf_core::detect_rotations(&scan6, &mut |_, _| {}, &cancel);
    println!("auto detect 6p scan-real-boss: {} ms, result={:?}", t.elapsed().as_millis(), res.map(|r| r.iter().map(|x| (x.page, x.rotation, format!("{:?}", x.method))).collect::<Vec<_>>()));

    // --- one OSD step in isolation: render 150dpi + tesseract --psm 0 ---
    let t = Instant::now();
    let bm = pdf_core::render::render_page_rgba(&scan6, 0, 150.0).expect("render 150dpi");
    println!("single render 150dpi page 0 of scan6 ({}x{}): {} ms", bm.width, bm.height, t.elapsed().as_millis());
    let png = std::env::temp_dir().join("pdf247-bench-m16-osd.png");
    let gray = image::DynamicImage::ImageRgba8(
        image::RgbaImage::from_raw(bm.width, bm.height, bm.rgba).expect("raw"),
    ).to_luma8();
    gray.save(&png).expect("save png");
    let t = Instant::now();
    let out = std::process::Command::new("tesseract").arg(&png).arg("stdout").arg("--psm").arg("0").output().expect("tesseract");
    let stdout = String::from_utf8_lossy(&out.stdout);
    println!("single tesseract --psm 0: {} ms, out={:?}", t.elapsed().as_millis(), stdout.lines().take(4).collect::<Vec<_>>());

    // --- one text-vote step in isolation (page_text_char_angles is
    // pub(crate); the detect total above is the measured proxy) ---

    // --- auto detect, text pages, WARM (second run: the first run
    // above pays the one-time PDFium bind, if any) ---
    let t = Instant::now();
    let _ = pdf_core::detect_rotations(&four, &mut |_, _| {}, &cancel);
    println!("auto detect 4p text-4rot (warm, 2nd run): {} ms", t.elapsed().as_millis());

    // --- OSD DPI sweep: does a smaller render still answer, and how
    // much faster is tesseract on it? (OSD_RENDER_DPI is 150 today.)
    for dpi in [150.0f32, 100.0, 75.0, 50.0] {
        let t = Instant::now();
        let bm = pdf_core::render::render_page_rgba(&scan6, 0, dpi).expect("render sweep");
        let render_ms = t.elapsed().as_millis();
        let png = std::env::temp_dir().join(format!("pdf247-bench-m16-osd-{dpi}.png"));
        let gray = image::DynamicImage::ImageRgba8(
            image::RgbaImage::from_raw(bm.width, bm.height, bm.rgba).expect("raw"),
        )
        .to_luma8();
        gray.save(&png).expect("save png");
        let t = Instant::now();
        let out = std::process::Command::new("tesseract")
            .arg(&png)
            .arg("stdout")
            .arg("--psm")
            .arg("0")
            .output()
            .expect("tesseract");
        let tess_ms = t.elapsed().as_millis();
        let stdout = String::from_utf8_lossy(&out.stdout);
        let orient = stdout
            .lines()
            .find(|l| l.starts_with("Orientation in degrees:"))
            .unwrap_or("?")
            .to_string();
        let conf = stdout
            .lines()
            .find(|l| l.starts_with("Orientation confidence:"))
            .unwrap_or("?")
            .to_string();
        println!("OSD dpi={dpi}: render {render_ms} ms ({0}x{1}), tesseract {tess_ms} ms, {orient} / {conf}", bm.width, bm.height);
    }

    // --- apply phase alone (detect already done above for 4p) ---
    let rows = pdf_core::detect_rotations(&four, &mut |_, _| {}, &cancel).expect("detect 4p");
    let outa = tmp_out("apply-4p.pdf");
    let t = Instant::now();
    let _ = pdf_core::apply_rotations(&four, &outa, &rows, &cancel);
    println!("apply_rotations 4p (validate+load+save): {} ms", t.elapsed().as_millis());

    // --- thumbnail path, old way: page_count + render each page at 48dpi ---
    let t = Instant::now();
    let n = pdf_core::render::page_count(&big).expect("page count 200p");
    println!("page_count 200p: {} ms (n={n})", t.elapsed().as_millis());
    let t = Instant::now();
    let mut total_px = 0u64;
    for p in 0..n as u32 {
        let bm = pdf_core::render::render_page_rgba(&big, p, 48.0).expect("thumb render");
        total_px += (bm.width * bm.height) as u64;
    }
    println!("old thumbnail path 200p @48dpi (1 count + {n} renders): {} ms, px={total_px}", t.elapsed().as_millis());

    // --- NEW (M16): batch thumbnail path, one PDFium load ---
    let t = Instant::now();
    let mut pages = 0usize;
    let mut px = 0u64;
    let n = pdf_core::render::render_all_pages_rgba(&big, 48.0, |_, bm| {
        pages += 1;
        px += bm.width as u64 * bm.height as u64;
    })
    .expect("batch render");
    println!("batch thumbnail path 200p @48dpi (1 load + 200 renders): {} ms, pages={n}, px={px}", t.elapsed().as_millis());

    // --- merge 200p + 4p ---
    let outm = tmp_out("merge-200p-4p.pdf");
    let t = Instant::now();
    let res = pdf_core::merge_pdfs(&[big.as_path(), four.as_path()], &outm, &mut |_, _| {}, &cancel);
    println!("merge 200p+4p: {} ms, result={res:?}", t.elapsed().as_millis());

    // --- app startup proxy: --headless binary is not built here; skip ---
    let _ = Path::new("");
    println!("BENCH DONE");
}
