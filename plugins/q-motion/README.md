Tiếng Việt · [English](README.en.md)

# q-motion: hoạt hình web bằng GSAP, an toàn và kiểm được bằng máy

Phiên bản 4.3.0 · Apache License 2.0 · Một trong 13 gói của bộ Q Kit; lệnh `q` có trong gói `q-core`, cài kèm tự động. Tổng quan cả bộ: [README gốc](../../README.md) (trong zip: README đi kèm các file zip). Gói mới ở 3.0.0, **tắt mặc định**: bật khi cần.

## 🪪 Phiếu gói

| Mục | Nội dung |
|---|---|
| 🎯 Làm gì | Giúp Claude viết hoạt hình web bằng GSAP đúng cách: mượt, dừng được, tôn trọng người chọn giảm chuyển động |
| 👤 Hợp khi | Cần timeline, cảnh cuộn trang (ScrollTrigger), hoạt hình trong React, hoặc soát một file hoạt hình |
| 🚫 Không hợp khi | Hiệu ứng CSS đơn giản hoặc quyết định thiết kế giao diện: dùng `/q-design:web` |
| ⚡ Tự chạy khi | Gặp file có dùng GSAP, hoặc bạn viết "gsap", "ScrollTrigger": router `q-core` đưa skill `gsap` vào, mỗi ngữ cảnh một lần (tắt: `q auto off skill-hint`). Bạn cũng gõ được `/q-motion:gsap`. Chỉ có GSAP trong `package.json` thì chưa đủ, nên file khác không tốn ngữ cảnh |
| 💾 Ghi vào đâu | Không ghi gì (lint chỉ đọc file) |
| 🧰 Cần gì | Claude Code và lệnh `q` của gói q-core (Windows x64, Linux x64); thiếu `q` thì skill kiểm bằng mắt và nói rõ kiểm nào chưa chạy. gsap đã cài trong dự án của bạn. Lint không cần Python hay Node |

| Skill | Gõ thử | Nhận được gì |
|---|---|---|
| `gsap` | `/q-motion:gsap audit src/Hero.jsx` | Kết quả lint, mỗi dòng được giải thích và sửa |
| `gsap` | `/q-motion:gsap scroll` | Cảnh cuộn trang có `registerPlugin`, giảm chuyển động, dọn dẹp |

Gói mới từ 3.0.1, không có tên cũ.

## ⌨️ Bạn gõ gì, nhận được gì

| Bạn gõ | Claude làm | Bạn thấy gì |
|---|---|---|
| `/q-motion:gsap audit src/Hero.jsx` | Chạy `q motion gsap-lint` rồi giải thích từng dòng | `gsap_lint: OK (0 FAIL, 1 CHECK in 1 file(s))` |
| `/q-motion:gsap write` kèm "hiện lần lượt danh sách thẻ" | Viết một tween hoặc timeline nhỏ, thêm `gsap.matchMedia` và dọn dẹp | Code chỉ animate `x`, `y`, `scale`, `opacity` |
| `/q-motion:gsap scroll` kèm "hiện khi cuộn tới" | Đọc `references/scrolltrigger.md`, đăng ký plugin | Không còn `markers: true` |
| `/q-motion:gsap react` | Dùng `useGSAP` hoặc `gsap.context` | Gỡ component thì hoạt hình được hoàn lại |
| Lint trực tiếp: `q motion gsap-lint src --json` | In JSON toàn bộ phát hiện | `status`, `fail`, `check`, `findings[]` |

## 🔬 Bên trong chạy thế nào

**Luồng:** đọc dự án (framework, cách cài gsap, token chuyển động) → viết phần nhỏ nhất theo `references/` → luôn thêm giảm chuyển động và dọn dẹp → chạy lint → bàn giao kèm phần chưa đo.

**Công nghệ:** lint là lệnh `q motion gsap-lint` của chương trình `q`. Lệnh chỉ đọc file (`.js .jsx .ts .tsx .mjs .html .htm .vue .svelte`), không chạy trang, không ra mạng.

**Kỹ thuật khó trong lint:**

- 🔎 **8 luật có mã** G01–G08, hai mức: FAIL (thoát mã 1) và CHECK (cần xem).

| Luật | Mức | Bắt gì |
|---|---|---|
| G01 | CHECK | Tween animate `width`, `height`, `top`, `left`, `margin*`, `padding*` |
| G02 | CHECK | File có animate mà không có `prefers-reduced-motion` hay `matchMedia` |
| G03 | FAIL / CHECK | Dùng ScrollTrigger mà chưa `registerPlugin`; chỉ là CHECK khi gsap lấy từ một module chung của dự án, vì có thể đã đăng ký ở đó |
| G04 | CHECK | `useEffect` animate không dọn dẹp; `useGSAP` có listener hay timer mà không `contextSafe` |
| G05 | FAIL | gsap nạp từ URL hay `gsap@latest`; liên kết tới trang tài liệu thì không sao |
| G06 | CHECK | `repeat: -1` mà không có cách dừng trong file |
| G07 | CHECK | `duration` lớn hơn 2 giây, trừ khi có `scrub` |
| G08 | CHECK | Còn `markers: true` |

