# Smoke Test Windows — PDF All in One 247 (M10)

**Mốc:** M10 trong `PHASE-1-PLAN.md` §4 — kiểm tra installer Windows trên máy Windows
thật (Velopack pack + cài đặt + chạy một job Merge end-to-end), mở rộng ra cả 10
tool MVP.
**Phạm vi:** chỉ bản Windows. Không test macOS/Linux, không test tool ngoài MVP.
**Ngôn ngữ giao diện:** English (v1 chỉ có tiếng Anh — quyết định của boss 04/12/2026).
**Nguồn yêu cầu:** spec trong repo — `architecture-spec.md` (§1, §4, §8, §9.4),
`ui-spec.md` (§4.9, §5, §7), các file spec theo nhóm tool
(`organize-manage.md`, `compress-optimize.md`, `convert-to-pdf.md`,
`convert-from-pdf.md`, `ocr-ai.md`, `security.md`), `PHASE-1-PLAN.md` §3–§4.

> **Lưu ý quan trọng trước buổi test:** bước đóng gói Velopack (`vpk pack`,
> `docs/packaging.md`) tại thời điểm viết checklist này **chưa có trong repo**.
> Buổi test chỉ bắt đầu được khi coordinator đã đưa cho boss file installer
> `Setup.exe` kèm **số phiên bản + commit** để đối chiếu (ghi vào mục A1).
> Nếu chưa có installer thì dời buổi test, không test bằng bản build chạy tay
> từ `cargo run` — M10 test đúng cái người dùng sẽ tải về.

---

## A. Chuẩn bị trước test

### A1. Thông tin bản test (điền trước khi bắt đầu)

| Mục | Điền vào đây |
|---|---|
| File installer | `Setup.exe` — tên file đầy đủ: ______________________ |
| Phiên bản app | ______ (đối chiếu với `Cargo.toml` workspace version; hiện tại là `0.1.0`) |
| Commit đã build | ______________________ |
| Ngày test | ______ / Người test: ______ |
| Máy Windows | Phiên bản (chạy `winver`): ______________________ |
| CPU / RAM / ổ trống | ______________________ |
| Màn hình | Độ phân giải: __________ (yêu cầu kiểm chứng ở 1280×800 trở lên — `ui-spec.md` §4.9) |
| Mạng | Có mạng / Không mạng (ghi rõ — OCR lần đầu và test cập nhật cần mạng) |
| Quyền | Tài khoản user thường (không cần admin — installer Velopack cài per-user, **không hiện UAC prompt**, `architecture-spec.md` §8.1) |

### A2. File test cần có trên máy Windows

