Tiếng Việt | [English](README.md) <!-- i18n-allow -->

# AI Worker Viewer

App hỗ trợ từ xa của [AI Worker](https://github.com/anhle9x/ai-worker): admin xem và điều khiển máy nhân viên để giúp xử lý sự cố, và chỉ vào được sau khi người ngồi ở máy đó bấm **Chấp nhận**.

AI Worker Viewer là bản sửa từ [RustDesk](https://github.com/rustdesk/rustdesk) 1.5.3. Dự án không liên kết và không được RustDesk hay Purslane Tech Pte. Ltd. bảo trợ.

## Cách hoạt động

- **Máy chủ của bạn.** Các máy tìm nhau qua máy chủ RustDesk của chính bạn (`hbbs` và `hbbr`), chạy với khoá bắt buộc. Không đi qua máy chủ công cộng của RustDesk.
- **Nhân viên đồng ý từng lần.** App được đặt để hỏi người ngồi ở máy trước mỗi phiên (`approve-mode = 'click'`), kèm mật khẩu dùng một lần.
- **Admin nối bằng chính app này.** Gõ mã máy nhân viên, hoặc mở link `aiworkerviewer://connection/new/<mã>`. Nút **Điều khiển** trên trang Quản trị của AI Worker để mở link này đang được làm, chưa phát hành.
- **Không ghi sẵn địa chỉ máy chủ.** Bộ cài AI Worker ghi địa chỉ máy chủ và khoá vào cấu hình của từng máy, nên repo này không chứa thông tin của công ty nào.

## Tải về

Bản dựng nằm ở trang [Releases](https://github.com/anhle9x/ai-worker-viewer/releases), kèm file mã băm `SHA256SUMS`. Hiện mới dựng bản Windows x64 (`.exe` và `.msi`), chưa ký số, nên Windows SmartScreen có thể cảnh báo ở lần chạy đầu.

## Cấu hình

App đọc file `AIWorkerViewer2.toml`:

| Hệ điều hành | Thư mục |
|---|---|
| Windows, đã cài dạng dịch vụ | `C:\Windows\ServiceProfiles\LocalService\AppData\Roaming\AIWorkerViewer\config\` |
| Windows, chạy không cài | `%APPDATA%\AIWorkerViewer\config\` |
| macOS | `~/Library/Preferences/io.github.anhle9x.AIWorkerViewer/` |

```toml
rendezvous_server = 'board.example.com:21116'

[options]
custom-rendezvous-server = 'board.example.com'
relay-server = 'board.example.com'
key = '<khoá công khai của hbbs, id_ed25519.pub>'
approve-mode = 'click'
verification-method = 'use-temporary-password'
```

Thay `board.example.com` bằng máy chủ của bạn. Máy chủ cần mở cổng 21115–21117/tcp và 21116/udp cho mạng của nhân viên và admin.

## Khác gì so với RustDesk 1.5.3

- Tên app `AIWorkerViewer`, hiện là "AI Worker Viewer", đặt trong bản fork [ai-worker-viewer-common](https://github.com/anhle9x/ai-worker-viewer-common) của `hbb_common`. Tên không có dấu cách vì lệnh tạo dịch vụ Windows và lệnh `taskkill` dùng tên này mà không bọc ngoặc kép. Khi tên khác RustDesk, app bỏ việc kiểm bản mới của RustDesk và mở link `aiworkerviewer://` thay cho `rustdesk://`.
- Định danh `io.github.anhle9x` (tổ chức) và `io.github.anhle9x.aiworkerviewer` (bundle id và gói Android) thay cho `com.carriez`.
- Biểu tượng AI Worker, tên sản phẩm và mô tả trên Windows.
- [`.github/workflows/ai-worker-viewer.yml`](.github/workflows/ai-worker-viewer.yml) dựng file `.exe` và `.msi` cho Windows x64, chưa ký số. Chạy bằng tay, hoặc đẩy thẻ `viewer-<số bản>` để đăng bản phát hành thử. Các workflow gốc vẫn để trong repo nhưng đã tắt.

## Dựng

Chạy workflow **AI Worker Viewer (Windows x64)** ở thẻ Actions. Muốn dựng trên máy mình thì làm theo [hướng dẫn dựng](https://rustdesk.com/docs/en/dev/build/) của RustDesk với repo này, tải bằng `git clone --recurse-submodules`.

## Giấy phép

GNU Affero General Public License v3.0, giống RustDesk: xem [LICENCE](LICENCE). Giữ nguyên các ghi chú bản quyền gốc. Bản thân AI Worker vẫn theo giấy phép MIT, vì nó chỉ kèm file đã dựng của app này như một chương trình riêng.
