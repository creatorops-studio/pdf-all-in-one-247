# Cài PDF All in One 247 — bản M22 lên máy boss (Windows)

**Bản cài:** M22, commit `f2e35aa`, version 0.1.0, **40 tool**, build ngày 9/12/2026 22:01.
**Trạng thái:** gói cài ĐÃ SẴN, đã kiểm chứng hash. **CHƯA CÀI lên máy boss — vòng này chỉ chuẩn bị.**

## File cài (trong repo `~/workspace/pdf-all-in-one-247/dist/win-x64/`)

| File | Dung lượng | SHA-256 |
|---|---|---|
| `com.senguyen.pdfallinone247-win-Setup.exe` (dùng file này) | 42.130.130 byte (~40,2 MB) | `ddf3306843d0729ebee2473a5dd85b769999a0df04d25c3e07e2bd906d860981` |
| `com.senguyen.pdfallinone247-win-Portable.zip` (dự phòng, không cần cài đặt) | 34.614.957 byte (~33 MB) | `c521212c158bc7f7b5c4f226d48f783e4d7bd9186b96abc2e90213f495fa9613` |

Kiểm chứng hash khớp `SHA256SUMS.txt` trong cùng thư mục (đã kiểm ngày 11/12/2026). File `.nupkg` đi kèm là gói Velopack đầy đủ (`com.senguyen.pdfallinone247-0.1.0-full.nupkg`, SHA-256 `fe18bed3fb2185b4286c6f55f564bf9a752e9fdd4b6de793c28764538f17805e`).

## Cách lấy file sang máy boss

- Cách 1 (khuyên): copy `com.senguyen.pdfallinone247-win-Setup.exe` lên Drive `GAME-DEV/work/` (cron sync 15 phút tự mirror) rồi tải về máy boss, hoặc gửi qua kênh boss vẫn dùng.
- Cách 2: chạy trực tiếp file `.exe` từ máy boss sau khi copy qua USB/lan.

## Các bước cài (boss làm tay, ~2 phút)

1. Đóng các app đang dùng file PDF nếu có (không bắt buộc).
2. Chạy `com.senguyen.pdfallinone247-win-Setup.exe` (nháy đúp).
3. Nếu Windows SmartScreen hiện cảnh báo (app chưa ký code-signing — chứng chỉ nằm trong CI secrets, chưa ký ở bản này): bấm **More info → Run anyway**.
4. Theo wizard Velopack: chọn thư mục cài (mặc định) → Install → Finish. App tự tạo shortcut.
5. Mở app lần đầu: màn hình Home hiện 40 tool, 6 danh mục. Không cần đăng nhập, không cần mạng (offline hoàn toàn; LibreOffice chỉ tải khi dùng lần đầu tool chuyển đổi Office — download on first use).

## Kiểm tra sau khi cài (smoke test, ~1 phút)

1. Merge: chọn 2 file PDF bất kỳ → Merge PDFs → ra file `-merged.pdf`, đủ số trang.
2. Compress: chọn 1 file PDF → Compress PDF → ra file `-compressed.pdf`, không lớn hơn file gốc.
3. Kiểm tra tool mới M22: **Digital Signature** (cần file chứng chỉ .pfx/.p12 của boss — không test nếu chưa có chứng chỉ), **PDF to SVG** (chọn 1 PDF → ra file `.svg`).
4. Nếu app báo thiếu LibreOffice khi dùng tool Word/Excel/PowerPoint: bấm Download trong app (tải 1 lần, ~ dung lượng LibreOffice 25.8.7).

## Lưu ý

- **Đây là bản M22 (40 tool).** Bản M23 (45 tool, thêm 5 biến thể nén theo dung lượng đích) đang làm trên repo, CHƯA build gói cài mới — khi M23 xong + test xanh sẽ build lại Setup.exe mới rồi mới cài.
- Bản cài M16/M17–M21 trước đây trên máy boss (nếu còn): cài đè bằng Setup.exe này sẽ cập nhật lên M22 (Velopack update tại chỗ, giữ settings).
- Không cài bản Portable.zip cùng lúc với bản Setup (tránh 2 bản song song gây nhầm).
- App lưu settings/recent files ở thư mục dữ liệu local của Windows (theo chuẩn app), không ghi vào thư mục cài.