Đặt tất cả vào **một thư mục riêng**, ví dụ `C:\Users\<tên>\Desktop\PDF247-smoke\`
(đừng để lẫn với file thật của boss — app không bao giờ ghi đè file input,
nhưng test thì cứ tách riêng cho chắc).

| # | File test | Lấy từ đâu | Dùng cho bước |
|---|---|---|---|
| 1 | `spike-b-base-3page.pdf` (3 trang, có text layer: "Spike B page one alpha / two bravo / three charlie") | Repo: `fixtures/spike-b-base-3page.pdf` | B, C1, C2, C3, C4, C8, C9, C10 |
| 2 | `spike-b-base-2page.pdf` (2 trang, text: "page four delta / five echo") | Repo: `fixtures/spike-b-base-2page.pdf` | C1 (merge), C4 |
| 3 | `text-4rot.pdf` (4 trang text, xoay 0°/90°/180°/270°) | Repo: `fixtures/text-4rot.pdf` | C5 Auto-Rotate (text-vote) |
| 4 | `scan-4rot.pdf` (4 trang scan, không có text layer, xoay 0°/90°/180°/270°) | Repo: `fixtures/scan-4rot.pdf` | C5 Auto-Rotate (OSD), C9 OCR |
| 5 | `spike-b-big-200page.pdf` (200 trang) | Repo: `fixtures/spike-b-big-200page.pdf` | E (sanity hiệu năng, tùy chọn) |
| 6 | 2 ảnh PNG chụp màn hình (bấm `Win + Shift + S`, lưu ra PNG) | Tự tạo trên máy test | C6 Images → PDF |
| 7 | 1 ảnh JPG (ảnh chụp bằng điện thoại, chép sang máy, hoặc ảnh bất kỳ `.jpg`) | Tự tạo / có sẵn | C6 Images → PDF |
| 8 | Mật khẩu test | Tự đặt, ví dụ `test1234` — **chỉ dùng cho test, không dùng mật khẩu thật** | C10 Protect/Unlock |

> Cách lấy file 1–5: coordinator gửi qua Drive/USB, hoặc boss tự clone repo về
> máy Windows rồi copy thư mục `fixtures/` ra. File fixture là file tự tạo bằng
> script trong repo (không copy từ app khác), dùng đúng mục đích test.
> **Không cần chuẩn bị file Word/Excel, file scan thật, hay file PDF có chữ ký
> số** — các thứ đó ngoài phạm vi MVP.

### A3. Kiểm tra trước khi chạy installer

- [ ] Đóng hết các trình đọc PDF đang mở (để tránh khóa file khi kiểm tra output).
- [ ] Ghi lại dung lượng file `Setup.exe`: ______ MB (đối chiếu sau nếu cần).
- [ ] Máy có mạng (bắt buộc cho C5 Auto-Rotate lần đầu và C9 OCR lần đầu —
  engine Tesseract tải về ở lần dùng đầu; xem C9).
- [ ] Chuẩn bị sẵn một trình đọc PDF khác (Edge, Acrobat Reader, SumatraPDF…)
  để mở file output kiểm chứng độc lập — **không chỉ tin màn hình của app**.

**Thời gian ước tính cả buổi: 60–90 phút**
(cài đặt ~5 phút, lần chạy đầu ~5 phút, 10 tool ~5 phút/tool, cập nhật +
gỡ cài đặt ~10 phút, ghi phiếu ~5 phút).

---

## B. Cài đặt + lần chạy đầu

| # | Bước | Thao tác | Kết quả kỳ vọng (theo spec) | Cách xác nhận |
|---|---|---|---|---|
| B1 | Chạy installer | Nhấn đúp `Setup.exe` | Cài đặt chạy, **không hiện hộp thoại xin quyền admin (UAC)** — cài per-user vào `%LocalAppData%` (`architecture-spec.md` §8.1) | Không thấy prompt UAC |
| B2 | SmartScreen | Nếu Windows hiện cảnh báo SmartScreen / Defender | **Đây là hành vi đã biết, không phải lỗi:** bản đầu tiên trên chứng chỉ OV mới vẫn có thể bị cảnh báo cho tới khi đủ reputation (`architecture-spec.md` §8.3). Ghi lại: có / không có cảnh báo, và bấm "Run anyway" / "More info → Run anyway" để tiếp tục | Chụp ảnh màn hình cảnh báo (nếu có) |
| B3 | Cài xong | Đợi installer báo xong | App tự mở (hoặc có shortcut để mở). **Không báo lỗi thiếu file/DLL.** Installer đã tự kiểm tra PDFium (engine E2) có mặt sau khi cài (`architecture-spec.md` §8.1) | App mở lên được |
| B4 | Shortcut + gỡ cài đặt | Kiểm tra Start Menu và Settings → Apps | Có shortcut "PDF All in One 247" trong Start Menu; có mục gỡ cài đặt trong danh sách Apps (`architecture-spec.md` §8.1) | Nhìn thấy cả hai |
| B5 | Màn hình onboarding lần đầu | Lần chạy đầu tiên | Hiện **một màn hình duy nhất**, 3 ý: (1) app làm việc offline — file ở trên máy này; (2) nhấn `Ctrl+K` để tìm tool; (3) gắn sao tool hay dùng để nó nằm chờ ở Home. Có nút chính để vào Home và nút Skip — cả hai đều vào Home trong **dưới 60 giây**, không có tour nhiều trang, không video, **không hỏi tạo tài khoản** (`ui-spec.md` §7.1) | Đọc đủ 3 ý; bấm nút chính → vào Home |
| B6 | Home | Nhìn màn hình Home | Thấy ô tìm kiếm/`Ctrl+K`, 6 nhóm task (category), danh sách tool; giao diện tiếng Anh, không chữ lỗi font, không ô trống; cửa sổ hiển thị đủ ở 1280×800 | Chụp ảnh Home |
| B7 | Tìm tool bằng `Ctrl+K` | Nhấn `Ctrl+K`, gõ `merge` | Palette hiện ra, gợi ý "Merge PDF" lên đầu | Gõ `merge` → thấy Merge PDF |
| B8 | Thả file lần đầu | Kéo file `spike-b-base-3page.pdf` thả vào vùng drop ở Home | Hiện bảng hỏi "What do you want to do with this file?" gợi ý các tool phù hợp với file PDF theo thứ tự: Merge, Split, Compress, Protect, Edit… (`ui-spec.md` §7.3) | Thấy bảng gợi ý, chọn Merge để sang bước C1 |

> Nếu B3 app không mở / báo thiếu DLL: **DỪNG, ghi FAIL, chụp ảnh lỗi** —
> đó là lỗi blocker của installer, không làm tiếp phần C.

---

## C. Kiểm tra nhanh từng tool MVP (10 tool)

Quy tắc chung cho mọi tool (ghi nhớ khi test, khỏi lặp lại từng bước):

- **Tên file output mặc định** = tên file input + hậu tố ghi tên thao tác, nằm
  **cùng thư mục với file input đầu tiên**, không ghi đè file input
  (`organize-manage.md` §0.3 rule 5). Nếu file output đã tồn tại, app phải
  **hỏi** có thay thế hay chọn tên khác — không ghi đè lặng lẽ.
- **Nút Run bị vô hiệu hóa kèm lý do** cho tới khi đủ input tối thiểu
  (ví dụ Merge cần ≥ 2 file).
- **Job lỗi giữa chừng thì không để lại file output dở**; job bị hủy thì
  output dở cũng bị xóa.
- **Xử lý local hoàn toàn:** không file nào được upload đi đâu; không cần
  đăng nhập.
- Sau mỗi lần Run, kiểm chứng output bằng **trình đọc PDF khác** (mở file,
  đếm trang, tìm chữ), không chỉ nhìn bảng kết quả trong app.

### C1. Merge PDF (T-ORG-01) — gộp nhiều PDF thành một

- **File test:** `spike-b-base-3page.pdf` (3 trang) + `spike-b-base-2page.pdf` (2 trang).
- **Thao tác:**
  1. Mở tool **Merge PDF** (từ Home hoặc `Ctrl+K` gõ `merge`).
  2. Thêm 2 file trên theo đúng thứ tự (3-trang trước, 2-trang sau).
  3. Bấm nút Run (nhãn "Merge PDFs").
  4. Mở file output bằng trình đọc PDF khác.
- **Kết quả kỳ vọng:**
  - Output **5 trang**; trang 1–3 là nội dung file 3-trang theo đúng thứ tự
    ("page one alpha", "two bravo", "three charlie"), trang 4–5 là nội dung
    file 2-trang ("page four delta", "five echo").
  - Mỗi trang giữ nguyên khổ giấy, hướng trang và góc xoay gốc — không bị
    resize hay xoay.
  - Bảng kết quả trong app báo tên file output, số trang (5), dung lượng.
- **Kiểm tra thêm (đổi thứ tự):** quay lại, đổi thứ tự 2 file (kéo-thả hoặc
  nút move-up/move-down) rồi Run lại — output phải bắt đầu bằng nội dung của
  file được đưa lên đầu.
- **Cách xác nhận:** đếm trang + đọc chữ 2 trang đầu và 2 trang cuối trong
  trình đọc PDF khác.

### C2. Split PDF (T-ORG-02) — cắt một PDF thành nhiều file

- **File test:** `spike-b-base-3page.pdf` (3 trang).
- **Thao tác:**
  1. Mở tool **Split PDF**, thêm file 3-trang.
  2. Chọn chế độ tách **mỗi trang thành một file** (every page separately).
  3. Run.
- **Kết quả kỳ vọng:** 3 file output, mỗi file **1 trang**, đúng thứ tự
  trang 1, 2, 3; tên file có số thứ tự từng phần.
- **Kiểm tra thêm (tách theo khoảng, nếu giao diện có):** tách khoảng 1–2
  → 1 file 2 trang.
- **Cách xác nhận:** mở từng file output, đếm trang; kiểm tra tên file
  không ghi đè file gốc.

### C3. Compress PDF (T-CMP-01) — làm PDF nhẹ đi

- **File test:** `scan-4rot.pdf` (4 trang scan, ~445 KB — có ảnh để nén;
  file text thuần 1–2 KB nén không thấy khác biệt nên **không dùng file
  text-only để test bước này**).
- **Thao tác:**
  1. Mở tool **Compress PDF**, thêm `scan-4rot.pdf`.
  2. Để mặc định: Quality **Medium**, Max image resolution **150 DPI**,
     Remove unused objects **bật**, Keep metadata **bật**, Keep attachments
     **bật**.
  3. Run.
- **Kết quả kỳ vọng:**
  - Output **nhỏ hơn** file input, vẫn **4 trang**, mở được bình thường,
    trang hiển thị giống input.
  - Bảng kết quả báo dung lượng trước/sau.
- **Kiểm tra thêm (tùy chọn):** chạy lại với Quality **Low** → file phải
  nhỏ hơn hoặc bằng bản Medium.
- **Cách xác nhận:** so dung lượng 2 file trong File Explorer; mở output,
  đếm trang.

### C4. Organize Pages (T-ORG-03/04) — sắp xếp lại trang trong một màn hình

- **File test:** `spike-b-base-3page.pdf` + `spike-b-base-2page.pdf`
  (tổng 5 trang trong danh sách làm việc).
- **Thao tác:**
  1. Mở tool **PDF Multi Tool** (tên hiển thị "Organize Pages" trên Home),
     thêm cả 2 file.
  2. Xóa 1 trang giữa danh sách, kéo 1 trang cuối lên vị trí thứ 2,
     xoay 1 trang 90° theo chiều kim đồng hồ.
  3. Run.
- **Kết quả kỳ vọng:**
  - Output có đúng số trang còn lại sau khi xóa, đúng thứ tự đã sắp,
    trang bị xoay hiển thị xoay 90°.
  - Sau mỗi thao tác, danh sách thumbnail cập nhật ngay trước khi Run.
  - Nút **Undo** hoàn tác được từng thao tác trước khi Run.
- **Cách xác nhận:** mở output bằng trình đọc PDF khác, đếm trang và đối
  chiếu thứ tự/xoay với thao tác đã làm.

### C5. Rotate PDF + 1-Click Auto-Rotate (T-ORG-09)

**C5a. Xoay tay (Manual)**
- **File test:** `spike-b-base-3page.pdf`.
- **Thao tác:** mở **Rotate PDF**, thêm file, chọn Manual **90° clockwise**,
  áp cho **All pages**, Run.
- **Kết quả kỳ vọng:** output 3 trang, mọi trang hiển thị xoay 90° so với
  gốc; số trang và dung lượng file gần như không đổi (xoay lossless — chỉ
  đổi mục `/Rotate`, không re-encode nội dung).

**C5b. Auto-Rotate (1-click) — trang text**
- **File test:** `text-4rot.pdf` (4 trang text xoay 0°/90°/180°/270°).
- **Thao tác:** chọn chế độ **Auto-Rotate**, Run.
- **Kết quả kỳ vọng:** cả 4 trang trong output **đều hiển thị thẳng đứng
  (upright)**; bảng kết quả liệt kê từng trang: số trang, góc xoay cuối
  (0/90/180/270), độ tin cậy (confidence), phương pháp (`text-vote`).
- **Lưu ý:** lần đầu dùng Auto-Rotate, app có thể tải engine Tesseract
  (xem C9) — cần mạng ở lần đầu này. Nếu có hộp thoại tải engine thì ghi
  lại nội dung và bấm đồng ý.

**C5c. Auto-Rotate (1-click) — trang scan (tùy chọn, nếu còn thời gian)**
- **File test:** `scan-4rot.pdf`.
- **Kết quả kỳ vọng:** các trang scan cũng về thẳng đứng; phương pháp ghi
  là `osd`. Trang nào không xác định được hướng thì **giữ nguyên, không
  xoay bừa**, và được liệt kê là `unchanged`.
- **Cách xác nhận (C5a–c):** mở output bằng trình đọc PDF khác, xem từng
  trang có thẳng không; đối chiếu bảng kết quả từng trang trong app.
- **Đã đo thật trên bundle 5.4.0 (2026-12-05, máy boss):** OSD đúng hướng cả 4 trang scan-4rot (0°/90°/180°/270°, confidence 13.05–15.45) và đúng 6/6 trang file scan thật (đều 90° → Rotate 270°, confidence 4.55–20.24, đều trên ngưỡng 2.0). Chi tiết: `spikes/spike-a-osd/osd-540-results.json` (xem thêm CHANGELOG 2026-12-05, mục M11-verify).

### C6. Images → PDF (T-C2P-11) — gộp ảnh thành PDF

- **File test:** 2 ảnh PNG chụp màn hình (mục A2-6) + 1 ảnh JPG (mục A2-7).
- **Thao tác:**
  1. Mở tool **Images to PDF**, thêm 3 ảnh theo thứ tự: PNG-1, JPG, PNG-2.
  2. Run.
- **Kết quả kỳ vọng:**
  - Output **3 trang**, đúng thứ tự ảnh đã thêm; mỗi ảnh nguyên vẹn,
    không bị cắt (ảnh không vừa trang thì thu nhỏ cho vừa, không crop);
    ảnh màu vẫn giữ màu; ảnh chân dung không bị xoay ngang.
- **Cách xác nhận:** mở output, xem đủ 3 trang, đúng thứ tự, ảnh không
  bị cắt góc.

### C7. PDF → Images (T-CFP-01…06; MVP: JPG/PNG) — xuất từng trang ra ảnh

- **File test:** `spike-b-base-3page.pdf`.
- **Thao tác:**
  1. Mở tool **PDF to JPG**, thêm file, để Resolution mặc định **150 DPI**.
  2. Run.
- **Kết quả kỳ vọng:** **3 file JPG** (một file mỗi trang, tên có số thứ
  tự), mở được bằng trình xem ảnh, chữ trong ảnh đọc được; kích thước
  ảnh (pixel) tương ứng khổ trang ở 150 DPI.
- **Kiểm tra thêm (tùy chọn):** làm lại với **PDF to PNG** → 3 file PNG.
- **Cách xác nhận:** đếm file trong thư mục output; mở 1–2 ảnh xem nội dung.

### C8. PDF → Text (T-CFP-12) — trích chữ ra file .txt

- **File test:** `spike-b-base-3page.pdf`.
- **Thao tác:** mở tool **PDF to Text**, thêm file, Run.
- **Kết quả kỳ vọng:**
  - 1 file `.txt` (UTF-8) chứa **đủ chữ của cả 3 trang theo đúng thứ tự**,
    không thiếu chữ, không thêm chữ ("page one alpha" … "three charlie").
  - File text chỉ có chữ, không kèm ảnh hay dữ liệu nhị phân.
- **Kiểm tra thêm (tùy chọn):** chạy với `scan-4rot.pdf` (scan, không có
  text layer) → file `.txt` trống/không có chữ + app **báo rõ trang nào
  không trích được chữ**, chứ không báo thành công lặng lẽ và không tự
  chạy OCR thay.
- **Cách xác nhận:** mở file `.txt` bằng Notepad, đọc và đối chiếu với
  nội dung 3 trang gốc.

### C9. OCR PDF (T-OCR-01) — thêm lớp chữ ẩn cho file scan

- **File test:** `scan-4rot.pdf` (4 trang scan, không có text layer).
  **Chạy sau C5** để khỏi lẫn với file đã Auto-Rotate (hoặc dùng bản copy
  riêng của file này).
- **Thao tác:**
  1. Mở tool **OCR PDF**, thêm file.
  2. Chọn ngôn ngữ tài liệu **English** (tick chọn ngôn ngữ trước khi Run).
  3. Run. **Lần đầu này cần mạng** — xem ghi chú dưới.
- **Kết quả kỳ vọng:**
  - Output **4 trang**, cùng thứ tự và khổ trang với input; ảnh các trang
    **không thay đổi** (không re-encode).
  - Mở output bằng trình đọc PDF khác, bấm `Ctrl+F` tìm một từ có trong
    trang scan (ví dụ từ in trên trang 2) → **tìm thấy** (lớp chữ ẩn đã
    được thêm, chữ chọn/copy được bằng chuột).
  - **Tải engine lần đầu:** lần OCR đầu tiên, app tải Tesseract + dữ liệu
    ngôn ngữ English (+ dữ liệu orientation `osd`) **một lần duy nhất**,
    có hộp thoại/thông báo trước khi tải, có kiểm tra checksum/chữ ký
    trước khi dùng. Ghi lại: có hộp thoại không, tải mất bao lâu, dung
    lượng khoảng bao nhiêu. Lần OCR thứ hai (chạy lại ngay sau đó) phải
    **không tải lại** và chạy được cả khi **tắt mạng** (engine đã cache).
- **Cách xác nhận:** `Ctrl+F` tìm chữ trong trình đọc PDF khác; chạy lại
  lần 2 sau khi tắt Wi-Fi để kiểm tra cache offline.

### C10. Protect / Unlock PDF (T-SEC-01/02) — đặt và gỡ mật khẩu

- **Mật khẩu test:** `test1234` (mục A2-8). Nhập xong app **không được**
  lưu, ghi log hay hiển thị lại mật khẩu ở đâu.
- **Thao tác:**
  1. Mở tool **Protect PDF**, thêm `spike-b-base-3page.pdf`.
  2. Nhập mật khẩu `test1234` **hai lần** (mật khẩu + xác nhận), chọn
     Encryption **AES-256 (recommended)** nếu có lựa chọn, Run.
  3. Mở file output bằng trình đọc PDF khác: phải **hỏi mật khẩu trước**;
     nhập sai mật khẩu → **từ chối, không hiện nội dung**; nhập đúng
     `test1234` → mở bình thường, đủ 3 trang.
  4. Mở tool **Unlock PDF**, thêm chính file output vừa protect, nhập
     `test1234`, Run.
  5. Mở file đã unlock bằng trình đọc PDF khác: **mở ngay không hỏi mật
     khẩu**, đủ 3 trang, chữ đọc được như file gốc.
- **Kết quả kỳ vọng:**
  - Nút Run ở Protect **bị khóa kèm lý do** khi chưa nhập mật khẩu hoặc
    hai lần nhập không khớp — và không tạo file output trong trường hợp đó.
  - File input gốc **không bị thay đổi** (Protect/Unlock luôn tạo file mới).
  - Unlock với **sai mật khẩu** → bị từ chối, không tạo file output.
  - Unlock file **không có mật khẩu** → bị từ chối kèm giải thích (không
    copy lặng lẽ rồi gọi là "đã unlock").
- **Cách xác nhận:** toàn bộ bằng trình đọc PDF khác + kiểm tra file gốc
  vẫn mở được bình thường không cần mật khẩu.

---

## D. Cập nhật phiên bản (Velopack delta update) — chỉ làm khi có bản cũ

> **Điều kiện:** chỉ test được khi máy đã từng cài một phiên bản cũ hơn của
> app. Nếu đây là lần cài đầu tiên, ghi **N/A** và bỏ qua mục này.
> Đây là mục **bắt buộc phải có** trong M10 vì spec ghi rõ watch-item:
> Velopack từng bị kẹt khi apply update trên một số máy Windows
> (Velopack issue #947, `architecture-spec.md` §8.1/§9.4).

| # | Bước | Kết quả kỳ vọng |
|---|---|---|
| D1 | Mở app bản cũ, vào Settings → Check for updates (hoặc đợi app tự báo) | App báo có bản mới, hỏi trước khi tải — **không tự tải lặng lẽ** |
| D2 | Đồng ý cập nhật, đợi tải + apply + restart | App tải delta package (nhỏ), apply xong, tự khởi động lại thành bản mới; **số phiên bản đổi đúng bản mới** |
| D3 | Kiểm tra sau cập nhật | Home + 1 tool (Merge) vẫn chạy bình thường; file recents/settings còn nguyên |
| D4 | Trường hợp đang chạy job | Nếu đang có job chạy mà có cập nhật: app phải **đợi hoặc hỏi**, không restart giữa chừng khi job đang chạy |

- **Nếu update bị kẹt (đứng im quá 5 phút không tiến triển):** ghi FAIL,
  chụp ảnh màn hình + ghi lại phiên bản cũ → mới, và thời gian chờ.

---

## E. Sanity hiệu năng (tùy chọn, ~5 phút)

| # | Bước | Kết quả kỳ vọng |
|---|---|---|
| E1 | Mở Merge, thêm `spike-b-big-200page.pdf` (200 trang) + `spike-b-base-3page.pdf`, Run | Hoàn thành không treo/crash; output 203 trang (`architecture-spec.md` §9.4: manual QA mỗi release gồm sanity check file 200 trang) |
| E2 | Mở app khi không có GPU tăng tốc (nếu máy test có cách tắt — ví dụ Remote Desktop hoặc máy ảo) | App vẫn mở được bằng software renderer fallback (mục manual QA §9.4) — nếu không test được thì ghi N/A |

---

## F. Gỡ cài đặt (Uninstall)

| # | Bước | Kết quả kỳ vọng |
|---|---|---|
| F1 | Settings → Apps → tìm "PDF All in One 247" → Uninstall (hoặc chạy uninstaller trong Start Menu) | Gỡ chạy, không báo lỗi, không đòi quyền admin |
| F2 | Kiểm tra Start Menu | Shortcut đã biến mất |
| F3 | Kiểm tra `%LocalAppData%` | Thư mục app (`PDF All in One 247` / tên tương tự) đã bị xóa; **ghi lại** nếu còn sót thư mục/file nào (tên + dung lượng) |
| F4 | Kiểm tra Settings → Apps | Không còn mục app trong danh sách |
| F5 | Cài lại từ `Setup.exe` (tùy chọn, nếu còn thời gian) | Cài lại được bình thường, app mở lên, onboarding **không hiện lại** nếu settings cũ còn, hoặc hiện lại nếu đã gỡ sạch — ghi lại hành vi thực tế |

---

## G. Phiếu ghi kết quả

Điền **PASS / FAIL / N/A** cho từng dòng, kèm ghi chú ngắn. Chụp ảnh màn hình
cho mọi bước FAIL và cho B2 (SmartScreen), B6 (Home), C5b (bảng kết quả
Auto-Rotate), C9 (tìm chữ sau OCR).

### G1. Bảng kết quả

| # | Mục | Kết quả | Ghi chú (lỗi hiện ra sao? file output tên gì, bao nhiêu trang/KB?) |
|---|---|---|---|
| B1 | Installer chạy, không hỏi admin | | |
| B2 | SmartScreen (có/không, đã chụp ảnh) | | |
| B3 | Cài xong, app mở, không lỗi DLL | | |
| B4 | Shortcut Start Menu + mục Apps | | |
| B5 | Onboarding lần đầu (3 ý, <60s, không hỏi tài khoản) | | |
| B6 | Home hiển thị đủ ở 1280×800 | | |
| B7 | `Ctrl+K` tìm được Merge PDF | | |
| B8 | Thả file → bảng gợi ý tool | | |
| C1 | Merge PDF (5 trang, đúng thứ tự) | | |
| C2 | Split PDF (3 file × 1 trang) | | |
| C3 | Compress PDF (nhỏ hơn, đủ 4 trang) | | |
| C4 | Organize Pages (xóa/sắp/xoay + Undo) | | |
| C5a | Rotate tay 90° (đủ 3 trang) | | |
| C5b | Auto-Rotate text (4 trang thẳng, `text-vote`) | | |
| C5c | Auto-Rotate scan (`osd` / `unchanged`) | | |
| C6 | Images → PDF (3 trang, đúng thứ tự, không crop) | | |
| C7 | PDF → Images (3 JPG, đọc được) | | |
| C8 | PDF → Text (đủ chữ 3 trang, UTF-8) | | |
| C9 | OCR PDF (tìm được chữ, lần 2 offline OK) | | |
| C10 | Protect/Unlock (sai pass bị từ chối, round-trip đủ 3 trang) | | |
| D1–D4 | Cập nhật phiên bản (hoặc N/A) | | |
| E1 | File 200 trang không treo | | |
| F1–F4 | Gỡ cài đặt sạch | | |

### G2. Log / ảnh cần thu thập

- [ ] Ảnh màn hình: SmartScreen (nếu có), Home, bảng kết quả Auto-Rotate, kết quả tìm chữ sau OCR.
- [ ] Ảnh màn hình mọi bước FAIL (kèm thông báo lỗi đầy đủ, không cắt).
- [ ] Tên + dung lượng + số trang của **mọi file output** (ghi vào cột Ghi chú ở G1).
- [ ] Nếu app crash: ghi lại đang làm bước nào, có hộp thoại lỗi gì; giữ lại file log nếu app có thư mục log (hỏi coordinator vị trí).

### G3. Tiêu chí đạt / không đạt (tổng thể)

**ĐẠT (M10 pass)** khi tất cả điều sau đúng:

- B1–B8 đều PASS (cài được, mở được, onboarding + Home đúng spec).
- C1–C10 đều PASS (đủ 10 tool MVP chạy đúng hành vi kỳ vọng).
- F1–F4 PASS (gỡ sạch).
- D (nếu test được) PASS — update không kẹt.

**KHÔNG ĐẠT (M10 fail)** khi **bất kỳ** điều sau xảy ra:

- **Blocker:** B3 FAIL (app không mở/thiếu DLL), hoặc bất kỳ tool nào trong
  C1–C10 FAIL (output sai số trang, sai thứ tự, sai nội dung, crash), hoặc
  D kẹt update, hoặc F FAIL (gỡ lỗi/còn sót file chạy).
- **Ghi chú (không tính fail, nhưng phải ghi):** B2 có cảnh báo SmartScreen
  (hành vi đã biết ở bản đầu, `architecture-spec.md` §8.3); C5c trang scan
  báo `unchanged` (đúng spec khi không xác định được hướng); D/E ghi N/A
  vì không có bản cũ/máy không tắt được GPU.

**Sau buổi test, boss chỉ cần nhắn cho agent:**
> "M10: [ĐẠT / KHÔNG ĐẠT]. Phiếu G1: [dán bảng hoặc chụp ảnh]. FAIL ở: [số
> bước, ví dụ C5b, C9]. Ảnh lỗi: [đính kèm]. Máy: [phiên bản Windows].
> Installer: [phiên bản + commit]."

---

## H. Hướng dẫn nhanh cho boss (đọc trước buổi test)

1. **Boss cần làm gì trước buổi test (~10 phút):**
   - Nhận file `Setup.exe` + số phiên bản + commit từ coordinator (ghi vào A1).
   - Chuẩn bị file test theo bảng A2: file 1–5 lấy từ repo (coordinator sẽ gửi);
     file 6–7 tự tạo (2 ảnh chụp màn hình PNG + 1 ảnh JPG); mật khẩu test
     `test1234` (tự nhớ, không dùng mật khẩu thật).
   - Bỏ hết file test vào một thư mục riêng trên Desktop.
2. **Trong buổi test (~60–90 phút):** làm theo từng bước B → C → D → F,
   điền phiếu G1 ngay sau mỗi bước (đừng để cuối buổi mới điền — sẽ quên
   chi tiết lỗi). Mọi output đều kiểm chứng bằng **trình đọc PDF khác**,
   không chỉ nhìn trong app.
3. **Sau buổi test (~5 phút):** nhắn kết quả cho agent theo mẫu ở G3,
   kèm ảnh các bước FAIL. Không cần viết báo cáo dài.
4. **Boss không cần:** tài khoản, đăng nhập, mạng liên tục (chỉ cần mạng ở
   lần đầu OCR/Auto-Rotate và lúc test cập nhật), quyền admin.

---

*Checklist này viết từ spec trong repo (không dựa vào bản build nào khác).
Nếu hành vi thực tế khác checklist, hành vi thực tế thắng — ghi lại đúng cái
thấy được, coordinator sẽ đối chiếu với spec và quyết định sửa app hay sửa spec
(`CHANGELOG.md` ghi lại mọi thay đổi spec).*
