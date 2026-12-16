Tiếng Việt · [English](README.en.md)

# web: thiết kế, rà soát và hoàn thiện giao diện web

Skill của gói `q-design`, phiên bản 3.1.0. Đường dẫn trong README này tính từ thư mục skill (`plugins/q-design/skills/web/`), trừ khi ghi rõ khác.

## 1. Skill làm gì, khi nào dùng

Không có hướng dẫn, Claude hay làm giao diện giống nhau: card quá to, blur quá nhiều, chữ mờ ở chế độ tối, chỗ nào cũng có animation (README của gói). Skill `web` cho Claude một quy trình ngắn: đọc dự án trước, chỉ sửa phần được nhờ, rồi kiểm cả hai theme, màn hình nhỏ, bàn phím và chế độ giảm chuyển động trước khi báo xong. Design system và logic nghiệp vụ của dự án được giữ nguyên.

Dùng cho: dashboard, màn hình ứng dụng, landing page; theme sáng / tối; responsive; hiệu ứng, kính mờ (glass), chuyển động; rà soát lỗi giao diện.
Không dùng cho: báo cáo in / PDF (skill `print` cùng gói); logic backend, mô hình dữ liệu; viết lời văn không gắn giao diện.

Ví dụ câu kích hoạt (`plugins/q-design/evals/web.triggers.json`):
- "src/pages/home.tsx bị vỡ layout khi màn hình hẹp, sửa responsive giúp mình"
- "Thêm dark mode cho app SampleApp, nhớ kiểm tra độ tương phản chữ nhé"
- "Rà soát giao diện trang đăng nhập của app todo … Chưa cần sửa, chỉ liệt kê vấn đề."
- "Our sales dashboard looks flat. Give it a glassy card style but keep the numbers readable."

| Cách cài | Lệnh gọi |
|---|---|
| Plugin | `/q-design:web [design\|audit\|improve\|motion\|effects\|theme\|responsive\|polish\|harden] [phạm vi]` |
| Cài kiểu thư mục | `/design-web …` (skill ở `.claude/skills/design-web/`) |

Ví dụ lệnh (README của gói): `/q-design:web audit bảng đơn hàng` (liệt kê lỗi kèm bằng chứng, chưa sửa code) · `/q-design:web responsive sửa tràn ngang ở 390 px` · `/q-design:web theme sửa tương phản modal ở chế độ tối`.

## 2. Cách hoạt động

```
Yêu cầu + $ARGUMENTS (chỉ là phạm vi việc)
   │ 1. đọc dự án: hướng dẫn, cấu trúc frontend, token, component, route, test
   │ 2. chọn chế độ → đọc đúng file tham khảo của chế độ đó
   │ 3. hợp đồng thiết kế: loại trang (app | landing), các điểm phải kiểm
   │ 4. một thay đổi nhỏ, nhất quán → kiểm phần nhìn thấy → mở rộng khi cần
   │    (ui_lint.py, contrast_gate.py nếu có Python)
   ▼ 5. báo: file đã sửa, đã kiểm gì, giới hạn
```

Quy trình (theo `SKILL.md`):
1. Đọc yêu cầu, hướng dẫn của dự án, cấu trúc frontend, token, component, route, test. Chọn phạm vi nhỏ nhất được phép sửa; giữ các lựa chọn thiết kế đã có, trừ khi việc được nhờ là đổi chúng.
2. Chọn chế độ. Việc lẫn nhiều loại → chỉ đọc file mà bước đầu cần. Chế độ `audit`: báo lỗi trước, chỉ sửa khi được nhờ sửa.
3. Ghi loại trang (`app` mặc định, hoặc `landing`) vào hợp đồng thiết kế, chốt các điểm kiểm: cả hai theme nếu có, các khung nhìn đích, bàn phím, trạng thái chờ / lỗi / rỗng, tùy chọn giảm chuyển động; chụp màn hình gốc khi có trình duyệt.
4. Một thay đổi nhỏ, nhất quán; kiểm phần nhìn thấy; chỉ mở rộng khi cần. Giữ handler, hợp đồng dữ liệu, kiểm tra nhập liệu, phân quyền, điều hướng.

