# Zeta Deepwoken Tool (Deepwoken Ether Balancer) — By Zeta

Ứng dụng desktop **Windows native thuần Rust** (`eframe` / `egui` + `glow` + `rfd` + `image` + `ab_glyph` + `arboard` + `strsim`) theo phong cách **Parchment & Dark Emerald/Slate** của `deepwoken.co`, giúp cân bằng **Ether, Modifiers, Sparks, Deep Gems, Bloodless vs Blue, Tempo/Vent**, đối chiếu **HP / Posture / DR / EHP** và kiểm tra **Shrine of Order Talent Checklist** cho mọi build Deepwoken.

- **100% native Windows**: không mở trình duyệt, không HTML/CSS/JS, không web server nội bộ.
- **Đóng gói 1 file `.exe` duy nhất**, nhúng sẵn dữ liệu offline:
  - **247 mantras** (Ether gốc đồng bộ từ Deepwoken Wiki `Template:MantraInfobox`, gồm `Bone Wisp`, `Ice Chains`, `Shadow Meteors`).
  - **155 bản ghi sát thương L5** (từ `deepwoken.co`, có cờ `noOnHit` cho `Gaze` / `Glare` / `Iceberg`).
  - **441 món Equipment** (innate stats, pips, Quality Stars, Drowned, set & innate talents).
  - **109 Outfits** (kháng vật lý/nguyên tố & **46 outfit có Ether Regen > 0**).
  - **974 Talents** (`data/talents.json`, đồng bộ từ Deepwoken Builder API với **952 mô tả chính thức**, **253 mục có `prereqs`**, **31 mục có `mutual_exclusives`**, đã lọc trùng lặp `VOI` / Vow of Iron, phục vụ đối chiếu Shrine of Order, planner `Next` & fuzzy matching; có thể ghi đè cạnh `.exe`).
  - **38 Talent phòng thủ** (đã lọc bỏ trùng lặp `VOI` / Vow of Iron).
  - **76 hiệu ứng Modifier & Spark** (`data/spark_effects.json`, đồng bộ từ Fandom Wiki `Mantra_Modifiers`, kèm bảng tương thích 7 Spark, 11 Regular Modifiers và URL GIF `Original` / `Modified` tải on-demand — không nhúng GIF vào `.exe`).
- **Kết nối mạng chỉ khi bạn chủ động dùng:**
  - `Auto-Update` → GitHub Releases (`api.github.com` / `github.com`).
  - `Link Builder` → `https://deepwoken.co/api/proxy/builds/<ID>`.
  - *(Quét ảnh OCR & quét màn hình chạy **100% offline** bằng **WinRT `Windows.Media.Ocr` native** qua crate `windows 0.58` — không cần PowerShell, không cần API Key, không gửi ảnh ra ngoài.)*
- **Lưu trữ cục bộ an toàn** (không mất dữ liệu khi cập nhật phiên bản mới):
  - Presets: `%AppData%\DeepwokenEtherBalancer\presets\presets.json` *(tự tạo bản sao lưu `.corrupt.<ts>.bak` nếu file bị hỏng)*.
  - Theme & hình nền: `%AppData%\DeepwokenEtherBalancer\theme.json` *(tự giữ nguyên cấu hình ảnh/GIF/video khi migrate)*.
  - Shrine OCR, tiến độ đánh dấu tay, `Progress` & cache GIF Wiki: `%AppData%\ZetaDeepwokenTool\shrine_config.json`, `shrine_progress.json`, `progress_state.json` & `cache\gifs\`.

---

## Giao diện & Bố cục (`v3.10.1`)

- **Theme mặc định `Deepwoken Parchment`**: nền canvas tối `#0E1311` có họa tiết lưới mờ tối giản, thẻ giấy da sáng kem trơn mịn **`#ECEAE1`** / header & input **`#F3F1EA`**, đường kẻ ngang **`#CCC9BC`**, viền kép cổ điển (`#1A1E1C` + `#8C897A`), thanh điều khiển tối `#171C1A`, mực **`#1F1D1A`** sắc nét (cửa sổ mặc định `1920 × 1080`, kéo nhỏ tối thiểu `1100 × 680`).
- **Top Header 2 dòng & Tab Bar liền khối**:
  - Dòng 1: Tên build cỡ lớn (sửa trực tiếp), badge `Builder`, pill phiên bản/update và dải nút phẳng: `Link Builder`, `Import .json`, `Auto-Tune`, `Presets`, `Theme`, `Wiki`, `Progress`, `Reset`, `Thêm...`.
  - Dòng 2: `Max Ether | Max Tempo | Ngân sách Combo | Ether dự phòng`.
  - 5 tab toàn chiều rộng nối liền nội dung: **`Setup`** | **`Talents`** | **`Mantras`** | **`Simulator`** | **`Summary`**.
