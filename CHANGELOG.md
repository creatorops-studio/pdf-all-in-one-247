# Spec Change Log — PDF All in One 247 Functional Spec v1.0

**Rule (spec README.md, "What Phase 1 needs next" item 4):** any correction
found during implementation is recorded here and goes through the spec
process. The spec files themselves (at the repo root: README.md,
PROVENANCE.md, inventory.md, the 9 group specs, ui-spec.md,
architecture-spec.md, test-vectors.md) are NOT edited directly, except to
fix a proven error — and then the change is logged here first with the
reason and the date. Nothing in this log is filled in by looking at the
reference application: where the spec says UNDETERMINED, the resolution
comes from a spike measurement, a spec-team black-box decision, or a boss
decision, and the source is named here.

**Format per entry:** date, spec file + section, what changed (or was
decided), why, decided/measured by whom. Entries are append-only, newest
first.

---

## 2026-12-17 — Fix Auto-Rotate: retry 300 DPI + fallback đa số + note nêu đích danh trang (boss báo lỗi 17/12 14:44, boss chốt sửa cả 3 cách 17/12 14:50)

- **Lỗi:** 2 file scan thật của boss (15 trang và 12 trang, không text layer) mỗi file mất 1 trang khi Auto-Rotate: Tesseract OSD ở 150 DPI grayscale (spec §2.7) đoán ĐÚNG góc nhưng confidence dưới ngưỡng an toàn 2.0 nên app bỏ qua không xoay, các trang còn lại xoay đúng 270°. Chẩn đoán trước khi sửa đo được confidence trang yếu 0,22 / 1,63 ở 150 DPI và 2,41 / 8,44 ở 300 DPI. **Boss chốt 14:50: sửa cả 3 cách dưới đây.** File của boss chỉ dùng test local kiểm chứng, không commit, không đưa nội dung vào bằng chứng.
- **Cách 1 — Retry 300 DPI (`crates/pdf-core/src/auto_rotate.rs`, hằng mới `OSD_RETRY_RENDER_DPI = 300`):** trang nào OSD confidence < 2.0 ở 150 DPI thì render lại đúng trang đó ở 300 DPI grayscale, chạy OSD lại 1 lần. Retry ≥ 2.0 thì dùng kết quả retry, method mới `DetectionMethod::OsdRetry` (bảng hiện `osd-retry`). Retry vẫn < 2.0 (hoặc OSD từ chối/lỗi ở retry) thì giữ best-guess angle + confidence tốt nhất trong 2 lần (hòa thì lấy lần 300 DPI) cho fallback đa số và bảng kết quả — trang không bị `Failed` vì retry khi lần đầu đã có guess. Chỉ trang yếu mới retry nên trang mạnh giữ nguyên tốc độ 150 DPI; trang OSD từ chối trả lời (không có guess) không retry. Comment cũ "Lowering the OSD DPI is NOT an option" là về HẠ dpi để tăng tốc (đo 8/12: 100 DPI confidence sụp 0,20) — retry TĂNG dpi cho trang yếu là chiều ngược lại, comment đã cập nhật ghi rõ.
- **Cách 2 — Fallback đa số (`apply_majority_fallback`, hằng `OSD_MAJORITY_MIN_SHARE = 0.8`, `OSD_MAJORITY_MIN_PAGES = 3`):** sau khi detect xong mọi trang của 1 file (kể cả retry), nếu các trang detect chắc chắn (method `Osd`/`OsdRetry`, tức confidence ≥ 2.0) cùng một góc xoay đích chiếm ≥ 80% tổng số trang VÀ ít nhất 3 trang, trang yếu còn lại có best-guess trùng góc đa số thì áp góc đa số, method mới `DetectionMethod::OsdMajority` (bảng hiện `osd-majority` / `osd-بالأغلبية` / `osd-Mehrheit`), giữ nguyên confidence thấp của trang trên dòng kết quả. KHÔNG áp khi: best-guess khác góc đa số (kể cả đa số là góc 0 mà trang yếu đoán khác 0 — không xoay trang yếu theo thiểu số); dưới 80% (vd 3 chắc + 1 yếu = 75% không áp, đúng biên 4/5 = 80% thì áp); trang không có guess (OSD từ chối/hòa text-vote/`Failed`). Trang text-vote không tính vào đa số (luật boss nêu theo confidence OSD). Ngưỡng 3 trang là lớp chặn phụ: với luật 80% trên tổng số trang, 2 trang chắc + 1 trang yếu chỉ đạt 67% nên không bao giờ qua được — giữ cả hai để file ít trang không bao giờ bị xoay theo đa số nếu sau này nới luật %.
- **Cách 3 — Bảng/note nêu đích danh trang (`crates/app/src/i18n.rs` `rotation_detail_note` thay `rotation_unchanged_note` đếm số cũ; `app.rs` dựng entry theo từng trang, batch nhiều file kèm tên file):** note sau "Done" nêu từng trang bị bỏ qua + lý do — confidence thấp kèm góc đoán + giá trị confidence + ngưỡng ("Page 8 was left unchanged — orientation confidence too low (best guess 270°, confidence 0.22, below 2.00)"), không xác định được, hoặc detection failed — và trang áp theo đa số ghi rõ ("Page 4 was rotated to 270° by majority vote of the other pages (its own confidence was 1.10)"). Đủ EN/AR/DE. `PageRotationResult` thêm `guessed_rotation` + `initial_confidence` (confidence lần đầu 150 DPI khi có retry); cột Confidence của bảng giờ hiện cả confidence thấp của trang yếu/đa số (trước đây hiện "—").
- **Kiểm chứng trên 2 file thật của boss (harness tạm local, đã xóa sau khi chạy, không commit):** file 15 trang — trang 8 confidence 150 DPI 0,65 → retry 300 DPI 1,87 (vẫn dưới 2.0) → áp theo đa số (14/15 trang chắc chắn cùng 270°) → **15/15 trang 270°**; file 12 trang — trang 12 confidence 1,86 → retry 7,70 qua ngưỡng (`osd-retry`) → **12/12 trang 270°**. Số đo trong app khác số chẩn đoán ban đầu (0,22→2,41 và 1,63→8,44, khác pipeline render khi chẩn đoán) nhưng kết quả cuối đúng cả 2 file, và 2 cơ chế retry/đa số mỗi cơ chế cứu đúng 1 trang thật. `/Rotate` lưu trong file output sau apply kiểm chứng toàn bộ 270° cả 2 file.
- **Test mới (fixture tổng hợp + mock detector, không dùng file boss):** `crates/pdf-core/tests/auto_rotate_retry_majority.rs` 7 test — retry đạt ngưỡng + trang mạnh không bị retry, retry vẫn yếu giữ best-guess/best-confidence (kể cả retry từ chối/lỗi), đa số áp đúng biên 80%, đa số không áp khi đoán khác góc / dưới 80% / đa số 0 đoán khác 0 / không có guess + từ chối không retry; 3 unit test đa số trong `auto_rotate.rs` (text-vote không tính, trang retry tính + `Failed` không bị xoay, góc chắc chắn chia đôi không có đa số); `crates/app/tests/kittest_autorotate_fix.rs` 2 test — bảng hiện `osd-retry`/`osd-majority`/`unchanged` + confidence thấp, note nêu đích danh trang đa số/bị bỏ qua/failed, nhãn + note AR/DE, chụp ảnh bằng chứng `~/workspace/your_files/PDF-M11-test-evidence/AUTOROTATE-FIX/rotation-table-en.png` (dòng dữ liệu tổng hợp, render thật; không có ảnh nội dung tài liệu của boss). Test note i18n cũ cập nhật sang `rotation_detail_note` EN/AR/DE.
- **Kiểm thử:** full workspace **512/512 PASS, 0 failed, 0 ignored (55 suite)** (`cargo test --workspace --no-fail-fast`, PDFIUM_LIB tuyệt đối, TMPDIR `/var/tmp`, log `~/workspace/.tmp-light/autorotate-fix-full-suite.log`; tesseract 5.3.4 + mesa còn nguyên, không phải cài lại). Quét secret theo skill `upload-security-audit` trên diff + 2 file test mới: sạch (0 hit). Build Windows (vpk 1.2.161, .NET 8.0.428, MinGW GCC 13-win32, TMPDIR `/var/tmp`): exe 29.711.817 B SHA-256 `7ab538d5…`, Setup.exe 42.145.783 B `161e8aa9…`, nupkg 34.631.671 B `b2e72f98…`, Portable zip 34.630.610 B `45ffdc67…`; PE Subsystem = 2 (Windows GUI) cho cả exe lẫn Setup.exe; verify trong nupkg: exe + pdfium.dll (7.586.816 B, `4b0dec92…`) + tesseract khớp hash staged; BUILD-INFO ghi commit của đợt sửa này (pack lại `--skip-build` sau commit để BUILD-INFO đúng commit, hash artifact không đổi). Installer UNSIGNED như các đợt trước. KHÔNG cài lên máy boss.
- **KHÔNG LÀM:** push (M25/M26 vẫn giữ chưa push theo lệnh), cài lên máy boss, commit file/ảnh tài liệu của boss.

## 2026-12-17 — M26: options panel cho Add Blank Page + Alternate & Mix

- **Phạm vi:** panel tùy chọn cho T-ORG-07 và T-ORG-11 theo `organize-manage.md` (phần M25 ghi rõ chưa làm), app vẫn **49 tool**. T-ORG-07: vị trí chèn (đầu / trước trang N / sau trang N / cuối; mặc định cuối), số trang trống 1–1000 (mặc định 1), kích thước (cùng trang kề — trang trước chỗ chèn, trang đầu khi chèn ở đầu / A4 595,28×841,89 pt / US Letter 612×792 pt; mặc định trang kề). T-ORG-11: interleave step 1–10000 (mặc định 1; step lớn hơn số trang một nguồn thì nguồn đó đóng góp hết trang ở lượt đầu theo spec), khi nguồn hết: tiếp tục với nguồn còn lại (mặc định) hoặc dừng trước vòng đầu tiên có nguồn hết trang (A3+B2 step 1 dừng ở A1 B1 A2 B2, trang còn lại bị bỏ). T-ORG-08 không có option ngoài tên file, giữ nguyên. `JobRequest` thêm `blank_page`/`alternate_mix` (`None` = mặc định spec = hành vi M25, test cũ không đổi); panel + `options_ready` + guard trong `start_run` chặn nhập sai kèm lý do EN/AR/DE, và job runner tự kiểm tra lại (vị trí ngoài phạm vi trang, count/step = 0 hoặc quá trần đều `Failed` kèm thông điệp bản địa hóa) nên request dựng ngoài panel cũng không chèn quá cuối file hay sinh tài liệu khổng lồ. Không sửa engine pdf-core.
- **KHÔNG LÀM:** Smart redact AI; sửa text gốc trong Edit; publish/upload/cài máy boss. Ghi nợ QC: kích thước "trang kề" lấy MediaBox qua `blank_like` sẵn có (từ M25) nên trang kề có `/Rotate` 90/270 thì trang trống chưa hoán đổi chiều hiển thị — cần quyết định riêng nếu muốn sửa ở engine.
- **Kiểm thử:** 3 test mới trong `job.rs` — `m26_blank_page_options_position_count_size` (chèn 1 sau trang 2 của file 3 trang → one/two/blank/three đúng kích thước trang 2; chèn 2 ở đầu file 2 trang → blank/blank/four/five; before trang 1; A4 + Letter đúng kích thước), `m26_alternate_mix_options_step_and_stop` (step 2 A3+B2 → A1 A2 B1 B2 A3; stop step 1 → A1 B1 A2 B2; step 99 → lấy trọn từng nguồn), `m26_organize_options_guards_refuse_bad_values` (after trang 99, before trang 0, count 0/quá trần, step 0/quá trần đều `Failed`). App lib **92/92 PASS**; full workspace **500/500 PASS, 0 failed, 0 ignored (53 suite)** (`cargo test --workspace --no-fail-fast`, PDFIUM_LIB tuyệt đối, TMPDIR `~/workspace/.tmp-light/cargo-tmp`, log `~/workspace/.tmp-light/m26-full-suite.log`). Quét secret trên diff: sạch (0 hit trên dòng thêm mới). Build Windows: chưa chạy trong đợt này, còn nợ (kittest nằm trong full workspace ở trên và đã xanh).

---

## 2026-12-17 — M25: Add Blank Page, Reverse Pages, Alternate & Mix (boss lệnh làm việc các phòng ban 17/12 08:23)

- **Phạm vi:** 3 tool Organize theo mặc định spec (`organize-manage.md` T-ORG-07/08/11), app 46 → **49 tool**. T-ORG-07: 1 trang trống sau trang cuối, cùng kích thước trang cuối. T-ORG-08: đảo ngược toàn bộ thứ tự trang. T-ORG-11: trộn round-robin step 1 từ ≥2 file, file hết trang thì tiếp tục với file còn lại. Cả 3 giảm về `OrganizePlan` trên engine sẵn có — nội dung/kích thước/hướng/rotation giữ nguyên lossless, không sửa engine. Registry + i18n EN/AR/DE + output suffix (`-blank-page`/`-reversed`/`-mixed`) + continue-with như Delete/Extract. Panel tùy chọn (vị trí/số trang trống, step trộn) chưa làm — mặc định spec chạy ngay, ghi rõ giới hạn.
- **KHÔNG LÀM:** Smart redact AI; sửa text gốc trong Edit; publish/cài máy boss (chờ cổng test đầy đủ + lệnh coordinator).
- **Kiểm thử:** test mới `m25_organize_defaults_blank_reverse_alternate` (blank 3→4 trang, reverse giữ 3, alternate 3+2→5, tên output, guard trộn 1 file bị từ chối) PASS; app lib **89/89 PASS**. Quét secret trên diff: sạch (0 hit).

---

## 2026-12-12 — Fix PDF/A: conformance HOA + đồng bộ Info↔XMP cho Part 1 (lệnh fix PDF/A theo bằng chứng veraPDF 11/12; boss lệnh tự quyết 12/12 11:09 "các phòng ban tự triển khai hết")

- **Lý do:** kiểm chứng veraPDF 1.30.4 ngày 11/12 trên engine M20 (bằng chứng `~/workspace/your_files/PDF-M11-test-evidence/VERIFY-M20-M22/pdfa/VERAPDF-RESULTS.md`): **0/8 PASS**. Hai lỗi đã xác định ở mức byte: (1) `pdfaid:conformance` ghi chữ thường ("b"/"u") trong khi ISO 19005-1/2/3 yêu cầu HOA ("B"/"U"/"A") — lỗi duy nhất khiến 2b/2u/3b/3u FAIL (mỗi mức chỉ sai 1 check); (2) Part 1: XMP mới tạo có CreateDate/ModifyDate = giờ convert và thiếu dc:title/dc:creator/pdf:Producer/xmp:CreatorTool, trong khi Info dict giữ giá trị gốc — vi phạm ISO 19005-1 cl. 6.7.3 (6 rule fail ở 1b).
- **Sửa 1 — conformance HOA (`crates/pdf-core/src/pdfa.rs`):** `PdfALevel::conformance()` giờ trả về `'B'`/`'U'`/`'A'` (trước đây `'b'`/`'u'`/`'a'`). Đã rà soát mọi nơi dùng `conformance()`: chỉ có trong `pdfa.rs` — 3 chỗ so sánh (`!= 'b'` ở check ToUnicode, `== 'a'` ở check tagging và ở MarkInfo) đã đổi theo thành `'B'`/`'A'`; template XMP (`xmp_packet`) và check verify sau save dùng trực tiếp `conformance()` nên tự đúng theo. Label hiển thị `"PDF/A-2b"` dùng `label()`, không dùng `conformance()`, không đổi.
- **Sửa 2 — đồng bộ Info↔XMP cho Part 1 (`crates/pdf-core/src/pdfa.rs`, hàm mới `read_info_meta` + `pdf_date_to_xmp` + `xml_escape`, `xmp_packet` nhận thêm `&InfoMeta`):** khi convert Part 1, copy Title→`dc:title` (dạng `rdf:Alt` với `xml:lang="x-default"`), Author→`dc:creator` (đúng 1 entry `rdf:Seq`), Creator→`xmp:CreatorTool`, Producer→`pdf:Producer`, CreationDate/ModDate→`xmp:CreateDate`/`xmp:ModifyDate` (đổi dạng PDF `D:20260101000000Z` sang ISO-8601 `2026-01-01T00:00:00Z`, giữ nguyên offset `±HH:MM` nếu có). Trường nào Info thiếu thì bỏ qua, không bịa giá trị; ngày nào không parse được thì fallback về giờ convert như trước; giá trị chèn vào XMP được XML-escape; chuỗi UTF-16BE (BOM `FE FF`) được giải mã đúng. Chỉ áp dụng cho Part 1 — Part 2/3 giữ nguyên packet cũ (đã PASS mọi check khác ngoài conformance), tránh rủi ro mới.
- **Mức 'a' giữ nguyên hành vi:** file gốc không tagged vẫn bị từ chối (strict) hoặc downgrade xuống 'u'/'b' với note ghi rõ — KHÔNG bịa structure. Kiểm chứng trung thực: file đã downgrade chạy flavour 'a' yêu cầu vẫn FAIL đúng 3 rule tagging (thiếu MarkInfo + StructTreeRoot + conformance "B"/"U" thay vì "A" vì file thực tế là mức thấp hơn) — xem bằng chứng `verapdf-<mức>-vs-requested.xml`.
- **Test mới/sửa (`crates/pdf-core/tests/pdfa_m20.rs`):** `assert_markers` giờ assert conformance HOA theo `level.conformance()`; `level_labels_and_ladder` assert `'B'`/`'A'` + vòng lặp cả 8 mức đều uppercase; test mới `pdfa_1b_syncs_info_into_xmp` đọc XMP stream của output 1b và assert đủ 7 giá trị mirror từ Info của fixture (Title "Spike B Second Document", Author "Spike B Author", Creator "spike-b-gen", Producer "spike-b-gen 1.0", 2 ngày `2026-01-01T00:00:00Z`).
- **Kiểm thử.** Engine PDF/A: **10/10 PASS** (`cargo test -p pdf-core --test pdfa_m20`, PDFIUM_LIB tuyệt đối, TMPDIR `~/workspace/.tmp-light/cargo-tmp`). Target liên quan: **9/9 PASS** (`cargo test -p pdf-all-in-one-247 --test kittest_m20`, gồm `pdfa_run`). Harness tạm sinh 8 output (`pdfa_verify_gen_tmp.rs`) đã xóa sau khi chạy, không commit. Tesseract 5.3.4 + mesa vẫn còn trên máy (không cần cài lại).
- **Kiểm chứng veraPDF 1.30.4 sau sửa (dùng lại bản đã cài tại `~/workspace/.tmp-light/verapdf/`, không cài lại hệ thống): 8/8 PASS ở mức thực tế sản xuất** — 1b: 129 rule / 612 check, 0 fail; 1a→1b: 129/612; 2b: 144/599; 2u: 146/637; 2a→2u: 146/637; 3b: 146/599; 3u: 148/637; 3a→3u: 148/637 (mỗi mức 0 failed rule, 0 failed check). Bằng chứng mới `~/workspace/your_files/PDF-M11-test-evidence/PDF-A-FIX/pdfa/` (8 file `pdfa-<mức>.pdf` + 8 log text + 8 XML + 3 XML/log flavour 'a' yêu cầu + `VERAPDF-RESULTS-AFTER-FIX.md`); bằng chứng cũ không bị ghi đè. Doc comment M20 trong `pdfa.rs` đã được dọn cùng đợt này: ghi đã kiểm chứng veraPDF 1.30.4 ngày 12/12/2026, 8/8 PASS (câu cũ đã lỗi thời).
- **Full suite sau sửa (12/12, `cargo test --workspace --no-fail-fast`, PDFIUM_LIB tuyệt đối, TMPDIR `/var/tmp`): 496/496 PASS, 0 failed, 0 ignored (53 suite)** — gồm `pdfa_m20` 10/10 và `kittest_m20` 9/9; lần rerun trước của worker M23/M24 còn 4 fail (3 flake đã PASS khi chạy lẻ + 1 test pdfa lúc đang sửa dở) giờ đã xanh hết. Build Windows (vpk 1.2.161, .NET 8.0.428): Setup.exe 42.136.940 B, nupkg 34.622.828 B, PE Subsystem Windows GUI, pdfium.dll trong nupkg khớp hash staged `4b0dec92…`; BUILD-INFO ghi đúng commit mới sau khi repack `--skip-build`.
- **KHÔNG LÀM:** cài bản mới lên máy boss (coordinator/main chat lo; không cài trong đợt này).

## 2026-12-11 — M24: T-CMP-07 Compress for Email, target 10 MB (phòng ban tự quyết theo lệnh boss 11/12 ~16:04 "phòng ban TỰ QUYẾT TỰ LÀM")

- **Quyết định (phòng ban tự quyết, không chờ boss): LÀM, target 10 MB (10.485.760 byte).** U-1 trong `compress-optimize.md` §15 được chốt ở đây: target cố định 10 MB, theo đúng mẫu gia đình T-CMP-02..06 (một implementation, tham số target-size), không làm dạng user tự nhập. Lý do không chọn 25 MB (giới hạn Gmail trên giấy): giới hạn Gmail 25 MB và Outlook 20 MB đều tính cả base64 (~+33% dung lượng) nên file 25 MB thực tế đã vượt Gmail — file ~19 MB mới là giới hạn hiệu dụng; Exchange doanh nghiệp thường chỉ cho 10 MB. 10 MB là mức lớn nhất vừa với mọi nhà cung cấp lớn, và khác biệt thật với T-CMP-06 (2 MB): file 5–30 MB cần gửi mail sẽ được nén thật, trong khi target 25 MB thì hầu như chỉ copy nguyên file — tool gần như vô dụng. Ghi rõ: nếu boss muốn đổi sang 25 MB thì chỉ cần đổi 1 con số trong `target_size_for_tool` + tên output; không cần sửa engine.
- **Phạm vi:** chỉ nối dây (wiring) như M23 — engine `compress_pdf_to_target` đã có từ M18, không sửa engine. App từ 45 lên **46 tool**. T-CMP-07: registry entry (Optimize & Repair, 1 file PDF, run label "Compress for Email"), i18n EN/AR/DE, `is_implemented` + dispatch `run_compress`, output name `-compressed-10mb`, continue-with sau khi chạy giống T-CMP-01 (Protect + Save As), panel không có tùy chọn (target cố định). Chống chạy nhầm như M23: `run_compress` suy target từ tool id khi request không mang target; `app.rs` cũng set `compress_target` từ tool id.
- **Hành vi theo spec (§0 + §2 rule 4):** input đã ≤ 10 MB thì giao bản copy + note "already at or below the target (10485760 bytes)"; không đạt target thì giao output nhỏ nhất + note target không đạt (kèm target và dung lượng thật); không bao giờ fail mà không có output khi nén nhỏ hơn được.
- **Test mới:** `start_job_compress_for_email_derives_target_from_tool_id` (request không mang target vẫn chạy ladder 10 MB, tên output `in-compressed-10mb.pdf`, note ghi đúng target 10485760 byte); `target_size_variants_are_implemented_named_and_mapped` mở rộng thêm T-CMP-07 (6 biến thể, bỏ assert "T-CMP-07 stays out"); cập nhật count 45 → 46 (registry, i18n struct `[ToolText; 46]` + assert, kittest m11d/m12/ui-evidence, test grouped-search Optimize & Repair giờ cắt ở T-CMP-08 vì T-CMP-07 chen vào — category đầy đủ giờ 10 tool).
- **Kiểm thử.** Targeted 6/6 PASS (`cargo test -p pdf-all-in-one-247 --lib` — variants test, email job test, suffixes, glyph, grouped-search, registry-table-complete). Full workspace (`cargo test --workspace --no-fail-fast`, log `~/workspace/.tmp-light/m24-full-suite.log`, PDFIUM_LIB tuyệt đối, TMPDIR=/var/tmp): **436 pass / 59 fail trên tổng 495 test**. Cả 59 fail đều là lỗi môi trường đã có từ trước, KHÔNG có fail nào do assert M24: 56 kittest `egui_kittest "No adapter found"` (VM không GPU) + 3 OCR job test `tesseract is not installed` lúc chạy full suite. Kiểm chứng lại ngay sau đó: 2/3 OCR test PASS khi chạy lẻ (tesseract 5.3.4 đã có trên máy), test thứ 3 (`start_job_ocr_unknown_language_fails`) PASS khi chạy solo — flake khi chạy song song (cùng họ với flake PDFium single-init đã ghi ở M22). LƯU Ý: số "491/491" của M22 không tái lập được trên VM này; số xanh đầy đủ cần máy Windows/GPU — không báo số xanh giả. Lần chạy full suite đầu tiên (log `/tmp/m24-full-suite.log`) bị VM restart giết giữa chừng nên không có số; đã chạy lại toàn bộ và lấy số ở lần 2 này.
- **KHÔNG LÀM:** build Windows / gói cài mới (chờ test xanh đầy đủ trên máy Windows/GPU + lệnh boss/coordinator); không sửa spec file trực tiếp (theo rule CHANGELOG: quyết định U-1 ghi ở đây).

## 2026-12-11 — M23: Compress target-size variants T-CMP-02..06 (lệnh coordinator 11/12 15:06, boss lệnh "các phòng ban tự triển khai hết")

- **Phạm vi M23 (không có kế hoạch M23 trong repo — CHANGELOG M22 ghi rõ "CHỈ M22, không code M23"):** 5 tool biến thể nén theo dung lượng đích trong `compress-optimize.md` §0 (một implementation, tham số target-size). Engine đã có sẵn từ M18 (`compress_pdf_to_target`, `target_size_for_tool`); M23 chỉ nối dây (wiring) vào registry + job runner + UI. App từ 40 lên **45 tool**.
- **5 tool mới:** T-CMP-02 Compress to 100 KB, T-CMP-03 200 KB, T-CMP-04 500 KB, T-CMP-05 1 MB, T-CMP-06 2 MB. Mỗi tool: registry entry (category Optimize & Repair, 1 file PDF, run label riêng), i18n EN/AR/DE, `is_implemented` + dispatch `run_compress`, output name riêng (`-compressed-100kb` … `-compressed-2mb`), continue-with sau khi chạy giống T-CMP-01 (Protect + Save As), panel không có tùy chọn (target cố định — panel T-CMP-01 vẫn giữ chế độ chọn target cho người muốn đổi).
- **Chống chạy nhầm:** `run_compress` tự suy target từ tool id khi request không mang target (`req.compress_target.or_else(target_size_for_tool)`), nên tool target-size không bao giờ lặng lẽ chạy thành quality compress; `app.rs` cũng set `compress_target` từ tool id khi build request.
- **Hành vi theo spec (§0 + §2 rule 4):** input đã ≤ target thì giao bản copy + note "already at or below the target (N bytes)"; không đạt target thì giao output nhỏ nhất + note "target of N bytes was not reached — smallest output is M bytes"; không bao giờ fail mà không có output khi nén nhỏ hơn được.
- **KHÔNG LÀM — T-CMP-07 Compress for Email:** target chưa xác định (U-1 trong `compress-optimize.md` §15: không có con số KB nào trong spec). Tool vẫn `not implemented`; cần boss quyết target (vd 25 MB theo giới hạn Gmail, hoặc để user tự nhập) trước khi làm.
- **Test mới:** `target_size_variants_are_implemented_named_and_mapped` (5 tool implemented + tên output + map target, T-CMP-07 vẫn out), `start_job_compress_to_100kb_reports_target`, `start_job_compress_variant_derives_target_from_tool_id`; cập nhật count 40 → 45 (registry, i18n, kittest m11d/m12/ui-evidence).

## 2026-12-10 — M22: PDF to SVG, Digital Signature X.509, Validate Signature, Redact metadata, kéo-thả chữ ký (lệnh boss 9/12 22:36)