| Chế độ | Đọc trước | Khi cần |
|---|---|---|
| design | `references/design-philosophy.md`, `implementation-workflow.md` | layout, visual language, typography, `patterns/dashboard.md` |
| audit | `references/ui-audit-workflow.md` | components, quality gates |
| improve | `references/implementation-workflow.md` | một file liên quan trong `patterns/` |
| motion | `references/motion-system.md`, `performance.md` | `patterns/interactions.md`, `sidebar.md` |
| effects | `references/effects-catalog.md`, `glass.md` | effects components, performance |
| theme | `references/light-dark-themes.md` | contrast gate, `patterns/forms.md` |
| responsive | `references/layout-responsive.md`, `screens-devices.md` | `patterns/tables.md` |
| landing | `references/landing.md`, `patterns/hero.md` | marketing sections, pricing, effects landing, screens landing |
| polish · harden | `references/quality-gates.md` (danh sách polish / harden) | anti-patterns, design rules, UX writing |

Trước khi nghiệm thu: `references/quality-gates.md` và `accessibility.md`. Chưa có hướng thiết kế được duyệt → đưa lựa chọn từ `references/style-directions.md`, ghi lựa chọn vào `examples/DESIGN-CONTRACT.template.md`.

Đầu vào: mã frontend của dự án, token và tài liệu thiết kế của dự án. Đầu ra: thay đổi trong mã của dự án (trừ chế độ `audit`), báo cáo file, điểm đã kiểm, giới hạn. Skill không đổi cấu hình Claude toàn cục và không deploy.

## 3. Công nghệ dùng

| Thành phần | Chi tiết | Nguồn |
|---|---|---|
| Tài liệu skill | `SKILL.md` + 28 file `references/`, 11 file `patterns/`; tổng 71 file trong thư mục skill | `plugins/q-design/README.md` |
| Token mẫu (PROPOSED) | `tokens/`: `design-tokens.css` (biến CSS `--q-*`), `light.json`, `dark.json`, `semantic.json`, `motion.json`, `effects.json` / `effects.css`, `landing.css` | `tokens/` |
| Ví dụ | `examples/`: dashboard, landing, effects demo (HTML / CSS / JS), bộ điều khiển theme `theme.js` (sáng / tối / theo hệ thống, lưu `localStorage`), `Sidebar.tsx`, `integration.md` (gắn vào framework) | `examples/` |
| `ui_lint.py` | Linter tĩnh cho `.css .html .htm .jsx .tsx .js .mjs .ts`; Python (thư viện chuẩn: `argparse`, `os`, `re`, `sys`, `collections`); regex + bộ đọc CSS nhẹ, không phải trình duyệt | `scripts/ui_lint.py` |
| `contrast_gate.py` | Tính tỷ lệ tương phản sRGB (độ chói tương đối), có trộn alpha; thư viện chuẩn (`json`, `hashlib`, `re`, `argparse`) | `scripts/contrast_gate.py` |
| `render_check.py` | Mở file HTML cục bộ bằng Edge / Chrome không giao diện ở 375 / 768 / 1280 px, báo tràn ngang (R01) và lỗi script / tài nguyên (R02); thư viện chuẩn, không mạng | `scripts/render_check.py` |
| Python | 3.8 trở lên cho các script; skill vẫn dùng được khi không có Python | `plugins/q-design/docs/limitations.md` § 3 |
| Hook, mạng | Không có hook. Script không gọi mạng | README của gói |

## 4. Điểm xử lý đáng chú ý

