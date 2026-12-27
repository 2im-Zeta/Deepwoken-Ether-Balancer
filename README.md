# Deepwoken Ether Balancer — By Zeta

Ứng dụng desktop **Windows native thuần Rust** (`eframe` / `egui` + `glow` + `rfd`) giúp cân bằng **Ether, Modifiers, Sparks, 12 Deep Gems, Bloodless vs Blue và Tempo/Vent** động theo từng build Deepwoken.

- **Không mở trình duyệt**, không HTML/CSS/JS, không web server nội bộ.
- Nhúng sẵn **244 mantras** (Ether gốc đồng bộ từ Deepwoken Wiki), **155 bản ghi sát thương L5** (từ `deepwoken.co`) và **441 món Equipment** trong 1 file `.exe` duy nhất.
- **Kết nối mạng chỉ khi bạn chủ động dùng:**
  - `Auto-Update` → GitHub Releases (`api.github.com` / `github.com`).
  - `Link Builder` → `https://deepwoken.co/api/proxy/builds/<ID>`.
- Presets lưu cục bộ tại `%AppData%\DeepwokenEtherBalancer\presets\presets.json` (tự sao lưu `.corrupt.<ts>.bak` nếu file hỏng) — **không mất dữ liệu khi cập nhật phiên bản mới**.

## Tính năng
- Tính **Max Ether / Max Tempo động** theo `INT`, `CHA`, `WLP`, `Erudition`, `Equip Ether`, `Sanity pips`, `Devastating Power` (hoặc tự nhập thủ công).
- `Link Builder` & `Import .json` trực tiếp từ Deepwoken Builder qua hộp thoại Windows gốc.
- Công tắc `Neuroplasticity` (`-20%` Ether mod), `Bluestone Boots` (`Blue: 25% → 45%`), `Đang bơi` (`Warped Blue: -50%`), `Neural Overload` (cap `4`/loại + cảnh báo & nút `Cắt về 3` khi tắt), `Keen Recovery`, `Bỏ qua Wisp`.
- Phân tích **Bloodless Gem vs Blue Gem** (cap `15 HP` / `Grilled Parasol Brain` `20 HP` / `No-Life King's Crown` `30–35 HP` / `Gank 2+`).
- Modifier Cap `18` tổng (`3` trùng loại hoặc `4` với `Neural Overload`), Sparks và 12 Deep Gems.
- Mô phỏng `Vent (-40 Tempo)` kèm cảnh báo hồi `0.5%/s` ở `0 Tempo`, và mô phỏng `Feint -> Cast`.
- `Auto-Tune` (không hạ cấp `Warped Blue`, ưu tiên bảo vệ `Bloodless` hồi máu cao, báo rõ đạt/chưa đạt mục tiêu), gợi ý tối ưu 1-click, phân bổ Gem, danh sách nguyên liệu + `Copy`.
- **Custom Theme** hỗ trợ ảnh tĩnh, `GIF` động và video (nếu máy có `ffmpeg.exe`).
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
