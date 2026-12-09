Tiếng Việt | [English](README.md) <!-- i18n-allow -->

# AI Worker Viewer

App hỗ trợ từ xa của [AI Worker](https://github.com/anhle9x/ai-worker): admin xem và điều khiển máy nhân viên để giúp xử lý sự cố, và chỉ vào được sau khi người ngồi ở máy đó bấm **Chấp nhận**.

AI Worker Viewer là bản sửa từ [RustDesk](https://github.com/rustdesk/rustdesk) 1.5.5. Dự án không liên kết và không được RustDesk hay Purslane Tech Pte. Ltd. bảo trợ.

## Cách hoạt động

- **Máy chủ của bạn.** Các máy tìm nhau qua máy chủ ID và máy chủ chuyển tiếp do bạn chạy trên máy chủ bảng nhóm AI Worker (`aiwv-id` và `aiwv-relay`, chạy với khoá bắt buộc). Không đi qua máy chủ công cộng nào. AI Worker dựng cả hai bằng một lệnh: `sudo bash server/viewer-server.sh <tên của bảng>`, xem [Hỗ trợ từ xa bằng AI Worker Viewer](https://github.com/anhle9x/ai-worker/blob/main/docs/INSTALL.vi.md#hỗ-trợ-từ-xa-bằng-ai-worker-viewer-tuỳ-chọn).
- **Hai bản của cùng một app.** Máy nhân viên chỉ bị điều khiển: mọi kết nối ra đều bị chặn, và người ở máy bấm chấp nhận từng phiên, không cần mật khẩu. Máy của admin chỉ điều khiển máy khác. Bộ cài AI Worker quyết định bản nào, bằng một file chỉ quản trị của máy mới ghi được.
- **Admin nối từ trang Quản trị của AI Worker.** Mỗi máy nhân viên đã gửi mã Viewer có nút **Điều khiển** ở mục **Máy nhân viên và khoá riêng**; nút này mở `aiworkerviewer://connection/new/<mã>`. Gõ mã vào app cũng được.
- **Không ghi sẵn địa chỉ máy chủ.** Bộ cài ghi địa chỉ máy chủ và khoá trên từng máy, nên repo này không chứa thông tin của công ty nào.

## Tải về

Bản dựng nằm ở trang [Releases](https://github.com/anhle9x/ai-worker-viewer/releases), kèm file mã băm `SHA256SUMS`: Windows x64 (`.exe`) và macOS chip Apple (`.dmg`). Các file chưa ký số, nên Windows SmartScreen hay macOS có thể cảnh báo ở lần chạy đầu. Phần lớn các nhóm không cần tải tay: bộ cài AI Worker mang đúng bản dựng mà `packaging/viewer-lock.json` ghim và kiểm bằng SHA-256.

## Cấu hình

App đọc file `ai-worker-viewer.json`:

| Hệ điều hành | File |
|---|---|
| Windows | cạnh chương trình đã cài, `C:\Program Files\AIWorkerViewer\ai-worker-viewer.json` |
| macOS | `/Library/Application Support/AIWorkerViewer/ai-worker-viewer.json` |
| Linux | `/etc/ai-worker-viewer/ai-worker-viewer.json` |

```json
{"role": "staff", "server": "board.example.com", "key": "<khoá công khai của máy chủ ID, id_ed25519.pub>"}
```

`role` là `staff` hoặc `admin`; thiếu file hay file hỏng thì tính là `staff`. Thay `board.example.com` bằng máy chủ của bạn. Máy chủ cần mở cổng 21115–21117/tcp và 21116/udp cho mạng của nhân viên và admin.

## Khác gì so với RustDesk 1.5.5

- Tên app `AIWorkerViewer`, hiện là "AI Worker Viewer", đặt trong bản fork [ai-worker-viewer-common](https://github.com/anhle9x/ai-worker-viewer-common) của `hbb_common`. Tên không có dấu cách vì lệnh tạo dịch vụ Windows và lệnh `taskkill` dùng tên này mà không bọc ngoặc kép. Khi tên khác RustDesk, app bỏ việc kiểm bản mới của RustDesk và mở link `aiworkerviewer://` thay cho `rustdesk://`. Chương trình phát hành, thư viện lõi và các phần phụ trên Windows đều mang tên AI Worker Viewer.
- Định danh `io.github.anhle9x` (tổ chức) và `io.github.anhle9x.aiworkerviewer` (bundle id và gói Android) thay cho `com.carriez`.
- Bản nhân viên và bản admin như trên (`src/ai_worker_role.rs`). Bản nhân viên chỉ hiện mã máy và lời nhắc bấm Chấp nhận: không có Cài đặt, Giới thiệu hay mật khẩu dùng một lần. Bản admin có tiêu đề Admin, menu kết nối giữ Kết nối, Gửi file, Xem camera và Terminal, bỏ thẻ Discovered, và chạy một máy chủ MCP nhỏ để công cụ AI trên máy admin xem được phiên (`src/mcp.rs`).
- Menu Ngôn ngữ chỉ còn tiếng Anh và tiếng Việt. Không có biểu tượng khay riêng, và không gọi tới máy chủ API web, thứ AI Worker không chạy.
- Biểu tượng AI Worker, tên sản phẩm và mô tả trên Windows.
- [`.github/workflows/ai-worker-viewer.yml`](.github/workflows/ai-worker-viewer.yml) dựng file `.exe` và `.msi` cho Windows x64 và file `.dmg` cho macOS (mặc định Intel, chip Apple khi chọn), chưa ký số, để ở phần artifact của lượt chạy. Workflow chỉ chạy bằng tay. Trước khi đóng gói, nó báo hỏng khi tên gốc có thể tới máy người dùng: tên file hay thư mục, file chữ như Info.plist hay bảng của `.msi`, hoặc chuỗi trong chương trình không có trong danh sách tên nội bộ [`.github/ai-worker/names-allow.txt`](.github/ai-worker/names-allow.txt) ([`check-names.py`](.github/ai-worker/check-names.py)). Các workflow gốc vẫn để trong repo nhưng đã tắt, và các file gốc giữ nguyên, để bản cập nhật từ RustDesk ghép vào gọn.

## Dựng

Chạy workflow **AI Worker Viewer** ở thẻ Actions. Muốn dựng trên máy mình thì làm theo [hướng dẫn dựng](https://rustdesk.com/docs/en/dev/build/) của RustDesk với repo này, tải bằng `git clone --recurse-submodules`.

## Phát hành

Mỗi bản là một bản phát hành thử mang thẻ `aw-<số bản gốc>-<n>`, ví dụ `aw-1.5.3-5`, đăng bằng tay:

1. Chạy workflow **AI Worker Viewer** trên commit đó và lấy file từ phần artifact. Khi máy Mac chip Apple của GitHub đang bận, dựng app Mac trên một máy Mac từ cùng commit.
2. Đăng bản phát hành thử trên commit đó, kèm file `.exe`, file `.dmg` và một file `SHA256SUMS` cho chúng: `gh release create aw-1.5.5-1 --prerelease --target <commit> <các file>`. Ghi trong phần ghi chú mỗi file dựng ở đâu.
3. Trong AI Worker, ghim bản đó ở `packaging/viewer-lock.json` (thẻ, tên và SHA-256 của từng file): bộ cài chỉ lấy đúng bản dựng này.

## Giấy phép

GNU Affero General Public License v3.0, giống RustDesk: xem [LICENCE](LICENCE). Giữ nguyên các ghi chú bản quyền gốc. Bản thân AI Worker vẫn theo giấy phép MIT, vì nó chỉ kèm file đã dựng của app này như một chương trình riêng.