- **Dự án trước, mẫu sau**: đọc `references/project-design-contract.md` trước khi đề xuất giá trị. Thiết kế đích đã duyệt thắng mọi giá trị mẫu. Giá trị trong `tokens/` và `examples/` đều là PROPOSED (đề xuất, không phải số đo).
- **`$ARGUMENTS` chỉ là phạm vi việc**, không phải quyền làm việc khác.
- **Nhãn bằng chứng**: mọi khẳng định ghi VERIFIED, OBSERVED, INFERRED, PROPOSED hoặc UNKNOWN. Tài liệu được đưa ghi VERIFIED vẫn chỉ là "VERIFIED được báo lại" cho đến khi đọc nguồn gốc (`references/project-design-contract.md`).
- **Ràng buộc cứng** (`SKILL.md`): không thay cả giao diện cho một sửa cục bộ; không đổi logic nghiệp vụ cho vừa ví dụ; dùng token ngữ nghĩa và hệ khoảng cách / bo góc của dự án; luôn có bề mặt đặc đọc được khi không có `backdrop-filter`; luôn có đường đi bằng bàn phím không cần hover; giảm chuyển động thì hoàn tất ngay; không dùng màu làm cách duy nhất báo trạng thái; không blur sau dữ liệu dày.
- **`ui_lint.py`, 25 quy tắc gợi ý** (QL01–QL25), in `file:dòng QLnn tên-quy-tắc: thông báo`. Ví dụ: `transition: all` (QL01), animate thuộc tính bố cục (QL02), bỏ `outline` mà không có `:focus-visible` (QL03), blur > 30px (QL05), animation thiếu xử lý `prefers-reduced-motion` (QL07), chữ < 12px (QL09), `100vh` không có `dvh` / `svh` (QL10), ô nhập chữ < 16px làm iOS Safari phóng to (QL11), chặn phóng to (QL13), ảnh lazy ở đầu trang (QL15), lắng nghe sự kiện `scroll` (QL19). QL22 đọc CSS và HTML / JSX của cùng một lần chạy để thấy ô nhập kế thừa cỡ chữ nhỏ từ lớp cha. Bỏ qua thư mục `node_modules`, `.git`, `dist`, `build`, `.next`, `coverage`, file `*.min.*`, `*.d.ts`. Tắt một kết quả bằng chú thích `ui-lint-ignore QLnn` trên cùng dòng hoặc dòng trên. Tùy chọn: `--list-rules`, `--warn-only`, `--ignore QL06,QL07`.
- **Cổng tương phản `contrast_gate.py`**: đầu vào JSON gồm `modes` (vai trò → màu `#RRGGBB` theo từng theme), `checks` (cặp chữ / nền + ngưỡng 1–21), tùy chọn `composites` (bề mặt có alpha trộn trên các nền, ví dụ `#000000` và `#FFFFFF`) và `requiredRoles`. Kết quả: `PASS`, `FAIL` hoặc `INCOMPLETE` (thiếu vai trò thì không đoán màu). Biên nhận có SHA-256 của file đầu vào và thời điểm tính (UTC); chỉ ghi file khi có `--output`. Mã thoát: 0 đạt, 1 có cặp trượt, 2 thiếu dữ liệu hoặc lỗi đầu vào. PASS chỉ phủ các cặp đã khai, không phải toàn bộ WCAG (`references/contrast-gate.md`).
- **Ngưỡng tham chiếu** (`references/contrast-gate.md`): chữ thường 4.5:1, chữ lớn đủ điều kiện 3:1, thành phần không phải chữ 3:1.
- **Cổng chất lượng** (`references/quality-gates.md`): chức năng giữ nguyên; so trước / sau cùng khung nhìn; trạng thái hover, focus, pressed, disabled, lỗi, rỗng; ma trận khung nhìn chính 2560×1440 đến 360×780; theme giữ sau khi tải lại; giảm chuyển động hiện nội dung cuối; thêm cổng riêng cho hiệu ứng (5 phương án dự phòng cho glass) và cho landing (phần tử LCP của hero không bị hiệu ứng chạm).
- **Thay đổi cấu trúc** giữ một mốc có thể quay lại và nêu cách hoàn tác.

## 5. Cài đặt

Cần: Claude Code. Python 3.8+ chỉ cần cho hai script.

