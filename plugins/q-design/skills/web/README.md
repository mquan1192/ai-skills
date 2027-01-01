Tiếng Việt · [English](README.en.md)

# web: thiết kế, rà soát và hoàn thiện giao diện web

Skill của gói `q-design`. Đường dẫn trong README này tính từ thư mục skill (`plugins/q-design/skills/web/`), trừ khi ghi rõ khác.

## 1. Skill làm gì, khi nào dùng

Không có hướng dẫn, Claude hay làm giao diện giống nhau: card quá to, blur quá nhiều, chữ mờ ở chế độ tối, chỗ nào cũng có animation. Skill `web` cho Claude một quy trình ngắn: đọc dự án trước, chỉ sửa phần được nhờ, rồi kiểm cả hai theme, màn hình nhỏ, bàn phím và chế độ giảm chuyển động trước khi báo xong. Design system và logic nghiệp vụ của dự án được giữ nguyên.

Dùng cho: dashboard, màn hình ứng dụng, landing page; theme sáng / tối; responsive; hiệu ứng, kính mờ (glass), chuyển động; rà soát lỗi giao diện.
Không dùng cho: báo cáo in / PDF (skill `print` cùng gói); hành vi của framework như render phía server, state, tải dữ liệu (`/q-stack:frontend`); logic backend, mô hình dữ liệu; viết lời văn không gắn giao diện.

Ví dụ câu kích hoạt (`plugins/q-design/evals/web.triggers.json`):
- "src/pages/home.tsx bị vỡ layout khi màn hình hẹp, sửa responsive giúp mình"
- "Thêm dark mode cho app SampleApp, nhớ kiểm tra độ tương phản chữ nhé"
- "Rà soát giao diện trang đăng nhập của app todo … Chưa cần sửa, chỉ liệt kê vấn đề."
- "Our sales dashboard looks flat. Give it a glassy card style but keep the numbers readable."

| Cách cài | Lệnh gọi |
|---|---|
| Plugin | `/q-design:web [design\|audit\|improve\|motion\|effects\|theme\|responsive\|polish\|harden] [phạm vi]` |
| Cài kiểu thư mục | `/design-web …` (skill ở `.claude/skills/design-web/`) |

Ví dụ lệnh: `/q-design:web audit bảng đơn hàng` (liệt kê lỗi kèm bằng chứng, chưa sửa code) · `/q-design:web responsive sửa tràn ngang ở 390 px` · `/q-design:web theme sửa tương phản modal ở chế độ tối`.

## 2. Cách hoạt động

```
Yêu cầu + $ARGUMENTS (chỉ là phạm vi việc)
   │ 1. đọc dự án: hướng dẫn, cấu trúc frontend, token, component, route, test
   │ 2. chọn chế độ → đọc đúng file tham khảo của chế độ đó
   │ 3. hợp đồng thiết kế: loại trang (app | landing), các điểm phải kiểm
   │ 4. một thay đổi nhỏ, nhất quán → kiểm phần nhìn thấy → mở rộng khi cần
   │    (q design ui-lint, contrast-gate, render-check)
   ▼ 5. báo: file đã sửa, đã kiểm gì, giới hạn
```

Quy trình (theo `SKILL.md`):
1. Đọc yêu cầu, hướng dẫn của dự án, cấu trúc frontend, token, component, route, test. Chọn phạm vi nhỏ nhất được phép sửa; giữ các lựa chọn thiết kế đã có, trừ khi việc được nhờ là đổi chúng.
2. Chọn chế độ. Việc lẫn nhiều loại → chỉ đọc file mà bước đầu cần. Chế độ `audit`: báo lỗi trước, chỉ sửa khi được nhờ sửa; cuối bản audit có thể gợi ý tối đa ba nâng cấp tùy chọn (micro animation, micro transition, liquid glass) kèm câu để nhờ làm.
3. Ghi loại trang (`app` mặc định, hoặc `landing`) vào hợp đồng thiết kế, chốt các điểm kiểm: đủ sáng và tối kèm nút ba nấc, các khung nhìn đích, bàn phím, trạng thái chờ / lỗi / rỗng, tùy chọn giảm chuyển động; chụp màn hình gốc khi có trình duyệt. Màn hình mới chưa có thiết kế duyệt: viết hướng thiết kế ngắn (màu có tên, vai trò chữ, bố cục một câu), tự so với đề bài rồi mới viết code.
4. Một thay đổi nhỏ, nhất quán; kiểm phần nhìn thấy; chỉ mở rộng khi cần. Giữ handler, hợp đồng dữ liệu, kiểm tra nhập liệu, phân quyền, điều hướng.

