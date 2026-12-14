# YuuDesk Pocket

## Tiếng Việt

[Mở Pocket](https://nguyenminhhieu19nht.github.io/YuuDesk/) để sắp xếp các vùng trên desktop Windows bằng điện thoại hoặc máy tính. Trên iPhone/iPad, chọn **Safari → Chia sẻ → Thêm vào Màn hình chính**. Trên Android hoặc máy tính, chọn **Cài đặt ứng dụng** trong Chrome hoặc Edge. Mở ứng dụng một lần khi có mạng và đợi tải xong để dùng ngoại tuyến.

1. Quét mã QR từ YuuDesk trên Windows hoặc chọn **Mở JSON** để nhập tệp bố cục từ Windows.
2. Chọn màn hình, kéo vùng để di chuyển hoặc kéo góc dưới bên phải để đổi kích thước. Pocket giữ nguyên các vùng đã khóa và `revision` của bố cục.
3. **Xuất trước khi tải lại hoặc đóng trang.** Tải xuống hoặc chia sẻ tệp JSON rồi nhập lại trên Windows. Nếu trình duyệt hỗ trợ, bạn cũng có thể sao chép mã `YD1:` và dán vào YuuDesk trên Windows.

**Quyền riêng tư.** Pocket xử lý bố cục trong bộ nhớ của thẻ, không tải dữ liệu lên máy chủ và không cần LAN. Phần `#layout=` của liên kết QR không được gửi trong yêu cầu HTTP và được xóa khỏi thanh địa chỉ khi mở. Trình duyệt chỉ lưu tài nguyên ứng dụng và lựa chọn ngôn ngữ. Tệp, mã QR và mã trả về có thể chứa tên vùng. Chỉ chia sẻ chúng với người bạn tin tưởng.

**GitHub Pages.** Trong **Settings → Pages**, chọn **GitHub Actions**. Dùng `actions/upload-pages-artifact` với `path: pocket` rồi triển khai bằng `actions/deploy-pages`. Giữ `index.html`, `.nojekyll`, `sw.js` và manifest ở gốc trang cùng thư mục `assets/`. Các đường dẫn tương đối hỗ trợ thư mục con bất kỳ. Không cần Jekyll hay bước biên dịch.

**Tài nguyên.** [Ionicons 7.4.0](https://github.com/ionic-team/ionicons/tree/v7.4.0/src/svg) của Ionic được gộp thành [tệp SVG cục bộ](assets/icons.svg) và dùng `currentColor`. Giữ [giấy phép MIT](assets/Ionicons-LICENSE.txt) khi phân phối. Hình nền `horizon.webp` và biểu trưng `icon-*.png` được tạo riêng cho Pocket theo [giấy phép Apache 2.0 của dự án](../LICENSE).

## English

[Open Pocket](https://nguyenminhhieu19nht.github.io/YuuDesk/) to arrange Windows desktop fences on a phone or computer. On iPhone or iPad, choose **Safari → Share → Add to Home Screen**. On Android or desktop, choose **Install app** in Chrome or Edge. Let the app finish loading online once before using it offline.

1. Scan the QR code from YuuDesk on Windows or choose **Open JSON** to import a Windows layout file.
2. Select a display. Drag a fence to move it or drag its lower-right corner to resize it. Pocket preserves locked fences and the layout `revision`.
3. **Export before reloading or closing the page.** Download or share the JSON file and import it on Windows. In supported browsers, you can also copy a `YD1:` return code and paste it into YuuDesk on Windows.

**Privacy.** Pocket processes layouts in tab memory without uploading them or requiring a LAN. The `#layout=` fragment stays out of HTTP requests and Pocket removes it from the address bar on opening. The app stores only static resources and the language preference. Files, QR codes and return codes can contain fence names. Share them only with people you trust.

**GitHub Pages.** Select **GitHub Actions** under **Settings → Pages**. Use `actions/upload-pages-artifact` with `path: pocket`, then publish with `actions/deploy-pages`. Keep `index.html`, `.nojekyll`, `sw.js`, the manifest and `assets/` at the site root. Relative URLs support any project subpath. No Jekyll or build step is needed.

**Assets.** The [local SVG sprite](assets/icons.svg) combines icons from Ionic’s [Ionicons 7.4.0](https://github.com/ionic-team/ionicons/tree/v7.4.0/src/svg) and uses `currentColor`. Keep the [MIT license](assets/Ionicons-LICENSE.txt) when redistributing it. The `horizon.webp` wallpaper and `icon-*.png` app icons were created for Pocket under the [project’s Apache 2.0 license](../LICENSE).