- **Quick Wiki & `Progress` Right-Side Drawers (bên phải, bật/tắt loại trừ lẫn nhau)**:
  - **`Wiki`**: hover xem trước tức thì (`125ms` debounce), click ghim `RECENT`, nút **`Ghim` / `Bỏ ghim`**, và mục **`XEM TRƯỚC SPARK / MOD`** (hiệu ứng riêng từng Mantra + 2 ô GIF **`Gốc` | `Sau khi gắn`** tự động tải on-demand & cache ổ cứng tại `%AppData%\ZetaDeepwokenTool\cache\gifs\`).
  - **`Progress`** (giống `deepwoken.co`): 5 tab **`Plan | Next | Talents | Live | Me`** — lộ trình `P1..=P20`, **`Next`** (tối ưu thứ tự tăng stat theo chuỗi `prereqs` + tự gom talent mở miễn phí + 1-click **`Áp dụng bước này`**), `Shrine of Order` 1-click (`-25` cap cho stat thường/vũ khí, attunement không chặn), checkbox theo dõi **`Mantra` đã lấy**, `Live` hỗ trợ **`Quét màn hình (Scan)`** đa màn hình + **Win32 layered click-through `TAKE` overlay** (`PRE-SHRINE TAKE` / `TAKE` / `BUILD`, phím tắt toàn cục **`Ctrl+E`** — cần Roblox ở chế độ Windowed/Borderless) + `Ctrl+V`/kéo-thả + `Pop out` Always-On-Top, `Me` hỗ trợ `Paste from game`. *(Đã sửa lỗi vẽ `LayerId::background()` sau `SidePanel::right` ở `v3.7.0` khiến sidebar bị che đen.)*

---

## Tính năng chính

### 1. `Setup` — Build & Chỉ số
- Tính **Max Ether / Max Tempo động** theo `INT`, `CHA`, `WLP`, `Erudition`, `Equip Ether`, `Sanity → E`, `Outfit Regen`, `Devastating Power` *(hoặc bật `Tự nhập`)*.
- Công tắc điều kiện dạng lưới: `Neuroplasticity` (`-20%` Ether mod), `Bluestone Boots` (`Blue: 25% → 45%`), `Đang bơi` (`Warped Blue: -50%`), `Neural Overload` (cap `4`/loại + cảnh báo & nút `Cắt về 3` khi tắt), `Devastating Power`, `Magical Resolve`, `Deficient` (`-20%` regen), `Keen Recovery`, `Bỏ qua Wisp`.
- Trình duyệt **Equipment (Wiki)** dạng master-detail 2 khung (ô slot kèm chấm rarity pip + bảng `INNATE | PIPS | TOTAL`).

### 2. `Mantras` — Danh sách & Modifiers
- Lọc nhanh theo tên/mod/gem (`Ctrl+F`), loại (`Combat`, `Mobility`, `Support`, `Wisp`), trạng thái (`Tất cả`, `Trong Build`, `Combo`) và dải tag hệ có thể thu gọn.
- Modifier Cap `18` tổng (`3`/loại, hoặc `4`/loại với `Neural Overload`), Sparks (kèm paired sparks `Multiplying + Blast/Reversal/Spring`) và 12 Deep Gems.
- Trong **`ModModal`** hiển thị trực tiếp khung **`THAY ĐỔI DỮ LIỆU THỰC TẾ`** (`Size / Speed / Range / AoE / Duration / Intensity / Ether`), cảnh báo tương thích Wiki (`Incompatible Ingredients`), cảnh báo `×3 Ether` (`Shadow Gun + Blast`), tooltip ghi chú từng Modifier, và GIF `Original` vs `Modified`.
- Bấm tên Mantra để mở ngay thông số chi tiết trong **Wiki Sidebar**.

### 3. `Simulator` — Mô phỏng & Tối ưu
- **Ngân sách Combo**: đánh giá chiêu nặng / trung bình / nhẹ kèm vạch mốc dự phòng.
- **Tempo & Vent**: mô phỏng `Vent (-40 Tempo)`, Tempo Gain từ `Erudition`, cảnh báo hồi `0.5%/s` ở `0 Tempo`.
- **Feint → Cast**: tính chi phí feint `A → A`, `A → B` hoặc cả vòng combo (hỗ trợ `Keen Recovery` hoàn `100%` / `200%` khi `INT ≥ 55`).
- **Bloodless vs Blue**: cap `15 HP` / `Grilled Parasol Brain` (`20 HP`) / `No-Life King's Crown` (`30–35 HP`) / `Gank 2+`, hiển thị `HP / -E / HP/E`.
- **`Auto-Tune` & Gợi ý tối ưu**: không hạ cấp `Warped Blue`, ưu tiên bảo vệ `Bloodless` hồi máu cao (`≥ 12 HP` & `≥ 0.75 HP/E`), báo trung thực đạt / chưa đạt mục tiêu.

### 4. `Summary` — Tổng kết Build kiểu Deepwoken Builder
- Khung **`Notes`** (tự lưu cùng Preset) kèm nút `Copy text`, **`So sánh A vs B`**, **`Xuất ảnh PNG ▾`** (chọn **`Parchment`** hoặc **`Dark`**, `1200×760` sẵn gửi Discord), `Lưu Preset`.
- **`DEFENSIVE`**: phân rã chi tiết **Health** (`Base`, `Power`, `Fortitude`, `Vitality`, từng `Talent`, `Equipment`) và **Posture**.
- **`DAMAGE REDUCTION`**: **vs Physical** (`Outfit`, `Equipment`, `Exoskeleton` scale theo `FTD < 40`, **`Padded Armor`** `Blunt ×0.97`, **`Steel Scales`** `Slash ×0.97`, trung bình EHP 2 loại) và **vs Attunement** (stack nhân từng món theo từng nguyên tố + trung bình EHP 7 hệ).
- **`ETHER & TEMPO`**, **`ĐÁNH GIÁ BUILD`** (Sống sót / Kinh tế Ether / cảnh báo), phân bổ Deep Gems và danh sách nguyên liệu (`Copy`).

### 5. `Talents` (`Shrine`) — Shrine of Order Talent Checker
- **Timeline `Power 0 → 20` & Pre-Shrine Stat Drop Strip**: nút `<` / `>`, chấm tròn `Power X`, hình thoi tím mốc `shrine_power`, bấm số để nhảy Power, cảnh báo khi `current_power >= shrine_power` mà vẫn thiếu Pre-Shrine; dải pill **Stat Drop** (`FTD 90→65`, `AGI 45→25`, sắp xếp giảm dần theo mức tụt) giúp nhìn ngay lý do talent Pre-Shrine khẩn cấp.
- **Cột phải cố định cho `Lấy dư / Phân loại` (`Off-Build & Non-Power`)**: trên màn hình rộng (`>= 1040px`), bảng này nằm cố định dọc hết chiều cao bên phải tab `Talents` (cuộn độc lập, tự xuống dòng tên dài, khóa chiều rộng không tràn mép phải), **tự lọc tiêu đề UI rác (`POWER`, `EQUIPMENT`, `ASPECT`, ...)** và **tách thành 6 nhóm gập/mở riêng**: `Power (Lệch build)`, `Unbounded` (`Boundless Potential`), `Equipment / Outfit / Weapon`, `Oath / Quest / Murmur / Faction`, `Origin / Aspect / Echo / Innate`, và `Khác / Chưa khớp DB`. *(Các talent `Unbounded` cũng tự tách khỏi pool rút thẻ Power trong panel `Progress`.)*
- **Quét ảnh OCR WinRT Native & Quản lý talent đã quét**: chọn nhiều ảnh (`rfd`), **kéo-thả file ảnh trực tiếp vào tab**, dán ảnh chụp màn hình bằng **`Ctrl+V`** (bắt cạnh lên Win32) hoặc **`Ctrl+C` file ảnh từ Explorer (`CF_HDROP`)**; tải & tạo **thumbnail preview bất đồng bộ** (`Xóa hết ảnh`, click để mở **cửa sổ phóng to Zoom**), tự sửa alpha toàn `0`, retry khi clipboard bận. Quét bằng **WinRT `Windows.Media.Ocr` native trong RAM (`windows 0.58`) — không cần PowerShell, không tạo file PNG tạm, không cần API Key** (tự đảo màu nền tối Deepwoken + upscale 2× cho ảnh nhỏ), **tự tách các ô talent nằm cùng hàng ngang theo khoảng cách bounding-box + tách chuỗi gộp dựa trên DB `974` talent** (trong khi chế độ **`Đọc Stats`** của `Progress -> Live` vẫn giữ nguyên từng dòng), lọc nhiễu biểu tượng và chống trùng lặp chồng lấn bằng `dedupe_scanned_talents` (`strsim`: `Jaro-Winkler` + `Levenshtein`). Mục **`Tùy chọn OCR`** gọn nhẹ chỉ gồm **`Lọc Origin/Aspect/Echo/Quest`** và thanh trượt **`Ngưỡng fuzzy`**; khung lỗi có nút `×` để đóng và giữ nguyên độ tương phản nút disabled + sửa lỗi glyph `?`. Khu vực **`Quản lý talent đã quét (N)`** có thể thu gọn, hiển thị từng chip xóa lẻ (`Ghost ×`) kèm ô **`Thêm 1 talent...`** (`Enter` để thêm).
- **Checklist, Bộ lọc độ hiếm & Tooltip mô tả**: tick `[ ] Đã lấy` ngay ở Pre-Shrine / Post-Shrine để chuyển sang `Matched` kèm nhãn `[Đánh dấu tay]`; tự động lọc talent non-power theo cả `category` lẫn `rarity` (`Equipment`, `Oath`, `Outfit`, `Weapon`, `Origin`, `Aspect`, `Echo`, `Quest`, ...). Bộ lọc `Tất cả` / `To obtain` / `Obtained`, **lọc độ hiếm** (`Mọi độ hiếm` | `Common` | `Rare` | `Advanced`), **sắp xếp** (`A→Z` | `Yêu cầu stat` | `Độ hiếm`), tìm kiếm nhanh, hover xem **tooltip chi tiết kèm mô tả chính thức (`desc`)**, độ hiếm, category, stat reqs, lý do Pre/Post & điểm khớp OCR. Thanh công cụ có đủ nút **`Tick hết Pre-Shrine`**, **`Tick hết Post-Shrine`**, **`Bỏ tick tay`**, **`Copy Checklist`**, và **`Copy còn thiếu`** (xuất riêng danh sách Pre/Post còn thiếu cho Discord).
- **Bloodless & `Cryonis` mở rộng**: hỗ trợ `Songchant (0–6)`, `Stat hệ (0–100)`, `Cryonis (-40% E trên băng)` và hiển thị các talent đặc biệt (`A World Without Song`, `Ether Absorption`, `Ether Overdrive`, `Ether Proselyte`, `Saint's Overload`).

### Khác
- **Custom Theme**: 8 preset màu + chỉnh màu tự do + hình nền **Ảnh tĩnh / GIF động / Video** (video `.mp4/.webm/.mov/.mkv` cần `ffmpeg.exe`).
- **Auto-Update qua GitHub Releases**: kiểm tra ngầm khi mở app, xác minh mã **SHA256**, tự thay file an toàn và khởi động lại.
- **Phím tắt**: `Ctrl+F` nhảy sang ô tìm Mantra, `Esc` đóng modal.

---

## Tải & Sử dụng
Tải bản mới nhất **`DeepwokenEtherBalancer.exe`** tại [GitHub Releases](https://github.com/2im-Zeta/Zeta-Deepwoken-tool/releases/latest) (khuyên dùng kiểm tra mã SHA256 kèm file `DeepwokenEtherBalancer.exe.sha256`).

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
