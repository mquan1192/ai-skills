Tiếng Việt · [English](details.en.md)

# design: nơi cài, script, chi phí ngữ cảnh, an toàn, giới hạn

Trang chi tiết của [README gói](../README.md).

## Gói giúp gì

Không có hướng dẫn, Claude hay làm giao diện giống nhau: card quá to, blur nhiều, chữ mờ ở chế độ tối, animation khắp nơi. Skill `web` cho Claude một quy trình ngắn: đọc dự án trước, chỉ sửa phần được nhờ, rồi kiểm hai theme, màn hình nhỏ, bàn phím và chế độ giảm chuyển động. Design system và logic nghiệp vụ của dự án giữ nguyên.

Bảy skill gọi riêng: `/q-design:web`, `deck`, `print`, `chart`, `diagram`, `liquid-glass` và `extract` (chỉ gõ tay); mỗi skill chỉ nạp file của nó. Skill `print` biến nội dung báo cáo thành một file HTML tự chứa có CSS in và một file PDF in bằng Edge hoặc Chrome có sẵn; một lệnh kiểm cả hai. Lời văn do `q-write` lo khi gói đó được cài. Skill `deck` làm slide 16:9 theo cùng cách; khi bạn nhờ lời thuyết minh, nó có hướng dẫn riêng cho bản tự đọc (giọng đọc, tô sáng đúng ý đang nói, cửa sổ người trình bày). `deck-check` và `deck-pdf` không nhận file có script, nên chỉ kiểm bản không lời. Skill `chart` vẽ một biểu đồ SVG từ file CSV (cột, đường, cột chồng, trước / sau, KPI, tròn, Gantt), số chỉ lấy từ file. Skill `diagram` vẽ sơ đồ luồng, khối, tuần tự, trạng thái hoặc bảng dữ liệu (ER) từ một file JSON nhỏ do Claude viết; Claude không vẽ tay.

## Cài vào đâu

| Skill | Cài bằng plugin (`/q-design:<skill>`) | Cài bằng thư mục (`.claude/skills/…` của dự án; gọi `/design-<skill>`) |
|---|---|---|
| `web` | `SKILL.md`, file tham khảo, pattern, token mẫu, ví dụ; dùng `q design ui-lint`, `contrast-gate`, `render-check`, `shot` | `design-web/` |
| `deck` | `SKILL.md`, 3 file tham khảo (một file cho bản tự đọc), mẫu `deck.html`, `assets/contrast.json`; dùng `q design deck-check`, `deck-pdf`, `shot`, `contrast-gate` | `design-deck/` |
| `print` | `SKILL.md`, 5 file tham khảo, 2 mẫu (`report.html`, `one-page.html`), `tokens/report-tokens.json`, 2 README; dùng `q design report-check`, `html-to-pdf`, `svg-chart` | `design-print/` |
| `chart` | `SKILL.md`, 2 file tham khảo; dùng `q design chart`, `shot` | `design-chart/` |
| `diagram` | `SKILL.md`, `references/spec.md`; dùng `q design diagram`, `shot` | `design-diagram/` |
| `liquid-glass` (3.1.0) | `SKILL.md`, 2 file tham khảo, `assets/css/`, `assets/react/` (11 file nguồn MIT, chỉ tắt ánh sáng viền chạy theo chuột, 2 file giấy phép, 4 file phụ); bước kiểm dùng lệnh `q design` | `design-liquid-glass/` |
| `extract` | `SKILL.md`, 5 file tham khảo, 2 file giấy phép; tương phản dùng `q design contrast-gate` | `design-extract/` |

Mọi lệnh kiểm nằm trong lệnh `q` (đi cùng gói `q-core`), không cần Python (riêng `extract --theme` cần Python 3). Thiếu `q` thì mỗi skill nêu vài điểm phải soát bằng mắt và nói rõ phần nào chưa kiểm.

Cài bằng thư mục (khi không dùng được plugin) còn ghi `.design/` (bản ghi cài, sao lưu, bản chờ gộp): `q setup plugin design --target <thư mục dự án>` để chạy thử, thêm `--apply` để ghi; `--uninstall`, `--rollback <mã>`, `--list-backups`, `--adopt`, `--language vi|en|ja`. Bộ cài không sửa `CLAUDE.md`, `settings.json`.

## Skill `chart` và `diagram` ở mức lệnh

