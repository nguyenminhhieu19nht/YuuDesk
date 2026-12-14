# YuuDesk 2.0.0-beta

[English](README.md) | [Tiếng Việt](README.vi.md) | [简体中文](README.zh-CN.md) | [Tài liệu chi tiết](docs.md)

[Tải ZIP cho Windows x64](https://github.com/nguyenminhhieu19nht/YuuDesk/releases/tag/v2.0.0-beta) · [Mở Pocket](https://nguyenminhhieu19nht.github.io/YuuDesk/) · [Hướng dẫn bản 2.0](docs/YUUDESK-2.md)

Giải nén toàn bộ rồi chạy `pecofence.exe`. Vào **Cài đặt → Khung → Studio bố cục** để thử 5 mẫu sắp xếp, ghim khung và chỉnh trên điện thoại bằng QR. Chọn ảnh trong khung rồi nhấn `Space` để chỉnh và lưu bản sao.

![Studio bố cục](docs/images/studio-v2.png)

## Tổng quan

Trang trí màn hình Windows theo cách của bạn. Gom lối tắt vào từng khung, tự động phân loại tệp và dọn gọn màn hình để có thêm khoảng trống cho hình nền.

YuuDesk được phát triển trực tiếp từ kiến trúc và giao diện của **[PecoFence](https://github.com/DayuanJiang/PecoFence)** do **DayuanJiang** tạo ra. YuuDesk tinh chỉnh giao diện, rút ngắn thao tác thường dùng và bổ sung nhiều công cụ sắp xếp mới.

## Tính năng chính

- Gom biểu tượng vào khung (Fence), ghép khung thành thẻ hoặc hiển thị nội dung thư mục.
- Tự phân loại tệp mới theo quy tắc và dọn các biểu tượng hiện có khi cần.
- Mở Hub bằng `Ctrl+Alt+H`, quản lý khung riêng tư qua Vault và chỉnh nhiều khung cùng lúc.
- Chọn giao diện Fluent hoặc Liquid Glass, dùng tiếng Việt, tiếng Anh hoặc tiếng Trung Giản thể.

## YuuDesk bổ sung gì so với PecoFence?

- **Auto-Organizer** quét lại Desktop cá nhân và công cộng khi bạn nhấn. Tên khung, đích lối tắt và ứng dụng bạn đã xếp thủ công giúp chọn khung phù hợp. Bạn có thể chỉ gom ứng dụng hoặc căn chỉnh thêm các khung theo từng màn hình.
- **Hub & Vault** tập trung các tùy chọn thường dùng và cho phép ẩn nội dung khung bằng mật khẩu. Tệp trên ổ đĩa không được mã hóa.
- **Chỉnh sửa hàng loạt và xem trước** giúp đổi giao diện các khung đã chọn cùng lúc và xem nhanh ảnh, văn bản bằng phím `Space`.

## Cài đặt và thiết lập nhanh

1. Trên **Windows 10 hoặc 11 x64**, cài Git, Rust 1.95+ kèm Cargo (MSVC), Visual Studio Build Tools (Desktop development with C++ và Windows SDK) cùng WebView2 Runtime.
2. Mở PowerShell để tải mã nguồn, biên dịch và chạy ứng dụng.

```powershell
git clone https://github.com/nguyenminhhieu19nht/YuuDesk.git
cd YuuDesk
cargo build --release --locked
Copy-Item third_party/webview2/WebView2Loader.x64.dll target/release/WebView2Loader.dll
.\target\release\pecofence.exe --portable
```

3. Từ khay hệ thống, mở **Cài đặt → Chung** để chọn ngôn ngữ và giao diện. Chọn **Khung mới** rồi kéo biểu tượng vào khung.
4. Giữ `--portable` để lưu cấu hình tại `target\release\config\config.json`. Bỏ cờ này để dùng `%APPDATA%\PecoFence\config.json`.

## Tìm hiểu thêm

[Tài liệu chi tiết](docs.md) hướng dẫn sử dụng phím tắt, sao lưu, cấu hình và CLI. · [Apache 2.0](LICENSE)

*Dự án này sẽ còn tiếp tục được nâng cấp và hoàn thiện thêm mỗi khi tôi có thời gian rảnh.*