- **Lệnh boss 9/12 22:36 (main chat, qua coordinator):** \"Làm tiếp M22 đi em\". App từ 38 lên **40 tool** (PDF to SVG đã có trong registry từ M16 nhưng \"not built yet\", giờ chạy thật; thêm 2 tool mới T-SEC-08 Digital Signature + T-SEC-09 Validate Signature). CHỈ M22, không code M23, không code AI (AI đã loại khỏi v1 theo quyết định boss 4/12). Hai worker trước chết do daemon restart/runtime drain khi đang làm — worker hoàn thiện tiếp tục từ thay đổi chưa commit, không làm lại từ đầu.
- **Điểm 1 — PDF to SVG (T-CFP-06, mới chạy thật).** Vector thật, không phải raster đổi tên thành `.svg`: hình chữ nhật/đường/cong giữ nguyên vector, text giữ nguyên `<text>` sửa được, JPEG nhúng mang theo dạng data URI, ảnh FlateDecode RGB/Gray mang theo dạng PNG nhúng. Chọn trang (mặc định tất cả). **Giới hạn ghi rõ:** clipping path, shading, transparency group và ảnh JPX/JBIG2 bị bỏ qua và nêu tên trong warnings của run; text ở font dùng custom encoding được giải mã theo WinAnsi (có thể sai, nêu trong warnings); text xoay được vẽ không xoay.
- **Điểm 2 — Digital Signature X.509 (T-SEC-08, mới).** Ký số THẬT bằng PKCS#7/CMS detached (SHA-256 + RSA PKCS#1 v1.5) trên ByteRange của PDF, chứng chỉ của người ký nhúng trong CMS; SubFilter `adbe.pkcs7.detached`, Filter `Adobe.PPKLite`. Chứng chỉ do USER cung cấp: file PKCS#12 (.pfx/.p12) hoặc PEM (chứng chỉ + private key); app không bao giờ tự sinh chứng chỉ, không lưu chứng chỉ hay mật khẩu (mật khẩu chỉ giữ trong bộ nhớ của run, ô nhập masked). Chỉ RSA trong bản này (chứng chỉ EC bị từ chối kèm lý do rõ ràng). File đã có chữ ký số bị từ chối ký thêm (ký lần 2 cần incremental update, viết lại toàn bộ sẽ làm mất hiệu lực chữ ký đầu). Không có timestamp authority, không kiểm tra thu hồi (validation ghi rõ). Tùy chọn dấu hiển thị (trang + X/Y/rộng mm, tên người ký + ngày ký vẽ lên trang, bytes đó nằm trong vùng đã ký). Test dùng chứng chỉ test tự sinh bằng openssl (tên \"Test Signer\", mật khẩu test `test1234` chỉ nằm trong test). Dependency mới (pure-Rust): `cms =0.3.0-rc.2` (builder), `x509-cert 0.3`, `pkcs12 =0.2.0-rc.0`, `pkcs8 0.11`, `rsa 0.10`, `der 0.8`, `spki 0.8`, `const-oid 0.10`, `sha2 0.11` (đổi tên `sha2_011`, vì `cms`/`rsa` build với sha2 0.11; workspace `sha2` 0.10 giữ nguyên cho engine). `.gitignore` bổ sung `*.pfx` + `*.p12` (cùng `*.pem`/`*.key` đã có).
- **Điểm 3 — Validate Signature (T-SEC-09, mới).** Kiểm tra mọi chữ ký số trong file, ghi báo cáo `<stem>-signature-report.txt`: Valid hay tài liệu đã đổi sau khi ký, tên người ký, thời điểm ký, trạng thái chứng chỉ tại thời điểm ký; ghi rõ không kiểm tra thu hồi (offline).
- **Điểm 4 — Redact metadata (T-SEC-11, tùy chọn mới).** Toggle \"Also remove document metadata\": khi bật, redact xóa cả document Info (title/author/subject/...) lẫn XMP Metadata stream; note kết quả liệt kê key đã xóa. Mặc định tắt (redact cũ chỉ xử lý content trang).
- **Điểm 5 — Invite others (một phần, giới hạn offline trung thực).** Gửi lời mời + theo dõi ai đã ký CẦN server nên KHÔNG làm được offline — ghi rõ trong panel + CHANGELOG. Phần làm được dạng local: panel Sign có mục \"Invite others\" (email người được mời + message); khi chạy Sign, app ghi thêm file `<stem>-sign-request.json` (hash file, danh sách invitee, message, hướng dẫn) để user tự chia sẻ bằng tay. Không gửi mail, không theo dõi trạng thái.
- **Điểm 6 — Kéo-thả vị trí chữ ký trên preview (T-EDT-07).** Panel Sign vẽ preview trang + hộp chữ ký kéo được bằng chuột (egui Sense::drag); kéo hộp thì X/Y (mm) cập nhật lại vào ô nhập, và run dùng đúng vị trí đã kéo. Đổi từ mm sang px preview và ngược lại bằng `preview_px_to_mm` / `mm_to_preview_px`, kẹp trong khổ trang (`clamp_signature_rect`).
- **Điểm 7 — WIA/TWAIN: KHÔNG LÀM.** Không có máy quét trên máy build/sandbox Linux để test (cùng lý do như M21); panel Scan ghi rõ, không giả vờ quét được.
- **Điểm 8 — KHÔNG LÀM.** Smart redact AI (AI đã loại khỏi v1); sửa text gốc trong Edit (Edit chỉ thêm/annotate như iLovePDF).
- **Điểm 9 — Sửa trong lúc hoàn thiện (trước commit).** (a) `i18n::tests::registry_table_complete_for_all_tools` fail: bảng ToolText 3 ngôn ngữ đặt T-SEC-08/T-SEC-09 sau T-SEC-11 trong khi registry đặt sau T-SEC-02 — đã dời 3 cặp entry về sau T-SEC-02 (pure move, nội dung không đổi). (b) `svg_blocked_with_bad_selection` fail: `start_run` thiếu guard cho T-CFP-06 (nút Run đã bị `options_ready` chặn nhưng gọi trực tiếp vẫn chạy với selection mặc định) — đã thêm guard `resolve_svg()` như các tool khác. (c) `digisign_run_signs_and_validate_reports_valid` fail: test tìm `adbe.pkcs7.detached` (19 byte) bằng `windows(20)` nên không bao giờ khớp — đã sửa thành `windows(19)` (lỗi test, engine đã ghi đúng SubFilter). (d) `cargo fmt` (rustfmt 1.100.1) reformat cả repo nên KHÔNG chạy fmt cho commit này — commit giữ đúng code M22 như đã test (như M17–M21); một lần thử revert churn do fmt bằng script đã làm hỏng `app.rs` (mất khối panel) nên đã khôi phục lại toàn bộ từ diff đã lưu trước fmt (`/tmp/m22-diff.txt`) và kiểm chứng lại bằng `cargo check`.
- **Điểm 10 — Kiểm thử.** Full suite: **490 pass / 1 fail trên tổng 491 test** (`cargo test --workspace --no-fail-fast`, log `~/workspace/.tmp-light/m22-full-suite-5.log`, PDFIUM_LIB tuyệt đối, TMPDIR=/var/tmp). Fail duy nhất là `compare_one_word_changed_on_page_two` (M21) — lỗi `PdfiumLibraryBindingsAlreadyInitialized` (PDFium chỉ init được 1 lần/process, race khi chạy song song trong cùng binary); chạy lẻ 1 test đó thì PASS (log `~/workspace/.tmp-light/m22-m21-rerun.log`) nên là flake, không phải lỗi M22. Engine M22: **17/17** (`crates/pdf-core/tests/m22.rs` — SVG vector/text/ảnh/chọn trang, ký số PFX + PEM + visible mark + sai mật khẩu + hết hạn + thiếu chứng chỉ + đã ký + validate/tamper, redact metadata, sign-request, drag maths). Kittest M22: **6/6** (`crates/app/tests/kittest_m22.rs` — SVG run + chặn selection xấu, digisign run + validate Valid + tên signer, chặn khi thiếu chứng chỉ, redact metadata, kéo-thả chữ ký). App lib: **84/84**. Sau khi khôi phục từ diff đã lưu (xem Điểm 9d) đã chạy lại trio lib + engine m22 + kittest m22: **84 + 17 + 6, toàn bộ PASS** (log `~/workspace/.tmp-light/m22-postfmt-trio.log`). Lịch sử chạy: lần 1 (log `/tmp/m22_full_test1.log`, đã mất do VM restart 9/12 19:09) 5 fail — 3 đã sửa ở Điểm 9 (a)(b)(c) + 2 flake chaining/merge (xanh ở lần 5); lần 3 (28 fail) toàn do VM restart làm mất `mesa-vulkan-drivers` + `tesseract-ocr` giữa chừng (kittest \"No adapter found\", OCR \"tesseract is not installed\") — đã cài lại (mesa 25.2.8, tesseract 5.3.4, libgif7) rồi chạy lại; lần 4 bị VM restart giết sau 25 binary, fail duy nhất `chaining_after_watermark` (flake, xanh ở lần 5 — M20 đã ghi nhận test này flake). Tổng cộng VM restart 3 lần trong lúc hoàn thiện M22 (19:09, ~20:11, ~20:44 9/12).
- **Điểm 11 — Windows build (vpk 1.2.161, cross-compile MinGW GCC 13-win32, .NET 8.0.428).** exe `pdf-all-in-one-247.exe` 29.669.434 B, SHA-256 `5346f17ba2b9dc0a126b925a2ab92ce14d94fa26e14b277acc4067df74ddc2bd`; Setup.exe 42.130.130 B, SHA-256 `ddf3306843d0729ebee2473a5dd85b769999a0df04d25c3e07e2bd906d860981`; nupkg 34.616.018 B, SHA-256 `fe18bed3fb2185b4286c6f55f564bf9a752e9fdd4b6de793c28764538f17805e`; Portable zip 34.614.957 B, SHA-256 `c521212c158bc7f7b5c4f226d48f783e4d7bd9186b96abc2e90213f495fa9613`. PE Subsystem = 2 (Windows GUI) cho cả exe lẫn Setup.exe (đọc PE header). Nupkg đã verify: pdfium.dll (7.586.816 B, SHA-256 `4b0dec92555d69437bef0df37be630181ab3e83a6823ca264ede355a4f2ef994`) + exe + tesseract (26 DLL + tessdata eng/osd) trong nupkg khớp hash file stage. Installer UNSIGNED (spec 8.3). Build đầy đủ trước commit rồi pack lại `--skip-build` sau commit để BUILD-INFO ghi đúng commit mới; hash exe/nupkg/Setup không đổi sau repack.
- **Điểm 12 — Bảo mật.** Quét secret bằng skill `upload-security-audit` (rg `api_key|secret|token|password|passwd|bearer|private_key|AKIA|sk-|ghp_|github_pat_|xox-|BEGIN … PRIVATE KEY` trên toàn bộ diff + 3 file mới) — kết quả: **sạch**. Các hit `password` đều là tên field/label/comment của luồng mật khẩu chứng chỉ (chỉ giữ trong bộ nhớ, ô masked, không lưu); `test1234` chỉ là mật khẩu chứng chỉ test tự sinh trong test (cùng loại với `test-password` của M20, không phải credential thật); `SECRET-*` là chuỗi fixture metadata để test kiểm tra đã xóa; các hit `PrivateKey` đều là tên type RustCrypto (`rsa::PrivateKey`, `DecodePrivateKey`), không có giá trị key nào. Không có `.env` trong lịch sử git. **Audit Cloudflare 6 phase đầy đủ chưa chạy** (cần main chat) — ghi rõ ở đây.
- **Điểm 13 — Bằng chứng.** `~/workspace/your_files/PDF-M11-test-evidence/M22/` (README.md tóm tắt, 9 file + README): m22-svg-panel.png + m22-svg-page1.svg (SVG trang 1 thật, có `<text>`), m22-digisign-panel.png + m22-signature-report.txt (Valid, Test Signer) + m22-signed-output.png, m22-validate-panel.png, m22-redact-metadata-panel.png, m22-sign-drag-panel.png + m22-sign-drag-output.png. Ảnh bằng chứng chính: m22-svg-page1.svg (SVG), m22-signature-report.txt (ký số), m22-sign-drag-output.png (kéo-thả).

## 2026-12-09 — M21: Security/advanced tools — Redact, Compare, Repair, Scan to PDF, Edit, Sign (lệnh boss 9/12 18:33)

- **Lệnh boss 9/12 18:33 (main chat, qua coordinator):** \"làm M21 đi em\" — milestone cuối của kế hoạch M17–M21. App từ 34 lên **38 tool**. CHỈ M21, không code M22, không code AI (AI đã loại khỏi v1 theo quyết định boss 4/12), không động nhóm Office đã xong ở M20.
- **Điểm 1 — Redact (T-SEC-11, mới).** Tìm text để redact + tìm nhanh Phone/Email (finder viết tay, không regex) + vẽ vùng bằng tay (mm từ góc trên-trái trang, đổi sang điểm khi bấm Add) + redact cả trang + xem lại trước khi chốt (nút Preview matches). **Xóa thật:** text khớp được thay bằng khoảng trắng trong content stream (giữ nguyên encoding WinAnsi/UTF-16BE), phủ đen lên vùng khớp; ảnh XObject nằm trọn trong vùng redact bị gỡ khỏi content stream + Resources; stream content cũ bị xóa khỏi document (không để lại bản sao mồ côi chứa text nhạy cảm). Text trong vùng vẽ tay không khớp được content string thì chỉ phủ đen và được ghi rõ trong `painted_only` của note kết quả — không bao giờ tự nhận đã xóa. Smart redact (AI, Premium) KHÔNG làm.
- **Điểm 2 — Compare PDF (T-VEW-02, mới).** 2 file OLD/NEW (file đầu = cũ, file sau = mới, đổi thứ tự bằng nút ^/v trên danh sách file) + chế độ xem Side-by-side / Content Overlay + Scroll sync (UI) + danh sách thay đổi (bấm vào từng mục để nhảy tới vị trí — UI) + Download Report (file báo cáo). So sánh theo cặp trang theo vị trí; diff dòng bằng LCS (chuẩn hóa whitespace); diff hình ảnh ở 100 dpi, dung sai kênh 12; trang được tính là khác khi diff% ≥ ngưỡng (sensitivity 50 → 1,0%) HOẶC bất kỳ ô 24 px nào đổi mạnh (>10% pixel trong ô). Ghi 2 output: `<stem>-compare.pdf` (trang tóm tắt + một trang side-by-side/overlay cho mỗi cặp khác, hộp đỏ quanh ô đổi) và `<stem>-compare-report.txt`. Không sửa file đầu vào. Trang thêm/bớt được báo theo đúng quy tắc spec §7.
- **Điểm 3 — Repair PDF (T-CMP-13, mới).** Không có tùy chọn — chỉ cần \"chạy được\": mở file PDF hỏng, sửa/xây lại cấu trúc hỏng (xref...), xuất file mở được. Chiến lược theo thứ tự: (1) cắt rác trước `%PDF-` / sau `%%EOF` cuối rồi load + lưu lại (xây lại xref); (2) xây lại bảng xref từ offset `N G obj` quét được + `/Root` từ trailer; (3) **salvage từ byte thô:** quét object hoàn chỉnh, tổng hợp catalog + Pages root mới (catalog gốc thường nằm sau điểm cắt), giữ trang nào còn đọc được, báo `pages_lost`. Output được kiểm chứng là mở được; input không cứu được (vd byte ngẫu nhiên) thì báo lỗi, không xuất file.
- **Điểm 4 — Scan to PDF (T-C2P-35, mới).** Khổ giấy Fit/A4/US Letter + sắp xếp/xoay ảnh + tạo PDF từ ảnh (dùng lại engine Images-to-PDF của M18). **Giới hạn trung thực: tích hợp máy quét phần cứng thật (WIA/TWAIN) CHƯA làm** — môi trường build/sandbox Linux hiện tại không có máy quét để test; panel ghi rõ điều này (\u201cScans come from image files here — a hardware scanner (WIA/TWAIN) is not connected in this version.\u201d) và không giả vờ quét được. Luồng quét bằng điện thoại qua QR của iLovePDF cũng chưa khảo sát được (cần live browser + điện thoại thật).
- **Điểm 5 — Edit PDF (T-EDT-01, đã có trong registry nhưng \u201cnot built yet\u201d).** CHỈ phạm vi thêm/annotate — **KHÔNG sửa text gốc** (như iLovePDF): thêm text (font/size/màu), thêm ảnh, thêm shape (chữ nhật/ellipse/đường/mũi tên), vẽ tay (pad vẽ bằng chuột, một stroke = một item), highlight (alpha 0.4), white-out (hình chữ nhật trắng đục), sắp lớp (item sau vẽ đè lên item trước — z-order theo thứ tự danh sách), xóa tất cả nội dung đã thêm, điền form có sẵn (nút Detect form fields liệt kê field text của AcroForm). Nội dung thêm vào được ghi thành content stream mới; content gốc không bao giờ bị viết lại. Nút Run đổi từ \u201cOpen Editor\u201d thành \u201cEdit PDF\u201d (registry + i18n EN/AR/DE) vì nút này giờ chạy thật job edit.
- **Điểm 6 — Sign PDF (T-EDT-07, đã có trong registry nhưng chưa implement).** Chữ ký hiển thị: Type (gõ tên + font viết tay Script/Cursive/Print) / Draw (vẽ bằng chuột trên pad) / Upload (up ảnh chữ ký) + màu chữ ký + đặt lên trang (trang + X/Y/rộng mm — kéo-thả trên preview chưa làm, vị trí nhập bằng số) + trường Name/Initials/Date/Text. Panel + note kết quả ghi rõ đây chỉ là chữ ký hiển thị, **không phải chữ ký số mật mã**. Invite others + Digital Signature X.509 (T-SEC-08) KHÔNG làm trong M21.
- **Điểm 7 — AI: KHÔNG LÀM.** Không code tính năng AI nào (quyết định boss 4/12).
- **Điểm 8 — Kiểm thử.** Full suite: **468 pass / 0 fail** (`cargo test --workspace --no-fail-fast`, log `/tmp/m21_full_test4.log`, PDFIUM_LIB tuyệt đối, TMPDIR=/var/tmp). Engine M21: 23/23 (`crates/pdf-core/tests/m21.rs`). Kittest M21: 9/9 (`crates/app/tests/kittest_m21.rs` — panel + run từng tool, redact kiểm tra text nhạy cảm không còn trong byte file, compare kiểm tra overlay + report, repair kiểm tra file hỏng mở lại được, scan kiểm tra ảnh thành 1 trang A4, edit kiểm tra text thêm có mặt + text gốc còn nguyên, sign kiểm tra text chữ ký có mặt; cộng 3 test chặn run khi chưa có việc để làm). Bằng chứng: `~/workspace/your_files/PDF-M11-test-evidence/M21/` (panel + output từng tool, README.md tóm tắt; đã tự xem bằng mắt 8 ảnh: redact/compare/edit/sign/scan/repair panel + redact output + compare overlay). Sửa kèm trong kỳ này (để suite xanh): (a) test `is_implemented_…_in_m9` bỏ T-EDT-01 khỏi danh sách \u201ckhông được implement\u201d (M21 đã implement Edit); (b) `click_header_into_view` (kittest_m11d, kittest_m11d_ui_evidence) chỉ bấm header khi nó đã đứng yên — trang dài thêm 4 tool làm header cuối cần scroll ngay trước khi bấm, bấm giữa lúc scroll animation đang chạy thì click trượt (Edit & Secure ở 1920×1080 chỉ render 30/38 card); (c) `scroll_down` (kittest_m18) chờ animation lắng xuống trước khi bấm nút Continue (chaining Compress → Protect flake); (d) `split_runs_in_m8` chờ panel Split sẵn sàng trước khi start_run (range mặc định chỉ được áp khi metadata worker báo số trang, gọi start_run sau 1 step thì flake dưới tải song song).
- **Điểm 9 — Windows build (vpk 1.2.161, cross-compile MinGW GCC 13-win32, .NET 8.0.428).** exe `pdf-all-in-one-247.exe` 28.223.934 B, SHA-256 `cf4d6d141c89883906b321b67a21cd77c328061be2bc932e294af2998674ff1f`; Setup.exe 41.537.313 B, SHA-256 `4414d9c730b9cfbb206dc27c3bb51d4729abb864a2056c433f9089f8ea31dc03`; nupkg 34.023.201 B, SHA-256 `65e32e74ce29e2f1f0725208b3e235ae83fb322966712435254e9c1aee821e14`; Portable zip 34.022.140 B. Nupkg đã verify: pdfium.dll + exe + tesseract trong nupkg khớp hash file stage. Installer UNSIGNED (spec 8.3). Build trước commit rồi pack lại `--skip-build` sau commit để BUILD-INFO ghi đúng commit mới; hash exe/nupkg/Setup không đổi sau repack.
- **Điểm 10 — Chưa làm + lý do.** (a) Tích hợp máy quét phần cứng WIA/TWAIN: không có máy quét trên máy build/sandbox Linux để test (xem Điểm 4). (b) Digital Signature X.509 (T-SEC-08) + Invite others: ngoài phạm vi M21 (chữ ký hiển thị đã xong). (c) Smart redact (AI, Premium): AI đã loại khỏi v1. (d) Sửa text gốc trong Edit: ngoài phạm vi — Edit chỉ thêm/annotate như iLovePDF. (e) Kéo-thả vị trí chữ ký trên preview: vị trí nhập bằng trang + X/Y/rộng (mm) thay vì kéo-thả. (f) Redact metadata của document: redact chỉ xử lý content stream của trang, không đụng metadata. (g) Audit Cloudflare 6 phase đầy đủ: chưa chạy — cần main chat.

## 2026-12-09 — M20: Office tools (PDF ↔ Word/Excel/PowerPoint), PDF to PDF/A, HTML to PDF (lệnh boss 9/12 16:21)

- **Lệnh boss 9/12 16:21 (main chat):** \"Làm M20 đi em\" — engine Office chốt **phương án A — bundle LibreOffice headless, tải về lần đầu dùng** (không nhúng sẵn ~300–400 MB vào installer). CHỈ M20, không code M21, không làm Edit/Sign/PDF to SVG.
- **Điểm 1 — Engine Office `crates/pdf-core/src/office.rs`.** **Phiên bản pin: LibreOffice 25.8.7** — MSI Windows `LibreOffice_25.8.7_Win_x86-64.msi`, URL `https://download.documentfoundation.org/libreoffice/stable/25.8.7/win/x86_64/LibreOffice_25.8.7_Win_x86-64.msi`, **366.170.112 byte (~349,2 MiB)**, SHA-256 `ecdb65e76f5e91dc198b8c8dce5b5d6e1eb12fea6023553e52b591afd10b619d` (lấy từ file `.sha256` cạnh MSI trên server ngày 9/12/2026; đường 24.2.7 đã không còn trên server — 404). Tìm binary theo thứ tự: biến môi trường `PDF_ALL_IN_ONE_OFFICE_BIN` → thư mục bundle `<data>/engines/libreoffice/program/soffice[.exe]` → PATH (`soffice`, `libreoffice`) → đường cài Windows quen thuộc (`C:\Program Files\LibreOffice\program\soffice.exe`, cả `(x86)` và ổ `D:`). Mỗi lần chạy LO dùng profile tạm riêng qua `-env:UserInstallation=file:///<tmpdir>/lo-profile` (một tham số duy nhất có dấu `=`, không tách hai tham số) để các run song song không tranh lock profile; tiến trình con chạy có thể hủy (poll `try_wait`, kill khi hủy) và ẩn cửa sổ console trên Windows.
- **Điểm 2 — Tải lần đầu (first-use download).** Không tự tải lén: người dùng bấm Download trên panel engine (trang tool Office + Settings) mới bắt đầu; panel ghi rõ dung lượng cần tải (~349,2 MiB) trước khi bấm; tiến độ hiện theo byte file đang tăng (luồng watcher poll kích thước file); tải bằng `curl` hệ thống (`curl.exe` có sẵn từ Windows 10 1803+, trên Linux là `curl` trên PATH; `-L --fail --max-time 3600`); xong thì kiểm tra đúng kích thước kỳ vọng + SHA-256, sai thì xóa file dở và báo lỗi rõ ràng để thử lại; trên Windows cài bằng `msiexec /i … /qn /norestart`. Trong khi chưa có engine, mọi tool Office cần LO + HTML to PDF bị chặn run kèm lý do rõ ràng. **Kiểm tra cập nhật:** chỉ tải danh sách stable từ server rồi báo phiên bản stable mới nhất — không tự cập nhật lén, user biết rồi mới quyết tải bản mới.
- **Điểm 3 — Giấy phép LGPL/MPL.** LibreOffice dùng theo MPL-2.0/LGPLv3+: app kèm đầy đủ file giấy phép trong `third-party/libreoffice/` (MPL-2.0.txt, LGPL-3.0.txt, LIBREOFFICE-NOTICE.txt — ghi rõ phiên bản pin, URL/kích thước/SHA-256, cơ chế tải-lần-đầu-rồi-offline, nguồn tại libreoffice.org / git.libreoffice.org) và script build Windows stage cả 3 file vào `THIRD-PARTY-LICENSES/` của installer; panel engine hiển thị đường dẫn giấy phép. Font Liberation nhúng cho PDF/A kèm `LICENSE-Liberation.txt` (SIL OFL 1.1) + `crates/pdf-core/third-party/README.md` ghi nguồn; ICC sRGB kèm `LICENSE-sRGB-icc.txt` (zlib/libpng). Không xóa giấy phép nào.
- **Điểm 4 — PDF → Word / PowerPoint qua LibreOffice (đã đo thật trên VM, LO 24.2.7.2).** PDF → Word dùng `--infilter=writer_pdf_import` + `docx:"MS Word 2007 XML"` — ra OOXML thật (`word/document.xml` chứa đúng text fixture). **Bẫy đã đo:** import Draw mặc định + `docx:writer8` viết file **ODF Drawing đội lốt `.docx`** — không bao giờ dùng; `docx:"MS Word 2007 XML"` không có Writer infilter thì lỗi store 0xc10. PDF → PowerPoint dùng `--infilter=impress_pdf_import` + `pptx` — OOXML thật (`ppt/slides/slide1.xml` chứa text). Sau mỗi lần chuyển, app kiểm tra central directory của ZIP output có `word/document.xml` (docx) / `ppt/presentation.xml` (pptx) rồi mới giao file cho user — không giao file đội lốt. **PDF → Excel KHÔNG có đường LibreOffice:** `calc_pdf_import` không tồn tại (Unspecified Application Error), Draw → xlsx báo \"no export filter\". Quyết định: PDF → Excel làm bằng Rust thuần — trích text từng trang bằng PDFium rồi viết `.xlsx` tối thiểu bằng ZIP writer tự viết (stored entry, CRC-32 tay, không thêm dependency); layout One sheet (mọi trang vào một sheet, dòng tiêu đề `Page N` trước mỗi trang) / Multiple sheets (một sheet mỗi trang). Chỉ trích text, không tái tạo bảng — ghi rõ giới hạn này. Office → PDF (docx/xlsx/pptx và cả legacy doc/xls/ppt) dùng convert headless thường (`writer_pdf_Export` / `calc_pdf_Export`), đã đo thật.
- **Điểm 5 — PDF to PDF/A bằng Rust thuần `crates/pdf-core/src/pdfa.rs` (KHÔNG dùng LibreOffice).** Đã đo: `soffice --convert-to "pdf:writer_pdf_Export:SelectPdfVersion=1"` (cả cách viết filter draw/impress lẫn macro Basic qua FilterData) đều ra PDF 1.7 thường, **không có XMP metadata stream, không có marker `pdfaid`** — đường này sẽ gắn nhãn sai PDF thường thành PDF/A nên không ship. Engine Rust: từ chối input mã hóa; strip JavaScript actions + XFA; strip embedded file ở part 1–2, giữ ở part 3; nhúng mọi font Type1/TrueType chưa nhúng bằng cách thay bằng face Liberation tương đương metric (width tính từ TTF: `cmap` format 4/12 + `hmtx`, scale về 1000 unit) kèm ToUnicode CMap WinAnsi tự sinh; thêm sRGB OutputIntent (ICC vendored) + XMP stream có `pdfaid:part`/`pdfaid:conformance`; đặt ngôn ngữ tài liệu `en-US` nếu thiếu; mở lại và verify (Metadata + OutputIntents có mặt, mọi font đã nhúng, XMP chứa đúng `pdfaid:part`) rồi mới báo thành công. Part 1 cấm transparency (ExtGState `/CA` hoặc `/ca` < 1, hoặc `/SMask` thì fail mức đó). Mức `u` yêu cầu ToUnicode trên mọi font (tự sinh cho font WinAnsi). Mức `a` yêu cầu input đã được tag sẵn (StructTreeRoot + `/Marked true`) — giữ cấu trúc, không bịa cấu trúc. Bậc hạ (downgrade) `3a → 3u → 3b → 2a → 2u → 2b → 1a → 1b`; kết quả ghi rõ mức thực tế đã tạo + lý do. **Giới hạn ghi rõ: chưa validate bằng veraPDF (không có veraPDF trên máy này); chỉ font lưu dạng indirect object mới được viết lại; font CID-keyed (Type0) không có chương trình nhúng thì fail kèm lý do rõ ràng.**
- **Điểm 6 — HTML to PDF qua LibreOffice Writer/Web import (đã đo thật).** Nguồn: URL (tải bằng curl vào file tạm) / file HTML / dán HTML (ghi file tạm); runner luôn nhận một file HTML. Tùy chọn: khổ giấy A3/A4/A5/Letter (mặc định A4), hướng Portrait/Landscape, lề None/Small 10 mm/Big 25 mm, single long page (mặc định bật). **Đã đo:** `@page` với kích thước mm tường minh được LO tôn trọng (A5 148×210 mm → MediaBox 419,556×595,304 pt; lề 25 mm → text bắt đầu xMin 70,95 pt) còn tên khổ (`A5`) bị bỏ qua (rơi về A4, dù `landscape` vẫn được tôn trọng) — nên app chèn `@page { size: Wmm Hmm; margin: Mmm;}` bằng mm tường minh. Single long page làm hai lượt: chuyển paged trước để đếm số trang, rồi render lại với chiều cao trang = số trang × chiều cao trang, trần 6000 mm (giới hạn tối đa của LibreOffice Writer). **Viewport (1200/1920/1440/768/320 px) KHÔNG làm:** LO render dạng tài liệu, không có viewport trình duyệt — ghi rõ lý do. **Chặn quảng cáo/pop-up KHÔNG làm:** LO import không chạy script nên quảng cáo/pop-up bằng script không bao giờ render — ghi rõ lý do.
- **Điểm 7 — Tùy chọn OCR cho PDF → Office.** PDF to Word/Excel/PowerPoint có toggle OCR: bật thì chạy engine OCR có sẵn trước (`ocr_pdf`, tiếng Anh, 300 dpi) để thêm lớp text tìm kiếm được rồi mới chuyển — đã nối thật ra runner, không phải tùy chọn trưng bày. Thiếu Tesseract thì pre-pass OCR fail kèm lỗi engine-unavailable rõ ràng. Word/Excel/PowerPoint → PDF không có tùy chọn (theo khảo sát).
- **Điểm 8 — Registry 28 → 34 tool.** Thêm 6 mục: T-CFP-08 (PDF to Excel), T-CFP-16 (PDF to PowerPoint), T-C2P-02 (Excel to PDF), T-C2P-03 (PowerPoint to PDF), T-CMP-08 (PDF to PDF/A), T-C2P-34 (HTML to PDF); T-CFP-07 (PDF to Word) và T-C2P-01 (Word to PDF) đã có sẵn trong registry, giờ mới được implement. **Hai ID mới ngoài inventory** (inventory không có tool PDF-to-PowerPoint và không có tool HTML): T-CFP-16 cho PDF to PowerPoint, T-C2P-34 cho HTML to PDF — ghi rõ ở đây. Panel Office dùng chung cho trang tool + Settings (trạng thái engine, nút Download + tiến độ + Cancel, kiểm tra cập nhật). Chaining: sau Word → PDF gợi ý Compress/Protect/Split; sau PDF → Word gợi ý Word → PDF (theo đuôi output, chỉ gợi tool đã build). i18n: AppStrings 231 → 270 trường, JobStrings 50 → 69 trường, bảng ToolText 28 → 34 mục, đủ EN/AR/DE.
- **Test (full suite `cargo test --workspace --no-fail-fast`, log `~/workspace/.tmp-light/m20-full-suite-2.log`, exit 0): 436 passed, 0 failed, 49 target.** Trong đó `crates/pdf-core/tests/office_m20.rs` 21/21 (chuyển thật qua LO: docx/pptx OOXML + text, xlsx text + layout, Office → PDF, HTML `@page` mm + single long page, download verify size/SHA-256 + lỗi mạng, chặn khi thiếu engine), `crates/pdf-core/tests/pdfa_m20.rs` 9/9 (8 mức + downgrade + từ chối font Type0 chưa nhúng), `crates/app` lib tests M20: 8 job test mới (chạy thật qua runner + guard thiếu engine + guard hai input + hậu tố tên output), kittest M20: 9 test (`crates/app/tests/kittest_m20.rs` — panel Office sẵn sàng + panel tải lần đầu khi thiếu engine, run thật Word/Excel/PowerPoint/PDF-A/HTML file/paste, chaining Word → PDF → Compress) + bằng chứng màn hình trong `~/workspace/your_files/PDF-M11-test-evidence/M20/` (panel Office, panel tải lần đầu, panel PDF/A, panel HTML, output PDF/A + HTML render, chaining). Lần chạy full suite đầu (287 passed / 7 failed) lộ 3 assert đếm tool còn 28 trong `kittest_m11d.rs:187`, `kittest_m11d_ui_evidence.rs:394`, `kittest_m12.rs:313` (message đã ghi 34 nhưng giá trị kỳ vọng còn 28) + 2 test Settings panic vì chuỗi `office_licence_note` dùng ký tự `→` (U+2192 không có trong font bundle — xem FONT COVERAGE trong `app.rs`) — cả 5 đã sửa (đếm về 34, `→`/`←` thành `>`); 2 fail còn lại (`chaining_after_watermark`, `split_runs_in_m8`) là flake kittest, chạy lại lẻ đều xanh. Giữa hai lần chạy, VM restart làm mất `mesa-vulkan-drivers` + `tesseract` (kittest panic "No adapter found") — đã cài lại bằng apt (`mesa-vulkan-drivers` 25.2.8, `tesseract-ocr` 5.3.4) rồi chạy lại.
- **Build Windows (9/12 10:52, log `~/workspace/.tmp-light/m20-build.log`):** exe 27.847.877 byte, SHA-256 `91b0356faa60d365dd653ca596cdebba003b41a5c7c7f9bc5075408ab13ffd49`; Setup.exe 41.376.333 byte, SHA-256 `c0bca3c07ba780eb8833c7f0e3ea55270ef99c6ad68f00186e7b0ae108bf1657`; nupkg 33.862.221 byte, SHA-256 `fbb7dd1d8e2865858d26a78722c2671263ea4aca39ceb18d624e6c64d084f901`; PE Subsystem = 2 (Windows GUI); nupkg đã verify pdfium.dll + exe + tesseract khớp hash stage; installer unsigned như mọi milestone (boss quyết không mua OV). Build lần đầu fail vì `install_office_msi` thiếu trong `pub use` của `pdf-core/src/lib.rs` (Linux check không bắt được do call site bị cfg-out trên Linux) — đã thêm re-export có `#[cfg(target_os = "windows")]` rồi build lại xanh. Licence LibreOffice đã stage vào `THIRD-PARTY-LICENSES/` của installer (MPL-2.0.txt, LGPL-3.0.txt, LIBREOFFICE-NOTICE.txt).
- **Bảo mật:** quét secret bằng skill `upload-security-audit` (rg key/token/password/private key + pattern secret cứng trên toàn bộ diff + file test mới) + scoped review trên đúng diff — kết quả: **sạch**. Hit duy nhất là `"test-password"` trong `pdfa_m20.rs` — mật khẩu giả dùng để mã hóa fixture test ngay trong test đó, không phải credential thật; các hit `WrongPassword` trong `job.rs` là đường xử lý lỗi có sẵn, không chứa giá trị. Không có key/token/API key/private key nào trong diff. **Audit Cloudflare 6 phase đầy đủ chưa chạy** (cần main chat) — ghi rõ ở đây.
- **Quyết định của team (ghi rõ vì không đo được giá trị iLovePDF từ quan sát công khai):** mọi mức số liệu LO đều đo thật trên VM (ghi ở Điểm 4–6), không suy từ iLovePDF; PDF → Excel bằng Rust thuần là quyết định kỹ thuật sau khi đo LO không có đường import (Điểm 4); PDF/A bằng Rust thuần sau khi đo LO export không gắn marker (Điểm 5).

## 2026-12-09 — M19: Watermark, Page Numbers, Delete/Extract Pages, Crop, Header & Footer (lệnh boss 9/12 14:54)

- **Lệnh boss 9/12 14:54 (main chat):** "Làm tiếp M19 đi em" — làm M19 theo đúng thứ tự đã duyệt trong `ILOVEPDF-GAP-TABLE.md` §3. CHỈ M19, không code M20/M21, không code nhóm Office.
- **Điểm 1 — Engine đóng dấu mới `crates/pdf-core/src/stamp.rs`.** Module chung cho Watermark / Page Numbers / Header & Footer: vẽ bằng content stream lopdf (font base-14, không nhúng font ngoài) + ExtGState `/ca`+`/CA` cho opacity + ma trận `cm` cho xoay; layer Over = append content stream, Under = prepend, nội dung gốc không bao giờ bị viết lại; Resources được promote (dict trực tiếp → indirect) rồi đăng ký Font/ExtGState/XObject theo từng trang bằng tên không trùng (`F-WM`, `GS-WM`, `Im-WM`, `F-PN`, `GS-PN`, `F-HF`). Text mã hóa WinAnsi (cùng mapping với `ocr.rs`); ký tự không có trong WinAnsi thì fail run kèm lý do rõ ràng thay vì thay thế lặng. Chiều rộng text để căn giữa là ước lượng (0,5 em/ký tự Helvetica/Times, 0,6 em Courier, 0,278 em khoảng trắng) — test chỉ assert có mặt/đúng phía căn, không assert tọa độ điểm chính xác. Tọa độ đóng dấu dùng box chưa xoay của trang (CropBox nếu có, không thì MediaBox); tương tác với `/Rotate` 90°/270° đã lưu không được spec định nghĩa nên không cam kết.
- **Điểm 2 — Watermark (T-EDT-04, 13 tùy chọn).** Loại Text/Image; text; font; cỡ chữ; màu chữ; màu nền; đổ bóng; opacity 10–100% (mặc định 30% theo spec); transparency preset No/75%/50%/25% (preset % CHÍNH LÀ opacity, 25% mờ nhất); vị trí lưới 3×3 + Mosaic (lát kín trang, bước ngang = rộng + 72 pt, bước dọc = cao×2 + 24 pt, hàng lẻ lệch nửa bước); góc xoay 0°/45°/90°/180°/270° (mặc định text 45°, image 0°); layer trên/dưới nội dung; phạm vi All / range / first only / all but first. Text rỗng (Text) hoặc chưa chọn ảnh (Image) thì chặn run + báo rõ. Ảnh watermark rộng 50% khổ trang theo spec, giữ tỉ lệ. **Quyết định của team (ghi rõ vì không đo được giá trị iLovePDF từ quan sát công khai): map font iLovePDF sang base-14 — Arial/Verdana/Impact → Helvetica, Times New Roman → Times-Roman, Courier → Courier** (không nhúng font ngoài); text dài quá 90% khổ trang thì thu nhỏ cho vừa (spec §4.6). Panel có nút chọn ảnh (picker native, `dialogs::pick_image_file_async`).
- **Điểm 3 — Page Numbers (T-ORG-25, 14 tùy chọn).** Single/Facing pages; trang đầu là bìa (bật thì trang 1 không đánh số và không tiêu số); vị trí trên/dưới × trái/giữa/phải; lề Small/Recommended/Big; phạm vi trang; số bắt đầu (mặc định 1); định dạng chỉ số / "Page {n}" / "Page {n} of {p}" / Custom với placeholder `{n}`; text tùy chỉnh (chỉ khi Custom, trống thì chặn run); font (map base-14 như Watermark); cỡ chữ; màu chữ; màu nền; đổ bóng; opacity. **Quyết định của team (ghi rõ vì không đo được giá trị iLovePDF từ quan sát công khai): lề Small 36 pt / Recommended 54 pt / Big 72 pt; cỡ chữ Small 10 pt / Medium 12 pt / Large 16 pt (cùng mức dùng cho Header & Footer); Facing thì trái/phải đảo chiều ở trang chẵn** (khảo sát chỉ nói chẵn/lẻ nằm ở hai phía đối nhau, không nói phía nào là phía nào).
- **Điểm 4 — Delete Pages (T-ORG-06).** Ô nhập khoảng "1-3, 5" + validate (`PageSelection::parse` có sẵn); run bị disable khi chưa chọn trang hoặc khi chọn hết tất cả các trang (kiểm tra cả ở `options_ready` khi đã biết số trang lẫn ở `start_run` bằng `open_and_validate` — xóa hết là lỗi trước khi ghi). Engine tái dùng `OrganizePlan` (trang còn lại giữ nguyên thứ tự, nội dung, kích thước, xoay).
- **Điểm 5 — Extract Pages (T-ORG-05).** Ô nhập khoảng + 2 chế độ: 1 file chứa tất cả trang đã chọn (theo thứ tự trong tài liệu) hoặc mỗi trang 1 file (part 2 trở đi tên `<stem> (<n>).pdf` theo `split_part_name` có sẵn); khoảng chồng lấn chỉ lấy mỗi trang 1 lần (`dedupe_pages_sorted` mới trong `pages.rs`); run bị disable khi chưa chọn trang. Engine tái dùng `extract_pages` (split) có sẵn.
- **Điểm 6 — Crop (T-EDT-03).** Cắt lề thật bằng cách set CropBox (giữ MediaBox, nội dung ngoài vùng giữ lại chỉ bị ẩn chứ không xóa — spec rule 5); ô nhập lề trên/dưới/trái/phải theo mm (mặc định 0 = chưa cắt cho tới khi user định nghĩa, theo spec); cùng 1 crop cho mọi trang đã chọn; crop làm chiều rộng/cao còn 0 thì chặn run + báo rõ (`crop_check` kiểm tra theo đúng khổ từng trang đã chọn, chạy ở `start_run` trước khi ghi). **KHÔNG làm trong M19 (ghi rõ): crop khác nhau từng trang — để milestone sau.** Test vector spec: A4 crop 20 mm 4 phía → CropBox nhỏ đi 40 mm mỗi chiều (kiểm chứng trong test bằng Letter 612×792 pt: CropBox [56,69, 56,69, 555,31, 735,31]).
- **Điểm 7 — Header & Footer (T-EDT-06).** Ô nhập header text + footer text (ít nhất 1 ô phải có, không thì chặn run); placeholder `{n}` số trang và `{p}` tổng số trang (spec §17 chưa chốt — chọn theo đúng placeholder của định dạng Custom bên Page Numbers, ghi rõ); vị trí header (trên-trái/giữa/phải) + footer (dưới-trái/giữa/phải); cỡ chữ Small/Medium/Large (10/12/16 pt như Page Numbers); màu chữ (mặc định đen); lề từ mép 10 mm mặc định; chọn trang; toggle Different first page (bật thì trang đầu không có header/footer — chỉ bản "bỏ qua trang đầu", bản "text khác cho trang đầu" chưa được spec chốt nên không làm).
- **Điểm 8 — Registry + i18n + chaining.** 6 Tool entry mới (category đúng ui-spec §2.7: Watermark/Crop/Header & Footer = Edit & Annotate; Page Numbers/Delete/Extract = Organize Pages; mỗi tool ≥3 synonym gồm tiếng Việt; `input_types`/`output_types` ["pdf"], `min_files` 1, `max_files` 1). `AppStrings` 154 → 231 trường (thêm 77: 76 cho 6 tool + `bad_color` dùng chung cho 3 panel đóng dấu); `JobStrings` 38 → 50 trường (mỗi tool 1 cặp needs_one/exactly_one); ToolText 22 → 28 tool. Ngoại lệ chuỗi giống nhau giữa các ngôn ngữ: "A4"/"US Letter" (cũ), "Normal" giống tiếng Đức (M18) — không thêm ngoại lệ mới (chuỗi "75%"/"0°" và tên font "Arial" không phải trường i18n mà build bằng `format!`). Home/Browse giờ render 28 tool (3 test kittest cập nhật 22 → 28) + test search theo category cập nhật danh sách Organize Pages (thêm T-ORG-25, T-ORG-06, T-ORG-05). Chaining: sau Watermark/Page Numbers → Protect, Compress; sau Delete/Extract/Crop/Header & Footer → Compress, Protect, Merge (chỉ tool ĐÃ build).
- **Không làm trong M19 (ghi rõ):** crop khác nhau từng trang (xem Điểm 6); Add Page Labels (T-ORG-26) + Bates Numbering (T-ORG-27) — để sau.
- **Test mới (34 test, M18: 355 → M19: 389):** `crates/pdf-core/tests/stamp_m19.rs` (25: watermark text hiện trên trang + text gốc vẫn selectable + opacity qua ExtGState `ca=0.3` + xoay 45° → `0.7071` trong ma trận + mosaic ≥4 lần xuất hiện + layer under = stream đầu / over = stream cuối + text rỗng / thiếu ảnh fail không ghi file + watermark ảnh (PNG sinh trong test) → XObject + `Do` + scope FirstOnly/AllButFirst + map font + parse màu hex; page numbers bắt đầu từ 10 ở trang 2–4, bìa không tiêu số, "Page {n} of {p}" + Custom, custom rỗng fail, facing đảo trái/phải ở trang chẵn (đọc tọa độ `Tm`), top + Big margin; `dedupe_pages_sorted`; delete 5 trang trừ 2–3 → 1,4,5 đúng thứ tự + xóa hết lỗi; extract 1 file + dedup + rỗng fail; crop A4 20 mm → CropBox ≈481,6×728,6 pt, MediaBox nguyên, text còn; crop 0 chiều bị `crop_check` và `crop_pdf` từ chối không ghi file; crop chỉ trang 2; header/footer `{n}`/`{p}`, cả 2 ô trống fail, different-first bỏ qua trang 1, header trái vs footer phải); `crates/app/tests/kittest_m19.rs` (9: watermark text run + chặn text rỗng; page numbers "Page {n} of {p}" + cover/start 10; delete trang 2 + chặn xóa hết; extract 1 file / mỗi trang 1 file / khoảng chồng lấn; crop 20 mm (CropBox đúng số đo, MediaBox nguyên) + chặn crop 0 chiều cao; header/footer `{n}`/`{p}` + different-first + chặn cả 2 ô trống; chaining Watermark → Protect). **Kiểm chứng:** `cargo test --workspace --no-fail-fast` (env `PDFIUM_LIB` đường dẫn TUYỆT ĐỐI, `TMPDIR=~/workspace/.tmp-light`, log `~/workspace/.tmp-light/m19-full-suite-2.log`) — lần 1: **387 pass + 2 fail** (`registry::tests::grouped_category_search_exact_prefix_typo` — kỳ vọng cũ liệt kê đúng 3 tool Organize Pages, đã sửa kỳ vọng thành 6 tool; `kittest_m18::chaining_carries_output_to_next_tool` — Protect liệt kê 0 file thay vì 1, chạy lại riêng target xanh ngay — flake do tải song song của full suite, M18 không động trong M19 ngoài 6 arm chaining mới không liên quan tới T-CMP-01); **chạy lại full suite lần 2: EXIT=0, 46 target, 389 test pass, 0 fail, 0 SKIP** (app lib 76/76, `stamp_m19` 25/25, `kittest_m19` 9/9, `kittest_m18` 6/6 — gồm chaining đã flake ở lần 1). Ảnh kiểm chứng (đã xem bằng mắt): `~/workspace/your_files/PDF-M11-test-evidence/M19/` — `m19-watermark-panel.png` (Text/DRAFT/Arial 48 pt/#808080/Transparency Custom/Opacity 30%/Centre/45°/Below/All pages), `m19-pagenumbers-panel.png` (Single/Bottom Centre/Recommended/First number 1/"Page {n} of {p}"/Arial Medium/#000000/Opacity 100%), `m19-delete-panel.png` (Pages "2"), `m19-extract-panel.png` (Pages "1, 3", One file/One file per page), `m19-crop-panel.png` (4 lề 20 mm + ghi chú cùng crop cho mọi trang), `m19-headerfooter-panel.png` (Header "Doc {n}/{p}", Footer "End", Centre, Small, #000000), `m19-watermark-output-page1.png` (chữ DRAFT xám nhạt xoay 45° giữa trang, text gốc còn nguyên), `m19-pagenumbers-output-page1.png` ("Page 1 of 3" giữa, sát mép dưới), `m19-chaining-result.png` (gợi ý "Continue with: Protect PDF") + `README.md` ở đó.
- **Bảo mật (cổng upload-security-audit):** quét `rg` trên toàn bộ diff M19 + 3 file mới (`stamp.rs`, `stamp_m19.rs`, `kittest_m19.rs`) theo pattern của skill — **0 hit** (diff M19 không chạm dòng nào chứa "password"; không có token/secret/key nào); `git log --all -- .env` trống; `.gitignore` đã có `.env`, `*.pem`, `*.key`; `git diff --check` sạch; gitleaks chưa cài trên máy (như ghi chú 5/12, `rg` là phương pháp chính). Scoped review trên đúng diff M19 (không chạy audit Cloudflare 6 phase đầy đủ — cần main chat, đã ghi rõ theo lệnh giao việc; review tay: không có network mới, không spawn tiến trình mới, không đọc env; điểm ghi file mới duy nhất là ảnh trích/render ra thư mục evidence và output user chọn; không động Office, không động Protect/Compress/OCR). Anti-REA: release profile giữ nguyên `lto = "fat"` + `codegen-units = 1`, không nhúng secret vào binary.
- **Windows build (M19, 9/12/2026, vpk 1.2.161, MinGW GCC 13-win32, rustc 1.100.1, UNSIGNED):** build đầy đủ trước commit rồi pack lại bằng `scripts/build-windows-installer.sh --skip-build` sau commit để BUILD-INFO ghi đúng commit M19 (theo cách làm M15–M18). Exe 23.233.364 B, SHA-256 `43101a701221758f226e17ffa721c8cdc4d7b0ebda2b688dfaa9714b41b64247`; **PE Subsystem = 2 (WINDOWS_GUI, kiểm chứng bằng đọc PE header của exe đã build)**; Setup.exe `com.senguyen.pdfallinone247-win-Setup.exe` 38.880.263 B, SHA-256 `21556a01a643960c13ef96de36491e5e1c0efc8cad302cc375bfd65b28a54407`; nupkg 31.366.151 B, SHA-256 `0cc8a06200fd0a9acb82f964c3d36dc339e34c787d61db1e7ac4e34a8f720836`. Verify trong `.nupkg` (script tự check, PASS): pdfium.dll 7.586.816 B SHA `4b0dec92555d69437bef0df37be630181ab3e83a6823ca264ede355a4f2ef994` khớp nguồn; exe khớp exe vừa build; tesseract.exe SHA `f2e24376…` + 26 DLL + tessdata eng `7d4322bd…` + osd `9cf5d576…` khớp nguồn vendored; LICENSE có mặt. Log build: `~/workspace/.tmp-light/m19-build.log` (build đầy đủ) + `m19-build-2.log` (pack lại sau commit). **KHÔNG cài lên máy boss lần này** — Setup.exe đã sẵn trong `dist/win-x64/`, chờ boss rảnh mới cài.
- **Lưu ý môi trường (không phải lỗi M19):** VM đã restart nên lần chạy đầu mất `mesa-vulkan-drivers` + `tesseract` (đúng bài học M14/M16 — kittest fail "No adapter found"); đã cài lại bằng apt (`apt-get update` ~10 phút do proxy, rồi `mesa-vulkan-drivers` + `tesseract-ocr` 5.3.4 + `tesseract-ocr-osd`, `lvp_icd.json` đã có) rồi chạy lại xanh.

## 2026-12-09 — M18: Compress levels + target, Merge per-file, Rotate per-page, Images-to-PDF setup, PDF-to-JPG extract, Protect 7 restrictions, chaining (lệnh boss 9/12 13:56)

- **Lệnh boss 9/12 13:56 (main chat):** "Làm tiếp M18 đi em" — làm M18 theo đúng thứ tự đã duyệt trong `ILOVEPDF-GAP-TABLE.md` §3. CHỈ M18, không code M19/M20/M21, không code nhóm Office.
- **Điểm 1 — Protect (T-SEC-01) SỬA ENGINE, ưu tiên cao.** Trước đây `protect_pdf` luôn dùng `Permissions::all()` (mọi hành động đều được phép trong file đã khóa). Giờ struct mới `ProtectRestrictions` (7 bool `allow_*`, mặc định true = hành vi cũ) + enum `ProtectRestriction`; `protect_pdf` nhận thêm `restrictions`, `ProtectOutcome` trả `denied: Vec<ProtectRestriction>`, và engine tự kiểm chứng sau khi ghi: mở lại file bằng password rồi đọc `encryption_state.permissions()` (giá trị /P đã parse) so với yêu cầu — sai là fail run. Helper công khai mới `read_protections(path, password)` để đọc lại quyền (sai password thì lỗi, file không khóa thì lỗi `NotProtected`). Cấm in xóa cả 2 bit in (thường + chất lượng cao). Panel Protect có thêm 7 checkbox "Allowed actions" (mặc định tick hết); note kết quả liệt kê hành động bị cấm ("Not allowed: printing, …") khi có cấm, thay vì chỉ ghi strength. i18n thêm `protect_note_denied` + `extract_no_images`/`extract_skipped` (JobStrings) và helper `job_protect_note_restricted` / `protect_restriction_name` / `job_extract_skipped_note`.
- **Điểm 2 — Compress (T-CMP-01).** Panel mới thay checkbox "smaller file": chế độ Quality với 4 mức High (JPEG 85) / Medium (70) / Low (45) / Custom (slider 10–100) + slider DPI tối đa 72–300 (mặc định 150) + 3 toggle (remove unused objects, keep metadata, keep embedded files); chế độ Target size với 5 đích 100 KB / 200 KB / 500 KB / 1 MB / 2 MB (T-CMP-02..06 — chạy ladder `compress_pdf_to_target` có sẵn của engine). `CompressOptions` có đủ 5 trường từ trước nhưng `start_run` chỉ set quality — giờ nối đủ. Engine thêm `CompressQuality::Custom(u8)` (clamp 10–100) + note khi đạt đích ("target of … reached."). Note kết quả đã có từ trước ("Compressed from X bytes to Y bytes (Z% smaller)") giờ hiện đúng với cả 2 chế độ (target thì kèm note của engine). i18n thêm 12 trường compress.
- **Điểm 3 — Merge (T-ORG-01).** Panel thêm nút Sort A–Z (so tên file, không phân biệt hoa/thường) + mỗi file 1 dòng: ô nhập trang ("1-3, 5", trống = tất cả — dùng `PageSelection::parse` có sẵn) + nút xoay 0°/90°/180°/270°. `MergeInput` thêm `rotation: u8` (engine xoay thêm sau khi gộp, theo đúng luật U-04: giá trị /Rotate không phải bội số 90° giữ nguyên); `start_run` gửi `merge_ranges` + `merge_rotations` (trước đây luôn rỗng). Validate panel qua `refresh_merge_state` (sai cú pháp / vượt số trang đều báo lỗi, chặn run; runner kiểm tra lại bounds). i18n thêm 3 trường merge.
- **Điểm 4 — Rotate (T-ORG-09).** Panel thêm chế độ Per page bên cạnh Manual/Auto: ô nhập trang (trống = tất cả) + scope All/Portrait/Landscape (engine `RotatePageFilter`; trang vuông không thuộc nhóm nào) + 1 nút/trang bấm xoay vòng — → 90° → 180° → 270° → — + 3 nút bulk (Set all / Portrait / Landscape theo góc manual — orientations đọc lúc bấm, không đọc mỗi frame). Engine: `rotate_pdf` thêm tham số filter; hàm mới `rotate_pdf_per_page` (trang không liệt kê giữ nguyên; trang 0/vượt cuối lỗi trước khi ghi) + `page_orientations` (MediaBox + /Rotate đã lưu). KHÔNG làm góc tùy ý 45° (T-ORG-10 riêng), KHÔNG đổi ngưỡng OSD/DPI (giữ 2.0/150). i18n thêm 10 trường rotate.
- **Điểm 5 — JPG/Images to PDF (T-C2P-11/T-C2P-04).** Panel mới: khổ giấy (Fit to image / A4 / US Letter), hướng (Portrait/Landscape), lề (None/Small/Big), fit (Fit/Fill — Fill dùng clip path), xoay từng file. Engine: `ImagesToPdfOptions` mới (page_size, orientation, margin, fit, rotations theo index file) + `images_to_pdf_with_options`; `images_to_pdf` cũ giữ làm wrapper mặc định. **Quyết định của team (ghi rõ vì spec không chốt số): lề Small = 36 pt, Big = 72 pt** (không đo được giá trị của iLovePDF từ quan sát công khai). Nút ^/v đổi thứ tự file giờ hiện cho cả 2 tool này (`order_matters` mở rộng). i18n thêm 16 trường images.
- **Điểm 6 — PDF to JPG (T-CFP-01).** Panel thêm: ô nhập trang (trước đây luôn tất cả — engine đã hỗ trợ `selection` nhưng `start_run` luôn gửi All); chế độ Render pages / Extract embedded images (engine mới `extract_embedded_images`: DCTDecode giữ nguyên bytes JPEG, FlateDecode 8-bit RGB/Gray không predictor → mã hóa PNG, còn lại skip có lý do, không bỏ lặng; ảnh dùng chung XObject chỉ lấy 1 lần; file ra `<stem>-img-<n>.<ext>`); preset chất lượng Normal 60 / Recommended 85 / High 95 (slider vẫn là chỉnh tinh). **Quyết định của team: đối chiếu preset 60/85/95** (spec không chốt số; 85 là mặc định cũ của app). Extract trên file không có ảnh nhúng thì fail rõ ràng ("No embedded images were found in this PDF."); ảnh skip được báo số lượng trong note. i18n thêm 7 trường pdf_images.
- **Điểm 7 — Chuỗi công việc (workflow chaining).** `JobResult` thêm `all_paths: Vec<PathBuf>` (mọi output, theo thứ tự run — trước đây chỉ giữ output đầu); nút "Continue with" mang TẤT CẢ output sang tool nhận nhiều file (vd Split → Merge), chỉ output đầu sang tool 1 file. Gợi ý tiếp theo giờ chỉ gồm tool ĐÃ build (trước đây fallback generic có thể gợi tool chưa làm như T-CFP-07/T-EDT-01) + mapping theo từng tool: sau Protect chỉ gợi Unlock (file khóa không đưa sang tool khác được); sau PDF-to-Images gợi Images to PDF (vòng về) + Save; sau Images-to-PDF gợi Compress/Protect/Split/Rotate; sau PDF-to-Text chỉ Save; sau Split gợi Compress/Protect/Merge; sau Rotate/Organize/Unlock/OCR gợi Compress/Protect/Split.
- **Dọn nhẹ:** dòng "This tool has no extra options in the prototype — …" bỏ chữ "prototype" (cả 3 ngôn ngữ). **Không làm trong M18 (ghi rõ):** toggle "one file per image" cho Images to PDF (engine chỉ hỗ trợ 1 file) — để M19+ theo bảng gap.
- **Test mới (31 test, M17: 324 → M18: 355):** `crates/pdf-core/tests/security_m18.rs` (4: từng lệnh cấm chỉ cấm đúng hành động đó — đọc lại /P; cả 7 cấm trên AES-256 + AES-128; mặc định cho phép hết; `read_protections` từ chối sai password + file thường); `compress_m18.rs` (3: thứ tự kích thước High > Medium > Low; Custom 90 > 20 + DPI 72 nhỏ hơn 150; target đạt/không đạt/500 KB); `pages_m18.rs` (8: merge chọn trang theo file; merge xoay theo file; merge chọn trang sai lỗi không ghi file; orientations portrait/landscape/square; per-page angles; per-page trang sai lỗi; filter portrait/landscape/all; filter + selection); `create_m18.rs` (6: A4 portrait Fit; Letter landscape; lề Small thu hẹp; Fill có clip vs Fit không clip; xoay tay đổi khổ Fit; xoay tay trên A4 giữ khổ); `export_m18.rs` (4: trích 2 JPEG đúng bytes gốc; Flate → PNG đúng pixel; file chỉ text trích rỗng; render chọn trang); `crates/app/tests/kittest_m18.rs` (6: compress High note có sizes + % + target note có "target"; merge 1-2 xoay 90° + trang 3 → 3 trang, /Rotate [90,90,0]; rotate per-page [90,0,180]; protect chỉ cấm in — đọc lại /P + note "Not allowed: printing"; PDF-to-JPG chỉ render trang 2 + extract trên file text fail rõ "No embedded images"; chaining: bấm "Protect PDF" ở result panel → trang Protect đã có file compressed). **Kiểm chứng:** `cargo test --workspace --no-fail-fast` (env `PDFIUM_LIB` đường dẫn TUYỆT ĐỐI, log `~/workspace/.tmp-light/m18-full-suite-2.log`) — **EXIT=0, 44 target, 355 test pass, 0 fail, 0 SKIP** (app lib 76 = 75+1 — lần chạy đầu fail `app_table_complete` vì "Normal" tiếng Đức trùng tiếng Anh, đã thêm ngoại lệ có ghi chú như "Beta"; kittest_m18 6/6 — lần đầu fail chaining vì nút Continue nằm dưới fold 800x500, đã thêm scroll trước khi bấm). i18n: `AppStrings` 100 → 154 trường (thêm 56, bỏ 2 trường `compress_smaller`/`compress_smaller_expl` cũ của checkbox M9g); test `fields()` cập nhật 154; ngoại lệ mới: "A4"/"US Letter" giống mọi ngôn ngữ, "Normal" giống tiếng Đức. Ảnh kiểm chứng (đã xem bằng mắt): `~/workspace/your_files/PDF-M11-test-evidence/M18/` — `m18-compress-panel.png` (Quality/High + DPI 150 + 3 toggle), `m18-merge-panel.png` (Sort A–Z + a.pdf "1-2" 90° + b.pdf "3" 0°), `m18-rotate-panel.png` (Per page + bulk + "1: 90°", "2: —", "3: 180°"), `m18-protect-panel.png` (7 checkbox, "Allow printing" bỏ tick), `m18-chaining-result.png` (note "Compressed from 1542 bytes to 1450 bytes (5% smaller)" + "Continue with: Protect PDF"), `m18-chaining-protect.png` (trang Protect đã có file compressed) + `README.md` ở đó.
- **Bảo mật (cổng upload-security-audit):** quét `rg` trên toàn bộ diff M18 + 6 file test mới theo pattern của skill — 0 hit (trừ chuỗi "password" trong UI Protect/Unlock + doc + test password giả "panel-test-pw" — mật khẩu người dùng nhập hoặc dummy test, chỉ giữ trong bộ nhớ, không phải secret nhúng); `git log --all -- .env` trống; `.gitignore` đã có `.env`, `*.pem`, `*.key`; `git diff --check` sạch. Scoped review trên đúng diff M18 (không chạy audit Cloudflare 6 phase đầy đủ — cần main chat, đã ghi rõ theo lệnh giao việc; review tay: không có network mới, không spawn tiến trình mới, không đọc env; 1 điểm ghi file mới duy nhất là `std::fs::write` ảnh trích ra thư mục output user chọn; không đổi luật detect/rotate/OSD; không động Office). Anti-REA: release profile giữ nguyên `lto = "fat"` + `codegen-units = 1`, không nhúng secret vào binary.
- **Windows build (M18, 9/12/2026, vpk 1.2.161, MinGW GCC 13.2.0, rustc 1.100.1, UNSIGNED):** build đầy đủ trước commit rồi pack lại bằng `scripts/build-windows-installer.sh --skip-build` sau commit để BUILD-INFO ghi đúng commit M18 (theo cách làm M15–M17). Exe 23.039.207 B, SHA-256 `85668c7357f39a788f7e98d24a0dd437f097d5b1040a8138d10fcc5450128d0d`; **PE Subsystem = 2 (WINDOWS_GUI, kiểm chứng bằng đọc PE header của exe đã build)**; Setup.exe `com.senguyen.pdfallinone247-win-Setup.exe` 38.801.712 B, SHA-256 `10dbd5ad8d15d7c3519ec7e3dbbc2ecab27c13dbca30c96308caceb6b132ba02`; nupkg 31.287.600 B, SHA-256 `2af7fd02b5cc84537802e729b728d01796a3a2f212212950cfae4dfd6fcba986`. Verify trong `.nupkg` (script tự check, PASS): pdfium.dll 7.586.816 B SHA `4b0dec92555d69437bef0df37be630181ab3e83a6823ca264ede355a4f2ef994` khớp nguồn; exe khớp exe vừa build; tesseract.exe SHA `f2e24376…` + 26 DLL + tessdata eng `7d4322bd…` + osd `9cf5d576…` khớp nguồn vendored; LICENSE có mặt. Log build: `~/workspace/.tmp-light/m18-build.log` (build đầy đủ) + `m18-build-2.log` (pack lại sau commit). **KHÔNG cài lên máy boss lần này** — Setup.exe đã sẵn trong `dist/win-x64/`, chờ boss rảnh mới cài.

## 2026-12-09 — M17: Split options + page editor cho Multi Tool / Duplicate & Organize (lệnh boss 9/12 12:57)

- **Lệnh boss 9/12 12:57 (qua WhatsApp, main chat chuyển):** "Cứ làm đi em ơi" — duyệt kế hoạch M17–M21 theo đúng thứ tự trong `ILOVEPDF-GAP-TABLE.md` §3. Lần này CHỈ M17. **Protect KHÔNG làm** (sửa engine Protect thuộc M18).
- **Điểm 1 — Split (T-ORG-02): panel Options thật.** Trước đây `start_run` luôn gửi `split_mode: None` → runner mặc định 1 range toàn bộ file (1 output = bản sao). Giờ panel có: (a) chế độ By page ranges — ô nhập "1-3, 5, 8-10" (dùng `PageSelection::parse` có sẵn) + nút Add range + từng range hiện 1 dòng có nút x xóa; validate qua `split_plan` khi đã có file (khoảng trùng / vượt số trang đều báo lỗi rõ ràng, tên cả 2 khoảng; lỗi chặn run); toggle "Merge all ranges into one file" (mode mới `SplitMode::RangesMerged` — 1 file, các trang nối theo thứ tự user liệt kê, đúng spec behavior 5); (b) Fixed — số trang/file, N≥1; (c) EveryPage — mỗi trang 1 file; (d) tách theo dung lượng tối đa (KB/MB) — mode mới `SplitMode::MaxSizeBytes(u64)` trong pdf-core: đo từng trang riêng bằng cách ghi trang đó ra thư mục tạm (`pdf-all-in-one-247-size-plan-<pid>-<counter>`, xóa sau khi xong cả khi lỗi) qua `extract_pages`, rồi greedy-pack theo thứ tự input — đóng chunk trước khi thêm trang làm vượt giới hạn; 1 trang đơn lẻ đã vượt giới hạn vẫn thành chunk riêng. Lý do cách đo này đúng: chunk gộp chung 1 catalog/page-tree nên kích thước thật không lớn hơn tổng các probe từng trang (mỗi probe mang overhead catalog/tree/trailer riêng). Limit 0 là lỗi. (e) toggle "Compress each output file" — mỗi part sau khi cắt được nén bằng `CompressOptions::default()` (Medium) trước khi giao; lỗi nén xóa cả part lỗi + các part đã tạo rồi báo lỗi; engine cam kết output không lớn hơn input nên giới hạn max-size vẫn giữ cho part đã nén. (f) **cảnh báo trang không được chọn — đổi có chủ ý so với spec §T-ORG-02 behavior 6 ("the tool does not warn"):** panel hiện "Pages not in any output: 2-3" (helper mới `split_unselected_pages` + `format_page_list` gom đoạn `a-b`, cắt sau 12 nhóm); cảnh báo không chặn run. Không làm chế độ Smart (AI, để sau). `start_run` gửi đúng `split_mode` + `split_compress` theo lựa chọn; `options_ready` chặn run khi `split_error` có giá trị.
- **Điểm 2 — Page editor dùng chung cho Multi Tool (T-ORG-03) + Duplicate & Organize (T-ORG-04).** Trước đây `start_run` luôn gửi `organize: None` → identity plan (bản sao y nguyên). Giờ `tool_central` hiện `show_organize_editor` thay lưới chỉ-xem: lưới thumbnail dùng lại batch render + Grid wrap của M16, 132 px; mỗi trang có nút Rotate (90° mỗi lần bấm, cộng dồn mod 4), Duplicate (bản sao chèn ngay sau bản gốc, đúng spec T-ORG-04 rule 2), Delete, và nút ^/v; nút Insert blank page chèn sau trang đang chọn (kích thước lấy từ trang nó theo sau qua `page_size_pt`, không có thì A4 595×842, dùng `OrganizeEntry::blank_like`); **kéo-thả thumbnail LÀM ĐƯỢC bằng egui 0.37 built-in `dnd_drag_source` / `dnd_drop_zone`** (đã kiểm chứng trong source egui vendored) — label số trang là button riêng ngoài drag source vì `Sense::drag()` không sense click, nên bấm số trang để chọn vẫn chạy; thả lên 1 ô gọi `organize_move_entry(from, cell_index)` với final-index semantics (entry di chuyển kết thúc đúng ở index đích, selection đi theo nó). Undo stack (tối đa 50 snapshot, trước mỗi thay đổi — spec T-ORG-03 rule 8) + nút Reset về identity list. Run bị disable khi mọi trang đã bị xóa (spec T-ORG-03 rule 10; `options_ready` hiện lý do "All pages were deleted — add pages back or reset to run."). `start_run` gửi đúng `organize` plan theo trạng thái biên tập (file index tính từ danh sách file hiện tại). Editor tự đồng bộ với file list: mở tool khác / lần đầu thì rebuild identity; file mới add thì trang của nó append cuối (rule 7), file bị xóa thì entry của nó biến mất, blank + sửa đổi được giữ. i18n thêm 24 trường (EN/AR/DE; `AppStrings` 76 → 100).
- **Test mới (20 test, M16: 304 → M17: 324):** `crates/pdf-core/tests/split_m17.rs` (11: parse range chấp nhận/từ chối 9 mẫu; fixed/every-page plans; overlap/overflow bị từ chối kèm tên khoảng; max-size 0 lỗi; limit 1 byte → 10 chunk 1 trang; limit lớn → 1 file; greedy packing đúng thứ tự + chặt; **test chứng minh chính `max_size_actual_output_files_stay_under_limit` — part thật ≤ limit với chunk nhiều trang, cả part đã nén**; unselected pages; RangesMerged 1 file đúng thứ tự liệt kê + overlap vẫn lỗi); `crates/app/tests/kittest_m17.rs` (7: ranges run → 2 part 2+1 trang; cảnh báo unselected "Pages not in any output: 2-3" + run với ranges rỗng/trùng bị từ chối; Fixed 2 → 2 part, EveryPage → 3 part; max-size 1 KB theo đúng plan + part nén ≤ input; editor T-ORG-03 duplicate+rotate+move+blank → run ra 6 trang; xóa hết → run bị từ chối + undo 4 lần khôi phục + run lại được; T-ORG-04 dùng chung editor → run ra 4 trang); unit test trong `app.rs` (2: `format_page_list` + `SplitSizeUnit::bytes`; `organize_move_entry` final-index + selection đi theo). **Kiểm chứng:** `cargo test --workspace --no-fail-fast` (env `PDFIUM_LIB` đường dẫn TUYỆT ĐỐI, `TMPDIR=~/workspace/.tmp-light`, log `~/workspace/.tmp-light/m17-full-suite.log`) — lần 1: **323 pass + 1 fail** `auto_rotate_m8::auto_rotate_skips_non_quarter_turn_stored_rotation` (page 1 trả `Unchanged` thay vì `TextVote` — race PDFium-init đã biết ở M12–M14, pdf-core auto_rotate/text/render KHÔNG động trong M17); **chạy lại riêng target xanh ngay 9/9** (log `m17-auto-rotate-rerun.log`), tổng **324 pass, 0 fail, 0 SKIP** (app lib 76 = 74+2, `kittest_m17` 7/7, `split_m17` 11/11). Ảnh kiểm chứng (đã xem bằng mắt): `~/workspace/your_files/PDF-M11-test-evidence/M17/` — `m17-split-panel.png` (panel đủ 4 chế độ + 2 range "1-2", "3" + merge/compress toggle), `m17-organize-editor.png` (lưới thumbnail Page 1–2 + Rotate/Duplicate/Delete/^/v + Insert blank/Undo/Reset), `m17-organize-editor-duplicate.png` (sau duplicate), `m17-organize-editor-duplicate-tool.png` (T-ORG-04 dùng chung editor).
- **Bảo mật (cổng upload-security-audit):** quét `rg` trên toàn bộ diff M17 + 2 file test mới theo pattern của skill — 0 hit (trừ các chuỗi password của UI Protect/Unlock đã có từ trước, là mật khẩu người dùng nhập, chỉ giữ trong bộ nhớ, không phải secret nhúng); `git log --all -- .env` trống; `.gitignore` đã có `.env`, `*.pem`, `*.key`; `git diff --check` sạch. Scoped review trên đúng diff M17 (không chạy audit Cloudflare 6 phase đầy đủ — cần main chat, đã ghi rõ theo lệnh giao việc; review tay: không có network mới — hit duy nhất `std::process::id()` chỉ để đặt tên thư mục tạm đo size; thư mục tạm size-plan xóa bằng `remove_dir_all` sau khi xong; không ghi file ngoài thư mục output user chọn + thư mục tạm; không đổi Protect/Office). Anti-REA: release profile giữ nguyên `lto = "fat"` + `codegen-units = 1`, không nhúng secret vào binary.
- **Windows build (M17, 9/12/2026, vpk 1.2.161, MinGW GCC 13.2.0, rustc 1.100.1, UNSIGNED):** build đầy đủ trước commit rồi pack lại bằng `scripts/build-windows-installer.sh --skip-build` sau commit để BUILD-INFO ghi đúng commit M17 (theo cách làm M15/M16). Exe 22.935.317 B, SHA-256 `8ea48868d5b5893e51a15a13cb770bffbadde5ca6f40d166432b3d191f756ecf`, **PE Subsystem = 2 (WINDOWS_GUI, kiểm chứng bằng đọc PE header của exe đã build)**; Setup.exe `com.senguyen.pdfallinone247-win-Setup.exe` 38.759.733 B, SHA-256 `7d2ce4f1a788789bcfb8acf46bb3e857eb5d521321b5c70c993a37d7cc0a08b5`; nupkg 31.245.621 B, SHA-256 `7590105db5f7c575b62ff60f8a3878a6779782621ef58f6d79027c675eab5b06`. Verify trong `.nupkg` (script tự check, PASS): pdfium.dll 7.586.816 B SHA `4b0dec92555d69437bef0df37be630181ab3e83a6823ca264ede355a4f2ef994` khớp nguồn; exe khớp exe vừa build; tesseract.exe SHA `f2e24376…` + 26 DLL + tessdata eng `7d4322bd…` + osd `9cf5d576…` khớp nguồn vendored; LICENSE có mặt. Log build: `~/workspace/.tmp-light/m17-build.log` (build đầy đủ) + `m17-build-2.log` (pack lại sau commit). **KHÔNG cài lên máy boss lần này** — Setup.exe đã sẵn trong `dist/win-x64/`, chờ boss rảnh mới cài.

## 2026-12-08 — M16: xoay nhanh + thumbnail to/nhiều dòng + setting nền light (lệnh boss 8/12 20:07 + 20:09)

- **Lệnh boss 8/12 20:07 (main chat):** "em cho đội tự test lại tự đánh giá qc lại tự so sánh lại với các phần mềm top tự cải tiến tốc độ các thứ em nhé. cho thêm setting nền light nhé". **Bổ sung khẩn 8/12 20:09 (boss đang test M15 trên máy thật):** (1) tốc độ xoay VẪN chậm — profile tìm đúng nút thắt rồi sửa đúng chỗ, không đoán mò; nếu user chỉ xoay 1 góc cố định thì phải có đường nhanh KHÔNG cần detect; (2) thumbnail bé quá + 1 dòng — làm TO HƠN (~120–150 px) và NHIỀU DÒNG (lưới wrap). **Bổ sung 8/12 20:25:** boss yêu cầu nghiên cứu đối thủ kỹ — coordinator spawn worker RIÊNG làm deep-dive + file `COMPETITOR-RESEARCH.md`; M16 chỉ giữ phần so sánh vừa đủ để xếp hạng cải tiến, KHÔNG viết file đó.
- **Điểm 1 — xoay nhanh: profile trước, sửa đúng chỗ (bench `crates/pdf-core/examples/bench_m16.rs`, đo trên VM này: release build, 4 vCPU theo `nproc` nhưng chỉ 1,5 core chia sẻ, fixture `spike-b-big-200page.pdf` / `text-4rot.pdf` / `scan-real-boss-6page.pdf`).** Kết quả đo M15 (baseline): manual rotate 200p CW90 chỉ **7 ms**, merge 200p+4p **6 ms**, apply 4p **0 ms** — đường xoay góc cố định ĐÃ nhanh và KHÔNG hề chạy detect (`job.rs`: Manual → `rotate_pdf`, Auto → `auto_rotate`), nên lời phàn nàn "xoay vẫn chậm" là ở đường Auto. Auto detect 4 trang text: lần đầu 1.376–3.163 ms nhưng lần 2 (warm) chỉ **7–8 ms** — chi phí lần đầu là one-time PDFium bind (~1,4 s, thường đã trả khi render thumbnail đầu tiên), text vote tự nó rẻ. Auto detect 6 trang scan: **6.718 ms (lần 1) / 9.593 ms (lần 2)**. Bóc từng thành phần trên 1 trang scan: render 150 dpi **43–44 ms**, Tesseract OSD spawn (`tesseract --psm 0`) **~1.000–1.090 ms** — OSD chiếm ~93% thời gian mỗi trang scan, ĐÓ là nút thắt. Hai hướng đã đo và LOẠI: (a) hạ DPI OSD — 100 dpi confidence sập còn **0,20** (dưới ngưỡng 2,0 → trang lặng lẽ không xoay, sai lặng), 75 dpi trả **270°** (sai hẳn), 50 dpi trả **0°** (sai hẳn), chỉ 150 dpi mới đúng (90°, conf 4,16) — DPI giữ nguyên 150; (b) `-l osd` / `--oem 1` — không đổi gì (~1,05–1,16 s). **Sửa: detect song song tối đa 4 worker** (`detect_rotations_with_ocr`, `std::thread::scope`; OSD spawn là tiến trình riêng nên song song được, render PDFium vẫn serialize trên gateway lock 44 ms/trang; `OcrAdapter` thêm supertrait `: Sync`, implementor test `RecordingOcr` vốn đã `Sync` qua `Mutex`). Progress giữ đúng hợp đồng cũ — `(1, total)…(n, total)` theo thứ tự trang dù việc xong lộn xộn (main thread gom completion rồi báo theo thứ tự; cancel báo prefix rồi `Err(Cancelled)` như cũ; `recv_timeout` 50 ms để không kẹt khi worker dừng vì cancel). Đo sau sửa: detect 6 trang scan **5.897 ms** trên VM 1,5 core này (M15: 6.718/9.593 ms — VM nhiễu lớn, cải thiện ở đây chỉ ~12–39%); chứng minh song song bằng shell: 4 lần tesseract nối tiếp **4,45 s** vs 4 lần song song **3,52 s** (~21% trên VM này — VM chỉ dùng được ~1,33 core cho 4 tiến trình; trên máy desktop nhiều core của boss, 6 trang scan kỳ vọng ~2,4 s thay vì ~6,7 s, ~2,7×). Kết quả detect không đổi (test M8/M15 cũ pass hết, đúng preset 0/270/180/90 + scan 6 trang 270°).
- **Điểm 2 — thumbnail: batch render + to hơn + nhiều dòng.** (a) **Batch render** — API mới `render::render_all_pages_rgba(pdf, dpi, on_page)`: 1 lần load PDFium + 1 lần lock cho mọi trang (callback giữ UI progressive, mỗi thumbnail hiện ngay khi render xong); đường cũ load lại document mỗi trang (201 lần cho file 200 trang). Đo: **465/453 ms → 34 ms (13×)** cho 200 trang @48 dpi, pixel giống hệt đường cũ (test `render_batch_m16`: so từng byte bitmap + đúng thứ tự trang + file thiếu thì lỗi trước khi giao trang nào). Worker `request_metadata` dùng API mới (vẫn gọi `page_count` trước để gửi `MetaMsg::Pages`; lỗi giữa batch báo 1 lần cho trang đầu chưa render). Merge/xoay tay đã nhanh (6–7 ms) nên KHÔNG sửa cấu trúc load của merge — đo rồi, không đáng đổi. (b) **To hơn + nhiều dòng** — `THUMB_DISPLAY_WIDTH` 72 → **132 px** (~1,8×; render 48 dpi của trang Letter rộng ~408 px nên 132 px hiển thị vẫn là downscale, không tốn thêm chi phí render). (c) **Wrap — nguyên nhân gốc:** `horizontal_wrapped` KHÔNG BAO GIỜ wrap với cell là `ui.vertical` — scope đi qua `scope_dyn`, chỉ `advance_cursor_after_rect` mà không gọi `next_space` (nơi duy nhất có nhánh wrap) — đo 8/12: 4 cell 132 px xếp 1 dòng tới x=566, vượt mép central 480 px, dù `available_width` đã đúng 452 px. Thử `.auto_shrink([false, true])` trên ScrollArea không đổi gì (đã revert). **Sửa: `egui::Grid` thật với số cột tính từ độ rộng khả dụng** (`cols = floor((avail+6)/(132+6))`, 800×500 → 3 cột, 2 dòng cho file 4 trang). (d) **Bug id-clash tìm ra khi chạy full suite:** test `kittest_m7` retry add lại đúng file tốt lần 2 → 2 grid cùng id `page_thumbs_spike-b-base-2page.pdf` → egui vẽ cảnh báo debug `"🔥 Id clash"` → panic vì font test thiếu glyph 🔥 (harness m7 không đặt Tofu policy). Sửa: id grid theo **index của entry** (`page_thumbs_{idx}_{name}`), vì cùng 1 file có thể add 2 lần hợp lệ; texture `thumb-{path}-{page}` trùng nhau thì cùng nội dung nên vô hại.
- **Điểm 3 — setting nền light (Phần A).** Màn Settings có thêm mục Theme: Dark / Light, bấm là áp dụng ngay + lưu `settings.json` + nhớ qua khởi động (test round-trip + file cũ thiếu trường → Dark + giá trị lạ → Dark). **Bảng sáng mới (KHÔNG dùng lại bảng M13 #262626/#303030 — boss đã chê phẳng/xấu):** BG #F5F5F5, PANEL/card #FFFFFF, BORDER #DADCE0, BAND #FFFFFF, BAND_BORDER #DADCE0, OPTIONS_FILL #FFFFFF, search #FFFFFF, **text #1F2937**, CARD_DESC #5F6368, META_GREY #757575, ROW_DIVIDER #E8EAED, DROP2_BORDER #9AA0A6, STAR_OUTLINE #9AA0A6, ACCENT_TEXT #2563EB (accent đặc #2563EB giữ nguyên cả 2 theme; #60A5FA chỉ 2,5:1 trên trắng nên không dùng), SUCCESS_TEXT #15803D, SUCCESS_BORDER #86EFAC. Tương phản đo bằng Python 8/12: body 14,7:1, desc 6,1:1, meta 4,6:1, accent trên trắng 5,2:1. `Palette` thêm trường `text` (Dark giữ đúng mặc định egui #8C8C8C để giao diện M14 không đổi; Light #1F2937 — `apply_theme` đặt `override_text_color` + `noninteractive.fg_stroke`; KHÔNG động `inactive.fg_stroke` vì chữ nút Dark đang #D7D7D7, Light #3C3C3C). Sửa test `kittest_m11d` `theme_applies_without_panic`: assert cũ "chữ light là đen #000000" là SAI (mặc định egui light là #505050) — giờ assert đúng giá trị palette (Dark #8C8C8C, Light #1F2937). i18n thêm 3 trường (`settings_theme`, `settings_theme_dark`, `settings_theme_light`, EN/AR/DE; `AppStrings` 73 → 76). Kittest chụp Home + Merge ở CẢ 2 theme.
- **So sánh với phần mềm top (mức vừa đủ — deep-dive là việc của worker `COMPETITOR-RESEARCH.md`):** app có **22 tool** (Merge, Compress, Split, PDF to Word, Word to PDF, JPG to PDF, Images to PDF, Edit, Sign, Rotate incl. Auto, PDF to JPG/PNG/WebP/BMP/TIFF/SVG, PDF to Text, OCR, PDF Multi Tool, Duplicate & Organize, Protect, Unlock). iLovePDF: đủ bộ trên + PowerPoint/Excel 2 chiều, Watermark, Page numbers, PDF/A, HTML to PDF, Scan to PDF, Compare, Redact, AI translate/summarise; free đa số, merge cap 25 file/100 MB. Smallpdf: 21 tool, nén + PDF-to-Word tốt nhất theo đánh giá, free ~2 task/ngày. PDF24: 100% free, 25+ tool incl. OCR, có desktop app. Adobe Acrobat Online: OCR/conversion tốt nhất, free hạn chế, cần tài khoản mới tải được, cap ~100 MB. Sejda: 3 task/giờ, 200 trang/50 MB, desktop xử lý local. **App thiếu so với top:** chuyển đổi PowerPoint/Excel, Watermark, Page numbers, Redact, PDF/A, HTML to PDF, Scan to PDF, Compare, tính năng AI. **App hơn:** offline hoàn toàn (không upload file, không cap số task/dung lượng, không cần tài khoản) + đủ 22 tool lõi. **Tốc độ (đo thật trên VM này, xem số đo ở Điểm 1–2):** merge 200p+4p 6 ms, xoay tay 200p 7 ms, thumbnail 200p 34 ms, auto-rotate scan 6 trang ~5,9 s — các tool web cộng thêm vòng upload/download (không đo được ý nghĩa trên VM, không bịa số). **Khoảng trống xếp theo ảnh hưởng (CHƯA làm trong M16 — chờ boss chốt sau khi đọc deep-dive):** (1) chuyển đổi PowerPoint/Excel, (2) Watermark, (3) Page numbers, (4) Redact, (5) PDF/A + HTML to PDF.
- **Test mới (8 test, M15: 296 → M16: 304):** `kittest_m16` (5: đổi theme đổi palette + text; theme nhớ trong `settings.json` + Reset về Dark; nút Dark/Light trong Settings áp dụng ngay; Home render đủ 2 theme + strip pixel >0,9 đúng màu nền; thumbnail 132 px + wrap 2 dòng + spacing >120 px); `render_batch_m16` (2: batch khớp từng byte với render từng trang + file thiếu lỗi trước khi giao trang); `storage.rs` (1: theme mặc định Dark + file cũ vẫn load). **Kiểm chứng:** `cargo test --workspace --no-fail-fast` (env `PDFIUM_LIB` đường dẫn TUYỆT ĐỐI — bài học M16: đường dẫn tương đối làm helper `pdfium_available()` của test báo thiếu và test SKIP lặng; log `~/workspace/.tmp-light/m16-full-suite.log`) **EXIT=0 — 36 target, 304 test pass, 0 fail, 0 SKIP**. Hai fail tìm ra giữa chừng đã sửa (id-clash grid ở trên; assert màu chữ light sai ở trên). Sự cố môi trường: VM restart làm mất `tesseract` + `mesa-vulkan-drivers` (lại như M14) — `m11d_screenshots_home_and_merge` fail "No adapter found"; đã cài lại (`tesseract 5.3.4`, `mesa-vulkan-drivers` + `lvp_icd.json`, apt update chậm do proxy + tranh lock với apt-get của agent khác) rồi chạy lại xanh. Race PDFium-init đã biết không xuất hiện lần này. Ảnh kiểm chứng (đã xem bằng mắt): `~/workspace/your_files/PDF-M11-test-evidence/M16/` — `home-800-dark.png`, `home-800-light.png`, `merge-800-dark.png` (3 thumbnail to dòng 1 + Page 4 xuống dòng 2, nền dark), `merge-800-light.png` (cùng lưới, nền sáng #F5F5F5).
- **Bảo mật (cổng upload-security-audit):** quét `rg` trên toàn bộ diff M16 + 3 file mới theo pattern của skill — 0 hit (trừ các trường password của UI Protect/Unlock đã có từ trước, là mật khẩu người dùng nhập, chỉ giữ trong bộ nhớ, không phải secret nhúng); `git log --all -- .env` trống; `git diff --check` sạch. Scoped review trên đúng diff M16 (không chạy audit Cloudflare 6 phase đầy đủ — cần main chat, đã ghi rõ theo lệnh giao việc; review tay: không có network mới, không đọc/ghi file ngoài `settings.json`/`usage.json`, không đổi luật detect/rotate — chỉ song song hóa + batch render, spawn tesseract không thêm flag). Anti-REA: release profile giữ nguyên `lto = "fat"` + `codegen-units = 1`, không nhúng secret vào binary.
- **Windows build (M16, 8/12/2026, vpk 1.2.161, MinGW GCC 13.2.0, rustc 1.100.1, UNSIGNED):** build đầy đủ trước commit rồi pack lại bằng `scripts/build-windows-installer.sh --skip-build` sau commit để BUILD-INFO ghi đúng commit M16 (theo cách làm M15). Exe 22.802.858 B, SHA-256 `aeeddbf331e91c5e21046fdf2ed2efe11fd3a2383e5153a79a185bd893e76925`, **PE Subsystem = 2 (WINDOWS_GUI, kiểm chứng bằng đọc PE header của exe đã build)**; Setup.exe `com.senguyen.pdfallinone247-win-Setup.exe` 38.699.248 B, SHA-256 `4efed86de2195e126b340adfb5087457e8f91402bbd0de304bc9ef9e5a2fac03`; nupkg 31.185.136 B, SHA-256 `bdc9aab76e0c3e5bbd55c47530d3e4f33b18bf29517542fb2604489eab0becb8`. Verify trong `.nupkg` (script tự check, PASS): pdfium.dll 7.586.816 B SHA `4b0dec92555d69437bef0df37be630181ab3e83a6823ca264ede355a4f2ef994` khớp nguồn; exe khớp exe vừa build; tesseract.exe SHA `f2e24376…` + 26 DLL + tessdata eng `7d4322bd…` + osd `9cf5d576…` khớp nguồn vendored; LICENSE có mặt. Log build: `~/workspace/.tmp-light/m16-build.log` (build đầy đủ; lần đầu dừng ở staging vì `vpk` không nằm trên PATH — chỉ export `~/.dotnet` mà thiếu `~/.dotnet/tools`, đã sửa PATH rồi chạy lại `--skip-build`, log `m16-build-2.log`). **KHÔNG cài lên máy boss lần này** (boss đang dùng app trực tiếp, máy không rảnh) — Setup.exe đã sẵn trong `dist/win-x64/`, chờ boss rảnh mới cài.

## 2026-12-08 — M15: 5 điểm boss sau khi dùng M14 trên máy thật (8/12 15:46)

- **Boss nhắn 8/12 15:46, sau khi dùng bản M14 trên máy thật:** (1) thumbnail phải toàn bộ các page (tham khảo iLovePDF); (2) cửa sổ cmd hiện lên phải ẩn; (3) luồng xoay chưa chuẩn — scan một loạt góc các trang, cài sẵn góc xoay, rồi xoay một loạt, thay vì xoay từng trang rất lâu; (4) bỏ vùng chọn PDF ở đầu phần mềm, hoặc chọn xong phải chọn tính năng tiếp theo — hiện bấm up file không có tác dụng; (5) Settings chưa hoạt động. Làm đủ cả 5 điểm, theo phương án (b) ở điểm 4 (chooser) vì làm được sạch sẽ.
- **Điểm 1 — thumbnail toàn bộ các trang (iLovePDF-style grid):** trước đây chỉ render trang 1 của file PDF đầu tiên (`MetaMsg::Thumb`, `thumb_texture` đơn). Giờ worker thread đếm trang rồi render MỌI trang của MỌI file PDF ở 48 dpi (`THUMB_DPI`), báo về từng `MetaMsg::PageThumb` (state `page_thumbs: HashMap<(PathBuf, u32), TextureHandle>` + `thumb_pages`), hiện dần trong lúc render nên UI không chặn. Trang tool hiện lưới thumbnail theo kiểu iLovePDF (chỉ lấy ý tưởng bố cục: lưới xem trước + số trang dưới mỗi ảnh, không copy asset/text của họ): tiêu đề "Pages", tên file, mỗi trang một ảnh ~72 px + caption "Page N", trạng thái "Page thumbnails: N of M pages, rendered through pdf-core (PDFium)." (cả ở panel Options lẫn dưới lưới). `remove_file` xóa cả thumbnail của file đó. `thumbnail_ready()` / `thumbnail_status()` giữ nguyên hợp đồng cũ (kittest_flow vẫn assert "PDFium").
- **Điểm 2 — ẩn cửa sổ cmd:** exe release ĐÃ là GUI subsystem (PE subsystem 2, `windows_subsystem = "windows"` trong `main.rs`, kiểm chứng lại sau build) — cửa sổ cmd boss thấy là của các tiến trình con console: mỗi lần spawn `tesseract.exe` (preflight khi mở Rotate, 1 lần/trang scan Auto-Rotate, 1 lần/trang OCR) và `cmd /C start` khi mở file bằng app mặc định đều tạo console window mới vì tiến trình cha GUI không có console. Sửa: helper mới `pdf-core::process::no_window` (`CREATE_NO_WINDOW` 0x08000000 trên Windows, no-op nơi khác), dùng ở mọi điểm spawn tesseract (`auto_rotate.rs`: `tesseract_runs`, `detect_orientation`; `ocr.rs`: `available_languages`, preflight `--version`, `recognize_page`) và ở `cmd /C start` trong `dialogs::open_with_default`. Kiểm chứng trên VM bằng PE header của exe sau build (Subsystem phải là 2); không cần máy boss cho điểm này. KHÔNG cài lên máy boss lần này (boss đang dùng app trực tiếp).
- **Điểm 3 — Auto-Rotate hai pha (scan trước, xoay một loạt sau):** trước đây `auto_rotate_with_ocr` detect một trang rồi mutate document ngay trong cùng vòng lặp từng trang, nên một file scan dài trông và chạy như xoay từng trang. Giờ tách thành 2 API công khai trong `pdf-core`: pha 1 `detect_rotations` / `detect_rotations_with_ocr` — scan hết mọi trang (text vote, rồi Tesseract OSD cho trang không chữ), chốt góc từng trang, KHÔNG ghi file nào; pha 2 `apply_rotations` — load document một lần, đặt toàn bộ `/Rotate` theo preset, `save` một lần duy nhất. `auto_rotate` / `auto_rotate_with_ocr` = detect + apply, kết quả trả về giống hệt cũ, progress vẫn báo sau mỗi trang scan (test M8 cũ assert đúng chuỗi progress vẫn pass). Trang Rotate hiện thêm ghi chú luồng mới dưới lựa chọn Auto ("Scans every page first to find its angle, then rotates all pages in one save."). Không đổi ngưỡng OSD (2.0), DPI OSD (150), hay luật detect nào.
- **Điểm 4 — Home picker mở tool chooser (phương án b):** nguyên nhân gốc: drop zone Home gọi `open_picker("T-ORG-01")` nhưng không hề `open_tool` — file được add vào trang Merge trong khi người dùng vẫn ở Home, nên "bấm up file không có tác dụng". Giờ `open_picker_from_home` (filter PDF + ảnh) đánh dấu `picker_from_home`; khi picker trả về, file chờ trong `home_pending` và Home hiện panel chooser ngay dưới drop zone: "What do you want to do with \"<file>\"?" + "Pick a tool — your file will be carried over to it." + nút cho mọi tool nhận được loại file đó (theo registry `input_types`, theo thứ tự registry) + Cancel. Bấm một tool thì `choose_tool_for_home_pick` mở đúng trang tool đó với file đã add sẵn; Cancel hoặc file không tool nào dùng được thì không file nào đi đâu (file lạ bị từ chối kèm notice, không giữ lặng). Drop file lên Home vẫn mở Merge như cũ (gap §7.3 đã ghi, không thuộc 5 điểm này).
- **Điểm 5 — Settings thật:** nút Settings trước đây chỉ hiện notice "Settings is not built in this prototype." Giờ là màn `Screen::Settings` đầy đủ (arch §7): ngôn ngữ EN/AR/DE (đổi là áp dụng ngay + nhớ qua lần khởi động sau), thư mục output mặc định (chọn bằng folder picker riêng; Run sau dùng nó, trừ khi trang tool chọn thư mục khác cho lần chạy đó), kênh cập nhật Stable/Beta, trạng thái engine Tesseract (đường dẫn đã tìm thấy / chưa tìm thấy — chỉ kiểm tra 1 lần khi mở Settings, KHÔNG spawn mỗi frame), nút Clear recent files (có xác nhận) và Reset settings (về mặc định + tiếng Anh). Lưu trong `settings.json` cạnh `usage.json` (`storage::Settings`, load/save không bao giờ crash khi file thiếu/hỏng; test hook `use_test_settings` cho kittest hermetic). Nút Settings trên top bar mở màn này; Back về Home; status bar hiện "Settings".
- **i18n (M11f):** bảng `AppStrings` 56 → 73 trường (bỏ 4 trường cũ `settings_not_built`, `first_page_label`, `thumb_rendered`, `thumb_unavailable`; thêm 21 trường mới cho 5 điểm, đủ EN/AR/DE, kèm helper `thumbs_rendered` / `thumbs_unavailable` / `page_thumb_label` / `choose_tool_heading` / `settings_tesseract_found`). "Beta" giữ nguyên tiếng Đức (tên kênh chuẩn, đã ghi ngoại lệ trong test như `percent_suffix`).
- **Test đổi theo (ghi rõ lý do — hành vi cũ đã thay đổi theo lệnh boss):** `kittest_m12.rs` `rotate_merged_table_fits_at_800x500` — header bảng xoay giờ đếm bằng exact-label (`query_all_by_label`) thay vì contains, vì lưới thumbnail thêm caption "Page 1".."Page 8" + heading "Pages" + status "Page thumbnails: …" đều chứa "Page"; ý đồ test giữ nguyên (cột bảng phải vừa khung 800×500).
- **Test mới (15 test):** `crates/pdf-core/tests/auto_rotate_m15.rs` (4: scan không ghi file + đúng preset 0/270/180/90 trên `text-4rot.pdf`; apply ghi đúng góc trong 1 lần save; preset sai số dòng bị từ chối, không ghi file; `auto_rotate` khớp đúng 2 pha chạy riêng); `crates/app/tests/kittest_m15.rs` (8: đủ 4 thumbnail của file 4 trang + status "4 of 4" + "PDFium"; 2 file render đủ 2+3 thumbnail + status "5 of 5"; chooser Home giữ file, chỉ offer tool nhận PDF, mang file sang Rotate, Merge không nhận file; chọn khi không có pick = noop; file .txt bị từ chối kèm notice; Cancel chooser không đặt file đâu; Settings mở được + đổi ngôn ngữ/thư mục/kênh đều lưu xuống `settings.json` + kênh lạ bị bỏ qua + Clear recents + Reset; trang Rotate hiện ghi chú luồng scan-trước); unit test `process::no_window_command_still_runs` (pdf-core, 1) + 2 test `storage::Settings` round-trip / file hỏng → mặc định.
- **Kiểm chứng:** `cargo test --workspace --no-fail-fast` (env `PDFIUM_LIB=spikes/spike-d-pdfium/pdfium/lib/libpdfium.so`, `TMPDIR=~/workspace/.tmp-light`, 8/12/2026) **EXIT=0 — 34 target, 296 test pass, 0 fail** (M14: 281 — thêm đúng 15 test mới: app lib 73 = 71+2, `kittest_m15` 8/8, `auto_rotate_m15` 4/4, `kittest_m12` 9/9, `kittest_flow` 6/6, pdf-core lib 1). Lưu ý: lần chạy full suite đầu còn 1 fail `kittest_m12` `rotate_merged_table_fits_at_800x500` (đếm node "Page" được 12 thay vì 1 — đúng nguyên nhân lưới thumbnail mới, đã sửa test như ghi trên); chạy lại full suite xanh hết (log `~/workspace/.tmp-light/m15-full-suite-2.log`; log lần 1 `m15-full-suite.log`). Race PDFium-init đã biết không xuất hiện lần này. Ảnh kiểm chứng (đã xem bằng mắt): `~/workspace/your_files/PDF-M11-test-evidence/M15/` — `merge-4page-thumbs.png` (lưới đủ 4 thumbnail Page 1–4 + status "4 of 4 pages"), `home-chooser.png` (panel "What do you want to do with …?" + 19 nút tool PDF + Cancel), `settings.png` (đủ 5 mục Settings, Tesseract "Found: tesseract"), `rotate-auto-note.png` (ghi chú scan-trước dưới lựa chọn Auto) + mục mới trong `README-evidence.md` ở đó.
- **Bảo mật (cổng upload-security-audit):** quét `rg` trên toàn bộ diff M15 theo các pattern của skill — 0 hit (trừ các trường password của UI Protect/Unlock đã có từ trước, là mật khẩu người dùng nhập, chỉ giữ trong bộ nhớ, không phải secret nhúng); `git log --all -- .env` trống; `.gitignore` đã có `.env`, `*.pem`, `*.key`; `git diff --check` sạch. Scoped review trên đúng diff M15 (không chạy audit Cloudflare 6 phase đầy đủ — cần spawn nhiều subagent, đã ghi rõ theo lệnh giao việc; review tay: không có network mới, không đọc/ghi file ngoài `settings.json`/`usage.json`, không đổi luật detect/rotate, spawn tesseract chỉ thêm flag ẩn console). Anti-REA: release profile giữ nguyên `lto = "fat"` + `codegen-units = 1`, không nhúng secret vào binary.
- **Windows build (M15, 8/12/2026, vpk 1.2.161, MinGW GCC 13.2.0, rustc 1.100.1, UNSIGNED):** từ commit `82d45b8` (working tree sạch), build lại bằng `scripts/build-windows-installer.sh --skip-build` sau khi commit để BUILD-INFO ghi đúng commit. Exe 22.773.041 B, SHA-256 `7a063951429378b6d660a70a7242c4b36cb80565d4c69bd6c4c572b389f71b4e`, **PE Subsystem = 2 (WINDOWS_GUI, kiểm chứng bằng đọc PE header của exe đã build — điểm 2 đã kiểm chứng trên VM)**; Setup.exe `com.senguyen.pdfallinone247-win-Setup.exe` 38.686.929 B, SHA-256 `31ef5df0ce809ada843150816d12c23fb8c1e85075f99fff38fabf87f27b585e`; nupkg 31.172.817 B, SHA-256 `63d52bd491a0cf79436724a080f1ad0668ef8fc5a89f3005ff6b0db0fc16ebb7`. Verify trong `.nupkg` (script tự check, PASS): pdfium.dll 7.586.816 B SHA `4b0dec92555d69437bef0df37be630181ab3e83a6823ca264ede355a4f2ef994` khớp nguồn; exe khớp exe vừa build; tesseract.exe SHA `f2e24376…` + 26 DLL + tessdata eng `7d4322bd…` + osd `9cf5d576…` khớp nguồn vendored; LICENSE có mặt. Log build: `~/workspace/.tmp-light/m15-build.log` (build đầy đủ) + `m15-build-2.log` (pack lại sau commit, Setup.exe SHA giống hệt lần 1). **KHÔNG cài lên máy boss lần này** (boss đang dùng app trực tiếp, máy không rảnh) — Setup.exe đã sẵn trong `dist/win-x64/`, chờ boss rảnh mới cài.

## 2026-12-08 — M14: mockup palette (boss decision 8/12 14:28 "Giao diện PDF xấu quá, làm giống mockup đi")

- **Boss quyết 8/12 14:28 (main chat): giao diện PDF xấu quá, làm giống mockup.** Bảng màu lấy đúng mockup `~/workspace/pdf-ui-mockup/mockup.html` (đã đối chiếu trước khi làm, không lệch với bảng phương án chính mục M12 trong README M12-bg-color): nền cửa sổ #1E1E1E (`.win`), top/status/action bar #232323 + viền 1 px #333333, Options panel #222222 + viền #333333 (`.opts`), card #262626 + viền #383838 (`.card`), search #191919 (`.search`), accent #2563EB giữ nguyên. KHÔNG dùng #2E2E2E, #303030, #2B2B2B, #444444, #2A2A2A, #202020 ở đâu (bảng M13 cũ).
- **Kỹ thuật (chỉ đổi màu, giữ nguyên hình học M13):** `crates/app/src/app.rs` — BG #262626 → #1E1E1E, PANEL #303030 → #262626, BORDER #3A3A3A → #383838, BAND #2B2B2B → #232323, BAND_BORDER #444444 → #333333, OPTIONS_FILL #2A2A2A → #222222, `visuals.extreme_bg_color` (search) #202020 → #191919. Dải vẫn làm bằng `.frame(Frame::side_top_panel(..).fill(..))` + helper `paint_band_divider` 1 px (y=47 top, y=434 action, y=479 status, x=480 Options LTR). Grep code không còn giá trị M13 cũ nào.
- **Test đổi theo (đúng 2 assert màu, như M13):** `crates/app/tests/kittest_m12.rs` — `window_size_consts_are_800x500_default_768x400_min` đòi PANEL #262626 / BORDER #383838; `card_surface_and_border_render` đòi card fill #262626 (tỉ lệ tương phản viền #383838 vs nền #1E1E1E là 1.42:1, vẫn > 1.4). Không test nào khác đổi.
- **Kiểm chứng:** `cargo test --workspace --no-fail-fast` (env `PDFIUM_LIB=spikes/spike-d-pdfium/pdfium/lib/libpdfium.so`, `TMPDIR=~/workspace/.tmp-light`, 8/12/2026) **EXIT=0 sau khi chạy lại target flaky — 32 target, 281 test pass, 0 fail** (app lib 71, `kittest_m12` 9/9, `kittest_m12_fix` 4/4, `kittest_m11d_ui_evidence` 7/7, `kittest_rtl` 7/7, pdf-core ocr 9 + merge 16+8 + …). Lưu ý môi trường: VM bị restart giữa chừng nên lần chạy đầu mất log `/tmp` + mất `tesseract`/`mesa-vulkan-drivers` vừa cài (apt cache cũng mất); đã cài lại cả hai (`tesseract 5.3.4`, `mesa-vulkan-drivers 25.2.8`, apt update chậm ~10 phút do proxy) rồi chạy lại: lần chạy 2 còn đúng 1 fail `ocr01_three_page_scan_gains_searchable_text` (thiếu trang 1, `[2,3]` thay vì `[1,2,3]`) — đúng race PDFium-init đã biết ở pdf-core ghi trong CHANGELOG M12/M13, pdf-core không động trong M14 (`git diff` chỉ 2 file: app.rs, kittest_m12.rs); chạy lại riêng target `ocr_m9` xanh ngay 9/9 (EXIT=0). Log: `~/workspace/.tmp-light/m14-full-suite-2.log` (lần chạy 2), `m14-ocr-rerun.log` (chạy lại ocr). Ảnh kiểm chứng: `~/workspace/your_files/PDF-M11-test-evidence/M12-bg-color/home-800-en-mockup-final.png` (md5 `10e4f432…`), `merge-800-en-mockup-final.png` (md5 `30d39f74…`) + mục mới trong `README-evidence.md` ở đó (đo pixel: viền dải y=47/434/479 + x=480 đều 100% #333333; Options 78,6% #222222; status 91,6% #232323; search 94,1% #191919; card ≥95% #262626 trong test; màu M13 cũ chỉ còn 25–210 px nhiễu anti-aliasing mỗi màu). Thư mục `M12-ui-shrink/` đã khôi phục đúng ảnh M12 gốc sau khi copy (home md5 `61e50488…`, merge `20c616af…` khớp CHANGELOG M13).
- **Windows build + cài trên máy thật (8/12 15:32–15:33):** exe 22.697.541 B SHA `657abbff…`, Setup.exe 38.658.840 B SHA `f1a523b9…`; `.nupkg` verify pdfium.dll `4b0dec92…` + tesseract 26 DLL + tessdata eng/osd khớp nguồn. SCP (3 lần đầu rớt do tunnel, lần sau OK) + certutil trên máy boss khớp `f1a523b9…`; app M13 cũ đã không còn chạy nên không cần taskkill; cài lặng `--silent` RC=0, exe đã cài khớp SHA `657abbff…`. Mở bằng MCP (PID 35368), 816×539, không crash; đưa lên trước bằng 1 click taskbar (focus_window lỗi 258 như M13). Đo pixel Home thật: viền y=47 97,4% #333333, top bar 96,9% #232323, search 93,7% #191919, nền 798/800 px #1E1E1E, card 98,2% #262626, drop zone 89% #1F242E. **Merge thật chưa chụp được:** focus rời khỏi app lúc 15:33:15 (boss đang gõ trong extension Muse) nên dừng theo focus gate; Merge đã kiểm chứng bằng ảnh kittest cùng bản build. Chi tiết + ảnh: mục mới trong `~/workspace/your_files/PDF-M11-test-evidence/M12-bg-color/README-evidence.md`.

## 2026-12-07 — M13: light background palette (boss decision 6/12 21:59, after C6 PASS)

- **Boss quyết 6/12 21:59 (main chat): "Phương án nền sáng, làm sau C6".** C6 trên bản M12-fix PASS 5/5 lúc 17:41 ngày 7/12 nên làm ngay sau đó. Phương án dải mockup KHÔNG làm nữa.
- **Bảng màu (đã thử nghiệm thành công ở M12-bg-color, branch thử `bg-bands-probe` đã xóa):** nền cửa sổ #262626 (bằng màu card cũ), card #303030, các dải (top bar / status bar / action bar) #2B2B2B + viền #444444, Options panel #2A2A2A + viền #444444, search #202020. Accent #2563EB và viền card #3A3A3A giữ nguyên. **#2E2E2E không dùng ở đâu** (màu card bản nháp M12 đã bị loại).
- **Kỹ thuật (egui 0.37, Panel không có fill riêng):** fill toàn bộ panel bằng `.frame(Frame::side_top_panel(ui.style()).fill(MAU))` + vẽ viền 1 px #444444 bằng helper mới `paint_band_divider` lên rect ngoài của panel sau `show` (đè lên đúng hàng separator cũ: y=47 top bar, y=434 action bar, y=479 status bar; Options panel viền ở mép trong x=480 khi LTR, mép phải khi RTL). KHÔNG vẽ fill trong closure (content Ui bị clip vào inner margin). Hằng mới: `BAND` #2B2B2B, `BAND_BORDER` #444444, `OPTIONS_FILL` #2A2A2A. `BG` #1E1E1E → #262626, `PANEL` #262626 → #303030. Search #202020 qua `visuals.extreme_bg_color` (egui 0.37: `TextEdit` lấy nền từ `text_edit_bg_color`, mặc định là `extreme_bg_color` — đã kiểm chứng trong source egui 0.37). Hình học M12 không đổi.
- **Test đổi theo (đúng 2 assert màu, như README thử nghiệm đã chứng minh: chạy kittest_m12 trên phương án sáng được 7/9, đúng 2 assert này fail):** `window_size_consts_are_800x500_default_768x400_min` đòi PANEL #303030; `card_surface_and_border_render` đòi card fill #303030. Không test nào khác đổi.
- **Kiểm chứng:** `cargo test --workspace --no-fail-fast` (env `PDFIUM_LIB=spikes/spike-d-pdfium/pdfium/lib/libpdfium.so`, `TMPDIR=~/workspace/.tmp-light`, 7/12/2026 ~18:00) **EXIT=0 — 32 target, 281 test pass, 0 fail** (app lib 71, `kittest_m12` 9/9, `kittest_m12_fix` 4/4, `kittest_m11d_ui_evidence` 7/7, `kittest_rtl` 7/7, pdf-core ocr 9 + merge 16+8 + …). Lưu ý môi trường: lần chạy đầu 3 target fail oan vì VM thiếu `mesa-vulkan-drivers` (lavapipe — 2 test render kittest "No adapter found") và thiếu `tesseract` (3 test OCR app lib + kittest_m9g + ocr_m9) — đã cài cả hai bằng apt theo CONTRIBUTING.md rồi chạy lại xanh; `ocr_m9` còn 1 lần fail lẻ từng test khác nhau giữa các lần chạy (`ocr01_encrypted_input_fails_before_recognition`, rồi `ocr01_three_page_scan_gains_searchable_text` thiếu trang 1) rồi chạy lại xanh ngay — race PDFium-init đã biết ở pdf-core (CHANGELOG M12), pdf-core không động trong M13 (`git diff` chỉ 3 file: app.rs, kittest_m12.rs, CHANGELOG.md). Log đầy đủ: `/tmp/m13-full-suite-2.log` (lần chạy xanh; `/tmp/m13-full-suite.log` là lần chạy đầu thiếu driver/tesseract). Ảnh kiểm chứng: `~/workspace/your_files/PDF-M11-test-evidence/M12-bg-color/home-800-en-light-final.png`, `merge-800-en-light-final.png` + mục mới trong `README-evidence.md` ở đó (đo pixel khớp số đo probe).
- **Windows build (M13, 7/12 ~18:15, vpk 1.2.161, MinGW GCC 13.2.0, rustc 1.100.1, UNSIGNED):** exe 22.697.541 B, SHA-256 `40276092b287285210b74732f754d1d8f3b1c8f631c910a555eb05dd948150c5`; Setup.exe 38.658.839 B, SHA-256 `3f540e09acd6d7c752648362e2706d4beb6dc3b0d9615dacdba7c695c49de892`. Kiểm chứng stream-hash trong `.nupkg`: pdfium.dll 7.586.816 B SHA `4b0dec92555d69437bef0df37be630181ab3e83a6823ca264ede355a4f2ef994` khớp nguồn; exe khớp exe vừa build; tesseract.exe + 26 DLL + tessdata eng `7d4322bd…` + osd `9cf5d576…` khớp nguồn vendored; LICENSE có mặt. SCP lên máy boss `C:\Users\Sen\Downloads\com.senguyen.pdfallinone247-win-Setup.exe` (ghi đè bản M12-fix cũ 38.657.611 B, SHA `47c3d9bb…`), certutil trên máy boss trả `3f540e09…` khớp local.

## 2026-12-07 — M12 fix: "Images to PDF" accepts images again (C6 FAIL 7/12 rạng sáng, boss chốt phương án A 07:57)

- **Boss quyết 7/12 07:57 (main chat, chọn phương án A): sửa lỗi Images to PDF TRƯỚC → build lại → chạy lại C6 → rồi mới làm nền sáng.** C6 trên bản M12 FAIL lúc 00:15–00:44: tool "Images to PDF" luôn hiện "0 files added" dù thử 3 cách thêm file (gõ đường dẫn + Enter; chọn file filter "All files" + Open; nút Add more files) → nút Convert to PDF không bật → không có PDF kết quả, cả 5 tiêu chí C6 chưa kiểm chứng được. Đối chứng live trong cùng lần chạy: JPG to PDF (T-C2P-04) thêm được c6-test-2.jpg bình thường — harness chạy đúng, lỗi nằm ở app.
- **Nguyên nhân gốc (đã kiểm chứng trong code trước khi sửa):** `accepted_extensions` (`crates/app/src/app.rs:3679`) match cứng chỉ trả đuôi ảnh cho "T-C2P-04"; "Images to PDF" mang id "T-C2P-11" (`registry.rs:565`) nên rơi về mặc định `["pdf"]` → `add_paths` từ chối lặng mọi ảnh. Registry thực ra ĐÃ khai đúng: T-C2P-11 có `input_types: &["jpg", "jpeg", "png", "webp", "bmp", "tiff", "heic", "gif"]` — code kiểm tra chỉ không đọc nó.
- **Sửa 1 — đuôi chấp nhận lấy từ registry:** `accepted_extensions` giờ trả `tool.input_types` qua `tool_by_id` (id lạ vẫn mặc định `["pdf"]` như trước). Không tạo thêm danh sách đuôi nào khác.
- **Sửa 2 — filter picker theo tool:** `open_picker` giờ gọi `dialogs::pick_files_async_in(lang, accepted_extensions(tool_id))` thay vì `pick_pdf_files_async_in` cứng filter PDF (`dialogs.rs` mới: `pick_files_async_in` + 2 wrapper cũ giữ nguyên cho tool PDF). Filter đầu tiên theo đúng đuôi tool (tool ảnh → "Image files", tool Word → "Word documents", còn lại → "Supported files"), filter thứ hai vẫn "All files". Nhãn mới dịch đủ EN/AR/DE (`i18n::dialog_filter_labels_for`; quy tắc M11f: dịch mọi thứ).
- **Sửa 3 — giữ thông báo từ chối:** `add_paths` trước đây đặt `self.notice = cannot_use_here(...)` khi từ chối rồi xóa sạch bằng `self.notice.clear()` ở dòng cuối — người dùng chỉ thấy "0 files added" mà không biết vì sao. Giờ chỉ clear notice khi lần add này không từ chối file nào; nếu có từ chối thì giữ lại thông báo (ghi tên file bị từ chối + danh sách đuôi được chấp nhận). Áp dụng tương tự cho thông báo `only_n_files` (quá số file tối đa).
- **Không đổi:** palette/nền sáng (vẫn chờ sau C6 pass, theo lệnh boss); ghi chú "repaint trễ" của đội C6 không thuộc lỗi này, không đuổi theo.
- **Test mới:** `kittest_m12_fix.rs` (4 test, đúng repro C6 trên state thật của app: Images to PDF nhận PNG+JPG; từ chối PDF + notice còn lại và ghi tên file; add thành công sau đó xóa notice cũ; Merge vẫn từ chối ảnh + notice còn lại); unit test `accepted_extensions_come_from_registry` trong `app.rs`; unit test `dialog_filter_labels_for_matches_extensions` trong `i18n.rs` (4 nhóm đuôi × 3 thứ tiếng).
- **Kiểm chứng:** `cargo check -p pdf-all-in-one-247 --all-targets` pass (chỉ warning cũ: unused dep egui_table/tracing-subscriber + `load_mem_with_password` deprecated); `cargo test --workspace --no-fail-fast` (với `PDFIUM_LIB=spikes/spike-d-pdfium/pdfium/lib/libpdfium.so` theo CONTRIBUTING.md) xanh hết, EXIT=0 — 32 target, **281 test pass, 0 fail** (M12: 275 — thêm 6 test mới: kittest_m12_fix 4/4, app lib 71 = 69+2, i18n +1). Lưu ý: lần chạy full suite đầu quên đặt PDFIUM_LIB nên 9 test cần PDFium fail (7 lib job tests + kittest_m12 merge_page + kittest_m9g pdf_to_images) — không phải hồi quy do fix; đã dừng chạy đó, chạy lại đúng env và xanh hết. Log cả hai lần chạy trong thư mục bằng chứng (file `-no-pdfium.log` là lần chạy sai env).

## 2026-12-06 — M12: small default window (800×500) + UI matched to the mockup (boss decisions 19:53 + 20:09)

- **Boss quyết 6/12 19:53 (main chat): "giao diện app pdf vẫn tệ thế em. thứ 2 là cho nó nhỏ thôi nhé. 1/2 hiện tại". Boss bổ sung 20:09: "giao diện không giống bản demo hôm trước các em trình anh xem".** Bản demo là mockup `~/workspace/pdf-ui-mockup/mockup.html` — từ đây là chuẩn đối chiếu duy nhất. Main chat đối chiếu mockup với app M11 trên máy boss (ảnh C6 19:48 + 19:51) và ghi 5 điểm lệch; M12 sửa đúng 5 điểm đó, giữ nguyên những điểm đã khớp.
- **Cửa sổ 1280×800 → 800×500, tối thiểu 768×400** (`crates/app/src/main.rs` dùng `app::DEFAULT_WINDOW_SIZE` / `MIN_WINDOW_SIZE`; không maximize mặc định). Nửa đúng nghĩa đen 640×400 đã thử và **bị loại bằng số đo thật** (probe kittest, đã xóa sau khi đo): bảng C5b Auto-Rotate gộp cần chiều rộng trung tâm tối thiểu 442 px (cột Method kết thúc x=426..434 với panel Options 320 px — Confidence hiện "10.", Method chui hẳn dưới panel), hàng file cắt mất số trang ("pages..."), hint "Ctrl+K to search" bị cắt ở mép panel. 442 + 320 = 762 px là chiều rộng nhỏ nhất vừa đủ → chọn 800×500 (dư 38 px cho tên file dài / header DE); cao 500 là chiều cao tròn nhỏ nhất còn thấy đủ 2 hàng Most Popular + tiêu đề Browse. Tối thiểu 768×400 (trung tâm 448 px so với 442 cần; cao 400 đã đo dùng được).
- **Điểm 1 — thiếu màu nhấn xanh #2563EB → ĐÃ LÀM:** drop zone Home giờ có viền đứt nét 2 px #2563EB + fill accent 8% (`paint_dashed_rounded_rect` mới trong `app.rs`, dùng `Shape::dashed_line` của epaint 0.37 — gạch 8 / khoảng 6 — cộng 4 cung tròn ở góc); ô search có viền 1.5 px accent vẽ thường trực — bấm vào search là mở palette ngay nên TextEdit không bao giờ giữ keyboard focus, viền focus của theme không bao giờ hiện trong thực tế, vì vậy vẽ luôn để khớp mockup; nút Run giữ fill accent. Viền đứt nét trang tool là màu XÁM #3D3D3D theo đúng mockup `.drop2` (không phải xanh).
- **Điểm 2 — mật độ thưa, cao → ĐÃ LÀM:** drop zone Home 120 px, card Most Popular 84 px, mini card 64 px, gap 8 px, khoảng cách mục 14 px, nội dung cap 1140 px (mockup `.win` 1180 trừ padding 20 px mỗi bên — `CONTENT_MAX_WIDTH` 1100 → 1140). Ở 1920×1080 thẻ đầu tiên ~375 px rộng (trước ~610 px) và căn giữa. Phát hiện trong lúc làm: `allocate_ui_with_layout` trả về response rect bám theo *nội dung* (~90 px), KHÔNG phải kích thước đã xin — kiểm chứng trong source egui 0.37 (`ui.rs`: `scope_dyn` response = used rect của Ui con). Đó là lý do drop zone "120 px" của M11d thực tế chỉ render 90 px. Cả hai drop zone giờ dùng `allocate_exact_size` + Ui con, rect đo được đúng 120 px / 84 px (assert trong `kittest_m12.rs`).
- **Điểm 3 — Recent Files khác hẳn → ĐÃ LÀM:** hàng 36 px theo mockup `.frow` — tên file semibold 13 px + meta xám "tool · size · time" 12 px (dùng `RecentFile.size` đã có trong `storage.rs`, không đổi storage) + chấm xanh vẽ tay + "Ready" 12 px bold #22C55E ở cuối hàng; file đã dời thì xám đi, trạng thái là ghi chú "file has moved" màu xám thay vì Ready xanh, bấm không mở. ● (U+25CF) không có trong font kèm theo nên chấm được vẽ (hình tròn bán kính 4 px) như ở thanh trạng thái; chỉ • (U+2022) là ký tự hình học dùng được. Helper mới `i18n::moved_note` (EN/AR/DE), `recent_file_label` cũ dùng lại nó (unit test của nó vẫn pass).
- **Điểm 4 — drop zone trang tool → ĐÃ LÀM:** trang Merge (và mọi trang tool) giờ có hộp 84 px viền đứt nét xám #3D3D3D, nhãn + nút Browse mặc định trên một hàng căn giữa (`centered_and_justified` — `horizontal_centered` chỉ căn giữa theo chiều dọc, không căn giữa ngang); bấm vào hộp hoặc nút đều mở picker.
- **Điểm 5 — đã khớp, GIỮ NGUYÊN:** chips, chấm màu theo nhóm, panel Options với tiêu đề nhóm màu (MERGE tím, OUTPUT xanh), thanh trạng thái "● Ready | 22 tools · Offline", breadcrumbs, đánh số bước, icon card 2 chữ cái trên ô màu (chỉ đổi cỡ chữ viết tắt 17 → 19 px / 15 px theo mockup; không thiết kế lại ô icon).
- **Đổi kèm theo mockup:** nhãn Run 15 px / 800 (mockup `.run`); Cancel cao 40 px như Run (mockup `.cancel`); CentralPanel trang tool cùng margin Home (14 px hai bên / 12 px trên / 8 px dưới, mockup `.toolmain`); chữ mô tả thẻ #A8A8A8 (mockup `.card span`); sao outline về #666 1.5 px (mockup `.card .star`); thanh tiêu đề mục về 4 px; card về PANEL #262626 / BORDER #3A3A3A (bản nháp M12 đầu dùng #2E2E2E / #525252 tự sáng tác đã bị loại — mockup thắng); top bar 48 px đúng mockup (`.topbar`); heading mục 15 px, tiêu đề trang tool 19 px.
- **Chưa làm (không nằm trong 5 điểm bắt buộc, ghi rõ thay vì bỏ qua im lặng):** (a) hộp tiêu đề danh mục (mockup `.cathead`: nền #232323, viền #333, radius 8, padding 8×12, chevron phải) — chưa restyle, cần vẽ frame riêng trên header rect của `CollapsingResponse`; header giữ dạng M11d (• màu + số lượng). (b) Tách hàng file thành tên bold + meta xám (mockup `.file`) — chưa làm, cần tách nhãn hàng thành nhiều phần localised (việc i18n), không nằm trong 5 điểm. (c) Không đổi: palette đã duyệt, Run 190×40, panel kết quả, palette tìm kiếm.
- **Test đổi theo (ghi rõ lý do):** `kittest_m12.rs` mới (9 test): assert drop zone 115–125 px (đúng 120 px, trước ≤92 px); card về PANEL/BORDER mockup (tương phản 1.46:1 / 1.10:1); Recent Files viết lại thành test hàng mockup (cao 36 px + đủ 5 thành phần trong cùng một dải hàng sau một lần Merge thật); header Browse bấm bằng `click_accesskit()` thay vì click chuột — ScrollArea cuộn mượt vẫn chạy giữa các frame nên click chuột lệch ~31 px và bật nhầm header (lần chạy đầu chỉ được 11 thẻ thay vì 22); assert "2 pages" chờ kênh đếm trang bất đồng bộ (thread nền đọc qua PDFium) trước khi query — lần chạy đầu song song query trước khi thread trả lời nên không thấy node. `kittest_m11d_ui_evidence.rs`: patch lấy mẫu icon dời từ góc trên-trái (nằm trên cung bo tròn — cap 1140 đổi phần lẻ của card_x làm 1–2 pixel rơi ra ngoài icon, T-CMP-01 đọc 0.88 thay vì ≥0.95 dù icon đúng) xuống dải dưới-phải của icon (fill đặc, chữ 19 px kết thúc trên icon_y+27); comment về outline tài liệu đã xóa cùng outline. File debug `kittest_m12_debug.rs` đã xóa.
- **Kiểm chứng:** `cargo check -p pdf-all-in-one-247 --all-targets` pass (chỉ warning cũ: 3 field workspace package không dùng + `lopdf::load_mem_with_password` deprecated); `cargo test --workspace --no-fail-fast` xanh hết, EXIT=0 — 31 target, **275 test pass, 0 fail** (app lib 69, `kittest_m12` 9/9, `kittest_m11d_ui_evidence` 7/7, `kittest_rtl` 7/7, `kittest_m11d` 6/6, `kittest_flow` 6/6, `kittest_m7` 9/9, `kittest_m9g` 9/9, `kittest_note_m11` 9/9, i18n 7+10, autorotate 2+5+1; pdf-core: auto_rotate 9, compress 8, export 12, images_to_pdf 13, merge 16+8, ocr 9, organize 14, render 5+1, rotate 7, security 10, split 7). Log đầy đủ: `~/workspace/your_files/PDF-M11-test-evidence/M12-ui-shrink/full-suite-m12.log`. Lưu ý: lần chạy full suite đầu dừng ở `kittest_m11d_ui_evidence` vì test `popular_icon_boxes_match_category_colours` fail (T-CMP-01 0.88) — nguyên nhân là patch lấy mẫu, đã sửa như ghi trên, chạy lại full suite xanh hết; race PDFium-init đã biết ở pdf-core không xuất hiện lần này. Ảnh bằng chứng đã xem bằng mắt: Home EN/AR, Browse, Merge, Rotate ở 800×500 + Home 1920×1080 (xem `README-evidence.md` trong thư mục bằng chứng).

## 2026-12-05 — M11-note: render `JobOutput.note` in the result panel (boss decision 17:35)

- **Boss quyết 5/12 17:35 (WhatsApp, "Làm hết đi em"): làm luôn mục hiển thị note, không để riêng.** `JobOutput.note` đã được runner sinh đúng ngôn ngữ từ M11f (9 note template + 4 câu OCR) nhưng UI không bao giờ render vì `JobResult` không có field `note` — user không thấy tên file ảnh hỏng, báo cáo nén, hay ghi chú OCR.
- **Đổi:** thêm `JobResult.notes_by_file: Option<Vec<(String, String)>>` — một (tên output, note) cho mỗi output có note, theo thứ tự chạy (cùng hình dạng với `rotation_by_file` M11e); `poll_channels` thu thập note của đủ outputs thay vì chỉ file đầu; panel kết quả render note sau bảng xoay, trước nút hành động — job 1 file hiện note riêng, batch tiền tố mỗi note bằng tên file để không mất note của file nào. Bản dịch dùng lại từ M11f, không dịch lại. Test mới `kittest_note_m11.rs` (5 test: state + render EN + render AR + 2 screenshot bằng chứng, xe Protect T-SEC-01 AES-256).
- **Kiểm chứng:** `cargo test --workspace` xanh hết (xem log trong thư mục bằng chứng); `git diff --check` sạch.

## 2026-12-05 — License: free core Apache-2.0 → MIT; Pro = Commercial License (boss decision 17:01)

- **Boss quyết 5/12 17:01 (main chat): (1) bản free đổi giấy phép từ Apache-2.0 sang MIT** ("pdf cho mit luôn em nhé"); **(2) bản Pro dùng Commercial License** (đóng mã nguồn, thương mại; giá boss quyết sau; điều khoản chi tiết soạn khi build Pro — chưa soạn lúc này). **Free = MIT, Pro = Commercial License.**
- **Đổi (repo này, bản Rust clean-room):** `LICENSE` thay bằng văn bản MIT chuẩn, holder `Copyright (c) 2026 CreatorOps Studio`; `Cargo.toml` workspace `license = "MIT"` (2 crate con kế thừa qua workspace); header giấy phép 39 file `.rs` đổi từ Apache boilerplate sang MIT + thêm header MIT cho 6 file test M9 vốn chưa có header (tổng 45 file `.rs` mang header MIT); header 12 file spec (`— MIT (spec text)`); README.md + PROVENANCE.md (dòng license, §1 thêm mốc 5/12 17:01, §9 mục 2) + architecture-spec.md (§ license) + test-vectors.md + docs/packaging.md + PHASE-1-PLAN.md + CONTRIBUTING.md. Tổng 64 file đổi.
- **KHÔNG đổi (giữ nguyên có chủ đích):** (a) lịch sử — các mục CHANGELOG cũ + dòng timeline PROVENANCE.md §1 ngày 4/12 ghi quyết định Apache-2.0 lúc đó vẫn giữ nguyên; (b) giấy phép dependency — bảng crate trong architecture-spec.md §3 (egui MIT/Apache-2.0, Tesseract Apache-2.0, PDFium BSD-style...), spike B/D license inventories, THIRD-PARTY-LICENSES, `licenses/tesseract.txt`, `docs/packaging.md` dòng tesseract — đó là giấy phép của thư viện bên thứ ba, không phải của app; (c) bản fork TS cũ (AGPL) vẫn DỪNG hẳn, không đụng tới.
- **Kiểm chứng:** sau đổi, `grep -rn "Apache-2.0"` chỉ còn 91 chỗ, tất cả thuộc 3 nhóm trên (lịch sử CHANGELOG 8 + ghi chú đổi giấy phép trong README/PROVENANCE/PHASE-1-PLAN 9 + giấy phép dependency 74); `grep -rn "Apache" crates/` = 0; `cargo check --workspace` pass (chỉ warning cũ); `git diff --check` sạch.

## 2026-12-05 — M11f: Wire app.rs literals to string tables (full i18n complete)

- **Nối dây — toàn bộ 182 vị trí đã đếm giờ qua bảng chuỗi, không còn hardcode tiếng Anh ở UI (chỉ `crates/app/src/app.rs` + `crates/app/src/i18n.rs` + test mới + 1 test cũ sửa theo):** worker infra (commit `42715d3`) đã dịch registry 99 + job 42 + dialogs 2; worker cuối nối nốt app.rs 70 (69 literal + 1 const `TESSERACT_MISSING_MESSAGE`):
  - `job::start_job(req)` → `job::start_job_in(req, self.language())` (ngôn ngữ chốt lúc job bắt đầu, đổi ngôn ngữ giữa chừng không trộn 2 thứ tiếng trong 1 job); `dialogs::pick_pdf_files_async()` → `pick_pdf_files_async_in(self.language())`; palette → `search_tools_grouped_in` / `empty_query_groups_in` + `category_name`; `tool_display` / `run_label` đã có hiệu lực cho cả 22 tool.
  - Bảng mới `AppStrings` (56 trường EN/AR/DE) + hàm câu hoàn chỉnh theo số nhiều/dual (arch §6.3): `done_notice`, `rotation_unchanged_note`, `only_n_files`, `status_tool`, `result_line`, `pages_hidden`, `recent_file_label`, `relative_time_in` (chuyển từ `app.rs` sang `i18n.rs`; `relative_time` cũ giữ làm wrapper EN). Browse cards, Recently used, Recent Files, Continue-with, status bar, palette rows, options panel (Rotate/PDF-to-Images/Protect/Unlock/OCR/Output), bảng rotation (header/cột/method/pages-hidden) đều qua bảng.
  - Tái dùng, không nhân đôi: 2 chuỗi password đã có trong `JobStrings` (`enter_protect_password`, `enter_unlock_password`); heading "Recently used" đã có trong `RegistryStrings`. Cố tình giữ nguyên Latin (như quy tắc M11f): mã method `text-vote`/`osd`, `180°`, `AES-128`, ` dpi`, `%` (DE), tên brand, tool id, hậu tố file, mã ngôn ngữ `eng`, badge `PDF`.
  - Sửa nhỏ trong lúc nối dây: header file thu gọn "(N pages hidden)" số ít giờ đúng "1 page hidden" (trước "1 pages hidden").
- **1 test cũ phải sửa theo thay đổi có chủ đích:** `kittest_rtl.rs` `arabic_home_renders_rtl` — tên "دمج PDF" giờ khớp 2 node (card Most Popular + card Browse, vì Browse đã dịch) nên `query_by_label_contains` (chỉ chịu đúng 1 match) panic; đổi sang `query_all…count() >= 1`, ý đồ test giữ nguyên (nhãn AR có mặt). Cùng lớp sửa như M11d.
- **Test mới (12 test):** 2 unit test trong `i18n.rs` (`app_table_complete` — đủ 56 trường × 3 ngôn ngữ, EN khớp từng chữ với wording cũ, AR/DE khác EN trừ các mục giữ Latin đã liệt kê, EN `tesseract_missing` khớp từng chữ với const pdf-core; `app_plural_helpers` — Done số ít/nhiều, note rotation, only-N-files, status, result line, pages-hidden, recent row, relative time incl. dual AR) + `crates/app/tests/i18n_m11f_wiring.rs` (10 test: notices Protect/Unlock/go-home ở AR/DE, palette groups+rows AR/DE, Browse cards AR/DE, status bar DE, Merge Done AR, batch table AR/DE + screenshot). **Full suite workspace: 257 test duy nhất pass, 0 fail** — 29 suite ok (app 138 incl. lib 69 với 2 test mới + wiring 10 mới; pdf-core 119; doc-test 0 test, ok). Lần chạy song song: 212 pass + 1 fail `ocr01_cancel_writes_nothing` (xem ghi chú race bên dưới); chạy bù serial suite `ocr_m9` (`--test-threads=1`): **9/9 PASS** (119,13 s); 6 suite pdf-core còn lại (organize 14, render_integrity 5, render_smoke 1, rotate 7, security 10, split 7): **44/44 PASS**. `cargo check --workspace --all-targets` pass (chỉ warning cũ).
- **Bằng chứng:** `~/workspace/your_files/PDF-M11-test-evidence/M11e-M11f/` — `batch-merged-ar.png` + `batch-merged-de.png` (bảng gộp 8 dòng, header dịch; AR mirror đúng, options panel sang trái, Run dưới-trái; DE nhãn dài vừa khung), `home-1920-ar.png` + `home-1920-de.png`, `browse-1920-ar.png` + `browse-1920-de.png` (đủ 22 card dịch, không tràn, không tofu — đã mở xem từng ảnh; icon 2 chữ cái trên tên AR lấy chữ đầu Latin+AR, vd "دP" — hành vi có sẵn từ spike C, không phải hồi quy; lưới bảng rotation giữ thứ tự cột LTR như bản EN — thiết kế có sẵn M11c/M11e, chỉ nhãn dịch), `final-tests.log` (log đầy đủ: lần chạy song song + 2 lần chạy bù + doc-test), `README-evidence.md` (mục lục toàn bộ file trong thư mục, cả của 2 worker trước).
- **Ghi chú — race song song có sẵn trong pdf-core (KHÔNG sửa, ngoài phạm vi):** lần chạy song song, `ocr01_cancel_writes_nothing` fail với `PdfiumLibraryBindingsAlreadyInitialized` (nhiều test cùng process khởi tạo PDFium đồng thời) — cùng họ với race tên file PNG tạm đã ghi ở M11e (2 test ghi đè nhau), chỉ khác triệu chứng. Chạy lại serial 9/9 PASS xác nhận là race song song, không liên quan tới M11f (M11f không đụng pdf-core; 2 test mới trong i18n.rs và 10 test wiring đều không chạy qua engine OCR). Đề xuất sửa sau: khởi tạo PDFium 1 lần/process trong harness test (hoặc tách process), cùng với id duy nhất cho tên file PNG tạm đã đề xuất ở M11e.
- **Mục mở còn lại (KHÔNG làm trong đợt này, theo lệnh):** hiển thị `JobOutput.note` — bản dịch đã có đủ trong bảng job (9 mẫu note + 4 câu OCR) và runner đã trả note theo đúng ngôn ngữ, nhưng `JobResult` (app.rs) không có field `note` nên panel kết quả chưa render nó; cần thêm field + render ở panel kết quả (mục riêng).

## 2026-12-05 — M11e: Merged batch Auto-Rotate table (File column)

- **Boss chốt 5/12:** chạy batch nhiều file cần nhìn tổng thể một chỗ — file nào xong, file nào lỗi — để so sánh và phát hiện lỗi nhanh; tách mỗi file một bảng làm vụn cái nhìn tổng thể và bắt cuộn qua nhiều bảng. Bảng batch Auto-Rotate giờ là **1 bảng gộp** có thêm cột File; giữ khả năng mở rộng từng dòng để xem chi tiết từng file.
- **Gốc bug:** tầng job đúng (mỗi file 1 `JobOutput` riêng); dữ liệu mất ở `poll_channels` chỉ lấy `outputs.first()` (comment cũ ghi rõ "table shows the first file") và panel chỉ render `result.rotation_results` của file đầu.
- **Sửa (chỉ `crates/app/src/app.rs` + test mới):** `JobResult` thêm `rotation_by_file: Option<Vec<(String, Vec<PageRotationResult>)>>` — một nhóm (tên file output, các dòng) cho mỗi file có dòng xoay, theo thứ tự chạy; `poll_channels` (`JobMsg::Done`) thu thập đủ outputs của mọi file; panel kết quả render **một bảng gộp 5 cột** (Trang | File | Góc cuối | Confidence | Phương pháp) khi batch có >1 file — một dòng cho mỗi trang của mọi file, gom dưới header theo từng file. Header (dấu `v`/`>` + tên file, ASCII vì glyph hình học bị tofu trong font bundle — ghi chú font M11d) bấm được để **thu gọn/mở rộng** từng file (`PdfApp.rotation_collapsed_files`, mặc định mở hết; file thu gọn chỉ hiện header + "(N pages hidden)"). Chạy 1 file giữ nguyên bảng 4 cột cũ, không thêm cột File; trường `rotation_results` cũ vẫn giữ nguyên cho file đầu.
- **Test mới `crates/app/tests/kittest_autorotate_m11e.rs` (5 test, kittest 1280x800, chạy thật trên tesseract 5.3.4 + PDFium Linux):** batch 2 file (`text-4rot.pdf` + `scan-4rot.pdf`) — state mang đủ 2 nhóm, 4 dòng mỗi nhóm, đúng góc (0/270/180/90), đúng method (text-vote / osd), tổng 8 dòng; render đủ 8 dòng + cột File + tên từng file 5 lần (4 ô + 1 header); thu gọn/mở rộng từng file qua header (file kia vẫn hiện đủ); file đơn giữ bảng cũ, không có cột File; screenshot bằng chứng `batch-merged-en.png`. **5/5 PASS** (chạy lại 3 lần: 54,22 s / 34,40 s trong suite workspace / 9,38 s riêng test screenshot). `cargo check --workspace --all-targets` pass (chỉ warning cũ). Full suite workspace: **245 test duy nhất pass, 0 fail** — gồm 200 pass ở lần chạy song song + 44 pass ở 6 suite chạy bù (organize 14, render_integrity 5, render_smoke 1, rotate 7, security 10, split 7) + 1 test OCR chạy bù serial (xem ghi chú race bên dưới); doc-test 0 test, ok.
- **Bằng chứng:** `~/workspace/your_files/PDF-M11-test-evidence/M11e-M11f/batch-merged-en.png` (đã mở xem: bảng gộp đủ 8 dòng, 2 file, đúng cột) + `m11e-tests.log` cùng thư mục.
- **Ghi chú — race có sẵn ngoài phạm vi M11e (KHÔNG sửa trong commit này):** lần chạy workspace song song, `ocr01_single_page_scan_offline` (pdf-core) fail với text `"alpha bravo charlie"` — đó là nội dung trang 1 của test 3 trang chạy song song. Nguyên nhân: `ocr_pdf` (`crates/pdf-core/src/ocr.rs`) ghi ảnh PNG tạm theo tên chỉ gồm pid + số trang (`pdf-all-in-one-247-ocr-<pid>-<page>.png`), nên 2 test trong cùng process ghi đè nhau. Chạy lại suite `ocr_m9` serial (`--test-threads=1`): **9/9 PASS** (404,39 s), gồm đúng test đã fail — xác nhận là race song song có sẵn, không liên quan tới M11e (M11e không đụng pdf-core). Đề xuất sửa sau: thêm id duy nhất của lần chạy vào tên file PNG tạm.

## 2026-12-05 — M11-verify: OSD measured on bundled Tesseract 5.4.0 — item 3(d) CLOSED

- **Đo OSD bằng đúng engine bundle trong installer M11 (Tesseract 5.4.0.20240606 UB Mannheim, leptonica 1.84.1) trên máy thật của boss (DESKTOP-L5QR0BN, qua SSH, main chat)** — thay vì cài lặng Setup.exe, main chat copy thư mục tesseract từ `dist/win-x64-stage/` (tesseract.exe + 26 DLL + tessdata eng/osd) sang `Downloads\osd-540-test\` rồi chạy `tesseract <ảnh> stdout --psm 0` trên ảnh render 200 dpi (pdftoppm, VM) của file scan thật 6 trang + `scan-4rot.pdf` 4 trang. Kết quả đầy đủ: `spikes/spike-a-osd/osd-540-results.json`.
- **File scan thật 6/6 đúng hướng:** cả 6 trang OSD 90° → Rotate 270°, confidence 4.55 / 20.24 / 10.34 / 18.32 / 4.89 / 9.17 — tất cả trên ngưỡng 2.0 (thấp nhất 4.55, trang 1). So với đo 5.3.4 trước đó (4.16 / 15.30 / 10.79 / 13.94 / 9.38 / 6.61): hướng không đổi, confidence dao động vài điểm theo từng lần render — không có trang nào đổi hướng hay rơi dưới ngưỡng.
- **scan-4rot 4/4 đúng:** 0°/90°/180°/270° theo đúng thứ tự, confidence 15.45 / 13.05 / 14.99 / 14.82 (5.3.4: 15.47 / 15.71 / 12.51 / 15.31).
- **Kết luận: item 3(d) ĐÓNG.** Bundle 5.4.0 đo thật trên máy boss cho kết quả đúng hướng trên cả 10 trang; biên an toàn so với ngưỡng 2.0 vẫn còn (thấp nhất 4.55, gấp ~2,3 lần ngưỡng; ngưỡng U16 2.09 đo trên 5.3.4). Lưu ý script detection nhiễu trên file thật (trang 2–5 nhận "Cyrillic", confidence script chỉ 0.48–4.48) — không ảnh hưởng hướng xoay.

## 2026-12-05 — M11: Final Setup.exe (M11a–M11d) — bản build cuối

- **Bản build cuối M11, từ HEAD `decddd1` (M11d), working tree sạch.** Version 0.1.0, installer **UNSIGNED** (chưa có chứng chỉ OV — spec §8.3; SmartScreen/Defender sẽ cảnh báo khi cài, là đúng như dự kiến). Chứa đủ M11a (Show in Folder), M11b (verify pdfium hash lúc khởi động + sau pack), M11c (Auto-Rotate preflight + bundle Tesseract), M11d (UI pass: palette duyệt, density, status bar, Browse grid). Không nộp đi đâu; boss test lại trên máy thật.
- **Nền kiểm chứng lại trước build:** `cargo check --workspace` pass (chỉ warning cũ: unused deps/fields, 1 deprecated lopdf call); `cargo test --workspace` (PDFIUM_LIB trỏ lib Linux) **215 passed, 0 failed** — khớp nền sau M11d.
- **Build exe Windows:** cross-compile MinGW-gnu (`~/opt/mingw-apt`, GCC 13-win32), `cargo build --release --target x86_64-pc-windows-gnu`, xong trong 6m44s (incremental — target đã có từ M11c; M10 build đầy đủ mất 22m29s). Exe `pdf-all-in-one-247.exe`: **22.620.771 B**, SHA-256 `1899e42c5366140dda98abca68350c1760f995eb718a33e53c6a88188a7cc128`, `PE32+ executable (GUI) x86-64, for MS Windows` (Windows GUI subsystem — không còn console như M10), chỉ import DLL hệ thống Windows.
- **Pack:** `scripts/build-windows-installer.sh --skip-build`, vpk (Velopack) **1.2.161**, rustc 1.100.1. Setup.exe **`com.senguyen.pdfallinone247-win-Setup.exe`: 38.633.785 B**, SHA-256 `8aa168a8a50209b2da5dad313c67ba97f8b7b695cf04e2ddf56ea95c8b3c848a`. Nupkg `com.senguyen.pdfallinone247-0.1.0-full.nupkg`: **31.119.673 B**, SHA-256 `f46b5c0857af21b12b9f43d4b17e0e8f5e97fb248ddee6b887f71843ee7acb7e`. Portable.zip: 31.118.612 B, SHA-256 `e16dc65c86bf91eafcac45f811a688dc65e2146e415210f4a6a8848109e62336`. So với bản trung gian M11c (Setup.exe 38.616.750 B, SHA-256 `8b6408a0…`): khác nhau là đúng vì đã thêm M11d (exe 22.582.991 B → 22.620.771 B).
- **Verify sau pack (script, PASS):** giải nén .nupkg kiểm tra exe + pdfium.dll + tesseract.exe + osd.traineddata trong gói khớp hash nguồn staged. Kiểm chứng độc lập thêm: pdfium.dll trong nupkg **7.586.816 B**, SHA-256 `4b0dec92555d69437bef0df37be630181ab3e83a6823ca264ede355a4f2ef994` (khớp spike D); tesseract.exe + 26 DLL Tesseract + tessdata eng/osd đều có mặt trong `lib/app/`; `releases.win.json` ghi đúng version 0.1.0 + nupkg SHA-256/size khớp. `BUILD-INFO.txt` đầy đủ: version, commit, rustc, linker, vpk, hash nguồn pdfium/tesseract/exe VÀ hash file trong nupkg (4 dòng `sha256 (in nupkg)`) — không thiếu dòng nào.
- **Bẫy gặp lúc pack (đã xử lý, ghi lại để lần sau khỏi vấp):** lần pack đầu fail ở bước `vpk pack` — `cp -a` của Velopack không preserve được ownership của 2 thư mục stage (`THIRD-PARTY-LICENSES`, `tessdata`) khi `TMPDIR=$HOME/workspace/.tmp-build` (filesystem /home từ chối chown trên thư mục; `cp -a` sang /tmp thì chạy). Đã chạy lại với `TMPDIR=/tmp` (lúc đó /tmp trống 512 MB, đủ cho stage ~51 MB + nupkg) và pack PASS ngay. Lưu ý ngược với bẫy M11c (/tmp hết chỗ): lần này /tmp trống nên dùng được; trước mỗi lần pack cần kiểm tra dung lượng trống của cả /tmp và thư mục TMPDIR định dùng.
- **Cảnh báo (không chặn):** vpk báo `No signing parameters provided, 31 file(s) will not be signed` + `1 file(s) will not be signed` — đúng vì UNSIGNED có chủ đích. Warning biên dịch cũ vẫn còn (unused `egui_table`/`tracing-subscriber`, workspace fields thừa, `load_mem_with_password` deprecated).

## 2026-12-05 — M11d: Full UI pass — approved palette, density, status bar, Browse grid

- **Boss quyết 2026-12-05 10:45 (làm theo đúng từng chữ):** (1) bảng màu accent #2563EB + 6 màu category (Organize #8B5CF6, Convert to PDF #3B82F6, Convert from PDF #06B6D4, Edit & Annotate #F59E0B, Optimize & Repair #22C55E, Secure & Share #F43F5E; thành công #22C55E, cảnh báo #F59E0B, lỗi #EF4444, sao #FBBF24; nền #1E1E1E / panel #262626 / viền #3A3A3A); (2) làm HẾT đợt này (theme + mật độ + status bar + sao trên card Browse, không chia 2 đợt); (3) bám mockup `~/workspace/pdf-ui-mockup/mockup.html` (Home + trang Merge sau cải thiện). Nguồn: báo cáo điều tra 2026-12-05 mục 1 (UI đơn điệu: theme mặc định egui, không icon, Browse 1 cột).
- **Theme, 1 chỗ duy nhất (`crates/app/src/app.rs` `apply_theme`, gọi 1 lần ở frame đầu trong `eframe::App::ui`):** `Visuals::dark()` + nền/panel/viền theo bảng duyệt; `widgets.hovered/active` fill + stroke = accent, chữ trắng; `selection.bg_fill` = accent; `selection.stroke` = accent (đây là thứ cho search viền accent khi focus — egui 0.37 vẽ khung `TextEdit` lúc focus bằng `selection.stroke`); `text_styles` Body 14 / Heading 19 / Button 14; `spacing.item_spacing = [6, 4]`, `button_padding = [10, 6]`. Thêm `category_color()` + trường `glyph: char` vào `Tool` (`registry.rs`, đủ 22 entry, không emoji).
- **PHÁT HIỆN VỀ FONT (đo bằng fontTools trên file Ubuntu-Light.ttf mà egui bundle, 2026-12-05):** các ký tự hình học đề xuất (⧉ U+29C9, ✂ U+2702, ↻ U+21BB, ▣ U+25A3, ★ U+2605, ✓ U+2713, ↑/↓ U+2191/2193, → U+2192) đều KHÔNG có trong font — render ra sẽ là tofu trên máy thật, và panic dưới kittest (policy Panic). Ký tự giống-symbol duy nhất font có là • (U+2022). Vì vậy icon KHÔNG dùng ký tự hình học: ô icon màu vẽ bằng `epaint` với 2 chữ cái viết tắt trắng (`tool_abbrev`: "Merge PDF" → "MP"); sao yêu thích vẽ bằng `epaint` (ngôi sao 5 cánh); dấu check tiêu đề kết quả vẽ bằng `epaint` (2 đoạn thẳng); chấm chip dùng • màu category; nút file row giữ ASCII ^/v/x. Trường `glyph` giữ ký tự dự định làm dữ liệu, để dùng khi có font phủ được nó. Ghi chú này cũng là lý do nút Run KHÔNG có mũi tên → (tofu).
- **Top bar:** search 28px → 36px; logo thêm ô màu 26px chữ "P".
- **Home:** drop zone 180px → 120px, `add_space(48)` → 16, các `add_space(12)` → 8; chips cao 32px, gap 6px, chấm màu category; Most Popular grid `[12,12]` → `[8,8]`, card 108px → 84px, ô icon màu 40px + sao yêu thích (click sao thì toggle favourite, không mở tool — kittest bắt); `section_heading` thêm vạch màu 4px + tiêu đề đậm.
- **Browse:** thay nút text 1 cột bằng grid 3 cột, spacing `[8,8]`, card cao 64px (icon 32px + tên + one-line), heading `CollapsingHeader` có chấm màu category + số lượng. Kết quả: mở hết 6 category thì render 22 card (trước ~6–8 tool/màn hình). Lưu ý: OCR PDF thuộc Optimize & Repair (theo `registry.rs` EXPECTED_CATEGORIES), nên Convert from PDF có 8 tool, không phải 9.
- **Trang tool:** drop zone tool 100px → 84px; file row bọc `Frame` nền panel cao 40px, ô "PDF" trắng chữ đỏ + nút ^/v/x; Options panel `default_size` 300 → 320, nhóm option có tiêu đề màu (màu category của tool, "Output" màu accent nhạt #60A5FA — accent #2563EB thuần quá tối cho chữ 12px trên nền #262626) + đường kẻ; nút Run `fill(#2563EB)` + chữ trắng đậm + `min_size([190, 40])`; result panel thêm khung viền xanh lá + nền xanh nhạt + tiêu đề "Done" xanh lá (#4ADE80) kèm check vẽ tay.
- **Status bar mới:** `Panel::bottom("status_bar")` cao 26px, dưới cùng mọi màn hình (dưới cả action bar ở trang tool): chấm xanh lá vẽ tay + "Ready" + "22 tools · Offline — files stay on this computer" (ở trang tool: tên tool + số file) + ngôn ngữ ở đầu xa.
- **Palette:** hàng đang chọn tô nền accent nhạt; group heading chữ nhỏ in hoa màu accent nhạt (#60A5FA, cùng lý do tương phản như trên).
- **SỬA 1 BUG THẬT DO ĐỢT NÀY LỘ RA (card dùng Label):** `Label` mặc định selectable nên sense click-and-drag, nuốt click của card ở đúng vùng chữ — click vào tên/one-line của card không mở tool. Card giờ dùng `Label::selectable(false)`.
- **Test mới (`crates/app/tests/kittest_m11d.rs`, 6 test):** Run ≥ 190×40 trên trang Merge; Browse render ≥ 18 card khi mở hết category (đủ 22); click sao toggle favourite không mở tool + click thân card vẫn mở tool; bảng màu duyệt + viết tắt; `apply_theme` không panic + đúng giá trị; screenshot Home + Merge ra thư mục temp để đối chiếu mockup (`m11d-home.png`, `m11d-merge.png` — đã xem: khớp mockup). **1 test cũ phải sửa theo thay đổi có chủ đích:** `kittest_m7.rs` `palette_empty_query_groups_after_run` query "Recently used" → "RECENTLY USED" vì heading palette giờ in hoa (ý đồ test giữ nguyên: group vẫn hiện).
- **Không đổi:** thứ tự Home, vị trí panel Options bên phải, Run sticky góc dưới-phải, palette Ctrl+K, thứ tự Most Popular cố định (§4.5). Không làm đợt này: sidebar trái (§4), subsection Browse (§2.4), theme sáng. Không đụng `pdf-core`, không đổi job/run logic. **Điểm mở M11c giữ nguyên:** chuỗi mới hardcode tiếng Anh (chưa vào bảng EN/AR/DE); batch Auto-Rotate nhiều file chỉ hiện bảng file đầu tiên.
- **Kiểm chứng:** `cargo check` pass; `cargo test --workspace` (PDFIUM_LIB trỏ lib Linux) **215 passed, 0 failed** (app: 57 unit + 2 + 1 + 6 flow + 6 M11d + 9 M7 + 9 M9g + 7 RTL; pdf-core: còn lại). Các test bắt buộc pass: `home_above_the_fold_at_1280x800`, `assert_above_the_fold` EN/AR/DE, test tràn chips tiếng Đức.
- **Việc còn mở (checklist tay trên Windows thật, cho boss):** màu accent đúng 6 category; icon không tofu ở EN/AR/DE; Run 40px nhìn thấy ngay không cần cuộn; above-the-fold §4.9 vẫn giữ; boss test 1280×800 và 1920×1080, 3 ngôn ngữ EN/AR/DE. Screenshot kittest đã lưu ở `%TEMP%/pdf-all-in-one-247-kittest/m11d-home.png` và `m11d-merge.png` (máy Linux này).

## 2026-12-05 — M11c: Auto-Rotate preflight + results table + bundle Tesseract

- **Diagnosis (smoke test 2026-12-05, báo cáo điều tra mục 2):** Auto-Rotate
  không chạy trên file scan thật của boss vì 2 bug độc lập: (a) máy boss
  không có Tesseract, app không bundle/tải/kiểm tra trước → 6 trang đều
  `Failed` âm thầm, job vẫn `Done`, file output trùng byte tuyệt đối với
  file gốc chưa xoay (SHA-256 `2b3c999c…97ece`); (b) UI làm rơi bảng
  góc/confidence C5b dù dữ liệu đã có sẵn trong `rotation_results`.
  Logic detection trong `pdf-core` là ĐÚNG (OSD phát hiện đúng 90° cả 6
  trang, conf 4.15–14.53; output xoay 270° rồi OSD cross-check về 0°).
- **Boss quyết 2026-12-05 10:45 (3 quyết định, làm theo đúng từng chữ):**
  (1) A2 — NHÉT Tesseract vào bộ cài (không làm A1 lazy-download);
  (2) đồng ý commit file scan thật của boss làm test fixture — boss đã
  biết file chứa bảng kho nội bộ và repo là public, vẫn chốt "có";
  (3) YÊU CẦU CỨNG — khi thiếu Tesseract, job báo lỗi rồi DỪNG, KHÔNG
  xuất file ("đừng xuất file rác máy"). Quy tắc mới này THAY THẾ hành vi
  cũ (job `Done` dù trang `Failed`) — xem A3 bên dưới.
- **A3 preflight — cơ chế chính (chặn "Done giả"):**
  `crates/pdf-core/src/auto_rotate.rs` thêm `resolve_tesseract_binary()`
  (`TESSERACT_BIN` env thắng, rồi binary cạnh exe, rồi `"tesseract"` trên
  PATH — cùng mẫu `PDFIUM_LIB` ở `render.rs`), `tesseract_runs()` (chạy
  `tesseract --version`, exit 0 mới tính là có), `auto_rotate_preflight()`
  và hằng `TESSERACT_MISSING_MESSAGE` (một câu duy nhất cho mọi tầng).
  `crates/app/src/job.rs` `run_rotate`: khi `RotateRequest::Auto`, gọi
  preflight TRƯỚC mọi xử lý — thiếu engine thì trả `RunEnd::Failed`
  (message rõ ràng), không resolve/ghi file output nào. Manual Rotate
  không cần engine, không bị ảnh hưởng. `crates/app/src/app.rs`:
  `open_tool` refresh cache `rotate_tesseract_available` khi mở T-ORG-09
  (~10 ms); `options_ready` chặn Run (nút disabled + lý do hiện bên cạnh)
  khi Auto được chọn mà cache = false; `start_run` kiểm tra live lại một
  lần nữa (phòng caller bypass nút); panel T-ORG-09 hiện cảnh báo ngay
  cạnh lựa chọn Auto (cùng mẫu panel OCR). `auto_rotate()` (pdf-core) giờ
  dùng binary đã resolve (bundle cạnh exe thắng PATH) — nhưng pdf-core
  KHÔNG fail-fast khi thiếu engine: per-page `Failed` vẫn đúng rule 11
  (test cũ `auto_rotate_missing_tesseract_reports_failed_pages` vẫn pass);
  preflight fail-fast chỉ ở tầng app/job.
- **A4 cảnh báo:** `poll_channels` (job `Done`) đếm `Failed`/`Unchanged`
  từ `rotation_results` trên toàn batch; nếu > 0, notice "Done" được nối
  thêm: "Note: N of M pages left unchanged (F failed, U could not be
  determined) — see the table below." Sau A3, thiếu engine không bao giờ
  tới được đây (job đã fail trước) — A4 chỉ còn ý nghĩa cho trang fail
  vì lý do khác (trang hỏng, stored `/Rotate` không phải bội 90°, OSD từ
  chối). Bảng trong result panel chỉ hiện file đầu tiên (theo quy tắc
  panel hiện 1 file); notice đếm toàn batch.
- **B bảng kết quả C5b:** `JobResult` thêm
  `rotation_results: Option<Vec<PageRotationResult>>`;
  `poll_channels` copy từ `JobOutput`; result panel render bảng
  **Trang | Góc cuối | Confidence | Phương pháp** (`egui::Grid`, 4 cột):
  góc dạng `270°`; confidence `"{:.2}"` khi có, `"—"` khi `None` (U-20
  vẫn mở — không bịa số cho text-vote/unchanged/failed); phương pháp
  `text-vote`/`osd`/`unchanged`/`failed`. Chỉ Auto-Rotate mới có rows
  (`None` ở mọi tool khác → bảng không hiện).
- **A2 bundle Tesseract vào installer:**
  - Nguồn: UB Mannheim `tesseract-ocr-w64-setup-5.4.0.20240606.exe`
    (50.175.248 B, SHA-256
    `c885fff6998e0608ba4bb8ab51436e1c6775c2bafc2559a19b423e18678b60c9`,
    tải qua TLS từ github.com — release không công bố checksum nên đây
    là hash quan sát được, ghi lại để đối chiếu khi tải lại).
  - **Vì sao 5.4.0, không phải 5.3.4:** repo UB Mannheim chỉ có ĐÚNG 1
    release kèm asset tải được (v5.4.0.20240606); tag v5.3.4.20240503 và
    v5.5.3.20260724 không có asset (404 khi hỏi release theo tag).
    Ngưỡng OSD 2.0 được tune trên 5.3.4 — xem mục U16 bên dưới + việc
    còn mở (smoke test Windows kiểm chứng lại OSD trên bản bundle
    5.4.0).
  - **Closure runtime:** 26 DLL + `tesseract.exe` (tính bằng
    `objdump -p` lan truyền qua import table; mọi import không resolve
    được đều là DLL hệ thống Windows — `KERNEL32`, `USER32`, `msvcrt`,
    …). Chỉ vendor `eng.traineddata` + `osd.traineddata` (không lấy
    training tools, docs, man pages của installer — 139 file / 249 MB).
  - **Strip debug:** `libtesseract-5.dll` mang ~97 MB section
    `.debug_*` (`.debug_info` một mình ~81 MB) và `tesseract.exe`
    ~1,4 MB. `x86_64-w64-mingw32-strip --strip-debug` chỉ gỡ các
    section đó: libtesseract 101.471.336 → 4.197.120 B, exe 1.585.024 →
    126.348 B. Kiểm chứng: export table giống hệt trước/sau (9.010
    symbol), import table của exe giống hệt, không còn section
    `.debug`. 25 DLL còn lại không có debug section — và `strip` vẫn
    viết lại bytes dù không gỡ gì — nên chúng được copy NGUYÊN BẢN từ
    installer (repo bytes = upstream bytes). Hai file đã strip được
    ghi rõ hash trước/sau trong `third-party/tesseract-win64/README.md`
    để tái tạo/đối chiếu.
  - **Vendor trong repo:** `third-party/tesseract-win64/` (~36 MB:
    exe + 26 DLL + `tessdata/` + `licenses/` + README provenance).
    Lý do vendor thay vì tải lúc pack: theo mẫu `pdfium.dll` đã có
    trong repo (`spikes/spike-d-pdfium/pdfium/win/bin/`); và file
    `libtesseract-5.dll` gốc 101 MB vượt giới hạn 100 MB/file của
    GitHub nên không thể push bản chưa strip.
  - **License:** `licenses/tesseract.txt` (Apache-2.0, nguyên văn từ
    `doc/LICENSE` của installer), `licenses/leptonica.txt` (Leptonica
    license BSD-style, lấy từ upstream DanBloomberg/leptonica),
    `licenses/NOTICE-tesseract.txt` (danh mục toàn bộ component +
    license + upstream). Cả 3 được copy vào
    `THIRD-PARTY-LICENSES/` của installer. Audit đầy đủ từng chữ của
    license cho 25 DLL transitive (libpng, libjpeg-turbo, libtiff,
    …) vẫn còn mở — xem "Việc còn mở".
  - **Script** (`scripts/build-windows-installer.sh`): kiểm tra đủ
    26 DLL + exe + 2 traineddata + 3 file license trước khi pack;
    stage `tesseract.exe` + DLL cạnh exe, `tessdata/` cạnh exe (layout
    bản Windows của tesseract tự tìm tessdata cạnh exe — không cần
    `TESSDATA_PREFIX`); ghi version + hash (exe, libtesseract,
    eng/osd) + số DLL vào `BUILD-INFO.txt`; verify sau pack mở rộng
    sang `tesseract.exe` + `osd.traineddata` trong `.nupkg` (cùng mẫu
    M11b). Setup.exe tăng 22.743.610 B (M10) → 38.616.750 B (nupkg
    31.102.638 B). `docs/packaging.md` §1/§3/§4 cập nhật theo.
  - **Thay đổi spec (ghi theo quy tắc CHANGELOG):** A2 thay thế
    trigger lazy-download E7 (`architecture-spec.md` §3.1 E7: Tesseract
    lazy, trigger lần Run đầu của OCR/Auto-Rotate) — từ nay Tesseract
    được bundle lúc cài, không tải về lúc chạy. LibreOffice vẫn lazy
    như cũ.
- **Fixture file scan thật:** `fixtures/scan-real-boss-6page.pdf`
  (2.937.869 B, SHA-256
  `ec66657fa7ca067f4c545746beb9a7f2bc6106fe4fd0224386bc33cc12d711a2`,
  md5 `e8b41c68102bfa5cb112dcc50ab5e7ca`) — lấy qua SSH từ
  `E:\Downloads\Scan\img-Z03155617.pdf` trên máy boss, kiểm chứng
  size + hash khớp trước khi commit; ghi vào `fixtures/MANIFEST.md`
  (kèm lý do boss đồng ý). 6 trang Letter, không text layer, mỗi trang
  1 ảnh JPEG 1700×2200 @200 dpi, chữ nằm ngang 90°.
- **Re-tune ngưỡng U16 — NGƯỠNG GIỮ NGUYÊN 2.0, U16 ĐÓNG:**
  probe 2026-12-05 (tesseract 5.3.4 + osd.traineddata 1:4.1.0-2, render
  150 dpi grayscale, `tesseract --psm 0`): **38 phép đo — 35 đúng,
  1 sai, 2 từ chối.** Corpus: file boss ở cả 4 hướng hiển thị (24 phép
  đo, xoay ảnh bằng PIL), file boss đã xoay đúng về 0° (6), fixture
  scan tổng hợp (8). Confidence đúng thấp nhất **2.09** (trang 5–6 của
  file boss sau khi xoay về 0°), sai cao nhất **0.93** (trang 1 file
  boss ở hướng 0°, OSD đoán 180°). Ngưỡng 2.0 nằm trong khoảng đo được
  (0.93, 2.09]: nhận đúng cả 35 đáp án đúng, loại đúng đáp án sai duy
  nhất — nên **GIỮ 2.0, không đổi code**. 2 từ chối là trang ít chữ và
  trang trắng (OSD không trả confidence — đúng hành vi từ chối, không
  phải đoán mò). Kết quả thô:
  `spikes/spike-a-osd/u16-retune-results.json`; doc comment của
  `OSD_CONFIDENCE_THRESHOLD` và `docs/spike-a-osd.md` §2 đã cập nhật
  (U16 đóng). Lưu ý: biên mỏng ở phía đúng (2.09 so với 2.0) — trang
  bảng ít chữ sau khi xoay thẳng có thể rơi dưới ngưỡng ở lần chạy
  khác; đó là false-negative an toàn (trang ở yên, không xoay sai),
  không phải false-positive.
- **Test mới (5 test, đều pass — xem số liệu full suite bên dưới):**
  - `crates/pdf-core/tests/auto_rotate_m8.rs`
    `auto_rotate_vector_real_scan_boss_file`: file thật 6× Osd 270,
    conf ≥ 2.0, `/Rotate` output 270×6, OSD cross-check output 0° cả
    6 trang.
  - `crates/app/src/job.rs`
    `start_job_rotate_auto_without_tesseract_fails_without_output`:
    `TESSERACT_BIN` trỏ binary không tồn tại → job `Failed` có
    message nêu Tesseract, KHÔNG có file output `in-rotated.pdf`
    (guard RAII khôi phục env sau run; chỉ test này trong binary dùng
    Auto job nên không race).
  - `crates/app/tests/kittest_autorotate_m11c.rs` (2 test): chạy
    Auto-Rotate thật trên `text-4rot.pdf` (4 rows text-vote
    0/270/180/90, conf "—" ×4) và `scan-4rot.pdf` (4 rows osd,
    conf ≥ 2.0) — assert cả state `rotation_results` lẫn cell label
    exact trong cây widget (heading "Rotation results", 4×
    "text-vote"/"osd", từng góc đúng 1 lần).
  - `crates/app/tests/kittest_autorotate_no_engine.rs` (1 test, file
    riêng — 1 test/binary để override `TESSERACT_BIN` không race):
    mở T-ORG-09 ở chế độ Auto khi thiếu engine → `start_run()` false,
    notice nêu Tesseract, không job, không file output, cảnh báo hiện
    trên trang.
- **Kiểm chứng build Windows:** `scripts/build-windows-installer.sh`
  chạy đủ (cross-compile release `x86_64-pc-windows-gnu` với code M11c
  mới + pack) exit 0: exe mới 22.582.991 B, SHA-256
  `1e27545993d702c187023494593cd41e6fa3f9c7c80b91c0a06348dba97af61c`,
  Setup.exe 38.616.750 B, SHA-256
  `8b6408a021374ce3e65398696cae12a26fcf6e4257374f9f729ff2a7e80ac6b8`,
  verify trong nupkg pass (pdfium + exe + tesseract). Lưu ý: lần chạy
  `--skip-build` đầu tiên fail vì `/tmp` (tmpfs 512 MB) hết chỗ khi
  vpk copy stage — đã dọn scratch `/tmp` (239 MB tess-extract + 48 MB
  setup exe + 16 MB strip-test + 36 MB renders re-tune) rồi chạy lại
  pass; không phải lỗi code. (Bản pack này dùng exe M11c mới; bản
  `--skip-build` trước đó dùng exe M10 cũ chỉ để kiểm chứng script.)
- **Test full suite:** `cargo test --workspace` với `PDFIUM_LIB` spike-D,
  2026-12-05: **208/208 pass, 0 fail** (app lib 56,
  kittest_autorotate_m11c 2, kittest_autorotate_no_engine 1,
  kittest_flow 6, kittest_m7 9, kittest_m9g 9, kittest_rtl 7,
  auto_rotate_m8 9, compress_m9 8, export_m9 12, images_to_pdf_m9 13,
  merge_m7 16, merge_m8 8, ocr_m9 9, organize_m9 14, render_integrity 4,
  render_smoke 1, rotate_m8 7, security_m9 10, split_m8 7).
  `cargo check --workspace` pass (chỉ warning có sẵn: unused deps +
  lopdf deprecated API ở `security.rs`).
- **Việc còn mở:**
  - Smoke test tay trên Windows thật (bắt buộc trước khi coi xong):
    cài Setup.exe M11c → `tesseract --version` chạy được từ thư mục
    cài (bundle load đúng, đủ DLL + tessdata) → Auto-Rotate file scan
    thật của boss → 6× Osd 270, cross-check 0°; kiểm tra bảng C5b hiện
    đúng; gỡ Tesseract khỏi PATH máy test rồi chạy lại để thấy job
    Failed có message (A3) thay vì Done giả.
  - OSD trên bản bundle 5.4.0 chưa được đo trực tiếp (VM Linux không
    chạy được exe Windows) — ngưỡng 2.0 tune trên 5.3.4; smoke test
    trên sẽ xác nhận 6 trang file boss vẫn qua ngưỡng trên 5.4.0.
  - Audit license đầy đủ từng chữ cho 25 DLL transitive (chỉ mới ghi
    tên license + upstream trong NOTICE; 2 text đầy đủ đã có là
    Tesseract Apache-2.0 và Leptonica BSD).
  - i18n: các chuỗi mới (bảng, cảnh báo, message thiếu engine) đang
    hardcode tiếng Anh như các chuỗi panel T-ORG-09/OCR hiện có — chưa
    đưa vào bảng ngôn ngữ (EN/AR/DE).
  - Batch Auto-Rotate nhiều file: bảng chỉ hiện file đầu tiên (theo
    quy tắc panel hiện 1 file); notice A4 đếm toàn batch.

## 2026-12-05 — M11b: Verify pdfium hash at startup + verify after pack (P0)

- **Diagnosis (smoke test 2026-12-05, báo cáo điều tra mục 4; chẩn đoán
  qua SSH bởi main chat, boss cho phép) — H1(a) ĐƯỢC XÁC NHẬN, H2 BỊ
  LOẠI:** file `pdfium.dll` sai trên máy boss (5.566.668 B, SHA
  `2AEB30D5…`) là tiền tố byte-chính-xác của file đúng, bị cắt ngắn
  lúc Velopack giải nén khi cài (08:30:30 ngày 5/12). So sánh
  byte-by-byte 5.566.668 byte chung: diffs = 0 (cả 6 chunk 1 MB đều
  0 khác biệt); file sai = đúng 73,4% đầu của `pdfium.dll` thật.
  Header PE giống hệt nhau (MZ, peOff 120, machine 0x8664, 10
  sections, bảng section giống từng byte); điểm cắt nằm giữa section
  `.rdata` (bắt đầu 0x4E3A00, dài 2.313.216 B; file dừng ở 5.566.668
  B, mới được ~449 KB trong `.rdata`). Chuỗi `FPDF_InitLibrary`
  (bad 0 / good 2), `KERNEL32.dll` (0/1) đều mất; version resource
  nằm ở `.rsrc` cuối file nên VER của file sai trống hoàn toàn, file
  đúng là FileVersion 158.0.8125.0, ProductName `pdfium`, Company
  `Google Inc.`, Desc `PDFium (compiled by github.com/bblanchon)`.
  Đây là lý do LoadLibrary báo lỗi 193 (ERROR_BAD_EXE_FORMAT):
  header còn nguyên nhưng thiếu phần thân, loader không resolve
  được import/relocation. MSVCP140/VCRUNTIME140/api-ms-win-crt = 0
  ở cả 2 file — bản pdfium này link tĩnh, không liên quan MSVC
  runtime. Đã loại trừ: `packages\` chỉ có đúng 1 file `.nupkg`
  nguyên vẹn (15.229.498 B) + `.velopack_lock`, không nupkg lạ;
  Defender: 7 lần phát hiện trong lịch sử đều cũ (tháng 3–11/2026),
  không lần nào ngày 5/12, không chạm tới app hay `pdfium.dll`;
  Event log Application 08:20–08:45 không có lỗi nào — Velopack báo
  thành công dù file chưa ghi đủ. File `.bad` vẫn giữ nguyên trên
  máy boss (`current\pdfium.dll.bad`) nếu cần đối chiếu thêm. Gói
  cài nguyên vẹn (nupkg SHA `ff79bae0…` khớp VM; file trong nupkg
  đúng 7.586.816 B / SHA `4b0dec92…`); app không tự tải/ghi đè
  `pdfium.dll`. Chi tiết đầy đủ trong báo cáo
  `~/workspace/your_files/Bao-cao-dieu-tra-4-bug-smoke-test-PDF-2026-12-05.md`
  mục 4.
- **Fix (a) — verify lúc khởi động (`crates/pdf-core/src/render.rs`):**
  hằng mới `EXPECTED_PDFIUM_SHA256 =
  4b0dec92555d69437bef0df37be630181ab3e83a6823ca264ede355a4f2ef994`
  (64 ký tự) và `EXPECTED_PDFIUM_LEN: u64 = 7_586_816` (đo spike D);
  hàm public mới `verify_pdfium_library(path)` đọc file, kiểm tra
  size + SHA-256 (dep mới `sha2 = "0.10"` ở `[workspace.dependencies]`
  + `crates/pdf-core/Cargo.toml`; pdf-core trước đây chưa có crate
  hash nào). `pdfium_gateway()` gọi verify cho ứng viên `.dll`
  TRƯỚC `bind_to_library` và phân biệt 3 trạng thái thay vì gộp
  thành "missing": (1) không thấy file → `missing`; (2) thấy file
  nhưng sai size/hash → `corrupt: expected sha256 <…> (7586816 B),
  got <…> (<n> B) — reinstall/repair`; (3) hash đúng nhưng
  LoadLibrary lỗi → `could not load … (Windows error …)`. Câu
  `"PDFium rendering engine is missing"` cũ hiện cả khi file tồn tại
  nhưng load lỗi (thông báo boss thấy là `"Thumbnail unavailable:
  ..."` ở `app.rs:1143` qua `error.rs:50-51`) — giờ chỉ dùng khi
  thật sự không có file nào; có file nhưng hỏng thì message là
  `"could not be loaded"` + lý do `corrupt`/`could not load`. Ứng
  viên không phải `.dll` (Linux `.so`, macOS `.dylib`) là binary
  khác, khác hash nên bỏ qua bước verify. Khi đổi bản pdfium mới:
  cập nhật hằng + `docs/packaging.md` (§4a, quy trình 4 bước) +
  CHANGELOG.
- **Fix (b) — verify sau khi pack
  (`scripts/build-windows-installer.sh`, bước 5 mới):** sau `vpk
  pack`, giải nén `.nupkg` ra thư mục tạm, `sha256sum
  lib/app/pdfium.dll` + exe trong gói, so với hash file nguồn đã
  stage; fail build nếu khác. `BUILD-INFO.txt` ghi thêm hash của
  file TRONG nupkg (`pdfium.dll sha256 (in nupkg)` / `exe sha256 (in
  nupkg)`), không chỉ file nguồn. Đã kiểm chứng logic với nupkg M10
  thật: hash trong gói khớp hash nguồn (`pdfium.dll 4b0dec92…`, exe
  `80040612…`).
- **Tests mới (4, `crates/pdf-core/tests/render_integrity.rs`):**
  `corrupt_file_is_rejected_as_corrupt` (file giả sai hash → lỗi
  chứa `corrupt` + hash kỳ vọng đầy đủ + `reinstall/repair`),
  `missing_file_is_reported_missing_not_corrupt`,
  `spike_windows_dll_matches_expected_hash` (assert hash của
  `spikes/spike-d-pdfium/pdfium/win/bin/pdfium.dll` khớp hằng — tránh
  quên cập nhật hằng khi đổi binary → báo corrupt sai), và
  `good_library_binds_ok` (bind OK với lib tốt, qua `PDFIUM_LIB`
  trỏ `.so` Linux như `render_smoke`).
- **Tests:** `cargo check` toàn workspace pass; `cargo test
  --workspace` (với `PDFIUM_LIB` trỏ `.so` Linux): **203 passed, 0
  failed** — app 86 (lib 55 + kittest_flow 6 + kittest_m7 9 +
  kittest_m9g 9 + kittest_rtl 7) + pdf-core 117 (trong đó test mới
  `render_integrity` 4/4 pass, `render_smoke` 1/1).
- **Still open:** nhánh LoadLibrary thật (hash đúng nhưng bind lỗi)
  chỉ test được trên Windows — test Linux chỉ cover nhánh hash.
  Trên máy Windows thật: cài bản có DLL bị cắt ngắn phải thấy
  message `corrupt` lúc khởi động thay vì LoadLibrary error 193.
- **NOT in scope (P1, cân nhắc sau khi P0 chạy ổn):** self-heal /
  Velopack hook / tích hợp crate velopack. Không đụng Auto-Rotate
  hay UI trong hạng mục này.

## 2026-12-05 — M11a: Fix "Show in Folder" for paths with spaces (raw_arg /select)

- **Bug (smoke test 2026-12-05, báo cáo điều tra mục 3):** nút
  "Show in Folder" sau khi Rotate lần 2 không hiện file. Đường dẫn
  thì ĐÚNG (`...-rotated (2).pdf`, file tồn tại) — chỉ sai cách
  truyền arg cho Explorer: nhánh Windows của `show_in_folder`
  (`crates/app/src/dialogs.rs`) gọi
  `.arg(format!("/select,{}", path_str))`. Khi đường dẫn có khoảng
  trắng (hậu tố ` (2)` do trùng tên đích), Rust std quote cả token
  `/select,<path>` thành `"/select,..."` nên Explorer không nhận
  switch `/select` và mở thư mục mặc định thay vì chọn file. Bất kỳ
  đường dẫn nào có khoảng trắng cũng hỏng, không riêng ` (2)`.
- **Fix (chỉ 1 file, 1 hàm):** nhánh Windows giờ build token
  `/select,"<path>"` (chỉ quote phần path) và truyền qua `raw_arg`
  (`std::os::windows::process::CommandExt`, stable từ Rust 1.57;
  repo yêu cầu Rust 1.85) để Rust std không quote lại. Windows cấm
  ký tự `"` trong tên file nên không cần escape thêm. Phần build
  token tách thành helper KHÔNG cfg `select_arg(path: &Path) ->
  String` để test được trên mọi nền tảng. `job.rs`/`app.rs` không
  đổi.
- **Tests mới (3):** `dialogs::tests::select_arg_quotes_path_with_spaces`
  (path có ` (2)` → đúng `/select,"E:\...\file (2).pdf"`),
  `select_arg_quotes_plain_path_too`, và
  `job::tests::start_job_rotate_twice_same_output_name_second_is_suffixed`
  (Rotate 2 lần cùng tên đích → output thứ 2 là
  `img-Z03155617-rotated (2).pdf`, file tồn tại — khóa lại để đường
  dẫn không hồi quy; tham khảo bản tái hiện tạm
  `/home/hatch/showfolder-repro-tmp`, chỉ dùng code repo nên không
  vi phạm clean-room).
- **Still open:** hành vi Explorer thật (highlight đúng file ` (2)`)
  KHÔNG kiểm chứng được từ VM Linux — smoke test tay trên máy
  Windows của boss là bắt buộc: Rotate 2 lần, bấm "Show in Folder"
  ở lần 2, kiểm tra Explorer chọn đúng file ` (2)`.

## 2026-12-05 — M10: Setup.exe packed (Velopack 1.2.161, UNSIGNED) + build-script fixes

- **Setup.exe packed and verified.** `vpk 1.2.161` installed (boss
  approved the `dotnet tool install -g vpk` card 2026-12-05 06:56);
  `scripts/build-windows-installer.sh --skip-build` exits 0 in ~5 s.
  `dist/win-x64/com.senguyen.pdfallinone247-win-Setup.exe`
  22,743,610 B, SHA-256
  `d9c219f7aa7ab95da692898510b5e7bc3473432c52104bcb3a3a0bf7b29cb710`
  (byte-identical across the re-pack after the script fixes below).
  Also produced: `com.senguyen.pdfallinone247-0.1.0-full.nupkg`
  15,229,498 B (contains the 22,557,671 B exe + `pdfium.dll`
  7,586,816 B, SHA-256 `4b0dec92…` matching spike D + LICENSE),
  `com.senguyen.pdfallinone247-win-Portable.zip`,
  `releases.win.json`, `SHA256SUMS.txt`, `BUILD-INFO.txt` (now
  complete: linker + vpk lines filled). `dist/` git-ignored, no
  binaries committed.
- **Decision (boss, 2026-12-05 06:56): NO OV code-signing
  certificate.** The installer stays UNSIGNED; SmartScreen/Defender
  warnings at install time are expected behaviour for an unsigned
  build, not a defect. Spec §8.3 ("An unsigned release is not a
  release") still stands for a real release — signing would need the
  OV cert bought and stored in CI secrets.
- **Build-script fixes (this cleanup).** `BUILD-INFO.txt` `linker:`
  was empty because the script called the bare
  `x86_64-w64-mingw32-gcc` (not on PATH) — now uses the `$LINKER`
  variable (persistent MinGW copy); `vpk:` was empty because
  `vpk --version` is not a valid vpk command (exits 1) — the version
  is now read from `vpk --help` ("Velopack CLI 1.2.161, ...") with a
  `dotnet tool list -g` fallback. `docs/packaging.md` corrected the
  installer filename to `com.senguyen.pdfallinone247-win-Setup.exe`
  (was the wrong `PDFAllInOne247Setup.exe`).
- **Still open:** Windows smoke test on the boss's real machine
  (checklist `docs/windows-smoke-test-checklist.md`, 60–90 min) —
  needs scheduling; app-side Velopack wiring + installer icon not
  done yet.

## 2026-12-05 — M10: Windows cross-compile + installer packaging (Velopack)

- **Windows binary built on the Linux VM (`x86_64-pc-windows-gnu`,
  MinGW GCC 13.2.0, `CARGO_BUILD_JOBS=2`).** Release build 22m 29s
  (full) + 3m 44s (incremental rebuild). Current staged exe
  `pdf-all-in-one-247.exe` 22,557,671 B, SHA-256
  `8004061299f8519219278dede7694696a0338f4bb8ca1d736bfefbc8cf660727`,
  PE32+ x86-64, imports only Windows system DLLs; subsystem verified
  **Windows GUI** (`Subsystem 00000002`) after adding
  `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`
  to `crates/app/src/main.rs` (before that the exe was console
  subsystem and would flash a console window next to the GUI).
  Toolchain that survives VM restarts: Ubuntu MinGW .debs extracted
  to `~/opt/mingw-apt` (apt installs are wiped on restart; llvm-mingw
  tried and rejected — no `libgcc`/`libgcc_eh`, breaks the
  `rust-fontconfig` link; cargo-xwin/MSVC pending `aka.ms` approval).
- **Packaging (`docs/packaging.md`,
  `scripts/build-windows-installer.sh`, commits `37bd773` +
  `1732e9a`).** Stage layout: exe + `pdfium.dll` (7,586,816 B,
  chromium/8125, spike D measurement) + `LICENSE` +
  `THIRD-PARTY-LICENSES/pdfium.txt` in `dist/win-x64-stage/`; `dist/`
  git-ignored, binaries never committed. `vpk pack` (Velopack 1.2.161,
  .NET SDK 8) NOT run yet — `dotnet tool install -g vpk` needs a user
  approval that timed out; resume with
  `scripts/build-windows-installer.sh --skip-build` once approved.
- **Verification env note (also in CONTRIBUTING.md):** headless VM
  needs `mesa-vulkan-drivers` (lavapipe) or the 4 `egui_kittest`
  screenshot tests fail with "No adapter found"; tesseract 5.3.4 +
  tessdata `eng`/`osd` must be present or the 9 OCR tests fail.
  M9 baseline re-verified green 196/196 across 21 test binaries
  (see M9 entry context).
- **Known gaps:** installer will be UNSIGNED until an OV certificate
  is bought (spec §8.3: "An unsigned release is not a release");
  app-side Velopack wiring (crate 1.2.161, update UI, feed URL) and
  installer icon not done yet. Windows smoke test (install + one
  Merge job, §9.4) still needs a real Windows machine.

## 2026-12-05 — M10 prep: Windows smoke test checklist (docs only, no code)

- **New doc (`docs/windows-smoke-test-checklist.md`, 433 lines,
  commit `69371c6`):** step-by-step smoke test for a real Windows
  machine, written from the spec in this repo (architecture-spec.md
  §§1/4/8/9.4, ui-spec.md §§4.9/5/7, group specs). Covers: Velopack
  per-user install (no admin prompt), first-launch onboarding,
  Ctrl+K + first file drop, all 10 MVP tools with fixture files,
  steps, expected results and independent verification in a second
  PDF reader, Velopack delta-update watch-item (issue #947), 200-page
  sanity check, clean uninstall, result sheet (PASS/FAIL/N/A) +
  overall pass/fail criteria, and a short boss guide (files to
  prepare, ~60–90 min estimate, result report template).
- **Open items recorded in the checklist (not decided here):** the
  spec states no minimum Windows version — the test sheet records
  the machine's `winver`; the M10 session can only start once a
  `Setup.exe` with version + commit is supplied (`vpk pack` still
  pending approval).

## 2026-12-04 — M9g: Options panels for the M9 tools (UI wiring)

- **Panels (`app` `app.rs`, `show_tool_page`).** Every M9 tool
  whose options were previously runner-only now has a panel, and
  `start_run` feeds the panel state into the job request:
  - Protect (T-SEC-01): new password + confirmation, optional
    permissions (owner) password, current password when the input
    is already protected, AES-256 (recommended) / AES-128 radios.
    Run stays disabled until a password is set and confirmed
    (`options_ready`); a mismatch refuses the run with a plain
    notice. Passwords move into the request and are cleared from
    UI state the moment the run starts, and again whenever the
    tool page changes — they are never stored, logged, or written
    to disk (security.md cross-cutting rules 1–3).
  - Unlock (T-SEC-02): current-password field; Run disabled
    until it is non-empty.
  - OCR (T-OCR-01): checkboxes for exactly the languages with
    installed data (new engine helper
    `pdf_core::available_languages`, from `tesseract
    --list-langs`, refreshed in `open_tool`; `osd` excluded —
    it is orientation data, not a document language). At least
    one language stays picked. When tesseract is missing the
    panel says OCR cannot run on this machine.
  - PDF to Images (T-CFP-01..05): resolution slider (36–600
    dpi, default 150); JPEG quality slider (10–100%, default
    85) for JPG only.
  - Rotate (T-ORG-09): Auto-Rotate vs manual turn, with the
    manual amount (90° clockwise / 90° counter-clockwise /
    180°). Default is the M8 behaviour (manual 90° clockwise).
  - Compress (T-CMP-01): the existing "smaller file" checkbox
    is now wired — it picks quality Low, otherwise Medium
    (previously the checkbox toggled state the runner ignored).
- **Still panel-less in M9g (recorded as remaining Phase 1
  work, not hidden):** Split ranges (T-ORG-02), Merge ranges
  (T-ORG-01), the Organize plan editor (T-ORG-03/04 — the tool
  runs the identity plan from the UI, i.e. a copy), and PDF to
  Text page scope (T-CFP-12). All four run on their spec
  defaults from the UI; their runners and engines are complete
  and tested. These need a page-range editor and a page-reorder
  editor, which are bigger UI pieces than option controls.
- **Tests:** 9 kittest tests (`kittest_m9g.rs`: Protect round
  trip, mismatch and empty-password refusals, Unlock round
  trip, OCR panel run, Compress wiring, PDF-to-Images DPI
  flowing through (300 dpi → 2550x3300 JPG), Rotate manual 180°
  (stored `/Rotate` verified), all new panels rendering without
  panic). Panel state is set through `*_for_test` setters — the
  same state the panel widgets write — following the existing
  `set_output_dir_for_test` precedent.

## 2026-12-04 — M9f: OCR PDF (T-OCR-01) — the last of the 10 MVP tools

- **Engine (`pdf-core` `ocr.rs`, `ocr_pdf`).** Per page, in
  document order: a page with a real text layer is left exactly
  as it is (rule 3); other pages are rendered with PDFium (300
  dpi default) and recognized with the system `tesseract` CLI
  (TSV output, one row per word with pixel boxes); the words are
  added as a hidden text layer — a new content stream appended
  to the page's `/Contents`, drawing the words with rendering
  mode 3 (invisible, `3 Tr`) at the positions tesseract found
  them, in a standard Helvetica / WinAnsiEncoding font that needs
  no embedding. The page's original content is never re-encoded:
  image XObjects are untouched, so the page displays
  pixel-identical (verified by a render comparison in the
  tests). A page with no recognizable words is copied unchanged
  (rule 4); a failed page is copied unchanged, recorded against
  that page, and the run continues (rule 6). The document is
  loaded once, modified in memory, and saved once at the end —
  a cancelled or failed run writes nothing, and an encrypted or
  damaged input fails before any recognition (E-06). The output
  is verified by re-opening it and extracting the new layers.
- **Team decisions for the UNDETERMINED points (ocr-ai.md):**
  U-01 default language is `eng` (the user picks from installed
  tessdata when the M9 options panel ships); a picked language
  with no installed data fails the run before recognition,
  naming the language (E-05). U-03: no straightening/rotation
  before recognition — pages are recognized as they are. U-02:
  page scope is all pages by default (a `PageSelection` may
  restrict the run). U-04: bookmarks, annotations, form fields
  and document properties are preserved — the load-modify-save
  approach keeps the whole document structure, touching only
  pages that gain a layer. The engine uses the system tesseract
  CLI and already-installed tessdata, with no download step in
  this milestone, so a run with installed data works offline
  (V-03); the lazy-download UI (T-OTH-02) is a later milestone.
  Words with no WinAnsi mapping are skipped, never garbled (the
  hidden layer is WinAnsi; Latin-1 and common punctuation map to
  their WinAnsi bytes).
- **New error variant:** `Error::EngineUnavailable { detail }`
  (kind `"engine_unavailable"`) for a missing tesseract binary
  or missing language data; the runner maps it to
  "OCR is unavailable: …".
- **Runner (`app` `job.rs`).** `is_implemented` adds T-OCR-01;
  `JobRequest` gains `ocr: Option<OcrOptions>` (`None` = spec
  defaults: English, 300 dpi, all pages); default output
  `-ocr.pdf`; the note states how many pages gained a layer,
  which pages already had text, and which could not be
  recognized (E-01: "No page needed recognition — every page
  already has text.").
- **Tests:** 9 engine tests (`ocr_m9.rs`: 3-page scan gains
  searchable text with pixel-identical renders, mixed
  text+scan page (page 1 byte-identical in content), 1-page
  offline scan, already-searchable no-op, blank page copied
  unchanged, unknown language / missing tesseract / encrypted
  input fail before recognition, cancel writes nothing) + 3 job
  tests (scan round trip with note, already-searchable no-op,
  unknown language fails).
- **Fixture lesson (recorded so it is not repeated):** a scan
  fixture built with `images_to_pdf` sizes pages in pixels
  (2550x3300 pt), and OCR then renders a 146-megapixel image —
  it exhausted the VM's memory (OOM kill) and tesseract misread
  "alpha" as "aloha" on the upscaled render. Scan fixtures are
  built as Letter pages (612x792 pt) with the picture drawn
  full-page; the same words then read back exactly.

## 2026-12-04 — M9e: Protect/Unlock PDF (T-SEC-01/02)

- **Engine (`pdf-core` `security.rs`, `protect_pdf` / `unlock_pdf` /
  `is_protected`).** Protect writes an encrypted copy (V4 AES-128
  or V5 AES-256, default AES-256 — the strongest verified level);
  Unlock writes a plain copy. Passwords are borrowed `&str` for the
  run only — never written to disk, never in logs or error messages
  (security.md cross-cutting rules 1–3); the result note states the
  protection state (rule 5). Re-protecting an already-protected
  file needs its current password; a wrong password is refused
  with a plain message and nothing is written; Unlock on an
  unprotected file fails plainly (`Error::NotProtected`). Both
  verify the output by re-opening it (page count + encryption
  state) before the run reports success.
- **Correction found while implementing (spike B re-run, 2026-12-04):
  plain-load + `decrypt()` does NOT recover a protected file** —
  it returns `Ok` but leaves the document EMPTY (0 pages). The
  only correct path is `Document::load_with_password`, which
  re-reads and re-parses the file (spike B's own fresh output:
  `plain-load + decrypt(user): OK; pages=0`, `unlock-save:
  reloaded is_encrypted=false text=true`). Both engines use it.
  The lopdf reader strips `/Encrypt` from the trailer after a
  password load, so verification uses `was_encrypted()`; the
  `/Encrypt` dict (V/R values) is read from a plain load only.
  V4 AES-128 needs the trailer `/ID` (the R4 user hash is computed
  against it); the engine ensures `/ID` for both levels. The V5
  file encryption key is 32 random bytes from `getrandom` (never
  time/pid-derived). After a password load the stale `/Encrypt`
  object is pruned before re-saving.
- **Runner (`app` `job.rs`).** `is_implemented` adds T-SEC-01/02;
  `JobRequest` gains `protect: Option<ProtectRequest>` (password,
  optional separate owner password, strength, current password)
  and `unlock_password: Option<String>` (`None` = refused with
  "enter a password" until the M9 options panel supplies one).
  `start_job` does NOT pre-validate SEC inputs with
  `open_and_validate` (it rejects encrypted files; Unlock's input
  is always encrypted) — the engine opens with the password and
  validates afterwards. `run_protect` pre-checks an
  already-protected input without a current password and refuses
  plainly. Default outputs `-protected.pdf` / `-unlocked.pdf`
  (already in `default_output_name` since M7).
- **Tests:** 10 engine tests (`security_m9.rs`: AES-256 and AES-128
  round trips, V/R dict values, separate owner password, empty
  password refused, re-protect with correct/wrong/missing current
  password, unlock round trip, wrong password, unlock
  unprotected, cancel writes nothing) + 3 job tests (protect →
  unlock round trip with notes, no-password / wrong-password
  failures, unlock unprotected fails).
- **Test environment note:** the 4 screenshot-rendering kittest
  tests (`german_home_chips_wrap_no_overflow`, the 3 RTL render
  tests) fail on this VM with `egui_kittest wgpu: No adapter
  found` — the VM has no GPU and no lavapipe ICD; the only Vulkan
  ICD on the box is Chromium's SwiftShader
  (`/opt/meta-chromium/vk_swiftshader_icd.json`). They pass with
  `VK_ICD_FILENAMES` pointed at it. Unrelated to M9e (no rendering
  code changed); recorded here so a future red run is not mistaken
  for a regression.

## 2026-12-04 — M9d: Compress PDF (T-CMP-01 + target-size variants T-CMP-02..06)

- **Engine (`pdf-core` `compress.rs`, `compress_pdf` /
  `compress_pdf_to_target`).** One implementation for T-CMP-01
  and the target-size variants (compress-optimize.md §0). Per
  attempt, from a fresh load: prune unused objects; deduplicate
  identical embedded images (pages referencing two image objects
  with identical decoded pixels are rewritten to share one, the
  orphan is pruned); re-encode each remaining image as JPEG at the
  chosen quality, downsampled (Lanczos3) to the chosen maximum
  resolution computed from the image's real displayed size on the
  page (parsed from the content stream's `cm` matrices); re-pack
  streams (FlateDecode only where it saves space and the stream
  has no filter yet — JPEG and compressed streams are never
  touched); verify the output reloads with the same page count.
  An image is only replaced when the new bytes are smaller than
  the old stream (§1 rule 3). Images the engine cannot decode
  safely (JPX, CCITT, indexed colour, 1/4/16 bpc, predictors,
  masks) are left untouched rather than risked. Text, annotations,
  bookmarks and form fields are preserved — content streams are
  never rewritten.
- **Quality numbers (implementation detail, §15 U-12):** High =
  JPEG 85, Medium = JPEG 70, Low = JPEG 45. Defaults: Medium,
  150 dpi, remove unused objects on, keep metadata and attachments
  on.
- **Target ladder (mild → strong, §1 rule 4):** (80, 300 dpi) →
  (70, 150) → (55, 150) → (40, 72) → (25, 72); the run stops at
  the first setting that reaches the target and never applies a
  stronger setting than needed. Target already met → a copy of the
  input with a note. Target unreachable → the smallest output is
  delivered with a note stating the target and the actual size,
  never a failure without output when a smaller output was
  achievable. Output never larger than input (§1 rule 8): when
  nothing shrinks the file, the input is delivered as a copy with
  a "no reduction was possible" note.
- **T-CMP-07 (Compress for Email) NOT wired.** Its target size is
  UNDETERMINED (compress-optimize.md §15 U-1) — no value is
  invented. The engine accepts any target as a parameter, so the
  tool can be wired the moment the boss fixes one. The
  target-size variants T-CMP-02..06 share the engine and are
  covered by engine tests, but have no registry entry yet, so no
  tool id maps to them in the runner.
- **Runner (`app` `job.rs`).** `is_implemented` now lists
  T-CMP-01. The result note reports input size, output size and
  reduction (§1 rule 7) plus the engine's note when there is one.
- **Tests:** 8 new engine tests (`compress_m9.rs`: 10-page photo
  PDF at Medium shrinks with same pages/dimensions, text-only PDF
  at Low keeps identical selectable text, duplicated image at
  High shrinks and dedupes to one image object, 100 KB target
  reached, target already met, target unreachable delivers the
  smallest output with a note, no-reduction delivers a copy,
  cancel/corrupt write nothing) + 2 new job tests (size report,
  photo PDF shrinks). The M8 kittest that used Compress as its
  "not built" example now uses Protect (T-SEC-01) instead. Full
  workspace: **162 passed / 0 failed**.

## 2026-12-04 — M9c: PDF to Images (T-CFP-01..05) + PDF to Text (T-CFP-12)

- **Engine (`pdf-core` `export.rs`, `pdf_to_images`).** One image
  file per selected page, rendered with PDFium at the chosen
  resolution (default 150 dpi, JPEG quality 85). PNG and WebP keep
  the page's transparent background (transparent render); JPG, BMP
  and TIFF are flattened onto white (they have no alpha channel in
  the `image` crate's encoders). A page with no visible content
  still produces an image (a blank image at the page size). Bad
  resolution/quality and cancellation write nothing; a failed run
  deletes the files it already wrote.
- **WebP is lossless-only in this build** (convert-from-pdf.md
  §T-CFP-03: the lossy/lossless choice and its default are
  UNDETERMINED). The `image` crate's WebP encoder writes VP8L
  lossless — no lossy WebP encoder is in the stack. Team decision:
  ship lossless (exact pixels, still smaller than PNG for the same
  page — verified by test) and leave a lossy mode to a `libwebp`
  stack decision. No price or behaviour is promised either way.
- **DPI range (team decision for the UNDETERMINED point in
  convert-from-pdf.md §16 item 2):** 36–600 dpi. Wide enough for
  thumbnails and print, narrow enough to bound memory (a Letter
  page at 600 dpi is ~5100×6600 px).
- **Page separators and reading order for PDF to Text (team
  decision for the UNDETERMINED point in convert-from-pdf.md §16
  item 15):** pages are separated by one blank line (`\n\n`); text
  comes in PDFium's document order, which for ordinary
  single-column pages is the reading order. No OCR follow-up is
  offered here — a scanned page contributes nothing and is reported
  by number (OCR is the separate T-OCR-01 tool).
- **Collision rule for per-page names (team decision for the
  UNDETERMINED point in convert-from-pdf.md §0.7):** file names
  follow `<input-name>-<page-number>.<ext>` exactly, zero-padded
  to the width of the total page count; a collision is resolved
  with the same visible " (n)" suffix the rest of the app uses
  (architecture-spec §2.2) — never a silent overwrite.
- **T-CFP-06 (PDF to SVG) NOT implemented.** Writing SVG needs a
  vector path (architecture-spec §10 U7, still UNDETERMINED — no
  vector writer is in the stack). The runner refuses it with a
  plain message rather than producing a raster image with an
  `.svg` name. Needs a spike/boss decision — reported to the
  parent, not filled in by the team.
- **Runner (`app` `job.rs`).** `is_implemented` now lists
  T-CFP-01..05 and T-CFP-12. PDF to Images derives the per-page
  names from the input stem (the output-name field previews the
  first page's name, `report-1.jpg`, unpadded — a document of 10+
  pages pads the real first file to `report-01.jpg`); the engine
  writes to temporary files and the runner renames each into
  place. PDF to Text writes one `.txt` file and names textless
  pages in the output note for the result panel.
- **Tests:** 12 new engine tests (`export_m9.rs`: JPG default and
  higher-DPI, scanned PDF, PNG transparency, WebP smaller than
  PNG, BMP/TIFF, page-range selection, error/cancel write nothing,
  text in order, mixed text + scanned page, accented characters as
  UTF-8, image-only PDF writes an empty file) + 5 new job tests
  (naming per spec, collision suffix, zero-padding for 12 pages,
  textless page named in the note). Full workspace:
  **152 passed / 0 failed**.

## 2026-12-04 — M9b: Images to PDF (T-C2P-04..11)

- **Engine (`pdf-core` `create.rs`, `images_to_pdf`).** One image
  becomes one PDF page; a multi-page TIFF contributes one page per
  frame (via the `tiff` crate's frame iteration — the `image`
  crate's TIFF decoder exposes only the first frame; `tiff` 0.11.3
  was already a transitive dependency and is now also direct).
  Format is detected by content, not extension (team decision for
  the UNDETERMINED point in convert-to-pdf.md §6: converting by
  detected content is the safer of the two allowed behaviours).
  JPEG is embedded as-is (DCTDecode passthrough) when the EXIF
  orientation is upright, otherwise decoded + rotated per EXIF +
  re-encoded. PNG is stored lossless (FlateDecode, alpha flattened
  onto white — team decision for the UNDETERMINED transparency
  point); WebP/BMP/GIF/TIFF frames are re-encoded as JPEG quality
  90. GIF and animated WebP contribute their first frame only, and
  the run says so. Page size follows the image's aspect ratio (1 px
  = 1 pt at 72 dpi), scaled down only to fit the 14,400 pt PDF page
  limit (team decision for the UNDETERMINED page-size point). A
  corrupt or unsupported file fails by itself and is reported; the
  other files still convert (S-2); a run in which every file fails
  is an error and writes nothing. Tests: `images_to_pdf_m9.rs`
  (13 tests — T-C2P-04/05/06/08/10/11 vectors, EXIF orientation,
  extension mismatch, cancel, all-failed).
- **HEIC / SVG (U6/U7) — still open, reported plainly.** No HEIC
  decoder or SVG renderer is in the stack (architecture-spec §10
  U6/U7 are still UNDETERMINED — no Phase 0 spike resolved them).
  Such files are detected by their magic bytes and reported as
  unsupported with a plain reason (the arch §3.5 E6 fallback for
  HEIC), never silently dropped and never a blank page. The
  T-C2P-07 and T-C2P-09 normal vectors therefore cannot pass yet;
  this needs a spike/boss decision on the HEIC decoder and the SVG
  path — flagged to the coordinator, not filled in by the team.
- **Runner.** `T-C2P-04/11` are `is_implemented`; failures and
  notes ride on `JobOutput.note` for the result panel. `start_job`
  no longer PDF-validates image-tool inputs (existence only).
  Default output name `-images.pdf` (also for T-C2P-11).

## 2026-12-04 — M9a: Organize Pages engine + Rotate batch + RTL screenshot fix

- **Organize engine (T-ORG-03/04/05/06/07/08).** New `pdf-core`
  module `organize.rs`: the final working page list is a list of
  entries — page of an input file (with extra quarter-turns), or a
  blank page of an explicit size — plus extract outputs. One run
  builds the main output and any extracts from the same machinery as
  merge (`append_part` / `finish_merged`): pages keep their size,
  orientation, and content; rotation is lossless (`/Rotate` only).
  Validation is fail-fast before anything is written (empty working
  list, bad file index, page past the end, non-positive blank size);
  a failed or cancelled run deletes every output it already wrote.
  Extracts can deduplicate (T-ORG-05 vector 3: a selection naming
  the same page twice yields it once). Tests: `organize_m9.rs`
  (14 tests — all T-ORG-03/04/05 vectors plus T-ORG-06 delete,
  T-ORG-07 blank page, T-ORG-08 reverse, errors/cancel).
- **Rotate batch (T-ORG-09 rule 9, M8 leftover 1).** The runner now
  takes one or more files and writes one output per input (each
  named from its own stem); progress spans the whole batch; an
  output already written is deleted again when a later file fails
  or the run is cancelled. Registry `T-ORG-09 max_files` is now
  unlimited (was 1); `T-ORG-03 max_files` is now unlimited too
  (spec §T-ORG-03 takes one or more PDFs; was 1). Single-file runs
  keep the request's output name and behaviour exactly.
- **RTL screenshot fix (M8 leftover 2).** `kittest_rtl.rs` no longer
  writes its screenshot into `docs/`: the egui render is not
  byte-stable across runs, so every test run dirtied the committed
  `docs/spike-c-merge-ar.png`. Screenshots now go to the OS temp
  dir (`pdf-all-in-one-247-kittest/`); the file in `docs/` is the
  frozen spike-C record and is never rewritten by a test. Verified:
  a full `cargo test --workspace` leaves the working tree clean of
  `docs/` changes.
- **Runner wiring.** `T-ORG-03/04` are `is_implemented`; the runner
  uses the identity plan when no plan is supplied (every page of
  every input, in order, unchanged) until the organize screen
  supplies a real plan. Default output name `-organized.pdf`;
  extracts are named `<stem>-organized-extract-N.pdf`.

## 2026-12-04 — M8: Merge ranges + Split + Rotate (+ Auto-Rotate) + category search

- **M8a `2f122a3`: merge with page ranges + blank separator
  (T-ORG-01).** `merge_pdfs_with_options` (new `MergeInput` per file
  + `MergeOptions`): each input contributes only its selected pages,
  in the selection's order; a selection past the end of its file, or
  an empty selection, fails the whole run before anything is written.
  `blank_separator` inserts one blank page between consecutive input
  files (never after the last); the blank page takes the MediaBox of
  the last page of the file standing before it. With default options
  and `All` selections the output is byte-identical to the M7 merge
  (the M7 golden hash does not move). Tests: `merge_m8.rs` (8 tests).
- **M8b `89f56e0`: split plan + extract pages (T-ORG-02).**
  `split_plan` (ranges / fixed-count / every-page; overlapping ranges
  are an error naming both ranges, before anything is written) +
  `extract_pages` (writes exactly the listed pages, in listed order).
  A page the plan never names appears in no output file. Tests:
  `split_m8.rs` (7 tests).
- **M8c `ff5bf9f`: manual quarter-turn rotate (T-ORG-09 rules 1–4).**
  `rotate_pdf` sets the selected pages' stored `/Rotate` to
  `(stored + amount) mod 360`; content is never re-encoded and the
  page count is unchanged. A selected page whose stored `/Rotate` is
  not a multiple of 90° is left unchanged and listed in
  `RotateOutcome::skipped_non_quarter_turn` (U-04 still open — the
  tool never invents a quarter-turn result for it). Tests:
  `rotate_m8.rs` (7 tests).
- **M8d `51cc230`: Auto-Rotate — text vote + Tesseract OSD (T-ORG-09
  rules 5–13).** Per page, first method that answers wins: text-angle
  vote (PDFium per-character baseline angles, whitespace skipped,
  tie = page left unchanged, U-03 still open; final `/Rotate` EQUALS
  the dominant angle θ — the (360−θ) mapping is wrong for 90°/270°
  and is never used), then Tesseract OSD only for pages with no
  usable text (rendered ~150 dpi grayscale; rotate only when OSD
  confidence ≥ 2.0, spike A §2), then no answer = unchanged. The
  dimension heuristic (rule 5c) is never used to rotate on its own
  and is not implemented. One bad page never aborts the job (rule
  11): it is reported `Failed` and processing continues. Rotation is
  lossless (`/Rotate` only, rule 13). Confidence is `None` for
  TextVote/Unchanged/Failed pages (U-20 still open — the UI shows
  "—", it never invents a number). Tests: `auto_rotate_m8.rs`
  (8 tests).
- **M8e `e600742`: category-name search groups (ui-spec §3.2 +
  §3.3 rank 5).** Closes the M7 known gap. `search_tools_grouped`:
  format-direction groups, then the plain ranked list, then category
  groups (rank 5, lowest) — each matching category as a heading with
  ALL its tools beneath it in registry order, minus tools already
  shown above. Headings are display-only rows: they never enter the
  flat tool list, so Up/Down/Enter walk tools and the first tool
  stays selected by default (§3.2). Tests: `kittest_flow.rs`
  (`command_palette_category_name_shows_group`).
- **Decision (recorded here): category-name search reuses the
  format-group heading mechanism.** A query matching a category name
  shows the category as a group heading with its tools beneath it,
  via the same `SearchGroup` (heading + tools) the format-direction
  groups already use — no second heading concept, no new return
  type. Decided by the M8 team, recorded at cleanup.
- **Decision (recorded here): the blank-separator API is a team
  design, then wired to the checkbox.** The spec does not define the
  separator's size, so the team defined it: the blank page takes the
  MediaBox of the last page of the file standing before it, and the
  option lives on `MergeOptions::blank_separator`. M8 wires it end
  to end: the Merge blank-separator checkbox is enabled now (it was
  disabled with a reason in M7), and the runner honours it through
  `merge_pdfs_with_options`. Decided by the M8 team, recorded at
  cleanup.
- **App-layer wiring (cleanup, uncommitted M8 work finished here).**
  The M8 coordinator left `crates/app/src/job.rs` half-updated (new
  `Done { outputs: Vec<JobOutput> }` shape, `merge_ranges` /
  `split_mode` / `rotate` request fields, `JobOutput.rotation_results`
  + `skipped_pages`) while the runner body still called the M7
  `merge_pdfs` — `cargo check` failed with 4 errors. Fixed by
  dispatching `start_job` on the tool id to `run_merge` /
  `run_split` / `run_rotate` (same temp-file + rename discipline,
  §0.3 rules 2, 7, 10; Split deletes already-written parts on a
  later failure or cancel). `JobRequest.split_mode` / `rotate` set
  to `None` mean the spec defaults, resolved by the runner (Split:
  range mode, one range covering all pages; Rotate: manual 90°
  clockwise, all pages) until the M9 options panels supply real
  values. Split part names follow the visible " (n)" collision
  suffix (`report-split.pdf`, `report-split (2).pdf`, …). The result
  panel shows the first output; every output is recorded in Recent
  Files.
- **Known limit (M8, for M9): the Rotate runner handles one input
  file** (the UI caps the tool at one input); the multi-file batch
  of spec rule 9 is not wired yet. Split/Rotate option panels do
  not exist yet either — the runner uses the spec defaults above.
- **Fix found during M8 verification: relative `PDFIUM_LIB` did not
  resolve for test binaries.** `render::candidate_library_paths`
  used the env value as-is, but cargo runs each test binary with its
  package directory as the working directory, so the documented
  `PDFIUM_LIB=spikes/spike-d-pdfium/pdfium/lib/libpdfium.so` (from
  the repo root) never resolved and `real_pdf_page_count_and_
  thumbnail` timed out waiting for the page count (pre-existing on
  committed M8 HEAD, reproduced on a clean stash). Fixed by also
  trying the same path anchored at the workspace root
  (`CARGO_MANIFEST_DIR` + `../../`); the as-is path is still tried
  first and a missing anchored file is skipped like any other miss.
- **`docs/spike-c-merge-ar.png` re-rendered.** `kittest_rtl` saves
  this screenshot of the Arabic Merge page on every run, so the file
  is a generated artifact, not hand-made; this copy matches the M8
  UI (blank-separator checkbox enabled). It will dirty again on the
  next RTL run — pre-existing behaviour, left as is.
- **M7 test updated for M8:** `kittest_m7::not_built_tool_notice`
  asserted Split must not start — Split is built in M8, so the test
  is now `split_runs_in_m8` (run starts, one 2-page output) and the
  not-built check moved to Compress (T-CMP-01), which is still
  unbuilt. New runner unit tests in `job.rs`: `split_part_name_
  numbering`, `start_job_split_ranges_writes_parts`,
  `start_job_split_default_is_one_range_all_pages`,
  `start_job_rotate_manual_quarter_turn`,
  `start_job_merge_with_ranges_and_separator`.
- **Verification (2026-12-04, cleanup): `cargo check --workspace`
  PASS** (only pre-existing warnings: unused `krilla` / `printpdf`
  / `tracing` deps in pdf-core, unused `egui_table` /
  `tracing-subscriber` in the app, unused workspace package fields).
  **`cargo test --workspace` (env `PDFIUM_LIB=spikes/spike-d-pdfium/
  pdfium/lib/libpdfium.so CARGO_BUILD_JOBS=1`): 102 passed, 0
  failed** — app lib 33, kittest_flow 6, kittest_m7 9, kittest_rtl
  7, auto_rotate_m8 8, merge_m7 16, merge_m8 8, render_smoke 1,
  rotate_m8 7, split_m8 7.

## 2026-12-04 — M7: shell + registry + job runner running (Merge end to end)

- **Registry complete per ui-spec §3.7.** 10 new MVP entries
  (T-ORG-03, T-ORG-04, T-SEC-01, T-SEC-02, T-C2P-11, T-CFP-02–06);
  synonyms ≥4/tool; Vietnamese search keys for every tool;
  diacritic-fold helper + per-word Damerau-Levenshtein ≤1 typo
  tolerance (fuzzy tiered below exact, §3.4); `search_tools_boosted`
  + `empty_query_groups` with the exact contracted signatures.
  Category verification vs §2.7: **0 mismatches** (incl. T-OCR-01
  "Optimize & Repair", T-EDT-07, T-CFP-07, T-C2P-04).
- **Decision (coordinator, recorded here): T-EDT-01 keeps the name
  "Edit PDF".** inventory.md is the ONLY place using "PDF Editor"
  among the 12 (the other 11 inventory names match the registry
  exactly); §4.5 Most Popular, i18n.rs and spike E all use "Edit PDF".
  No boss question needed — a naming discrepancy in the spec, not a
  product decision.
- **Decision (coordinator): `empty_query_groups` dedupes.** A tool in
  both Favourites and Recently used shows once, in Favourites
  (highest-priority group). The spec is silent; showing the same tool
  twice in one palette is clearly unintended. The Most Popular six
  stay complete by design (§4.5) even when they overlap the usage
  groups.
- **Known gap: category-name search (§3.3 rank 5) NOT implemented.**
  Spec rank 5 returns a group heading (a UI concept); it does not fit
  the `search_tools` return type. Left for a parent decision on M8.
- **"Did you mean" (§3.6) is now reachable.** New pure function
  `registry::suggest_tools`: closest tools by minimum
  Damerau-Levenshtein distance (≤2) over folded name/keyword/synonym/
  format words, ranked by (distance, registry order); queries shorter
  than 3 chars never suggest (noise guard). One typo is already a
  search hit (§3.4), so this band covers the second typo. The palette
  calls it when the boosted search returns zero rows.
- **Real job runner (arch §2.2, ui-spec §5.4/§5.5, organize §0.3
  rules 2, 3, 5, 6, 7, 10).** `JobMsg::{Progress, Done, Failed,
  Cancelled}`; temp file + rename discipline (`.pdf-all-in-one-247-
  <random>.tmp`); output naming derived from the first input + suffix
  (§0.3 rule 5) with visible collision suffix " (2)" (arch §2.2);
  cancel/failure leave no partial output; real result actions Open /
  Show in folder / Save as; Continue-with driven by registry types
  with §5.5 defaults; recents/favourites persisted (Layer 5 JSON
  `usage.json`); German layout fixes from spike C (chips wrap, grid
  `wrap_text`). `start_fake_job` + `add_fake_file` deleted.
- **First real operation wired: Merge minimal.** `pdf_core::
  merge_pdfs` validates all inputs first via `open_and_validate`
  (spike-B rules: encrypted only via the password path, post-load
  validation catalog present + ≥1 page); progress per file; cancel
  before each file → `Err(Cancelled)`; same file twice = two copies;
  stored `/Rotate` preserved (`[90, 180, 270, 0]` verified).
  **Golden SHA-256 (merge 2+3 pages, pinned in test):
  `8eb99981accca1c802b09b60959ed6d2c08d56d66cc5f404a5068188b6b359c5`.**
  Merge 3+2 reproduces spike B's published hash `c1b858b1…ccbbf`
  exactly (independent validation). Deterministic, byte-identical.
- **Merge is end to end in the UI; other tools show a plain "not
  built yet — arrives with M8/M9" notice on Run.** No fake job
  anywhere. Open = open with the OS default app — **PROVISIONAL**
  (the in-app viewer is not built; recorded here, not hidden).
- **Merge blank-separator checkbox is disabled with a short reason**
  ("Blank pages between files are not available yet."). The M7 merge
  engine has no blank-page parameter; an option that does nothing is
  a defect (§5.3). M8 wires it (needs a pdf-core API decision).
- **Tests rewritten from fake files to real temp fixtures.**
  `kittest_flow.rs` (5 tests) and `kittest_rtl.rs` (7 tests) now run
  the real Merge job on temp copies of the fixtures, with a temp
  usage file and temp output dir (hermetic, §9.3). The Arabic merge
  test asserts a real 5-page `a-merged.pdf`; the German chips test
  now ASSERTS zero overflow (fix already in place, 0 px). Cancel
  test merges 200+3 pages, cancels mid-run, asserts no output file,
  re-runs to Done (203 pages).
- **Verification (2026-12-04, coordinator): `cargo check --workspace`
  PASS** (only the 5 known unused-dependency warnings, declared early
  for M7–M9: egui_table, tracing-subscriber, krilla, printpdf,
  tracing); **`cargo test --workspace` 59/59 PASS** (app lib 22 —
  incl. the new `suggest_tools` test — kittest_flow 5, kittest_m7 8,
  kittest_rtl 7, pdf-core merge_m7 16, render_smoke 1).
- **Known gaps / later cleanups (not blocking M7):** two error types
  coexist (`PdfCoreError` old in render.rs + new `Error`) — unify
  later; `EncryptedNoPassword`/`WrongPassword` implemented but
  untested (no committed encrypted fixture — spike B §6.7 gap; the
  on-the-fly in-test encryption was skipped as not worth the
  ~100-line lopdf setup for a 3-line branch); hand-rolled SHA-256 in
  tests (~90 lines, verified by known vectors + spike-B cross-check)
  — replace with the `sha2` dev-dep in a later cleanup; empty input
  list → `Error::EmptyDocument` (app layer enforces min 2);
  `render.rs`/`render_smoke.rs` have pre-existing fmt drift at HEAD,
  left as-is; §3.6 format-not-supported statement NOT built; Recent
  Files Repeat action (§4.7) + frequent-tool promotion UI (§6.3) not
  built (only `dismissed_promotion` storage); new M7 strings
  English-only (i18n.rs out of scope); localised
  `output_folder_label` no longer used for the folder row.

## 2026-12-04 — Spike C verdict: egui RTL GO (U12 resolved)

- **Verdict: GO for egui RTL as specified (U12 resolved: GO).**
  Report: `docs/spike-c-egui-rtl.md` (23,783 B); screenshots
  (kittest, headless): `docs/spike-c-home-ar.png`,
  `docs/spike-c-merge-ar.png`, `docs/spike-c-home-de.png`;
  Xvfb real-window cross-checks + notes:
  `spikes/spike-c-egui-rtl/` (`xvfb-home-ar.png`,
  `xvfb-merge-ar.png` — real window matches kittest
  pixel-for-pixel; no panic, no tofu). Tests:
  `crates/app/tests/kittest_rtl.rs` (7 tests).
- **Shaping works — no NO-GO.** egui 0.37.0 shapes Arabic via
  harfrust 0.12.0 (HarfBuzz port, MIT): "دمج" shaped 21.50 vs
  21.55 isolated, "محمد" 28.13 vs 28.39, glyphs in correct RTL
  visual order, every Arabic string in the screenshots is connected
  cursive with no tofu. No custom shaping crate needed.
- **Correction of spike E §6.2:** `MissingGlyphPolicy` defaults to
  **Tofu, not Panic** — the panic spike E hit came from
  egui_kittest's harness default. A missing glyph in the shipped
  app is a tofu box, not a crash.
- **Mirroring works with manual work.** Arabic Home: top bar flips,
  Merge card in the right column (x 859..1272), above-the-fold holds
  (first card y 225..309). Arabic Merge: options panel **left**
  (x 0..300), Run button **bottom-left** (x 308..401), Cancel
  bottom-right. `Ui::horizontal()` flips automatically under an RTL
  context, but panel side, action-bar sides, headings, grid order,
  and TextEdit alignment are all explicit manual work.
- **Three real gaps, all bounded:**
  1. **No bidi** — egui lays mixed strings out in logical order
     ("دمج PDF 2" → Arabic leftmost, digit rightmost). Pure-Arabic
     labels are correct; mixed file rows are readable but not fully
     correct bidi.
  2. **Checkbox and CollapsingHeader arrow don't mirror** (box stays
     left; ▶ points right when collapsed) — visible in both Arabic
     screenshots.
  3. **Two German defects** — chips row overflows 180 px (last chip
     clipped); Most Popular cards expand to 677 px because `Grid`
     defaults to `wrap_text(false)` → `TextWrapMode::Extend`, so the
     third column is clipped. Both are fixable layout work
     (`horizontal_wrapped`, `Grid::wrap_text(true)`), not framework
     limits.
- **Font-plan finding:** Ubuntu-Light (egui default) covers de/es/
  fr/pt/ru but **lacks Vietnamese ệ (U+1EC7)** — Vietnamese needs an
  extra Noto Sans face. CJK/Devanagari fonts are present on the
  system but still need load/`has_glyph` probes in Phase 1. Also a
  continuation-glyph quirk (3-char Arabic word → 5 glyph slots, 2
  zero-width): display-safe, but a cursor hazard for editable Arabic
  text — flagged as a Phase 1 audit.
- **Tests — coordinator independently re-ran the full suite:
  13/13 green, no regressions** (`PDFIUM_LIB=spikes/spike-d-
  pdfium/pdfium/lib/libpdfium.so CARGO_BUILD_JOBS=1 cargo test -p
  pdf-all-in-one-247 -p pdf-core`): spike E 5 + spike C 7
  (`default_fonts_cover_latin_cyrillic_vietnamese`,
  `default_fonts_have_no_arabic_glyphs`,
  `arabic_word_is_shaped_with_naskh_font`,
  `mixed_arabic_latin_is_not_bidi_reordered`,
  `german_home_long_strings`, `arabic_home_renders_rtl`,
  `arabic_merge_page_options_left_run_left`) + render smoke 1.
  Incremental run ≈ 11 s; full suite ≈ 24 s.
- **Five conditions for Phase 1 (all bounded, none
  architectural):** (1) ship the §7 font set (Naskh for Arabic;
  Noto Sans for Vietnamese; CJK + Devanagari with load/`has_glyph`
  probes); set `MissingGlyphPolicy::Tofu` explicitly; keep the
  Panic-policy kittest tests as the CI gate. (2) Do the §6 manual
  work as written: RTL context wrappers, right-aligned headings/
  labels, explicit panel and action-bar sides, grid order reversal
  + width computed outside the Grid. (3) Fix the two German defects
  before calling long-string layout done: wrap/scroll the chips
  row, and set `Grid::wrap_text(true)` (or `.wrap()` on card
  buttons). (4) Decide the three UNDETERMINED items from §8
  (checkbox/arrow mirroring, mixed-string bidi, editable-Arabic
  cursor audit) and record the decision in the spec — recommended
  defaults: accept box-left checkboxes and LTR arrows for v1
  (visible but minor), split mixed file rows into separate LTR/RTL
  labels instead of adding a bidi crate, audit `TextEdit` in Arabic
  before shipping editable Arabic fields. (5) Localise the
  Run-action notices and the output-filename field alignment
  (§5.2), and build the §8.1 native-name language switcher (the
  spike's cycle button is scaffolding).
- **Grid traps documented with root causes:** Grid panics on NaN
  inside an RTL context (order-reversal workaround used), and
  computing card width from `available_width()` inside a grid cell
  feeds a feedback loop (Arabic card stuck at x 525..819 until the
  width was hoisted outside the Grid).
- **Scope limits:** only Home + Merge localised; the language
  switcher is a cycle button (EN→AR→DE) as scaffolding; Run-action
  notices stay English. Clean-room rule honoured throughout.
- **Phase 0 COMPLETE: all five spikes GO** (A OSD, B lopdf, D
  PDFium, E egui prototype, C egui RTL). Stack decision (M6) is
  ready to commit: lopdf 0.47.0 + pdfium-render 0.9.6 + Tesseract
  OSD + egui/eframe 0.37.0 + rfd 0.17.2, with the open items
  recorded in this log (egui_table 0.9.0 pin inconsistent — pulls
  egui 0.35.0; U16 threshold 2.0 to re-tune on a real scanned corpus
  before ship; the three §8 UNDETERMINED items above).

## 2026-12-04 — Spike E verdict: egui 0.37.0 GO (UI shell proven)

- **Verdict: GO** for egui 0.37.0 + eframe 0.37.0 + rfd 0.17.2 as the
  UI shell (report: `docs/spike-e-egui-proto.md`; code: `crates/app/`
  — `app.rs`, `dialogs.rs`, `job.rs`, `lib.rs`, `main.rs`,
  `registry.rs` — plus new `crates/pdf-core/src/render.rs`;
  screenshots: `docs/spike-e-home-1280x800.png`,
  `docs/spike-e-merge-tool-page-1280x800.png`). All pinned versions
  compile on rustc 1.100.1 / edition 2024; no pin was changed.
  First full build 13m 09s (`CARGO_BUILD_JOBS=1`); first check
  ~3m 54s; incremental 6.3s; test-profile first build 5m 20s.
  Resolved: egui 0.37.0, eframe 0.37.0, egui_table 0.9.0, rfd 0.17.2,
  egui_kittest 0.37.0, pdfium-render 0.9.6, lopdf 0.47.0.
- **What was built (real code in `crates/app/`):** eframe window
  "PDF All in One 247" at 1280×800 (verified under Xvfb, software GL,
  DRI3 warnings only, and by kittest measurements); Home (§4: top bar
  with Ctrl+K hint, ~180 px hero drop zone, six task chips, Most
  Popular six in fixed order, collapsible browse-by-category;
  first-run state correct — no favourites/recents sections);
  **above-the-fold (§4.9) holds with margin — both rows of Most
  Popular visible** (screenshot). File picker: rfd `AsyncFileDialog`
  on a worker thread (hand-rolled `block_on`, no async runtime),
  results via channel; add-more never clears; add-time refusals
  (wrong type, single-file limit) implemented. Progress + cancel +
  async job: worker thread → channel → `try_recv` per frame →
  `request_repaint()`, progress bar + %; cancel via `AtomicBool`,
  page returns to ready state. **Proof by kittest:** Run refused at
  0 and 1 file (Merge min 2), starts at 2, a second `start_run()`
  while running returns `false`, cancel stops the job and a re-run
  completes. The job work is fake (100×25 ms sleeps, no PDF written)
  by design — the channel/repaint/cancel shape is the production
  shape.
- **Thumbnail: REAL, not placeholder.** New minimal
  `pdf-core::render` module (`render_page_rgba`, `page_count`)
  through one serialised `Mutex<Pdfium>` gateway, binding spike D's
  binary via `PDFIUM_LIB`. Proven by `crates/pdf-core/tests/
  render_smoke.rs` (real bitmap, non-white pixels, typed error for
  out-of-range page) and a kittest test adding the real
  `fixtures/text-4rot.pdf` and asserting page count + texture upload.
  Provisional: `page_count` is served via the rendering adapter until
  the document model lands (recorded in code).
- **Command palette:** Ctrl+K, filter (max 8), Up/Down + Enter + Esc,
  empty query shows Most Popular; tiered ranking per §3.3 implemented
  (a test caught the first flat version ranking Merge above Compress
  for "com"). No fuzzy matching, no group headings yet. **Tool page
  (Merge stub, §5):** header, Step 1, options panel ~300 px right,
  sticky bottom bar with disabled Run + reason, result panel with
  Open/Show in folder/Save as + "Continue with" (screenshot). Reorder
  is up/down buttons (no drag). Open/Show/Save are stubs (notice
  only); Settings/language are stubs; favourites in-memory only.
- **Tests — coordinator independently re-ran them: 5 kittest tests +
  1 render smoke test, 0 failures**
  (`PDFIUM_LIB=spikes/spike-d-pdfium/pdfium/lib/libpdfium.so
  CARGO_BUILD_JOBS=1 cargo test -p pdf-all-in-one-247 -p
  pdf-core`): `home_above_the_fold_at_1280x800`,
  `command_palette_ctrl_k_filter_enter_escape`,
  `real_pdf_page_count_and_thumbnail`,
  `cancel_returns_to_ready_state`, `home_to_merge_run_to_result`,
  `render_first_page_of_fixture` — all ok. `egui_kittest` 0.37.0
  runs headless on this VM with no workaround (note: it ships with
  no default features — the `eframe` feature must be enabled
  explicitly).
- **Two findings needing a decision before Phase 1:**
  1. **`egui_table 0.9.0` pulls egui 0.35.0 as a second copy**
     (`cargo tree` confirms) — the spec's pin table is internally
     inconsistent; it cannot be used in a 0.37 app as pinned. Needs a
     0.37-compatible table release or hand-rolled tables. Does not
     change the GO (the prototype's file list is already hand-rolled
     rows). (Build also warns `egui_table` is currently an unused
     dependency in the app.)
  2. **egui panics on a missing glyph by default** — the first test
     run died on `▾` (U+25BE). All UI glyphs were switched to ASCII.
     Shipping needs a font audit / `MissingGlyphPolicy::Tofu`, plus a
     12-language font plan.
- **Other spec gaps recorded (not worked around):** no sidebar in the
  prototype (§4 intro says the sidebar is navigation-only —
  clarification needed, it pressures the above-the-fold rule);
  file-drop sheet §7.3 not built (Home drop opens Merge for PDFs,
  with an on-screen notice); drag reorder not built; RTL/Arabic
  untested (still open per arch-spec §6.4 — spike C); kittest
  accessibility check disabled (bare text fields / small buttons lack
  accessible names — §9.2 gap); `/` shortcut lacks the focus guard;
  onboarding, recents persistence, i18n not built; 0.37 API breaks
  recorded (`App::update` → `App::ui(&mut Ui, …)`,
  `TopBottomPanel`/`SidePanel` → unified `Panel`,
  `default_width` → `default_size`). No UNDETERMINED item was filled
  in from memory of any existing app.
- **What would change the verdict:** nothing found suggests relaxing
  the native-UI requirement — Tauri stays a fallback only, Slint
  stays rejected on license grounds. If `egui_table` is load-bearing
  for Phase 1 and no 0.37-compatible release exists, hand-roll tables
  (feasible) — a scope decision, not an egui rejection.

## 2026-12-04 — Spike D verdict: pdfium-render 0.9.6 GO (U2 resolved)

- **Verdict: GO** for pdfium-render 0.9.6 as the rendering adapter
  (report: `docs/spike-d-pdfium.md`, 359 lines; crate:
  `spikes/spike-d-pdfium/`; run log `spikes/spike-d-pdfium/out/run-1.log`;
  new fixture `fixtures/spike-d-form-1field.pdf`, 863 B).
  Versions: pdfium-render =0.9.6 exact, edition 2024, rustc/cargo
  1.100.1. First clean build 98 s; full build with `image` ~4 min;
  zero meaningful warnings.
- **Binary story (U2) — RESOLVED: the crate ships NO PDFium binary.**
  No build-time or runtime download. The app must supply a dynamic
  library and bind at runtime via `Pdfium::bind_to_library(path)`
  (`Pdfium::default()` tries `./` then the system lib — do not rely on
  it). Source: **bblanchon/pdfium-binaries**, release `chromium/8125`
  = PDFium 158.0.8125.0; default feature `pdfium_latest` =
  `pdfium_8125` confirms the spec §3.1 coupling. **Measured sizes:
  Linux x64 `libpdfium.so` = 8,049,768 B** (tgz 3,828,800 B, SHA-256
  `e1c3ce6e…`); **Windows x64 `pdfium.dll` = 7,586,816 B** (tgz
  3,904,987 B, SHA-256 `9a964261…`). Spec "~8 MB" CONFIRMED. macOS
  binary unmeasured (tgz ~3.5–3.7 MB). Packaging must: fetch the
  per-platform tgz at CI/packaging time, verify SHA-256, ship the
  single binary next to the exe, ship the license texts, bind by
  explicit path. Missing binary gives typed
  `Err(LoadLibraryError(DlOpen …))` — mappable to the plain startup
  message, no crash.
- **Render:** Letter p1: 150 dpi → **1275×1650 exact** (4–7 ms),
  300 dpi → **2550×3300 exact** (25 ms); non-blank every time (4.49% /
  3.16% non-white px); 150 dpi PNG visually checked — crisp, correct
  text. **Stability: byte-identical** across two runs (same raw-RGB
  FNV-1a, same 361,519 B PNG). 200-page fixture: page count 200; **all
  200 pages @150 dpi in 143 ms wall (0.72 ms/page)**.
- **Text with positions — AGREE vs `pdftotext -bbox`:** coordinate
  system is PDF points, origin bottom-left; segments are tight
  glyph-ink extents; per-char `tight_bounds()` / `loose_bounds()` also
  available (837 chars on p1). Line 1 deltas vs poppler: ΔL +1.14,
  ΔB −0.16, ΔR −1.13, ΔT +0.13 pt (ink-extent vs word-box definition,
  not error); loose char bounds vs poppler: ΔL 0.000, ΔB −0.221 pt.
- **Form fill — WORKED:** fixture with one AcroForm text field
  `FullName`; found via page widget annotations →
  `as_text_field_mut()` → `set_value("Ada Lovelace")` (before `None`,
  after `Some("Ada Lovelace")`); saved (978 B), re-opened and re-read
  as `Some("Ada Lovelace")`; `pdftotext` on the saved file prints the
  value. Note for the adapter: **no document-level field list exists**
  — fields must be found by walking page annotations.
- **Encrypted input — clean typed error:** all of V1/RC4-40, V2/RC4-128,
  V4/AES-128, V5/AES-256-R6 with no password →
  `Err(PdfiumLibraryInternalError(PasswordError))`, no panic, no blank
  render. Correct `user-pass` opens (3 pages); wrong password → same
  `PasswordError`.
- **Serialised gateway — confirmed:** default features include
  `thread_safe`; `ThreadSafePdfiumBindings` serialises all calls behind
  a mutex (source-verified). Live test: one `Arc<Pdfium>` across 4
  threads rendering concurrently — no panic, correct dims, wall 44 ms
  vs summed 39 ms (effectively serial, as designed). Gateway rules:
  exactly one `Pdfium` per process (`Pdfium::new` twice →
  `PdfiumLibraryBindingsAlreadyInitialized`); pin `thread_safe`
  explicitly (default-on is not guaranteed-on); parallelism lives above
  the gateway.
- **Licenses — no copyleft:** crate 0.9.6 **MIT OR Apache-2.0**; PDFium
  binary **BSD-3-clause** (`licenses/pdfium.txt`, "Copyright 2014 The
  PDFium Authors") — exact text ships in every release archive and is
  retrievable at bundling time; archive also carries 17 permissive
  third-party texts. Normal dependency tree (~110 crates): all
  MIT/Apache-2.0/BSD-2/3/ISC/Zlib/Unlicense/CC0 — **no GPL/LGPL/AGPL**.
  Two CI-audit caveats (not blockers): `r-efi 6.0.0` is `MIT OR
  Apache-2.0 OR LGPL-2.1-or-later` (OR-licensed, not in the Linux tree
  — naive lockfile audits will false-positive); several lock entries
  lack a top-level license field but are all WASM-target or dev-only.
  Also: `image` 0.25 defaults pull `rav1e`/`ravif` (BSD) and grow the
  lock 60 → 148 packages — recommend `default-features = false` +
  png/jpeg only in the real app.
- **Spec issues (report §10):** U2 resolved (sizes above); macOS binary
  still unmeasured. §3.5/§4.9 "Bundled" understates reality: the binary
  comes from a **third-party community repackager**, not Google — the
  spec should name the source, pin tag+SHA-256, verify the release
  attestation, and decide on mirroring to project-owned storage. **No
  runtime version check exists:** nothing verifies the loaded binary is
  build 8125; packaging must guarantee the match. Form-field access is
  annotation-based; text coordinate system (points, bottom-left origin)
  is unstated in the spec.
- **Coordinator fix (manifest):** spike D flagged that the spike A
  manifest said `text-4rot.pdf` has "11 lines/page" — verified against
  the generator (`lines = [label] + BODY`) and `pdftotext` (13
  non-empty lines on p1): corrected to **13 lines/page** in
  `fixtures/MANIFEST.md`. (The earlier `grep -c .` count of 14 included
  the trailing form-feed line.)

## 2026-12-04 — Spike B verdict: lopdf 0.47.0 GO (with two mandatory pdf-core rules)

- **Verdict: GO** for lopdf 0.47.0 as the pdf-core foundation (report:
  `docs/spike-b-lopdf.md`; crate: `spikes/spike-b-lopdf/`; fixtures:
  12 new `fixtures/spike-b-*.pdf`, entries appended to MANIFEST.md).
  Versions: lopdf 0.47.0 exact (Cargo.lock checksum `c6ad532f…`),
  rustc/cargo 1.100.1, edition 2024. First release build 1m 36.6s
  (`CARGO_BUILD_JOBS=2`), incremental ~3.5s, zero warnings from lopdf
  or its deps.
- **Encryption (U17) — RESOLVED, tested both directions vs pypdf 7.2.0:**
  lopdf WRITES RC4-40 (V1/R2 + V2/R3), RC4-128, AES-128 (V4/R4) and
  AES-256 R6 (V5); AES-256 R5 is not offered (deprecated proprietary
  extension). All five read back under lopdf AND pypdf; wrong password
  → typed `InvalidPassword`. Permissions verified (no-print/no-copy →
  re-parsed `/P=-3392`, bits clear). Unlock (load-with-password → save)
  verified unprotected + text intact for all 5 variants. **Protect CAN
  promise AES-128 (standard) + AES-256/R6 (strongest, default); RC4
  only as legacy compat.**
- **Two MANDATORY pdf-core rules (API traps, found by testing):**
  1. Ensure a trailer `/ID` exists before R2–R4 encryption —
     `EncryptionState::try_from` fails `Decryption(MissingFileID)` on
     no-`/ID` input (V1/V2/V4 fail, V5 succeeds); lopdf's writer never
     generates an `/ID`, so lopdf-created/merged files have none until
     pdf-core adds one.
  2. Open encrypted files ONLY via `load_with_password` — plain
     `Document::load` on an encrypted file SUCCEEDS but loads zero
     objects, and the following `decrypt()` returns `Ok(())` while the
     document stays empty (0 pages): a silent no-op success. pdf-core
     must check `is_encrypted()`/page count after load. (Also: lopdf
     accepts empty user passwords — the spec's non-empty rule must be
     enforced by the app.)
- **Round-trips (§9.2) — all PASS under lopdf AND poppler:** merge
  3+2→5 pages (all 5 text markers), split 2..3, rotate `/Rotate`
  90/180/270 stored with text intact and no re-encode (1,482 B vs
  1,542 B), metadata edit confirmed by `pdfinfo`, bookmarks round-trip
  (3 entries). **Determinism: byte-identical** across runs (sha256
  `c1b858b1…`; writer emits no `/ID`, no timestamps) — the §9.2
  golden-file claim is CONFIRMED. Caveats: `extract_text` fails the
  whole call if any requested page is out of range (clamp ranges);
  keep `max_id` in sync when inserting objects directly.
- **Hostile inputs — no panic, no hang** (subprocess-isolated,
  timeout 30): truncated → Ok with 3 page shells, only p1 has content;
  zero-page → `PageNumberNotFound(1)`; deep nesting 2k/20k/100k →
  Ok with 0 pages, catalog dropped, <1s — **GHSA-6fj4-rcr3-r7rr fix
  confirmed**; broken xref → fully recovered; encrypted no-pw → 0-page
  doc; wrong pw → `InvalidPassword`; non-PDF/empty →
  `Parse(InvalidFileHeader)`. **Spec mismatch to flag:** §9.2 says
  hostile inputs "must produce a graceful typed error" — lopdf instead
  recovers-or-returns-Ok-with-gutted-document; pdf-core must validate
  after load (catalog present, pages ≥ 1, contents present). Not a NO-GO.
- **Performance (200-page / 65,115 B PDF, single run):** merge
  200+3→203p ~10 ms (harness: 2.68 ms); split 101p ~2.3 ms; rotate
  all 200p ~10 ms. No concern.
- **Dependencies / licenses:** 90 lock entries (lopdf + 89); **no
  copyleft** (all MIT/Apache-2.0/BSD/Zlib/Unlicense/Unicode-3.0). One
  flag: `r-efi 6.0.0` is `MIT OR Apache-2.0 OR LGPL-2.1-or-later` —
  LGPL only as one arm of an OR triple-license; the license audit must
  judge on the permissive arm, not flag it naively.
- **Spec items (report §6):** U17 resolved; security.md UNDETERMINED
  #1 (algorithms) closable on the algorithm side; #2 (separate
  open/owner passwords) supported by lopdf; #12 needs a decision
  (Unlock as verified clears permission limits too — T-SEC-02 rule 6
  should state this explicitly); §9.2 hostile-input wording needs
  amending to require post-load validation; fixture corpus should gain
  an encrypted fixture + a no-`/ID` fixture (both now exist as spike
  outputs/fixtures).

## 2026-12-04 — Spike A verdict: Tesseract OSD GO (with conditions)

- **Verdict: GO** for Tesseract OSD as the Auto-Rotate scanned-page
  detector (report: `docs/spike-a-osd.md`; harness:
  `spikes/spike-a-osd/`; fixtures: `fixtures/MANIFEST.md`, 6 PDFs).
  Versions: tesseract 5.3.4, Leptonica 1.82.0, tessdata `osd`
  10,562,727 B + `eng` (already installed on the VM, no install needed).
- **Results:** 8/8 answered pages correct (4/4 full scanned pages at
  0°/90°/180°/270°, confidences 12.51–15.71; 2/2 sparse pages at 5.92 and
  2.20; 2/2 text-page cross-checks); sparse/blank pages fail SAFE by
  refusing to answer (exit 1, "Too few characters") — no wrong answer
  observed at any confidence. Deterministic on repeat; 300 dpi gives the
  same answer as 150 dpi.
- **Threshold (U16) — PROPOSED 2.0, only partly closed:** apply the OSD
  rotation when confidence ≥ 2.0, else leave unchanged. Lowest correct
  confidence observed: 2.20 (one sentence). U16 stays OPEN until the
  threshold is re-tuned on a real scanned corpus before ship (the
  false-positive side is unmeasured on this clean synthetic corpus).
  The threshold must always be quoted with the tesseract + tessdata
  versions; the confidence scale is tesseract-internal (observed
  2.20–26.35), NOT 0–100.
- **Mapping rules CONFIRMED** (end-to-end: apply spec-rule `/Rotate` →
  re-render → OSD reads 0°, 4/4 pass), under the convention θ = text
  baseline angle measured counter-clockwise in PDF user space (y-up).
  The (360−θ) mapping is confirmed WRONG for 90°/270° (negative control:
  `/Rotate` 90 on 90°-CW content leaves the page 180° off).
  Text-vote inputs proved recoverable via `pdftotext -bbox` (147 words
  per page, all 4 angles); the vote itself is not implemented yet.
- **T-ORG-09 vectors:** 3 PASS (harness-level), 4 PASS, 6 PASS
  (harness-level); 5 NOT TESTED (needs the real Auto-Rotate job);
  1–2 out of scope for an OSD spike.
- **Spec amendments REQUIRED (open items, not yet made):**
  1. Define θ's convention explicitly in T-ORG-09 rule 6 + arch §2.7
     rule 7 — without it, a reader measuring θ clockwise on screen
     silently swaps 90°/270°.
  2. Name OSD no-answer as a normal "unchanged" outcome (rules 5d/11),
     not a per-page `failed` and not a job error.
  3. U-03 (text-vote tie-breaking) still UNDETERMINED; U-20 (confidence
     for text-vote pages) still UNDETERMINED.
  4. Arch §3.2 "40 out of 40 pages upright in independent testing" is
     unverifiable from the spec (no source/corpus/version cited) — do
     not treat it as established evidence.
- **Coordinator verification caveat:** the spike report §3b's sentence
  "Every row has implied delta == true rotation" and the JSON field
  `delta_corrects` compare the implied OSD delta to the true displayed
  rotation — that comparison is NOT the OSD correctness criterion (for
  a 90°-CW page the correct delta is 270, not 90). The GO verdict rests
  on the corrected-render experiments (§3a), which are sound; the
  sentence/flag wording should be corrected in the spike report, the
  verdict is unaffected.

## 2026-12-04 — Change log created (Phase 1 start)

- Created by the Phase 1 implementation coordinator. No spec content has
  been changed. The spec set is v1.0 as delivered by the Phase 0 team
  (15 files, 11,394 lines).
- Confirmed boss decisions (2026-12-04 10:41, already in README.md
  § Decisions): Apache-2.0; lazy LibreOffice headless for Office
  conversion; open-core (free core + paid Pro, price TBD by boss);
  Windows first; English first for v1; AI out of v1; renamed to
  "PDF All in One 247", slug `pdf-all-in-one-247`.
- App ID for the new application: `com.senguyen.pdfallinone247`
  (derived from the boss's GitHub handle `senguyen` + the new slug;
  recorded here for the packaging spike to confirm).
- 2026-12-04 ~10:49: GitHub repo created
  (https://github.com/senguyen/pdf-all-in-one-247, branch main, commit
  e4dac9d: 15 spec files + LICENSE). The implementation team works in
  this repo; the spec files live at the repo root and are the canonical
  copy. The old `~/workspace/pdf-all-in-one-rust/` directory keeps only
  the spec origin + admin staging and is NOT a working directory.
