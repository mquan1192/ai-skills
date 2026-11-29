# CHANGELOG — gói thiết kế giao diện web

## 1.2.1 — 29/11/2026

Đưa skill `q-webdesign` vào repo theo chuẩn chung của các gói khác. Nội dung thiết kế của skill giữ như 1.2.0, chỉ đổi những chỗ dưới đây.

- **Cấu trúc gói**: `webdesign-skill-bundle/` với `install.py`, `MANIFEST.json` (SHA-256 + kích thước mọi file, tạo bằng `tools/make_manifest.py 1.2.1`), `skills/q-webdesign/`, `tests/`, `tools/`, README hai phần (EN / VI), `SECURITY.md`, `THIRD-PARTY-NOTICES.md`, `LICENSE` (Apache 2.0). Bỏ `PACKAGE_MANIFEST.json` trong thư mục skill (thay bằng `MANIFEST.json` của gói), bỏ `installer/`, `INSTALL.md`, `Q-WebDesign-Installation-Guide.md`, `QA_SUMMARY.md` (kết quả QA chính vẫn ghi ở mục 1.2.0 bên dưới và trong `LIMITATIONS.md`).
- **Bộ cài mới** theo mẫu các gói khác: mặc định chạy thử, `--apply` / `--yes`, `--target <dự án>` (skill dự án) hoặc `--personal` (skill cá nhân, theo `CLAUDE_CONFIG_DIR`), bản ghi cài đặt `.webdesign/install-record.json`, `--adopt` (sao lưu rồi thay skill không do gói cài), `--uninstall` giữ file đã sửa, xóa file cũ của gói khi nâng cấp nếu chưa ai sửa.
- **Lệnh gọi Python theo máy**: `install.py` dò `python` → `python3` → `py -3` qua `tools/pylauncher.py` (bản giống hệt các gói khác) hoặc nhận `--python`; lệnh chạy script trong `SKILL.md`, `references/contrast-gate.md`, `references/quality-gates.md` được viết thống nhất `python scripts/...` và đổi theo lệnh của máy khi cài. Máy có `python` chạy được: file cài giống bản trong gói từng byte.
- **SKILL.md**: description để trong dấu ngoặc kép như các gói khác, thêm "Not for:" và từ khóa VI / JA; thêm một dòng cách chạy hai script.
- **Bỏ thông tin riêng** (repo công khai): ví dụ mẫu đổi thành `SampleApp` (`references/worked-examples/sample-app.md`, `examples/sample-app-snapshot.json`), bỏ mã revision, ngày, hash của bản gốc, tên palette / hướng thiết kế đổi sang tên trung tính, tiền tệ viết chung "integer minor currency units"; bỏ múi giờ, mã quyết định nội bộ và đường dẫn workspace trong tài liệu.
- **Test mới** (chỉ thư viện chuẩn): `tests/test_install.py` (chạy thử, cài, chạy lại, gỡ, `--adopt`, `--personal`, giữ file đã sửa, đổi lệnh Python), `tests/test_skill_structure.py` (frontmatter, UTF-8 NFC, link tương đối, JSON, từ cấm, `ui_lint.py` sạch trên examples / tokens, `contrast_gate.py` đạt trên 4 file ví dụ). Bộ 67 test của `ui_lint.py` trong bản 1.2.0 không có trong zip gốc nên chưa đưa vào.
- Gói Demo và gói Research của 1.2.0 không đưa vào repo (Demo trùng `examples/`; Research chứa ảnh chụp / video riêng).


## 1.2.0 — 11/11/2026 (bản phát hành riêng, trước khi vào repo)

- Added an effects layer: three glass tiers (solid, frosted, clear) with the five required fallbacks, an effects catalog and `references/glass.md`, `tokens/effects.css` / `effects.json`, `examples/effects.css` and the `effects-demo.html` page (also in Demo). Hover, focus, pressed and all new effect values are PROPOSED.
- Added the landing / marketing page type: `tokens/landing.css`, a sample `landing.html` + `landing.css` (also in Demo), `references/landing.md` and the patterns hero, marketing-sections and pricing.
- Fixed the starter findings in `examples/patterns.css`, `dashboard.html` and the Demo copies: text 12 px minimum, every `:hover` inside `@media (hover: hover)`, `-webkit-backdrop-filter` with a two-sided `@supports`, inline SVG nav icons, safe-area padding with `viewport-fit=cover` and `100vh` before `100dvh`, reduced-transparency and more-contrast blocks, theme `<select>` 16 px (was 13 px: iOS zooms into smaller inputs); default glass alpha now .84 light / .86 dark.
- Added `scripts/ui_lint.py` (22 rules QL01-QL22, standard library only; QL22 finds a form control that inherits a font size below 16 px from a class around it) with 67 tests (not shipped in this repository).
- Added references design-rules, anti-patterns, ux-writing, style-directions and screens-devices (7-viewport core matrix, wide / ultra breakpoints); updated typography, layout, performance, motion, quality gates, accessibility and the eight patterns.
- Checks: effects demo 7 viewports x 2 themes; glass contrast 44/44; landing 9 + 1 viewports, no-JS and simulated reduced motion, hero contrast 46 + 46; Demo baseline re-check 24 of 26 PASS (3 storage checks simulated), 2 NOT RE-RUN (axe); token pairs 34/34; ui_lint 0 findings on 25 files. Not verified: performance trace, real phones, OS-level motion / transparency / contrast settings, axe.

## 1.1.0 —11/11/2026

- Resumed all5 source browsers:207 new application states,45 theme/viewport cases, all47 old Cirrel pending routes, safe interactions and source video excerpts. Reload persistence still blocked.
- Added a scoped worked example (now SampleApp) with reported provenance,19 paired role rows/20 aliases, missing-role and modeled contrast receipts; no default token change.
- Added target design contract, risk-actions method, parameterized contrast gate and an optional circular theme-reveal recipe with new scoped tests.
- Updated research/motion/limits and versioned delivery artifacts; preserved prior reports as text history.

## 1.0.0 — 11/11/2026

- Added public source research with explicit checkpoint/coverage limits; Cirrel deep dark snapshots, all-five initial inventories, motion catalog and cross-site synthesis.
- Added compact Claude skill, references, independent semantic themes, eight patterns and framework examples.
- Added local offline demo; fixed modal Tab boundary after reproducing a Chromium keyboard issue.
- Added hash-verified staged installer with dry-run and backups outside skill discovery; tested lifecycle in temporary profile.
- Added structural, contrast, TypeScript, browser and motion evidence; marked actual model invocation and native Windows/macOS testing unrun.