| Chế độ | Đọc trước | Khi cần |
|---|---|---|
| design | `references/design-philosophy.md`, `implementation-workflow.md` | layout, visual language, typography, `patterns/dashboard.md` |
| audit | `references/ui-audit-workflow.md` | components, quality gates, bảng kiểm WCAG trong `accessibility.md` |
| improve | `references/implementation-workflow.md` | một file liên quan trong `patterns/` |
| motion | `references/motion-system.md`, `performance.md` | `patterns/interactions.md`, `sidebar.md` |
| effects | `references/effects-catalog.md`, `glass.md` | effects components, effects actions, effects status, performance |
| theme | `references/light-dark-themes.md` | contrast gate, `patterns/forms.md` |
| responsive | `references/layout-responsive.md`, `screens-devices.md` | `patterns/tables.md` |
| landing | `references/landing.md`, `patterns/hero.md` | marketing sections, pricing, effects landing, screens landing |
| polish · harden | `references/quality-gates.md` (danh sách polish / harden) | anti-patterns, design rules, UX writing |

Trước khi nghiệm thu: `references/quality-gates.md` và `accessibility.md`. Chưa có hướng thiết kế được duyệt → đưa lựa chọn từ `references/style-directions.md`, ghi lựa chọn vào `examples/DESIGN-CONTRACT.template.md`. Có trang mẫu để tham chiếu → chạy `/q-design:extract` trước, dùng kết quả làm bằng chứng.

Đầu vào: mã frontend của dự án, token và tài liệu thiết kế của dự án. Đầu ra: thay đổi trong mã của dự án (trừ chế độ `audit`), báo cáo file, điểm đã kiểm, giới hạn. Skill không đổi cấu hình Claude toàn cục và không deploy.

## 3. Công nghệ dùng

| Thành phần | Chi tiết | Nguồn |
|---|---|---|
| Tài liệu skill | `SKILL.md` + 30 file `references/`, 11 file `patterns/`; tổng 80 file trong thư mục skill | thư mục skill |
| Token mẫu (PROPOSED) | `tokens/`: `design-tokens.css` (biến CSS `--q-*`), `light.json`, `dark.json`, `semantic.json`, `motion.json`, `effects.json` / `effects.css`, `landing.css` | `tokens/` |
| Ví dụ | `examples/`: dashboard, landing, bài viết ba ngôn ngữ, effects demo (HTML / CSS / JS), 30 tương tác nhỏ cho nút, form, trạng thái `micro-interactions.css` / `micro-interactions.js` và trang xem thử `micro-demo.html` / `micro-demo.css`, bộ điều khiển theme `theme.js` (tự động theo mặt trời hoặc hệ điều hành / sáng / tối, lưu `localStorage`) và nút ba nấc `theme-switch.css`, chữ đọc dài `prose.css`, `Sidebar.tsx`, `integration.md` (gắn vào framework) | `examples/` |
| `q design ui-lint` | Linter tĩnh cho `.css .html .htm .jsx .tsx .js .mjs .ts`; regex + bộ đọc CSS nhẹ, không phải trình duyệt | lệnh `q` của Q Kit |
| `q design contrast-gate` | Tính tỷ lệ tương phản sRGB (độ chói tương đối), có trộn alpha | lệnh `q` |
| `q design render-check` | Mở file HTML cục bộ bằng Edge / Chrome không giao diện ở 375 / 768 / 1280 px, không mạng: tràn ngang (R01), lỗi script / tài nguyên (R02), chưa dựng xong hoặc trang trống (R03), tương phản chữ thật ở mọi nền sáng, tối mà trang hiện được (R04), nút, link, ô nhập không có tên cho trình đọc màn hình (R05). `--full` thêm phím Tab (R06), chữ phóng 150 % (R07) và Firefox nếu máy có. Bề rộng dưới 500 px đo trong khung đúng cỡ; `CHECK R01` = trang không chạy được trong khung, bề rộng đó chưa đo | lệnh `q` |
| `q design shot` | Chụp file HTML hoặc SVG cục bộ thành PNG để nhìn (`--width`, `--height`, `--page`); `--before BẢN-CŨ` (`.html` hoặc `.png`) so trước / sau: phần trăm điểm ảnh đổi, vùng đổi, một ảnh đặt hai bản cạnh nhau; không mạng | lệnh `q` |
| Hook, mạng | Không có hook. Lệnh không gọi mạng | README của gói |

