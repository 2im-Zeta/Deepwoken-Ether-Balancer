# Deepwoken Ether Balancer — By Zeta

Ứng dụng desktop **Windows native thuần Rust** (`eframe` / `egui` + `glow` + `rfd` + `image` + `ab_glyph`) theo phong cách **Parchment & Dark Emerald/Slate** của `deepwoken.co`, giúp cân bằng **Ether, Modifiers, Sparks, Deep Gems, Bloodless vs Blue, Tempo/Vent** và đối chiếu chỉ số **HP / Posture / DR / EHP** cho mọi build Deepwoken.

- **100% native Windows**: không mở trình duyệt, không HTML/CSS/JS, không web server nội bộ.
- **Đóng gói 1 file `.exe` duy nhất**, nhúng sẵn dữ liệu offline:
  - **244 mantras** (Ether gốc đồng bộ từ Deepwoken Wiki `Template:MantraInfobox`).
  - **155 bản ghi sát thương L5** (từ `deepwoken.co`, có cờ `noOnHit` cho `Gaze` / `Glare` / `Iceberg`).
  - **441 món Equipment** (innate stats, pips, Quality Stars, Drowned, set & innate talents).
  - **109 Outfits** (kháng vật lý/nguyên tố & Ether Regen).
  - **38 Talent phòng thủ** (đã lọc bỏ trùng lặp `VOI` / Vow of Iron).
- **Kết nối mạng chỉ khi bạn chủ động dùng:**
  - `Auto-Update` → GitHub Releases (`api.github.com` / `github.com`).
  - `Link Builder` → `https://deepwoken.co/api/proxy/builds/<ID>`.
- **Lưu trữ cục bộ an toàn** (không mất dữ liệu khi cập nhật phiên bản mới):
  - Presets: `%AppData%\DeepwokenEtherBalancer\presets\presets.json` *(tự tạo bản sao lưu `.corrupt.<ts>.bak` nếu file bị hỏng)*.
  - Theme & hình nền: `%AppData%\DeepwokenEtherBalancer\theme.json` *(tự giữ nguyên cấu hình ảnh/GIF/video khi migrate)*.

---

## Giao diện & Bố cục (`v3.4.1`)

- **Theme mặc định `Deepwoken Parchment`**: nền canvas tối `#0E1311`, thẻ giấy da `#E2DEC9` / `#DCD8C8` viền kép cổ điển (`#1A1E1C` + `#8C897A`), thanh điều khiển tối `#171C1A`, mực `#1F1D1A` dịu mắt (vẫn chọn lại được 7 preset tối cũ trong nút `Theme`).
- **Top Header 2 dòng & Tab Bar liền khối**:
  - Dòng 1: Tên build cỡ lớn (sửa trực tiếp), badge `Builder`, pill phiên bản/update và dải nút phẳng: `Link Builder`, `Import .json`, `Auto-Tune`, `Presets`, `Theme`, `Wiki`, `Reset`, `Thêm...`.
  - Dòng 2: `Max Ether | Max Tempo | Ngân sách Combo | Ether dự phòng`.
  - 4 tab toàn chiều rộng nối liền nội dung: **`Setup`** | **`Mantras`** | **`Simulator`** | **`Summary`**.
- **Quick Wiki Inspector Sidebar (bên phải, bật/tắt bằng nút `Wiki`)**:
  - Tra nhanh Mantra hoặc Equipment, chip `RECENT`, xem chi tiết Ether/Mod/Spark/Bloodless hoặc bảng `STAT | INNATE | PIPS | TOTAL` và thao tác nhanh `Chọn` / `Combo` / `Sửa Mod` mà không cần chuyển tab.

---

## Tính năng chính

### 1. `Setup` — Build & Chỉ số
- Tính **Max Ether / Max Tempo động** theo `INT`, `CHA`, `WLP`, `Erudition`, `Equip Ether`, `Sanity → E`, `Outfit Regen`, `Devastating Power` *(hoặc bật `Tự nhập`)*.
- Công tắc điều kiện dạng lưới: `Neuroplasticity` (`-20%` Ether mod), `Bluestone Boots` (`Blue: 25% → 45%`), `Đang bơi` (`Warped Blue: -50%`), `Neural Overload` (cap `4`/loại + cảnh báo & nút `Cắt về 3` khi tắt), `Devastating Power`, `Magical Resolve`, `Deficient` (`-20%` regen), `Keen Recovery`, `Bỏ qua Wisp`.
- Trình duyệt **Equipment (Wiki)** dạng master-detail 2 khung (ô slot kèm chấm rarity pip + bảng `INNATE | PIPS | TOTAL`).

### 2. `Mantras` — Danh sách & Modifiers
- Lọc nhanh theo tên/mod/gem (`Ctrl+F`), loại (`Combat`, `Mobility`, `Support`, `Wisp`), trạng thái (`Tất cả`, `Trong Build`, `Combo`) và dải tag hệ có thể thu gọn.
- Modifier Cap `18` tổng (`3`/loại, hoặc `4`/loại với `Neural Overload`), Sparks và 12 Deep Gems.
- Bấm tên Mantra để mở ngay thông số chi tiết trong **Wiki Sidebar**.

