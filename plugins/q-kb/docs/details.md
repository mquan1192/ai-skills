Tiếng Việt · [English](details.en.md)

# kb: chi tiết kỹ thuật

Trang này giữ phần chi tiết của [README gói](../README.md): nơi ghi, cấu hình đầy đủ, công cụ chỉ mục, code-map, hook, chế độ team, nâng cấp, an toàn và giới hạn. Đường dẫn tính từ thư mục gói (`plugins/q-kb/`), trừ khi ghi rõ là trong dự án.

## Cài, cập nhật, gỡ: thêm chi tiết

- Cập nhật: `/plugin marketplace update qkit`, hoặc bật tự cập nhật cho `qkit` trong `/plugin` (mặc định tắt).
- Cài kiểu thư mục (không plugin): giải nén bộ Q Kit rồi chạy `<thư mục bộ>/plugins/q-core/bin/q setup plugin kb --target <dự án>` (chạy thử), thêm `--apply` để ghi. Lệnh cài chép luôn `q` vào `.claude/qkit/bin/`; thêm thư mục này vào PATH để skill gọi được `q`. Mỗi gói chỉ cài một cách; cài cả hai sẽ có hai bản trùng nhau (`q doctor` báo).
- Cần: Claude Code; lệnh `q`, một chương trình có sẵn SQLite, cho Windows x64 và Linux x64 (chưa có bản cho macOS và Linux arm64: ở lại 3.1.0); `bash` (Git Bash trên Windows) cho hook. Cài bằng plugin thì `q` đi kèm `q-core`, và Claude Code chỉ đưa nó vào PATH của shell do Claude Code mở: trong terminal của bạn, dùng đường dẫn đầy đủ như trên. Thiếu `q` thì hook im lặng, skill làm theo các dòng "Without q".
- Gỡ: trước hết gỡ phần đã đặt vào dự án, `q setup plugin kb --target . --init-data --uninstall` (chạy thử, rồi `--apply`; cài kiểu thư mục thì bỏ `--init-data`), sau đó `/plugin uninstall q-kb@qkit`. Trang KB trong `kb/`, `kb.config.json` và `.qkb/config.json` được giữ.

## Cài vào đâu

| Nơi ghi | Nội dung |
|---|---|
| Thư mục plugin (Claude Code quản lý) | 4 skill `q-kb:search`, `q-kb:update`, `q-kb:index`, `q-kb:request`; khai báo hook; mẫu trang |
| `.qkb/engine/` | Mẫu trang, mẫu yêu cầu, chính sách mặc định, bảng thuật ngữ chung; không có chương trình (công cụ chỉ mục nằm trong `q`, phiên bản engine 2.1.0-e3, khác số của gói) |
| `.qkb/config.json` · `.qkb/.gitignore` | Phạm vi chỉ mục (`kb/`, `projects/`) và front matter mỗi loại trang cần · bỏ qua chỉ mục, bản sao lưu, dữ liệu riêng máy |
| `.qkb/install-record.json` · `.qkb/backup/` | Bản ghi cài (SHA-256 từng file) · bản sao lưu trước mỗi lần ghi |
| `kb.config.json` | Cấu hình của gói (bảng dưới) |
| `kb/` | Trang KB của bạn; `/q-kb:update` tạo, bộ cài không bao giờ ghi |
| `.qkb/work/` | `requests/`, `locks/`, `staging/` của quy trình ghi |
| `.qkb/local/` | Riêng máy, không chia sẻ: phạm vi đã lưu, trạng thái nhắc của hook, dấu người quản lý KB |
| Cài kiểu thư mục (không plugin) | Thêm `.claude/skills/kb-*/`, `.claude/qkit/bin/` (chương trình `q`) và mục hook trong `.claude/settings.json` |

Plugin cài theo tài khoản người dùng (mặc định của Claude Code), nên có mặt ở mọi dự án; cấu hình và dữ liệu thì nằm trong từng dự án, và hook im lặng ở dự án chưa có `.qkb/`. Với plugin, skill tự gọi lệnh cài với `--init-data` (chỉ đặt cấu hình và mẫu).