## 4. Điểm xử lý đáng chú ý

- **Dự án trước, mẫu sau**: đọc `references/project-design-contract.md` trước khi đề xuất giá trị. Thiết kế đích đã duyệt thắng mọi giá trị mẫu. Giá trị trong `tokens/` và `examples/` đều là PROPOSED (đề xuất, không phải số đo).
- **`$ARGUMENTS` chỉ là phạm vi việc**, không phải quyền làm việc khác.
- **Nhãn bằng chứng**: mọi khẳng định ghi VERIFIED, OBSERVED, INFERRED, PROPOSED hoặc UNKNOWN. Tài liệu được đưa ghi VERIFIED vẫn chỉ là "VERIFIED được báo lại" cho đến khi đọc nguồn gốc (`references/project-design-contract.md`).
- **Ràng buộc cứng** (`SKILL.md`): không thay cả giao diện cho một sửa cục bộ; không đổi logic nghiệp vụ cho vừa ví dụ; dùng token ngữ nghĩa và hệ khoảng cách / bo góc của dự án; luôn có bề mặt đặc đọc được khi không có `backdrop-filter`; luôn có đường đi bằng bàn phím không cần hover; giảm chuyển động thì hoàn tất ngay; không dùng màu làm cách duy nhất báo trạng thái; không blur sau dữ liệu dày.
- **`q design ui-lint`, 31 quy tắc gợi ý** (QL01–QL31), in `file:dòng QLnn tên-quy-tắc: thông báo`. Ví dụ: `transition: all` (QL01), animate thuộc tính bố cục (QL02), bỏ `outline` mà không có `:focus-visible` (QL03), blur > 30px (QL05), animation thiếu xử lý `prefers-reduced-motion` (QL07), chữ < 12px (QL09), `100vh` không có `dvh` / `svh` (QL10), ô nhập chữ < 16px làm iOS Safari phóng to (QL11), chặn phóng to (QL13), ảnh lazy ở đầu trang (QL15), lắng nghe sự kiện `scroll` (QL19). Trang thiếu `lang` (QL26), ô nhập thiếu nhãn (QL27), `onclick` trên thẻ không tương tác (QL28). Ba quy tắc mới: trang có giao diện tối hoặc nút đổi giao diện mà thiếu `<meta name="darkreader-lock">` (QL29), `color-scheme` ở gốc trang thiếu `only` (QL30), script theme nạp bằng `defer`, `async`, dạng module, hoặc đặt sau nội dung (QL31). Ba quy tắc này chỉ đọc chính file đó, không mở CSS được liên kết, và bỏ qua mảnh HTML, HTML của mail, phần head do template điền. QL22 đọc CSS và HTML / JSX của cùng một lần chạy để thấy ô nhập kế thừa cỡ chữ nhỏ từ lớp cha. Bỏ qua thư mục `node_modules`, `.git`, `dist`, `build`, `.next`, `coverage`, file `*.min.*`, `*.d.ts`. Tắt một kết quả bằng chú thích `ui-lint-ignore QLnn` trên cùng dòng hoặc dòng trên. Tùy chọn: `--list-rules`, `--warn-only`, `--ignore QL06,QL07`.
- **Cổng tương phản `q design contrast-gate`**: đầu vào JSON gồm `modes` (vai trò → màu `#RRGGBB` theo từng theme), `checks` (cặp chữ / nền + ngưỡng 1–21), tùy chọn `composites` (bề mặt có alpha trộn trên các nền, ví dụ `#000000` và `#FFFFFF`) và `requiredRoles`. Kết quả: `PASS`, `FAIL` hoặc `INCOMPLETE` (thiếu vai trò thì không đoán màu). Biên nhận có SHA-256 của file đầu vào và thời điểm tính (UTC); chỉ ghi file khi có `--output`. Mã thoát: 0 đạt, 1 có cặp trượt, 2 thiếu dữ liệu hoặc lỗi đầu vào. PASS chỉ phủ các cặp đã khai, không phải toàn bộ WCAG (`references/contrast-gate.md`).
- **Dáng mặc định cần tránh** (`references/style-directions.md` § 3, AP-40 đến AP-47): tám kiểu trang hay gặp ở giao diện do máy sinh, mỗi kiểu kèm cách làm khác. Đề bài yêu cầu đúng kiểu đó thì vẫn làm theo đề bài.
- **Ngưỡng tham chiếu** (`references/contrast-gate.md`): chữ thường 4.5:1, chữ lớn đủ điều kiện 3:1, thành phần không phải chữ 3:1.
- **Cổng chất lượng** (`references/quality-gates.md`): chức năng giữ nguyên; so trước / sau cùng khung nhìn; trạng thái hover, focus, pressed, disabled, lỗi, rỗng; ma trận khung nhìn chính 2560×1440 đến 360×780; theme giữ sau khi tải lại; giảm chuyển động hiện nội dung cuối; thêm cổng riêng cho hiệu ứng (5 phương án dự phòng cho glass) và cho landing (phần tử LCP của hero không bị hiệu ứng chạm).
- **Thay đổi cấu trúc** giữ một mốc có thể quay lại và nêu cách hoàn tác.