### 3. `Simulator` — Mô phỏng & Tối ưu
- **Ngân sách Combo**: đánh giá chiêu nặng / trung bình / nhẹ kèm vạch mốc dự phòng.
- **Tempo & Vent**: mô phỏng `Vent (-40 Tempo)`, Tempo Gain từ `Erudition`, cảnh báo hồi `0.5%/s` ở `0 Tempo`.
- **Feint → Cast**: tính chi phí feint `A → A`, `A → B` hoặc cả vòng combo (hỗ trợ `Keen Recovery` hoàn `100%` / `200%` khi `INT ≥ 55`).
- **Bloodless vs Blue**: cap `15 HP` / `Grilled Parasol Brain` (`20 HP`) / `No-Life King's Crown` (`30–35 HP`) / `Gank 2+`, hiển thị `HP / -E / HP/E`.
- **`Auto-Tune` & Gợi ý tối ưu**: không hạ cấp `Warped Blue`, ưu tiên bảo vệ `Bloodless` hồi máu cao (`≥ 12 HP` & `≥ 0.75 HP/E`), báo trung thực đạt / chưa đạt mục tiêu.

### 4. `Summary` — Tổng kết Build kiểu Deepwoken Builder
- Khung **`Notes`** (tự lưu cùng Preset) kèm nút `Copy text`, **`So sánh A vs B`**, **`Xuất ảnh PNG`** (thẻ `1200×760` sẵn gửi Discord), `Lưu Preset`.
- **`DEFENSIVE`**: phân rã chi tiết **Health** (`Base`, `Power`, `Fortitude`, `Vitality`, từng `Talent`, `Equipment`) và **Posture**.
- **`DAMAGE REDUCTION`**: **vs Physical** (`Outfit`, `Equipment`, `Exoskeleton` scale theo `FTD < 40`, **`Padded Armor`** `Blunt ×0.97`, **`Steel Scales`** `Slash ×0.97`, trung bình EHP 2 loại) và **vs Attunement** (stack nhân từng món theo từng nguyên tố + trung bình EHP 7 hệ).
- **`ETHER & TEMPO`**, **`ĐÁNH GIÁ BUILD`** (Sống sót / Kinh tế Ether / cảnh báo), phân bổ Deep Gems và danh sách nguyên liệu (`Copy`).

### Khác
- **Custom Theme**: 8 preset màu + chỉnh màu tự do + hình nền **Ảnh tĩnh / GIF động / Video** (video `.mp4/.webm/.mov/.mkv` cần `ffmpeg.exe`).
- **Auto-Update qua GitHub Releases**: kiểm tra ngầm khi mở app, xác minh mã **SHA256**, tự thay file an toàn và khởi động lại.
- **Phím tắt**: `Ctrl+F` nhảy sang ô tìm Mantra, `Esc` đóng modal.

---

## Tải & Sử dụng
Tải bản mới nhất **`DeepwokenEtherBalancer.exe`** tại [GitHub Releases](https://github.com/2im-Zeta/Deepwoken-Ether-Balancer/releases/latest) (khuyên dùng kiểm tra mã SHA256 kèm file `DeepwokenEtherBalancer.exe.sha256`).

## Build từ mã nguồn (Windows)
Cài Rust (`stable-x86_64-pc-windows-gnu`) và WinLibs MinGW-w64 (MSVCRT), sau đó chạy:
```powershell
cargo test --offline
cargo build --release --offline
```
Kiểm tra nhanh binary CLI:
```powershell
.\target\release\DeepwokenEtherBalancer.exe --test
```

## Cấu trúc dự án
```text
src/
  main.rs            # Khởi chạy eframe, state chính, modals, toast & layout panels
  model.rs           # Công thức Ether/Tempo/Feint/Bloodless/Auto-Tune/HP/Posture/DR/EHP
  equipment.rs       # Tính stat Equipment (innate, pips, stars, Drowned, sets)
  builder_fetch.rs   # Tải build JSON từ deepwoken.co/api/proxy/builds/<ID>
  card_export.rs     # Xuất thẻ ảnh PNG 1200x760 (image + ab_glyph)
  theme.rs           # Palette Parchment/Dark, double_border_frame, migration & persistence
  bg_media.rs        # Phát nền Ảnh / GIF / Video (qua ffmpeg)
  updater.rs         # Auto-update GitHub Releases + xác minh SHA256
  ui/
    mod.rs           # Top Header, connected Tab Bar, Quick Wiki Sidebar, Equipment Wiki
    setup.rs         # Tab Setup
    mantras.rs       # Tab Mantras
    simulator.rs     # Tab Simulator
    summary.rs       # Tab Summary
    compare.rs       # Modal So sánh 2 Build (A vs B)
data/                # mantras.json, mantra_dmg.json, equipment.json, outfits.json, talent_stats.json
scripts/release.ps1  # Script build release & tạo GitHub Release
```

## Phát hành phiên bản mới (Auto-Update)
1. Tăng `version` trong `Cargo.toml` (ví dụ `3.5.0`).
2. Chạy script đóng gói & tạo GitHub Release:
```powershell
.\scripts\release.ps1 -Version "3.5.0" -Notes "Mô tả thay đổi..."
```
Script sẽ tự build `--release`, tạo `DeepwokenEtherBalancer.exe.sha256` và gọi `gh release create`. Các bản app cũ sẽ tự phát hiện bản mới và cập nhật.
