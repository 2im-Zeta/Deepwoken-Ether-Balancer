# Deepwoken Ether Balancer — By Zeta

Ứng dụng desktop **Windows native thuần Rust** (`eframe` / `egui` + `glow` + `rfd`) giúp cân bằng **Ether, Modifiers, Sparks, 12 Deep Gems và Tempo/Vent** động theo từng build Deepwoken.

- **Không mở trình duyệt**, không HTML/CSS/JS, không web server nội bộ.
- Chạy offline hoàn toàn với **244 mantras** nhúng sẵn trong 1 file `.exe` duy nhất (chỉ kết nối GitHub Releases khi kiểm tra cập nhật).
- Presets lưu cục bộ tại `%AppData%\DeepwokenEtherBalancer\presets.json` — **không mất dữ liệu khi cập nhật phiên bản mới**.

## Tính năng
- Tính **Max Ether / Max Tempo động** theo `INT`, `WLP`, `Erudition`, `Equip Ether` (hoặc tự nhập thủ công).
- `Import .json` trực tiếp từ Deepwoken Builder qua hộp thoại Windows gốc.
- Công tắc `Neuroplasticity` (`-20%` Ether mod), `Bluestone Boots` (`Blue: 25% → 45%`), `Đang bơi` (`Warped Blue: -50%`), `Neural Overload` (cap `4`/loại).
- Modifier Cap `18` tổng (`3` trùng loại hoặc `4` với `Neural Overload`), Sparks và 12 Deep Gems.
- Mô phỏng `Vent (-40 Tempo)` kèm cảnh báo hồi `0.5%/s` ở `0 Tempo`.
- `Auto-Tune`, gợi ý tối ưu 1-click, phân bổ Gem, danh sách nguyên liệu + `Copy`.
- **Auto-Update qua GitHub Releases**: kiểm tra ngầm khi mở app, đối chiếu mã **SHA256**, tự đổi tên file an toàn và khởi động lại.

## Tải & sử dụng
Tải `DeepwokenEtherBalancer.exe` tại mục [Releases](https://github.com/maihoanganh024-ship-it/Deepwoken-Ether-Balancer/releases).

## Build từ mã nguồn (Windows)
Cài Rust (`stable-x86_64-pc-windows-gnu`) + WinLibs MinGW-w64 (MSVCRT), sau đó chạy:
```powershell
cargo test
cargo build --release
```

## Phát hành phiên bản mới (Auto-Update)
1. Tăng `version` trong `Cargo.toml` (ví dụ `2.1.0`).
2. Chạy script đóng gói & tạo GitHub Release:
```powershell
.\scripts\release.ps1 -Version "2.1.0" -Notes "Mô tả thay đổi..."
```
Script sẽ tự build `--release`, tạo `DeepwokenEtherBalancer.exe.sha256` và gọi `gh release create`. Các bản app cũ của bạn sẽ tự phát hiện bản mới và cập nhật.
