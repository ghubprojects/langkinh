# Lăng Kính (`langkinh`)

Tiện ích chạy ngầm khay hệ thống (System Tray) trên Windows 10/11 viết **100% bằng Rust (`eframe`/`egui`)**, kết nối **Dify Workflow API** giúp:
1. **Sửa tiếng Anh / Vinglish (hoặc dịch Việt → Anh)** từ đoạn văn bản đang bôi đen ở bất kỳ ứng dụng nào.
2. **Chụp vùng màn hình & phân tích qua Dify Vision** với lớp phủ 1:1 pixel mượt mà.

## Phím tắt mặc định

- **`Ctrl + Alt + E`**: Bắt chữ đang bôi đen (không làm mất clipboard cũ) → mở popup 3 gợi ý (*Tự nhiên*, *Ngắn gọn*, *Lịch sự*) + giải thích tiếng Việt. Nếu không bắt được chữ sẽ tự mở ô nhập tay (`Ctrl + Enter` để gửi).
- **`Ctrl + Alt + S`**: Chụp màn hình chứa con trỏ → kéo chọn & chỉnh khung → `Enter` gửi lên Dify Vision (`Esc` hoặc chuột phải để hủy).
- **`1` / `2` / `3`**: Copy nhanh thẻ gợi ý tương ứng (tự ẩn popup nếu chưa bật **Ghim**).

## Build & Chạy

> **Lưu ý trên Windows không cài Visual Studio C++ Build Tools:** dự án build mượt bằng toolchain `stable-x86_64-pc-windows-gnu` kết hợp `WinLibs` (cần có `dlltool.exe` và `as.exe` trong `PATH`).

```powershell
# Chạy thử chế độ dev (Mock Mode bật sẵn nếu chưa có API Key)
cargo run

# Chạy unit tests
cargo test

# Build bản Release gọn nhẹ (không hiện cửa sổ console)
cargo build --release
```

File thực thi sau khi build nằm tại `target/release/langkinh.exe` (file portable độc lập, không cần DLL ngoài).
File cấu hình và log được lưu tại `%APPDATA%\langkinh\config.toml` và `%APPDATA%\langkinh\langkinh.log`.

## Dựng Backend Dify

Xem hướng dẫn chi tiết từng bước tại [docs/dify-workflow.md](docs/dify-workflow.md), hoặc import trực tiếp [docs/[DEV]_LangKinh_complete.ifpkg](docs/%5BDEV%5D_LangKinh_complete.ifpkg) / [docs/LangKinh_dify_dsl.yaml](docs/LangKinh_dify_dsl.yaml) vào Dify Studio.
