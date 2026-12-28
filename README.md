# Fisch Macro

App Windows tự câu cá trong game **Fisch** (Roblox): cầm cần, quăng, shake, kéo cá, rồi lặp lại.
*(English below.)*

![Giao diện](docs/screenshot.png)

- **Tự học cần mới.** Gặp thanh câu lạ, app xem khoảng 2 giây để học rồi nhớ luôn. Tên cần được đọc trên thanh đồ.
- **Chỉ nhìn màn hình và giả lập chuột, phím.** Không can thiệp vào Roblox.
- **Một file exe nhỏ**, tiếng Việt và tiếng Anh.

> **Lưu ý:** macro có thể trái quy định của game hoặc của Roblox, và tài khoản có thể bị phạt. Bạn tự chịu trách nhiệm khi dùng.

## Cài đặt

1. Tải `Fisch.exe` ở mục **Releases**, để vào thư mục ghi được, ví dụ Documents. Bản `Fisch-Macro.zip` có thêm vài cần đã học sẵn.
2. Mở `Fisch.exe` (Windows 10/11 64-bit, không cần cài gì thêm). App chưa có chữ ký số nên Windows SmartScreen có thể cảnh báo.
3. Trong Roblox, vào Settings và bật **UI Navigation Toggle**.
4. Để cần ở ô số 1, hoặc chọn ô khác trong app.
5. Đứng gần nước rồi bấm **F6**. Bấm lại F6 để dừng, **F8** để thoát. Hai phím này đổi được trong app.

Cửa sổ Roblox phải nằm phía trước. Chuyển sang cửa sổ khác thì macro tạm dừng.

## Hạn chế

- Cần có thanh câu rất nhỏ hoặc hoạ tiết động che thanh câu có thể kéo kém hơn.
- Đọc tên cần dùng bộ OCR của Windows. Không đọc được thì app vẫn câu, nhưng gộp các cần có thanh câu giống nhau.

## Tự build

Cần Rust (msvc) và Visual Studio Build Tools. Chạy `build.cmd`, kết quả ở `dist\Fisch-Macro.zip`. Chạy test bằng `cargo test`.

---

## English

A Windows app that fishes for you in **Fisch** (Roblox). It equips the rod, casts, shakes, reels and repeats. It learns new rod bars by watching them, and it only reads the screen and simulates mouse and keyboard input.

> **Note:** macros may break the game's or Roblox's rules and could get your account penalised. Use at your own risk.

1. Download `Fisch.exe` from **Releases** into a writable folder. `Fisch-Macro.zip` also includes a few learned rods.
2. Run `Fisch.exe` (64-bit Windows 10/11, nothing else to install). It is not code-signed, so SmartScreen may warn you.
3. Turn on **UI Navigation Toggle** in Roblox settings.
4. Put your rod in slot 1, or pick another slot in the app.
5. Stand near water and press **F6** to start or stop, **F8** to quit.

Roblox must be the foreground window. To build it yourself, run `build.cmd` (needs Rust msvc and Visual Studio Build Tools).