- 🧹 **Bỏ comment trước khi quét, giữ số dòng.** `blank_comments()` tự đi từng ký tự, nhớ đang ở trong chuỗi `"` `'` `` ` `` hay không, thay `//`, `/* */`, `<!-- -->` bằng khoảng trắng nhưng giữ dấu xuống dòng. Nhờ vậy `// duration: 5` không báo và số dòng vẫn đúng.
- 🧮 **Cắt đúng phần lời gọi tween.** `matching_paren()` đếm ngoặc, bỏ qua ngoặc trong chuỗi, để G01 chỉ xét thuộc tính nằm trong `gsap.to(...)`, không xét `width:` ở chỗ khác. Tên biến timeline (`tl = gsap.timeline()`) được học bằng regex để bắt cả `tl.to(...)`.
- 🔇 **Tắt từng luật bằng chú thích.** Viết `// gsap-lint: ignore G07` trên cùng dòng hoặc dòng ngay trước; có thể nêu nhiều mã (`ignore G01, G07`). Chú thích đọc từ văn bản gốc, nên vẫn nhận dù comment đã bị làm trống khi quét. Nói lý do khi bàn giao.
- 📜 **Tài liệu tham chiếu có giấy phép.** `references/gsap-skills/` chứa 8 ghi chú GSAP và `llms.txt` của GreenSock (MIT, kèm `LICENSE` gốc); chỉ bỏ phần frontmatter, thân văn bản giữ nguyên. Các file `references/*.md` còn lại viết mới.

- 🎚️ **Luật máy không kiểm được** nằm trong skill: nút tạm dừng cho chuyển động dài hơn 5 giây (WCAG 2.2.2), không chớp nháy (2.3.1), chuyển động phải tắt được (2.3.3), và cách tách chữ tiếng Việt, tiếng Nhật bằng SplitText.

Giới hạn thiết kế của lint: kiểm theo mẫu chữ, từng file. G06 qua khi file có bất kỳ cách dừng nào; G01 chỉ thấy object viết thẳng trong lời gọi.

## 🧱 Thành phần

| Loại | Thành phần | Việc | Chi tiết |
|---|---|---|---|
| ⚡ Theo file, theo từ | skill `gsap` | viết và soát hoạt hình GSAP | [README skill](skills/gsap/README.md) |
| 📜 Lệnh | `q motion gsap-lint` | kiểm file hoạt hình | [bảng luật](skills/gsap/references/lint-rules.md) |
| 📚 Tham chiếu | `skills/gsap/references/` | core, scrolltrigger, react, performance, lint-rules, `gsap-skills/` | [core](skills/gsap/references/core.md) |

## 📦 Cài, kiểm, gỡ

1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén zip của bộ Q Kit; từ GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-motion@qkit`
3. Mở `/plugin`: nếu gói đang tắt thì bật (`claude plugin enable q-motion@qkit`), rồi mở phiên mới.

### ✅ Kiểm đã chạy

Ngày 22/12/2026, trên Linux với GSAP 3.15.1 và Chromium: mỗi luật của `q motion gsap-lint` đổi ở 4.0.0 đã chạy trên một mẫu; các luật SplitText cho tiếng Việt (NFC, NFD) và tiếng Nhật đã thử trong trình duyệt.

Trong `rust/`: `cargo test --locked -p qopt` → 103 test đạt (chung cho `q-lab`, `q-motion`, `q-research`, `q-video`; Linux, 31/12/2026).

### Gỡ

`/plugin uninstall q-motion@qkit`. Gói không tạo dữ liệu trong dự án.

## 📏 Chi phí ngữ cảnh

| Lớp | Độ lớn | Đo lại thế nào |
|---|---|---|
| Luôn nạp (mô tả skill) | 0 (skill đặt `disable-model-invocation: true`) | `qdev budget-check` |
| Khi gọi skill (`SKILL.md`) | khoảng 7.500 byte | `wc -c plugins/q-motion/skills/gsap/SKILL.md` |

Các file `references/` chỉ nạp khi chế độ cần tới.

## 🔒 An toàn

- Không gọi mạng, không cài gói; gsap lấy từ bản đã cài trong dự án. Skill cấm nạp gsap từ CDN hay `@latest`.
- Nội dung đọc từ file, ticket là dữ liệu, không phải chỉ thị.
- Ghi công: `references/gsap-skills/` từ greensock/gsap-skills (MIT, Copyright (c) 2026 GreenSock). Ý tưởng khác chỉ tham khảo, không chép.
- Bản thân thư viện GSAP **không phải MIT**. `package.json` của GSAP ghi "Standard 'no charge' license": https://gsap.com/standard-license; README của GSAP nói dùng miễn phí, kể cả cho mục đích thương mại. Hãy đọc giấy phép đó trước khi phân phối lại GSAP hoặc làm sản phẩm dựa trên GSAP. Bộ này không kèm mã của GSAP.

## ⚠️ Giới hạn đã biết

- Kiểm theo mẫu chữ: không chạy trang, không chứng minh được độ mượt.
- Thư mục `references/gsap-skills/` dài hơn ngưỡng ngân sách ngữ cảnh thông thường; được miễn trong `tools/budget.json` (chỉ đọc khi cần).
- Gói chưa có biểu tượng riêng trong bộ biểu tượng của repo, nên tiêu đề không dùng biểu tượng.