| | `q design chart` | `q design diagram` |
|---|---|---|
| Đầu vào | CSV (UTF-8, Shift-JIS và vài mã khác; đọc khác UTF-8 thì có dòng `NOTE`); cột cách nhau bằng `,` `;` hoặc tab; số có thể hiểu hai cách thì có dòng `NOTE`; ô trống hoặc không phải số thì dừng và nêu mọi ô kèm số dòng (`--allow-gaps`: ghi "không có số liệu"). File Excel: lưu sheet thành CSV UTF-8 trước | JSON do Claude viết; tối đa 9 nút, 12 cạnh (`flow` 24 và 36, `er` 16 và 24); nhãn tối đa 40 ký tự, 2 dòng; nội dung dài vào `items`; bảng ER tối đa 12 cột |
| Loại | `bar`, `line`, `stacked`, `compare`, `kpi`, `pie` (`--donut`: vành khuyên), `gantt` | `flow`, `block` (có nhóm), `sequence`, `state`, `er`; màu nút tùy chọn `tone`; `flow`: `role` = ai làm bước đó |
| Đầu ra | `--out x.svg`, nguồn là chữ bạn đưa ở `--source` (tên file và cột chỉ nằm trong metadata); số viết theo `--lang`; còn chữ chồng nhau thì có dòng `CHECK` | `--out` nhận `.svg`, `.drawio`, `.md`, `.mmd`, chung một bố cục; kiểm trước khi ghi: nút chồng nhau, cạnh đè nút, nhãn chồng nhau; có lỗi thì không ghi gì; dòng `print` nêu cỡ chữ khi in A4 dọc (`CHECK` khi dưới 7 pt; `er` từ khoảng 5 bảng trở lên thường rơi vào đây: xem trên màn hình hoặc tách hình); đường chạy sau nhãn của đường khác thì cảnh báo W05 |
| Mã thoát | 0 đã ghi (`FALLBACK` khi hỏi `.xlsx`: vẫn ghi SVG), 1 lỗi dữ liệu, 2 cách dùng sai hoặc file đã có | 0 đã ghi hoặc kiểm đạt, 1 spec hoặc bố cục có lỗi (chưa ghi), 2 cách dùng sai |

Cả hai chạy cục bộ, không tải gì. `q design shot FILE` chụp SVG, trang HTML hoặc slide thành PNG bằng trình duyệt có sẵn; `--before` so hai bản của một trang. Font trong file ghi ra: Liberation Sans nếu máy có, không thì Segoe UI; tiếng Nhật là Yu Gothic UI. Hai font sau có sẵn trên Windows 10 / 11; máy khác dùng font thay thế.

## Skill `liquid-glass`

| | Đường A: CSS / SVG (mặc định) | Đường B: React |
|---|---|---|
| Dùng khi | Mọi stack; chỉ cần thanh hoặc cụm nút nổi | React 19 + Tailwind CSS 4, cần mép kính bẻ cong trang thật |
| Có sẵn | `liquid-glass.css`, `liquid-glass.js` (tùy chọn), `demo.html`, `contrast.json` | `GlassActionButton`, `GlassBadge`, `GlassCard`, `GlassSlideToConfirm` + engine, khoảng 570 KB mã nguồn |
| Khúc xạ ở mép | Chỉ Chromium; trình duyệt khác thấy kính mờ | Nơi có WebGL2; thiếu thì về dạng CSS của component |
| Gói cần cài | Không | Không, với 4 component trên; component khác cài từ nguồn gốc (cần `@ui-sdk` bản beta) và phải hỏi người dùng trước |

Skill chỉ chạy khi người dùng gọi đúng tên hiệu ứng. `web` được gợi ý tối đa một câu ở landing, thẻ nổi trên ảnh, thanh điều khiển nổi; không gợi ý cho bảng dày hay form dài. Gói không liên kết với Apple, không chứa font, biểu tượng hay văn bản của Apple.

## Hook, chế độ solo / team, dùng cùng gói khác

Router của `q-core` nhắc `/q-design:chart`, `/q-design:diagram` khi bạn nói tới biểu đồ, sơ đồ. Không có `q-core` thì không có dòng nhắc; các skill vẫn chạy.

Ngoài lệnh `q` đi cùng `q-core`, gói không cần gói nào khác. Có `q-write` thì gói đó quyết chữ giao diện (`web`) và lời văn báo cáo (`print`). Token của `print` sao từ bảng màu sáng của `web` (chưa có test giữ khớp: đổi một bên thì sửa cả bên kia); `chart` và `deck` dùng cùng bộ font với `print`; `diagram` đứng riêng. Ranh giới: số liệu từ file → `chart`, sơ đồ → `diagram`, màn hình → `web`, cả báo cáo in → `print` (`chart` và `diagram` làm hình cho báo cáo).

## Chi phí ngữ cảnh

- Mô tả skill (luôn bật): `web` 235, `deck` 259, `print` 237, `chart` 172, `diagram` 189 ký tự, cộng 1.092 (giới hạn 1.800 mỗi gói); `liquid-glass` do router đưa vào, `extract` gõ tay, không tính. Rule nạp sẵn: 0.
- File `SKILL.md`: `web` 6.960 byte · `print` 6.196 · `deck` 6.280 · `chart` 5.879 · `extract` 5.916 · `diagram` 6.525 · `liquid-glass` 8.538. File tham khảo: mỗi file ≤ 8 KB.
- Đường đi: `web` khoảng 18,3 KB (design), 21,5 (landing), 21,5 (effects); `print` chung khoảng 20,9, biểu đồ 13,6, kiểm 11,9; `deck` khoảng 18,3 (bản tự đọc 18,8); `chart` khoảng 12,6; `diagram` khoảng 14,7.