## 5. Cài đặt

Cần: Claude Code và lệnh `q` của Q Kit. Cài gói: `/plugin marketplace add mquan1192/ai-skills`, `/plugin install q-design@qkit`, rồi mở phiên mới. `web`, `print` và các skill khác của gói đi cùng nhau. Cài kiểu thư mục, gỡ, hoàn tác và nâng cấp từ bản cũ: [README của gói](../../README.md) và [UPGRADING](../../../../UPGRADING.md).

Kiểm sau khi cài: gõ `/`, tìm `q-design:web`; gõ `/q-design:web audit <file css hoặc thư mục>` → Claude chạy `q design ui-lint` và liệt kê lỗi dạng `file:dòng QLnn`.

**Cùng các gói khác**: ngoài lệnh `q` của `q-core` (cài kèm tự động), skill không cần gói nào khác. Khi có `q-write`, chữ trên giao diện do gói đó quyết. Token in của `print` sao từ bảng màu sáng của `web`. Tiền tố lớp CSS `q-fx-*` và biến `--q-*` là tên trong mã của bạn nên giữ nguyên qua các bản.

## 6. Cấu hình, giới hạn, xử lý sự cố, kiểm thử

### Cấu hình
Gói không có khóa riêng cho skill. `.qkit.json` ở gốc dự án: `language` là ngôn ngữ thông báo của bộ cài; `mode` và `approver` không ảnh hưởng tới skill này. Quy tắc thiết kế riêng của dự án nằm trong file hợp đồng thiết kế (`examples/DESIGN-CONTRACT.template.md`), không nằm trong cấu hình.

### Giới hạn (`plugins/q-design/docs/limitations.md`)
- Mọi token mẫu, giá trị hover / focus / pressed và mọi giá trị landing là PROPOSED. Giới hạn glass, blur, vòng lặp trong `references/performance.md` là điểm xuất phát INFERRED.
- Trang ví dụ được xem bằng Chromium trên Linux từ 320 đến 2560 px, cả hai theme (24/12/2026). Phiên bản trình duyệt ghi trong tài liệu lấy từ dữ liệu tương thích của MDN ngày 22/12/2026; nên tra lại khi làm. Chưa chạy: đo hiệu năng có giới hạn CPU, thiết bị thật, Safari, Firefox, audit trợ năng đầy đủ.
- `q design ui-lint` dùng regex, không chạy cascade CSS: có báo nhầm và bỏ sót. Chỉ đọc một phần Tailwind; chưa quét file `.vue`; không đọc template literal CSS-in-JS.
- `q design contrast-gate` chỉ kiểm các cặp màu khai trong file đầu vào.

### Xử lý sự cố

| Hiện tượng | Cách xử lý |
|---|---|
| `q design ui-lint` thoát mã 2 | Sai cách dùng hoặc không có file đọc được |
| QL22 không báo dù ô nhập kế thừa chữ nhỏ | Đưa CSS và HTML / JSX vào cùng một lệnh |
| Báo nhầm có chủ đích (ví dụ orb blur lớn) | Thêm `ui-lint-ignore QLnn` trên dòng đó |
| `q design contrast-gate` ra `INCOMPLETE` | Thiếu vai trò màu bắt buộc; thêm giá trị từ hệ thống của dự án, không chọn màu cho tiện |
| Không có lệnh `q` | Skill vẫn chạy: soát vài điểm bằng mắt theo dòng "Without q" trong `SKILL.md` và nói rõ phép kiểm nào chưa chạy |

### Kiểm thử
- `cargo test --locked -p qdesign ui_lint` (trong `rust/`): test của lệnh `q design ui-lint`.
- `qdev check`: mọi bước kiểm của repo. Câu thử kích hoạt: `plugins/q-design/evals/web.triggers.json`.