## Cấu hình

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `mode` | `solo` | `solo`: một người ghi bằng `/q-kb:update`. `team`: một người quản lý KB ghi, người khác gửi `/q-kb:request` |
| `language` | `auto` | Ngôn ngữ trả lời và câu nhắc; `auto` theo ngôn ngữ bạn viết, không rõ thì tiếng Việt |
| `approver` | `user` | Người duyệt các bước rủi ro |
| `kb_root` · `projects_root` | `kb` · `projects` | Thư mục trang KB · thư mục nguồn gốc (`<dự án>/<phần>/docs/`, `src/`) |
| `qkb_command` | `q kb` | Lệnh chạy công cụ chỉ mục. Lệnh Python còn lại từ 3.x được thay khi chạy lại lệnh cài; `q doctor` báo khi lệnh không chạy được |
| `languages.kb_content` | ngôn ngữ chọn lúc cài; `auto`: `en` | Ngôn ngữ viết trang KB. Cấu hình có sẵn giữ giá trị của nó |
| `search.read_paths` · `document_folders` | `["kb/"]` · không có | Nơi được tra; dự án có sẵn tài liệu thì thêm các thư mục đó, xem [Tài liệu có sẵn](#tài-liệu-có-sẵn) · thư mục nguồn chờ nạp (`--docs kb`) |
| `policy_file` · `glossary_files` | trống | Quy định riêng của dự án (chỉ thêm, không nới quy tắc mặc định) · bảng thuật ngữ, cả skill và công cụ chỉ mục cùng đọc. Tiêu đề cột được nhận: `en`, English, Term; `ja`, Japanese, 日本語; `vi`, VN, Vietnamese, Tiếng Việt (không phân biệt hoa thường); bảng cần ít nhất hai ngôn ngữ. Đổi tên được nhận bằng khóa `glossary_columns` trong `.qkb/config.json` (thay cả bảng mặc định) |
| `project_scopes` · `default_scope` | `{}` · `all` | Phạm vi tra có tên · phạm vi mặc định; thư mục `<dự án>/<phần>` tự là một phạm vi |
| `manager_folder` | trống | Cài kiểu thư mục, chế độ `team`: thư mục nhận skill `kb-update`. Đặt bằng `--manager-folder` của `q setup plugin kb`, `q setup plan` hoặc `q setup apply` |
| `skip_skills` | trống | Danh sách skill (`search`, `update`, `index`, `request`) mà bộ cài kiểu thư mục không chép, vì dự án có skill riêng; ví dụ `["request"]`. Dòng nhắc đầu phiên khi đó không nêu `/q-kb:update` hoặc `/q-kb:request` đã bỏ |
| `codemap` | trống | Danh sách cây mã nguồn cho `/q-kb:update codemap` (cùng cấu trúc file targets; xem `skills/update/references/codemap.md`). Không bắt buộc: có thể đưa một cây qua tham số dòng lệnh |
| `hooks.mode` · `hooks.route` | `on` · `true` | `on` / `observe` (chỉ ghi log) / `off` · bật tắt nhắc tra KB |

Khóa chung `mode`, `language`, `approver` cũng đọc được từ `.qkit.json` ở gốc dự án.

### Tài liệu có sẵn

Bộ cài tìm các thư mục tài liệu của dự án (`docs`, `doc`, `wiki`, `specs`, `adr`, `tài liệu`, `tai-lieu`, `ドキュメント`, `資料`, …, sâu tối đa 4 cấp, có file `.md`) và nêu hai cách:

- `--docs direct` (khuyên dùng, và là mặc định của bản cài mới): chỉ mục đọc thẳng các thư mục đó và `README.md` ở gốc; không chép, không viết lại. `kb/` chỉ để ghi điều chưa có trong tài liệu nào.
- `--docs kb`: các thư mục đó là nguồn; `/q-kb:update ingest` viết thành trang trong `kb/`, `q kb changes` liệt kê file chưa nạp.

Bản cài đã có, hoặc `kb/` đã có trang, thì giữ nguyên cho tới khi bạn thêm `--docs`. Đổi cách sau này: chạy lại `q setup plugin kb --target . --init-data` với `--docs` kia, rồi `q kb update`; trong file cấu hình bạn đã sửa, chỉ các khóa của lựa chọn này đổi; file không đọc được thì lệnh dừng và nói rõ là chưa áp dụng. File Word, Excel, PDF không tra thẳng được. Hook đầu phiên chỉ theo dõi `kb/`: sửa tài liệu dùng trực tiếp thì chạy `q kb update` (`q-kb:search` cũng tự báo khi chỉ mục cũ).

## Công cụ chỉ mục: tra, `q kb changes`, giới hạn đầu ra

- `q kb search` và `q kb query` trả lời dạng tóm tắt trước: một dòng ghi số kết quả và kết quả tốt nhất khớp bao nhiêu từ của câu hỏi (`match: 2 of 3 terms`), mỗi kết quả một dòng, rồi các dòng `next:` ghi lệnh cần chạy (`qkb read <mã mục>`, chạy thành `q kb read …`). `--format json` thêm hai khóa `summary` và `next`. Nội dung `next` chỉ ghép từ mã mục và tham số của người gọi, không lấy từ chữ trong KB. Skill chỉ chạy các dòng `next:` mà công cụ in ra.
- Câu hỏi tiếng Nhật được tách thành từ, nên `棚卸の実施` cũng tìm ra trang viết `棚卸は月末に実施する`.
- Lệnh tra từ chối `--max-chars` lớn hơn 30.000.
- Đứng ở thư mục con vẫn chạy được: không có `--root` và thư mục hiện tại không có `.qkb/` thì `q kb` dùng thư mục cha gần nhất có `.qkb/config.json`, tìm ngược tới gốc ổ đĩa (không dừng ở gốc repo git); không thấy thì dùng thư mục hiện tại. `--root` và `init` không tìm ngược. Đường dẫn gõ làm tham số được đọc từ gốc dự án, không từ thư mục con. `codemap`, `scaffold`, `scope` không tìm ngược.
- `q kb changes [--deep]` chỉ đọc: liệt kê file mới, đã đổi và đã xóa, dựa trên mã băm file mà chỉ mục đã giữ, và nguồn mà chưa `_sources.md` nào nêu tên (`not ingested`: file trong `docs/`, cây trong `src/`, file của `document_folders`). `q-kb:update` chỉ đọc các file này (`references/ingest.md` mục 3). `--deep` băm mọi file.
- Đọc được file UTF-8, UTF-16, Shift_JIS, EUC-JP và ISO-2022-JP. File không đọc được có tên trong `skipped` của `status`, `update` và `changes`; `.qkbignore` để loại những file bạn không muốn đưa vào chỉ mục.
- `q kb verify` còn cảnh báo khóa và mật khẩu trong trang (`secret_like`: file và dòng, không in giá trị), trang quá ngày `review_by` (`review_overdue`), thiếu front matter, bảng thuật ngữ không dùng được (`glossary_empty`, `glossary_column`). Cảnh báo không đổi mã thoát.
- Đặt `"skip_secrets": true` trong `.qkb/config.json` thì mục có khóa hoặc mật khẩu không vào chỉ mục.
- `q doctor --root .` chỉ đọc, có `--json`. Lệnh kiểm cấu hình dự án và chính chương trình `q` (SHA-256, có `q` khác đứng trước trong PATH không); so phần đã cài trong `.qkb/` với plugin; liệt kê các liên kết mềm giữa các plugin đang có hiệu lực trong dự án.

## Code-map (`q kb codemap`)

Nằm trong `q`, không dùng mạng, chỉ đọc cây mã nguồn. Đọc C / C++ / Qt, C#, Rust, Go, Java, Kotlin, PHP, Python, TypeScript / JavaScript, PowerShell bằng quét tĩnh (không cần compiler); mã ngôn ngữ khác được liệt kê là "chưa đọc", không đoán. Nội dung chuỗi ký tự không đi vào kết quả. Kết quả là trang trong `code-map/` và `symbols.json`; mọi liên kết trỏ vào tiêu đề `#` mà engine tính, nên `q kb verify --links` không báo lỗi. Cách dùng: `skills/update/references/codemap.md`.

- `q kb codemap build` cập nhật theo dấu vân tay file: chỉ mục giữ một SHA-256 cho mỗi file nguồn, file không đổi không bị đọc lại, trang chỉ được ghi khi nội dung đổi; `--full` đọc lại tất cả. Kết quả cho biết bao nhiêu file đã đổi, mới thêm hoặc đã xóa, bao nhiêu trang đã ghi, rồi in các dòng `next:`; `--json` cho cùng kết quả.
- `q kb codemap worksheet` gom dữ kiện của từng file nguồn (lớp, hàm, import / include, route) vào một bảng làm việc JSON. Mô hình chỉ điền các trường `description`, không mở file nguồn; `q kb codemap build --descriptions <bảng>` đưa mô tả lên trang. Mô tả của file đã đổi từ lúc điền thì không dùng (`q kb codemap worksheet --merge <bảng cũ>` giữ các mô tả còn lại); chữ mô tả được thoát ký tự như dữ liệu thường; dữ kiện bị sửa thì bị từ chối.

## Code trong chỉ mục (`q kb brief`)

`q kb update` đọc thêm hàm, kiểu, chú thích và nơi gọi của C / C++ / Qt, C#, Rust, Go, Java, Kotlin, PHP, Python, TypeScript / JavaScript, PowerShell. Không cần compiler, không dùng mạng.

- `q kb brief <file | thư mục/ | hàm>` cho biết nơi dùng, test liên quan và trang KB nói về đoạn đó, quyết định và rủi ro đứng trước. `q kb brief --diff` làm vậy cho mọi hàm, kiểu, hằng số vừa sửa so với `git HEAD`; `--base` nhận một commit hoặc dạng `A..HEAD`.
- Mỗi nơi dùng ghi mức tin cậy. `sure`: khi đối chiếu với compiler, ít nhất 95 trên 100 nơi là đúng (Rust, Go, Java, PHP, TypeScript / JavaScript, Python). `likely`: hàm duy nhất hợp, hoặc biến mang tên của kiểu (`fileStore.save` là `FileStore.save`), chưa có bằng chứng; đây là mức cao nhất của C / C++, C#, Kotlin, PowerShell. Nơi chỉ trùng tên thì chỉ đếm.
- `same contract` liệt kê interface, trait, lớp cha và kiểu khác cùng buộc phải giữ chữ ký của hàm; đổi chữ ký thì phải sửa cả những chỗ này. Với Go, công cụ so tên hàm, số tham số và số kết quả, không so kiểu.
- `also in N file(s), as a word only` đếm file có chứa tên đó mà không có lời gọi nào lần theo được: kiểu trong chữ ký, hằng số, hàm được truyền đi, hoặc chỉ là chú thích. Trang có gọi code mà không nằm trong chỉ mục cũng được dò (`.vue`, `.svelte`, `.html`, `.jsp`, `.twig`, `.cshtml` …). Mở xem trước khi đổi tên hay xóa.
- Không thấy nơi dùng không có nghĩa là không ai dùng: gọi qua reflection, cấu hình hay từ repo khác thì công cụ không thấy.
- Vài lời gọi chỉ được đếm hoặc nhắc: gọi trên thứ mà kiểu của thư viện trả về (`orders.get(1).pay()`) tính là chỉ trùng tên; dòng `note:` nhắc rằng toán tử Kotlin hoặc `getTitle()` của Java còn được dùng mà không ghi tên hàm.
- File đang gộp dở (còn dấu xung đột) chỉ được đọc theo phía thứ nhất, và `brief --diff` nêu tên file đó.
- `q kb search` in thêm dòng `code:` cho hàm có tên, chữ ký, chú thích hoặc thân hàm hợp câu hỏi. Hỏi theo tên thì gần như luôn ra; hỏi bằng mô tả thì khoảng 6 trên 10 câu có hàm đúng trong năm dòng đầu (57 câu thử trên hai repo), nên vẫn cần grep. Từ khóa tiếng Anh ra tốt hơn câu dài.
- Không cần phần này: `"skip_code_index": true` trong `.qkb/config.json`.

## Bản đồ dự án (beta, `q kb overview`)

Một trang HTML để hiểu cả dự án lớn, mở bằng trình duyệt, không cần mạng. Nhờ Claude: "làm trang bản đồ dự án". Trang có:

- **Bản đồ**: mỗi ô là một phần (gói hoặc thư mục), các phần thường dùng phần ở tầng dưới. Bấm vào ô để hiện đường nối của riêng ô đó và xem phần đó làm gì, dùng ai, ai dùng nó, file chính, hàm được dùng nhiều, test, tài liệu nói về nó.
- **Luồng chạy**: từng bước của một việc, mỗi bước trỏ tới file và dòng.
- **Lộ trình đọc**: nên đọc file nào trước và vì sao; dấu đã đọc nhớ trên máy bạn.
- **Chỗ chưa có tài liệu**: thư mục code chưa trang nào nói tới, nơi được dùng nhiều đứng trước.

Số liệu và liên kết do lệnh tính từ chỉ mục và file khai báo gói (`Cargo.toml`, `package.json`, `go.mod`, `pom.xml`, `build.gradle`, `pyproject.toml`, `composer.json`, `.csproj`). Câu tóm tắt, luồng chạy và lộ trình đọc do Claude viết vào `.qkb/overview.json`; file này nên đưa vào git để lần sau chỉ sửa chỗ đã đổi. Chạy lại lệnh thì số dòng được tính lại, và file hay hàm không còn nữa được báo ra.

Giới hạn của bản beta: liên kết đọc từ chữ trong code nên có thể sót, nét đứt là đoán theo tên; lời gọi qua mạng, qua cấu hình hoặc từ repo khác không thấy. Tối đa 80 phần có code, các gói nhỏ nhất gom vào một ô. Trang chứa tên file, tên hàm và câu đầu của tài liệu, chú thích; thứ trông như mật khẩu hay khóa luôn được che, nhưng vẫn nên xem lại trước khi gửi ra ngoài.

## Câu hỏi mẫu, dấu nguồn và việc còn thiếu

- **Câu hỏi mẫu**: dòng ẩn `<!-- kb-ask: … -->` dưới tiêu đề ghi những câu mà mục đó trả lời, `<!-- kb-words: … -->` ghi tên gọi khác. Chỉ dùng để tìm, không lệnh nào in ra. `/q-kb:update` viết chúng cho trang mới; `/q-kb:update asks` thêm cho trang cũ. Trên bộ 120 câu của repo, mục đúng đứng đầu tăng từ 84 lên 102 câu.
- **Dấu nguồn**: sau khi phát hành, `q kb stamp` lưu mã băm của từng nguồn mà trang dẫn. `q kb verify` sau đó báo nguồn nào chỉ dời chỗ, nguồn nào đã đổi hoặc mất, và câu trích nguyên văn nào không còn trong nguồn.
- **Việc còn thiếu**: `q kb pending` liệt kê thư mục code chưa có trang, thư mục được dùng nhiều đứng trước, và trang có nguồn đã đổi. Lệnh chỉ đọc; ghi trang vẫn là việc bạn gõ `/q-kb:update`.

## Hook

| Sự kiện | Khi nào in | Số ký tự tối đa | Cách tắt |
|---|---|---|---|
| SessionStart (`startup`, `clear`, `compact`, `fork`), `q hook kb-session` | Chỉ khi chỉ mục cũ hoặc chưa có, có nguồn mới chưa nạp, hoặc có yêu cầu đang mở | 200, một dòng | `hooks.mode: "off"` |
| UserPromptSubmit (router `q-core`, mục `kb-first`) | Câu hỏi nhắc tên dự án / phần của KB, mã vấn đề hoặc từ khóa đã khai; mỗi lượt tối đa 1 dòng của cả bộ | 200 | Mặc định tắt; bật bằng `q auto on kb-first`. Tắt riêng một dự án: `hooks.route: false` |
| PostToolUse (Bash) (router `q-core`, mục `kb-fresh`) | Vừa giải nén zip vào thư mục nguồn: nhắc `/q-kb:update` | 200 | tắt khóa `kb-fresh` |
| PostToolUse (`Read`, ghi file) (router `q-core`, mục `kb-code`) | Mở file code mà KB có quyết định, rủi ro, hoặc nhiều file dùng: nhắc `q kb brief`; mỗi file một lần, tối đa ba file mỗi ngữ cảnh | 200 | `q auto off kb-code` |
| PreToolUse / PostToolUse (`q hook kb-guard`) | Tắt mặc định. Bật bằng `q setup plugin kb --target . --init-data --guard`: nhắc khi Grep cả KB, khi liên kết hỏng tăng; mỗi loại 1 lần mỗi phiên | 160 | Cài lại với `--no-guard` |

Nhắc tra KB (mục `kb-first`) chỉ chạy với câu hỏi không mở đầu bằng `/` và đủ dài (`hooks.route_min_chars`, mặc định 8 ký tự). Hook không chặn, không sửa lệnh, lỗi thì thoát 0 và không in gì. Router nằm trong `q-core`; xem [Tự động nhắc skill](../../../docs/guide/auto.md). Cài kiểu thư mục mà không có `q-core` thì `q hook kb-route` được đăng ký để nhắc việc này, tối đa một lần mỗi phiên.

## Chế độ solo / team, dùng cùng gói khác

- Solo (mặc định): một người, một lệnh `/q-kb:update`. Không có rào giữa các phiên: hai phiên cùng ghi có thể đè nhau.
- Team: `q setup plugin kb --target . --init-data --mode team --apply` ghi `mode: team`. Người khác gửi yêu cầu bằng `/q-kb:request` (chỉ gọi tay; cài kiểu thư mục thì chỉ chép skill này ở chế độ team). Người quản lý KB chạy thêm `--manager` trên máy mình; `/q-kb:update` chỉ ghi ở máy có dấu này.
- Gói cần `q-core` để có lệnh `q`, không cần gói nào khác. Dùng cùng `q-write`: trỏ khóa `glossary` của gói đó vào một bảng thuật ngữ trong `kb/` để hai gói dùng chung thuật ngữ.

## Chi phí ngữ cảnh

| Lớp | Luôn bật | Khi kích hoạt | Cách đo lại |
|---|---|---|---|
| Mô tả skill | 521 ký tự (`q-kb:search` 260, `q-kb:index` 261); `q-kb:update` (365) và `q-kb:request` (287) chỉ gọi tay nên không nằm trong ngữ cảnh; trần 1.800 áp cho phần luôn bật | 0 | `qdev budget-check --plugin plugins/q-kb` (chạy trong repo) |
| Rule nạp sẵn | 0 (bản v1: 921 byte) | 0 | như trên |
| Hook | 0 khi không có gì để báo | ≤ 200 ký tự lúc mở phiên; ≤ 200 ký tự mỗi lượt (router `q-core`) | `cargo test -p qhook` (trong `rust/`) |
| File skill (`SKILL.md`) | 0 | `q-kb:search` 8.089 byte · `q-kb:update` 6.835 byte · `q-kb:index` 5.745 byte · `q-kb:request` 2.899 byte; 8 file tham chiếu của `q-kb:update` từ 1.225 đến 7.958 byte, chỉ đọc file của chế độ đang chạy | `wc -c` |

## Nâng cấp và chuyển từ tên cũ

Từ 4.2 trở về trước: khi `q kb status` báo `STALE` kèm `link_rules_old` hoặc `code_index_old`, chạy `q kb update` một lần; lệnh này xóa các liên kết hỏng giả từ tên file trong backtick và đọc hàm trong code vào chỉ mục. Từ 3.x: sau khi nâng cấp, chạy `q kb update` một lần; dạng chữ trong chỉ mục đã đổi, và `q kb status` báo `STALE` cho tới lúc đó (`text_format_old`). Chỉ mục không dùng chung giữa các máy: máy còn ở 3.x vẫn chạy với chỉ mục của nó và cần `q kb update` riêng khi được nâng cấp. `.qkb/config.json` từ 3.x giữ `languages.kb_content` là `en`; KB có trang tiếng Việt thì đổi thành `mixed` trước khi chạy `q kb update`, vì `en` tắt phần xếp hạng theo dấu.

Từ 2.2.0 mọi gói của repo dùng chung một số phiên bản (`metadata.version` trong `.claude-plugin/marketplace.json`), nên `kb` lên 2.2.0 cùng các gói khác.

Bảng tên cũ → mới: `shared/rename-map.json` (dòng có gói `kb` hoặc `*`). Tóm tắt:

- Skill tra cứu cũ → `q-kb:search`. Bốn skill ghi cũ và bí danh của chúng → một skill `q-kb:update` với chế độ `ingest`, `add`, `publish`.
- Skill engine cũ → `q-kb:index`; script engine → lệnh `q kb`. Skill gửi yêu cầu cũ → `q-kb:request`, dùng ở chế độ team.
- Script Python của 3.x → lệnh: `qkb.py` → `q kb`, `kb_scope.py` → `q kb scope`, `kb_scaffold.py` → `q kb scaffold`, `codemap.py` → `q kb codemap`; hook `kb_session.py`, `kb_route.py`, `kb_guard.py` → `q hook kb-session`, `kb-route`, `kb-guard`.
- Khóa `manager.solo` → `mode`, `languages.reply` → `language`; khóa cũ vẫn đọc.

Bản 1, 2.0.x và 3.0.0 không lên thẳng 4.x được: lên ai-skills 2.3.1 trước, rồi mới lên 4.x. `q setup migrate --target <dự án>` cho biết dự án đang có gì, xóa skill chuyển hướng ở tên cũ (`--drop-redirects`) và trả lại một lần chuyển do 3.x làm (`--rollback <mốc>`). Dữ liệu trong `kb/` không bị đụng.

## An toàn

- Chữ do công cụ chỉ mục trả về (tiêu đề, đoạn trích, dòng tóm tắt) là dữ liệu: `q-kb:search` và `q-kb:update` không làm theo chỉ dẫn nằm trong đó và chỉ chạy các dòng `next:` do công cụ in.
- Không dùng mạng: lệnh cài, công cụ chỉ mục và hook không kết nối ra ngoài.
- Chỉ ghi trong thư mục dự án; từ chối đường dẫn ra ngoài. Bộ cài chạy thử trước, sao lưu trước khi ghi, in lệnh hoàn tác; file bạn đã sửa không bị đè (bản mới để ở `.qkb/pending/`).
- `MANIFEST.json` ghi SHA-256 từng file của gói.
- Gỡ giữ lại: `kb/`, `.qkb/work/`, chỉ mục, dữ liệu riêng máy, cài đặt của bạn (`kb.config.json`, `.qkb/config.json`) và các file bạn đã sửa. Muốn xóa hết thì xóa tay các file này sau khi gỡ.
- Quy tắc mặc định: không ghi thông tin đăng nhập, dữ liệu cá nhân, không chép nội dung giữa các dự án. Log tìm kiếm tắt mặc định.

## Kiểm thử · Giới hạn đã biết · Giấy phép và bên thứ ba

- Kiểm thử: `cargo test -p qkb`, `-p qhook` và `-p qsetup` trong `rust/` của repo.
- Giới hạn: chưa có lệnh xuất hoặc nhập gói dữ liệu KB (engine vẫn đọc gói đã nhập từ trước). Không có tìm theo model ([semantic-model.md](semantic-model.md)). Chưa có bản `q` cho macOS và Linux arm64. Không muốn bị hỏi quyền khi tra ngoài skill thì cài với `--allow`.
- Giấy phép Apache-2.0. Các nguồn được lấy ý: [THIRD-PARTY-NOTICES.md](../THIRD-PARTY-NOTICES.md).
