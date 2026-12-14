# YuuDesk 2.0.0-beta

[Windows x64](https://github.com/nguyenminhhieu19nht/YuuDesk/releases/tag/v2.0.0-beta) · [YuuDesk Pocket](https://nguyenminhhieu19nht.github.io/YuuDesk/) · [English](#english)

## Tiếng Việt

### Bắt đầu với desktop

Giải nén toàn bộ ZIP trên Windows 10/11 x64 có Microsoft Edge WebView2 Runtime. Chạy `pecofence.exe`. Dùng `pecofence.exe --portable` để giữ hồ sơ bên cạnh chương trình. Nếu nâng cấp, hãy lưu bố cục có tên, xuất cấu hình và thoát bản cũ trước khi mở bản mới. Để thử riêng, dùng thư mục mới và `--portable`.

Kéo một hình chữ nhật trên vùng trống rồi chọn **Khung mới**. Tạo vài khung có tên gợi ý như **Hình ảnh**, **Tài liệu**, **Games**. Kéo biểu tượng vào khung thường để gom chúng. Khung thư mục hiển thị một thư mục thật nên kéo tệp vào đó có thể di chuyển tệp trên ổ đĩa.

### Chọn cách sắp xếp

* **Studio bố cục** trong Cài đặt → Khung giúp thử trước khi thay đổi vị trí. Chọn màn hình, khoảng cách và mẫu rồi nhấn **Tạo bản xem trước**. Chọn **Cân bằng** cho khung lớn nhỏ khác nhau, **Thu gọn** để dành chỗ cho hình nền, **Dồn bên trái/phải** để chừa vùng làm việc, hoặc **Lưới đều** khi các khung có kích thước tương tự.
* Kéo một khung, dùng phím mũi tên hoặc giữ Shift để đi 10 đơn vị mỗi lần. X/Y là vị trí so với vùng làm việc, W/H là chiều rộng và chiều cao. Đơn vị DIP tính đến mức thu phóng của màn hình. Chọn **Ghim tại vị trí gốc** để giữ khung tại chỗ khi thử mẫu. Ghim tạm chỉ áp dụng trong phiên chỉnh này.
* Màu đỏ báo vị trí chồng nhau. Dời khung hoặc giảm kích thước trước khi áp dụng. Nếu không đủ chỗ, trình sắp xếp giữ bố cục cũ của màn hình đó. Khung khóa, Vault và khung tự chỉnh chiều cao được giữ tại chỗ. Các thẻ dùng chung cửa sổ và vùng biểu tượng rời không có vị trí riêng trong Studio.
* **Xem bản gốc** giúp đối chiếu. **Áp dụng bố cục** lưu `before-layout-studio` trước khi di chuyển. Trong khung, `Ctrl+Z` hoàn tác lần áp dụng vừa xong. Muốn quay lại sau khi khởi động lại, dùng ảnh chụp bố cục.
* **Tự sắp xếp** có thể phân loại cả biểu tượng, đổi thứ tự, chỉnh chiều cao, căn lưới, gom tiện ích và thu gọn khung phụ. Chọn chỉ phân loại để giữ nguyên vị trí. Ứng dụng dùng tên khung, đuôi tệp và thông tin lối tắt trên máy. Nếu không có khung phù hợp, một số mục sẽ ở lại. Khôi phục bằng `before-auto-organize`. Khi không còn chỗ do các bản lưu thủ công, hãy xóa một bản không cần dùng rồi thử lại.

### Gom ứng dụng còn rải rác

Trong **Cài đặt → Khung**, nhấn **Chỉ phân loại ứng dụng vào khung**. Bạn cũng có thể mở Hub bằng `Ctrl+Alt+H` rồi chọn **Chỉ phân loại ứng dụng**. Mỗi lần nhấn, YuuDesk đọc lại Desktop cá nhân theo vị trí Windows đang dùng (kể cả OneDrive) và Desktop công cộng. Phạm vi gồm biểu tượng rời trên các màn hình và các mục trong nhóm mặc định của Windows được YuuDesk tạo lúc đầu. Các thư mục Desktop cũ đã ngắt liên kết và thư mục con nằm ngoài phạm vi quét.

Ví dụ, đặt tên khung **Trình duyệt** hoặc kéo Chrome và Brave vào một khung tên **Hằng ngày**. Khi bạn nhấn phân loại, YuuDesk có thể đưa Firefox vào cùng khung. Tên khung được ưu tiên. Với tên tự đặt, cần ít nhất hai ứng dụng cùng loại, chiếm ít nhất hai phần ba số ứng dụng nhận diện được mà bạn đã tự xếp vào khung. Khi có nhiều khung ngang điểm, ứng dụng rời ở nguyên chỗ. Khung **Ứng dụng** có thể nhận các ứng dụng chưa rõ nhóm.

YuuDesk giữ các mục bạn đã xếp thủ công trong khung thường và ưu tiên quy tắc cụ thể. Kéo biểu tượng ra Desktop để phân loại lại ở lần nhấn sau. Thao tác chỉ thay đổi nơi hiển thị trong bố cục. Dùng **Sắp xếp tất cả** để áp dụng thêm các bước đã đánh dấu, gồm chỉnh chiều cao theo số hàng, nhãn và khoảng cách của từng khung.

![Studio bố cục](images/studio-v2.png)

### Chỉnh bằng điện thoại

1. Mở **YuuDesk Pocket** trong Studio. Chọn **Hiện mã QR** rồi quét hoặc xuất JSON và mở tệp trong [Pocket](https://nguyenminhhieu19nht.github.io/YuuDesk/). Trên iPhone, dùng Safari → Chia sẻ → Thêm vào Màn hình chính. Trên Android, chọn cài đặt trong Chrome hoặc Edge. Mở trực tuyến lần đầu để lưu ứng dụng dùng ngoại tuyến.
2. Chọn màn hình, kéo khung, đổi kích thước ở góc dưới bên phải hoặc dùng mẫu. Xuất trước khi đóng trang. Chuyển tệp JSON về máy tính hoặc sao chép mã `YD1:` qua kênh riêng của bạn.
3. Trong Studio, chọn **Nhập để xem trước** hoặc dán mã và chọn **Đọc mã**. Xem lại rồi áp dụng. Nếu desktop thay đổi, hãy tải lại desktop và gửi bố cục mới. Khi mã QR quá lớn, dùng JSON. Giới hạn dữ liệu sau giải nén là 1 MiB.

Pocket là ứng dụng web cài được. Việc chuyển bố cục do bạn thực hiện mỗi lần. Không cần mở cổng mạng hay tài khoản. Mã chứa tên khung, số mục, vị trí và kích thước. Vault được thay tên và ẩn số mục. Phần dữ liệu sau dấu `#` không được gửi trong yêu cầu HTTP. Mã và JSON không được mã hóa, hãy giữ riêng tư.

<img src="images/pocket-v2.png" width="340" alt="YuuDesk Pocket với dữ liệu mẫu">

### Hub và ảnh

`Ctrl+Alt+H` mở Hub. Dùng `Ctrl+K` để tìm khung hoặc tính năng và `Alt+1/2/3` để chuyển mục. Vault ẩn nội dung trong ứng dụng, không mã hóa tệp. Ảnh chụp bố cục không sao lưu tệp.

Chọn ảnh trong khung rồi nhấn `Space` khi bật trình xem tích hợp và không chạy QuickLook hoặc Seer. Cắt, xoay, lật, điều chỉnh ánh sáng và màu rồi xuất bản sao PNG, JPEG hoặc WebP. Chọn PNG để giữ nền trong suốt. JPEG thay nền trong suốt bằng trắng. Bản xuất là ảnh tĩnh. Giới hạn đầu vào 64 MiB và đầu ra 24 triệu điểm ảnh giúp giảm tải bộ nhớ. Với máy ít RAM, nên giảm kích thước xuất trước.

## English

### Start with your desktop

Extract the entire ZIP on Windows 10/11 x64 with the Microsoft Edge WebView2 Runtime. Run `pecofence.exe`. Use `pecofence.exe --portable` for a profile beside the program. Before upgrading, save a named layout snapshot, export your configuration and exit the old version. To try a separate profile, use a new folder and `--portable`.

Drag a rectangle over empty desktop space and select **New fence**. Give a few fences descriptive titles such as **Pictures**, **Documents** or **Games**. Drag icons into regular fences to group them. Folder portals show real directories, so dropping files into a portal may move them on disk.

### Choose how to organize

* **Settings → Fences → Layout Studio** previews position changes. Pick a display, gap and preset, then select **Generate preview**. Choose **Balanced** for mixed sizes, **Compact** to leave more wallpaper visible, **Pack left/right** for a clear work area or **Even grid** for similarly sized fences.
* Drag a fence, use arrow keys or hold Shift for steps of 10. X/Y are relative to the work area, W/H are width and height. DIP units account for display scaling. **Pin to original position** holds a fence in place for this editing session.
* Red marks overlapping fences. Move or shrink them before applying. If the planner cannot fit everything, it keeps that display's original arrangement. Locked, Vault and auto-height fences stay fixed. Hosted tabs and loose desktop icons have no separate position in Studio.
* **View original** compares the two layouts. **Apply layout** saves `before-layout-studio` before moving anything. Press `Ctrl+Z` in a fence to undo the last Studio placement. Use snapshots after restarting.
* **Auto-Organizer** can also classify icons, sort contents, fit heights, align fences, group widgets and roll up secondary panels. Choose classification alone to leave positions intact. It uses local fence titles, extensions and shortcut metadata. Unmatched items can stay put. Restore `before-auto-organize` to reverse it. If manual snapshots fill the list, remove an unneeded one before trying again.

### Gather loose apps

In **Settings → Fences**, choose the apps-only button, or open the Hub with `Ctrl+Alt+H` and choose apps only. Each click rescans the current Windows Desktop, including OneDrive redirection, and the Public Desktop. It considers loose icons across monitors and items in YuuDesk's initial broad groups. Disconnected former Desktop folders and subfolders are outside the scan.

For example, name a fence **Browsers**, or place Chrome and Brave in a fence called **Daily**. The next click can group Firefox with them. Fence titles take priority. For custom names, a category needs at least two examples and at least two thirds of the recognized apps you placed there by hand. Tied matches stay loose. An **Apps** fence can catch unknown programs.

Manual placements in regular fences stay put and specific rules take priority. Drag an icon back onto the desktop to reconsider it on the next click. Grouping changes only where icons appear in the layout. Choose the full organizer to run the selected steps, including fitting each fence to its rows, labels and spacing.

### Edit on your phone

1. Open **YuuDesk Pocket** in Studio. Select **Show QR code** and scan it, or export JSON and open it in [Pocket](https://nguyenminhhieu19nht.github.io/YuuDesk/). On iPhone, use Safari → Share → Add to Home Screen. On Android, install from Chrome or Edge. Load it online once for offline use.
2. Pick a display, drag fences, resize from the lower-right corner or use a preset. Export before closing the page. Send the JSON file back to your PC or copy a `YD1:` code through your own private channel.
3. In Studio choose **Import for review**, or paste the code and choose **Read code**. Review and apply. If the desktop changed, reload and send a fresh layout. Use JSON if the QR is too large. The uncompressed data limit is 1 MiB.

Pocket is an installable web app with manual transfers. No account or open network port is required. Codes contain fence names, counts, positions and dimensions. Vault names and counts are masked. The data after `#` stays out of the HTTP request. Keep codes and JSON private as they are unencrypted.

### Hub and images

`Ctrl+Alt+H` opens the Hub. Use `Ctrl+K` to find fences or features and `Alt+1/2/3` to switch sections. Vault hides contents in the app without encrypting files. Layout snapshots do not back up files.

Select a picture in a fence and press `Space` with built-in preview enabled and QuickLook or Seer inactive. Crop, rotate, flip, adjust lighting and color, then export a still PNG, JPEG or WebP copy. Use PNG for transparency. JPEG fills transparent regions with white. Input is limited to 64 MiB and output to 24 megapixels to reduce memory pressure. On low-memory PCs, reduce the output size first.