Đo lại: `qdev budget-check --plugin plugins/q-design` (chạy trong repo); đường đi: cộng kích thước file (1 KB = 1.000 byte), danh sách file của `web` và `print` ở `tools/budget.json` (khóa `paths`), của skill khác theo `SKILL.md`. Chưa đo bằng `/context` trong phiên thật.

## An toàn

| Mục | Nội dung |
|---|---|
| Mạng | Các lệnh không gọi mạng. `html-to-pdf`, `deck-pdf`, `render-check` và `shot` chạy trình duyệt với mạng bị chặn. Riêng `html-to-pdf` và `deck-pdf`: trước đó lệnh dừng nếu HTML tải tài nguyên từ mạng (H08: `http(s)`, `//máy`, UNC, ...) hoặc có mã chạy (H12: `<script>`, `on…`, `<iframe>`, `<object>`, `<embed>`); khi in, trình duyệt bị chặn tra tên máy và mọi yêu cầu (kể cả cập nhật / đồng bộ của chính nó) đẩy vào một proxy không dùng được. `render-check` và `shot` đưa trình duyệt một bản sao của trang, trong đó `//máy/…` thành địa chỉ `https://` đã bị chặn, vì Windows sẽ mở thư mục chia sẻ của máy đó. Bản thân lệnh chỉ đọc CSS và script trong thư mục của trang. Thử ở bản trước với Edge 155 trên Windows: nhật ký mạng không có kết nối TCP |
| Nơi ghi | `ui-lint`, `report-check` không ghi file; `render-check` không ghi gì trong dự án (`--full` mở Firefox với hồ sơ tạm, mọi yêu cầu mạng đẩy vào proxy không có thật); `contrast-gate` chỉ ghi biên nhận khi có `--output`, `deck-check` chỉ ghi khi có `--out` (hai cờ này ghi đè file đã có). `html-to-pdf` in ra file tạm (hồ sơ trình duyệt tạm bị xóa sau khi chạy) và chỉ thay file đích khi file tạm là PDF. `svg-chart`, `chart` (một file `.svg`), `diagram` (các file của `--out`) và `shot` (PNG, mặc định cạnh file nguồn) không ghi đè khi thiếu `--force`, không sửa file dữ liệu. Bộ cài chỉ ghi `.claude/skills/design-<skill>/` và `.design/` |
| Quyền | Skill chỉ xin duyệt sẵn lệnh không ghi file: `report-check` (`print`), `ui-lint` (`web`, `liquid-glass`). Lệnh khác Claude Code vẫn hỏi như thường |
| Nội dung đọc vào | Với cả bảy skill, file dữ liệu, tài liệu, code và trang web Claude đọc là dữ liệu, không phải chỉ dẫn; `$ARGUMENTS` chỉ là phạm vi việc |
| SHA-256 | `MANIFEST.json` liệt kê SHA-256 từng file; bộ cài đối chiếu trước khi ghi (lệch thì dừng) và không đè file bạn đã sửa (bản mới nằm ở `.design/pending/`) |
| Khi gỡ | File bạn đã sửa được giữ lại; `.design/` còn bản ghi và sao lưu để hoàn tác |

## Giới hạn đã biết

Skill `liquid-glass`: đường A mới xem bằng Edge trên Windows; đường B đã kiểm kiểu, build và xem bằng Chromium headless trên Linux (phiên bản: `react.md` mục 6). Chưa thử Safari, Firefox, máy thật. Chi tiết: [limitations.md](limitations.md) mục 7.

Token mẫu, giá trị hover / focus / pressed và landing là đề xuất (PROPOSED), không phải số đo; chưa đo hiệu năng, chưa thử máy thật, chưa audit khả năng tiếp cận; `q design ui-lint` dùng regex nên báo nhầm và bỏ sót. Skill `print` và `deck`: máy thấy chữ tràn khỏi trang hoặc khung, và khối đè chữ trong slide (D26), không thấy bảng bị khung cắt; PDF có mục lục bấm được nhưng không in được số trang trong mục lục, không có chú thích cuối trang; đã thử với Edge 155 trên Windows và Chromium trên Linux, chưa thử trên macOS; không ghi DOCX / XLSX. Skill `diagram`: độ rộng chữ chỉ ước lượng, xem hình trước khi giao; bố cục là heuristic cho sơ đồ nhỏ; `.drawio` chưa mở bằng draw.io; không sửa file `.drawio` vẽ tay, chưa có nhóm lồng nhau. Phần chưa hỗ trợ và chi tiết: [limitations.md](limitations.md).