**Cài riêng gói `q-design`** (`web`, `print` và các skill khác của gói đi cùng nhau):
1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén `qkit-v3.1.0.zip`; từ GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-design@qkit`
3. Mở phiên mới. Kiểm: gõ `/`, tìm `q-design:web`; gõ `/q-design:web audit <file css hoặc thư mục>` → Claude chạy `ui_lint.py` và liệt kê lỗi dạng `file:dòng QLnn`.

**Cài kiểu thư mục** (máy không dùng được plugin), từ thư mục gói: `python setup/install.py --target <dự án>` (chạy thử), thêm `--apply`. Tùy chọn khác: `--uninstall`, `--rollback <mã>`, `--list-backups`, `--adopt`, `--language vi|en|ja`. Bộ cài chép skill vào `.claude/skills/design-web/`, ghi tên thư mục vào dòng `name:` của `SKILL.md` đã cài, giữ bản ghi cài, bản sao lưu và bản chờ gộp trong `.design/`. Bộ cài đối chiếu SHA-256 từng file với `MANIFEST.json` trước khi ghi (lệch thì dừng), không sửa `CLAUDE.md` hay `settings.json`, không cần mạng.

**Cùng các gói khác**: gói không gọi, không import mã của gói nào. Khi có `q-write`, chữ trên giao diện do gói đó quyết. Token in của `print` sao từ bảng màu sáng của `web`; một test giữ hai bên bằng nhau.

**Gói portable (Windows x64)**: `qkit-v3.1.0-portable.zip` có Python 3.12 nhúng và zip của gói; `install-all.cmd --target <dự án> q-design` (chạy thử), thêm `--apply` (README gốc repo).

**Chuyển từ bản 1** (`setup/rename-map.json`): skill thiết kế web của bản 1 (tên skill, tên gói và thư mục cũ ghi trong bảng này) → skill `web` của gói `q-design`. Lệnh cũ không còn; dùng `/q-design:web` (cài thư mục: `/design-web`). Thư mục trạng thái `.webdesign/` → `.design/`. Tiền tố lớp CSS `q-fx-*` và biến `--q-*` giữ nguyên vì là tên trong mã của bạn.
- Thủ công: gỡ bản 1 bằng `python install.py --uninstall --apply` trong thư mục zip cũ, rồi cài mới bản 3.1.0.
- Tự động: lên 3.0.1 trước bằng `setup/migrate.py` của bản 3.0.1 (chuyển `.webdesign/` sang `.design/`), rồi lên 3.1.0 ([UPGRADING](../../../../UPGRADING.md)). Bản 3.1.0 không chuyển thẳng từ bản 1: `setup/migrate.py` của nó dừng và chưa ghi gì.

## 6. Cấu hình, giới hạn, xử lý sự cố, kiểm thử

### Cấu hình
Gói không có khóa riêng cho skill. `.qkit.json` ở gốc dự án: `mode` (giá trị `team` không đổi gì), `language` (chỉ là ngôn ngữ thông báo của bộ cài), `approver` (chưa dùng). Quy tắc thiết kế riêng của dự án nằm trong file hợp đồng thiết kế (`examples/DESIGN-CONTRACT.template.md`), không nằm trong cấu hình.

### Giới hạn (`plugins/q-design/docs/limitations.md`)
- Mọi token mẫu, giá trị hover / focus / pressed và mọi giá trị landing là PROPOSED. Giới hạn glass, blur, vòng lặp trong `references/performance.md` là điểm xuất phát INFERRED.
- Chỉ kiểm trong một khung Chromium trên máy để bàn. Chưa chạy: đo hiệu năng có giới hạn CPU, thiết bị thật, Safari, Firefox, audit trợ năng đầy đủ.
- `ui_lint.py` dùng regex, không chạy cascade CSS: có báo nhầm và bỏ sót (danh sách ở đầu file script). Chỉ đọc một phần Tailwind; không đọc template literal CSS-in-JS.
- `contrast_gate.py` chỉ kiểm các cặp màu khai trong file đầu vào.
- Chưa gọi `/q-design:web` qua Claude Code thật ở bản này; bộ cài kiểu thư mục mới thử trên Windows.

### Xử lý sự cố

| Hiện tượng | Cách xử lý |
|---|---|
| `ui_lint.py` thoát mã 2 | Sai cách dùng hoặc không có file đọc được |
| QL22 không báo dù ô nhập kế thừa chữ nhỏ | Đưa CSS và HTML / JSX vào cùng một lệnh |
| Báo nhầm có chủ đích (ví dụ orb blur lớn) | Thêm `ui-lint-ignore QLnn` trên dòng đó |
| `contrast_gate.py` ra `INCOMPLETE` | Thiếu vai trò màu bắt buộc; thêm giá trị từ hệ thống của dự án, không chọn màu cho tiện |
| Không có Python | Skill vẫn chạy; bỏ qua bước script và nói rõ trong báo cáo |

### Kiểm thử
Từ gốc repo:
- `python -B plugins/q-design/tests/test_ui_lint.py`: mỗi quy tắc QL01–QL25 có một đầu vào sai tối thiểu, tùy chọn và mã thoát, ví dụ và token đi kèm phải sạch, chạy thử `contrast_gate.py`, và red proof (bản `ui_lint.py` bị làm hỏng phải bị bắt).
- `python -B plugins/q-design/tests/test_skill_structure.py`: cấu trúc file của skill.
- `python -B plugins/q-design/tests/test_install.py`: bộ cài (chạy thử, ghi, gỡ, hoàn tác, adopt).
- `python tools/check.py`: mọi bước kiểm của repo. Câu thử kích hoạt: `plugins/q-design/evals/web.triggers.json`.
