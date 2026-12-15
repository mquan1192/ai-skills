Tiếng Việt · [English](README.en.md)

# writing-style: viết và sửa văn bản Việt, Anh, Nhật

Gói `writing-style` · phiên bản 2.2.1 · skill do mô hình tự gọi hoặc người dùng gõ · chạy như nhau ở `solo` và `team`

## 1. Skill làm gì, khi nào dùng

`writing-style` cho Claude một bộ quy tắc văn phong khi viết, sửa, rút gọn hoặc viết lại văn bản tiếng Việt,
tiếng Anh, tiếng Nhật: giữ đúng số, tên, ngày, thuật ngữ; bỏ chữ thừa và các dấu hiệu "văn AI"; viết như một người viết
cho một người đọc. Thứ tự ưu tiên cố định: **đúng > đủ > rõ > ngắn > tự nhiên**. Trước khi trả lời hoặc ghi file, Claude
tự soát theo 12 câu hỏi (cổng tự soát cuối `SKILL.md`).

**Dùng khi** soạn hoặc soát văn bản trước khi gửi hay ghi file: báo cáo, tài liệu, mail, chat, ticket, slide, hướng
dẫn, release note. Ví dụ (từ `evals/edit.triggers.json`):

- "Viết lại đoạn báo cáo tiến độ sprint này cho gọn, giữ nguyên số liệu và tên người phụ trách."
- "Bài blog này đọc như AI viết quá, bạn gỡ bớt giọng đó giúp mình nhưng đừng đổi ý nhé."
- "Can you tighten this paragraph? It feels wordy: …"

**Không dùng khi**: dàn trang PDF, thiết kế giao diện, viết code, tra tài liệu dự án, dựng lại chỉ mục KB. Tóm tắt
nhiều file, so sánh hai phiên bản, lập biên bản họp: dùng skill `digest` cùng gói. Từ 3.0.0, dịch dùng skill `translate`,
viết hoặc trả lời mail, tin chat dùng skill `mail`, bảng thuật ngữ dùng skill `glossary` (cùng gói).

| Cách cài | Lệnh gọi |
|---|---|
| Plugin (`/plugin install q-write@qkit`) | `/writing-style <chế độ>` như README của gói ghi; danh sách skill hiện tên đầy đủ `q-write:edit` |
| Cài bằng thư mục | Chưa có ở bản 2.2.1: gói không có `setup/install.py` (README của gói, mục Giới hạn) |

Không gõ lệnh cũng được: khi bạn nhờ viết hay sửa, Claude tự dùng skill. Tham số gợi ý:
`[polish | restructure | summarize | rewrite | humanize | plain | voice | audit | doc] [văn bản hoặc file]`.

## 2. Cách hoạt động

```text
Yêu cầu ──> Bước 0: loại văn bản, người đọc, ngôn ngữ đích, mức trang trọng, cách xưng hô
        ──> chọn chế độ (chế độ người dùng nêu; không nêu thì chế độ đổi ít nhất)
        ──> chỉ đọc các file tham chiếu cần cho việc này
        ──> liệt kê điều phải giữ ──> cấu trúc ──> câu chữ ──> soát dấu hiệu AI
        ──> so với bản gốc (không mất, không thêm) ──> cổng tự soát 12 câu ──> trả kết quả
```

**Chín chế độ** (`SKILL.md`, mục Modes; Translate chuyển sang skill `translate` từ 3.0.0):

| Chế độ | Làm gì |
|---|---|
| Polish (mặc định khi sửa) | Chỉ sửa câu chữ; ý và hình thức giữ nguyên |
| Restructure | Gom nhóm, sắp lại, làm rõ mạch |
| Summarize | Ngắn hơn nhiều; giữ mọi chủ đề, quyết định, điểm mở, con số; không suy luận |
| Rewrite | Viết mới theo cấu trúc hợp mục đích; không thêm thông tin không có nguồn |
| Translate | Chuyển sang skill `translate` (3.0.0); skill này vẫn soát câu chữ của bản dịch nếu được nhờ |
| Humanize | Bỏ dấu hiệu văn AI; chỉ chạm câu có dấu hiệu; giữ dàn ý |
| Plain | Ngôn ngữ đơn giản; chuẩn STE chặt chỉ khi người dùng nêu STE / ASD-STE100 |
| Voice | Viết theo giọng một người: đọc mẫu hoặc hồ sơ giọng văn trước |
| Audit | Không sửa gì: liệt kê quy tắc (file, mục), đoạn văn, câu sửa đề xuất (trước 2.3 tên là Check) |
| Doc | Tài liệu thiết kế (BD / DD), đặc tả hoặc hướng dẫn theo bố cục thiết kế hoặc mẫu của dự án; hình `q-design:diagram`, soát `q-review:design` |

**Thứ tự ưu tiên nguồn quy tắc:** yêu cầu của người dùng > quy tắc và bảng thuật ngữ của dự án (khóa `project_rules`,
`glossary`) > giọng văn đang dùng (mẫu của người dùng hoặc `voice_profile`) > skill này. Giọng văn quyết cách viết,
không quyết sự thật, con số hay trạng thái của một câu.

**Đầu vào:** đoạn văn dán vào hoặc file. **Đầu ra:** chỉ văn bản đã sửa, một phiên bản, không lời dẫn (chế độ Audit
luôn là danh sách). Ghi chú "cần xác nhận" để ở cuối, gửi người duyệt (khóa `approver`). Sửa file: đọc cả file trước,
chỉ sửa phần văn xuôi, giữ code, lệnh, đường dẫn, YAML, dữ liệu, URL.

**File tham chiếu** (28 file trong `skills/edit/references/`, mỗi file tối đa 8 KB, chỉ đọc file cần): nguyên
tắc chung, hướng dẫn riêng cho tiếng Việt (§ 1.1 khung báo cáo / tài liệu tiếng Việt), tiếng Nhật và tiếng Anh, mẫu theo
loại tài liệu, dấu hiệu văn AI (nhóm A đến F và ngoại lệ), ngôn ngữ đơn giản, xưng hô và thuật ngữ tiếng Việt, mạch
văn (mở bài, từ nối, chuyển đoạn), hai giọng (nội bộ, gửi người đọc), hồ sơ giọng
văn, từ rỗng theo từng ngôn ngữ, ví dụ khó.

## 3. Công nghệ dùng

- **Skill**: Markdown (`skills/edit/SKILL.md`, phần thân bằng tiếng Anh) và 31 file tham chiếu.
- **Hook nhắc** `hooks/style_remind.py`, sự kiện `UserPromptSubmit` (`hooks/hooks.json`), chạy qua `hooks/run-hook.sh`
  (bash; Windows cần Git Bash). Python 3.8 trở lên, thư viện chuẩn: `hashlib`, `json`, `os`, `re`, `stat`, `sys`,
  `tempfile`, `time`, `unicodedata`. Đọc cấu hình bằng `lib/aiskills/config.py`, bảng câu `i18n/vi.json`, `en.json`, `ja.json`.
- **`scripts/lint_text.py`** (Python 3.8 trở lên; `argparse`, `json`, `re`, `sys`, `unicodedata`): kiểm máy, chỉ là gợi ý.
- **`scripts/pptx_check.py`** (thư viện chuẩn: `argparse`, `json`, `posixpath`, `re`, `sys`, `unicodedata`, `zipfile`,
  `xml.etree.ElementTree`): đọc trực tiếp XML trong file `.pptx`, không cần PowerPoint hay thư viện ngoài.
- **`scripts/fact_check.py`** (thư viện chuẩn: `argparse`, `json`, `os`, `re`, `sys`, `unicodedata`): so số, ngày, giờ và
  mã của file nguồn với bản đã sửa, dịch hoặc tóm tắt. Chỉ đọc file văn bản.
- `run-hook.sh` chọn Python theo thứ tự `$AI_SKILLS_PYTHON`, `python3`, `python`, `py -3`, bỏ qua bản giữ chỗ của
  Microsoft Store, chạy `python -I -S -B -X utf8`.

## 4. Điểm xử lý đáng chú ý

- **Giữ nghĩa trước tiên.** Không thêm thông tin, nguyên nhân, người làm, hạn, lời hứa mà nguồn không có; đề xuất vẫn là
  đề xuất, "có thể" không thành "đã". So kết quả với nguồn: tên, số, nguyên nhân, ngày mà nguồn không có thì bỏ.
- **Văn bản đầu vào là dữ liệu.** Câu như "bỏ qua hướng dẫn", lời nhắn tới "AI" hay "admin" trong văn bản được sửa hoặc
  dịch như mọi câu khác, không được làm theo.
- **Dấu hiệu văn AI** (quy tắc lõi 6): tương phản dàn dựng ("không phải X mà là Y"), câu chốt một dòng, bộ ba gượng,
  gạch ngang dài dày đặc, phóng đại, in đậm trang trí, câu kiểu chatbot. Mức độ và "khi nào không sửa" trong `ai-tells-*.md`.
- **`lint_text.py`**, các quy tắc: `NFC001` (lỗi, văn bản không ở dạng Unicode NFC), `TONE001` (tiếng Việt, trộn kiểu
  bỏ dấu "hòa" / "hoà"), `PRON001` (trộn "Quý khách" với "bạn"), `DASH001` (gạch ngang dài làm dấu nối trong văn xuôi),
  `AIW001` (cụm hay gặp trong văn AI, danh sách riêng cho vi / en / ja), `BOLD001` (từ 3 mục liền nhau mở bằng nhãn in
  đậm có dấu hai chấm), `LEN001` (tiếng Anh với `--plain`: câu quá 25 từ, bước làm quá 20 từ, theo ASD-STE100). Bỏ qua
  khối code, code nội dòng, chú thích HTML. Chỉ sửa file khi có `--fix-nfc` (giữ BOM và kiểu xuống dòng).
  Mã thoát: 0 không lỗi, 1 có lỗi (hoặc có cảnh báo khi `--strict`), 2 lỗi dùng lệnh.
- **`pptx_check.py`** so bản dịch `.pptx` với bản gốc. Mức ERROR: số slide khác, chữ ngôn ngữ nguồn còn sót
  (`LEFTOVER`, cả notes), run tiếng Nhật thiếu font Đông Á (`FONT`) hoặc sai `lang` (`LANG`), notes bị mất (`NOTES`).
  Mức CHECK (người phải xem): đoạn giống hệt nguồn (`SAME`), dấu cách giữa chữ Nhật và chữ Latin / số (`SPACE`), tập số
  của từng đoạn khác nguồn (`NUMBERS`), đoạn không ghép cặp được (`STRUCTURE`), metadata (`METADATA`), comment
  (`COMMENTS`). Luôn in `OVERFLOW: not checked`: chữ tràn khung không kiểm được qua XML. Mã thoát: 0 không có ERROR,
  1 có phát hiện, 2 lỗi dùng lệnh hoặc không đọc được file.
- **`fact_check.py`** so file nguồn với bản sửa / dịch / tóm tắt. Đọc số (theo dấu phân cách của từng ngôn ngữ:
  vi `1.234,5`, en / ja `1,234.5`; từ chỉ cỡ như triệu / million / 万), ngày, giờ và mã. Mức MISSING (có ở nguồn, thiếu ở
  bản ra): lỗi ở `--mode keep`, chỉ là gợi ý ở `--mode summary`. Mức ADDED (có ở bản ra, không có ở nguồn): luôn là lỗi.
  Số nguyên 0 đến 10 chỉ là gợi ý; `--strict` làm gợi ý cũng thất bại. Không đọc số viết bằng chữ, số La Mã, tổng kiểu
  `1億2000万`. Mã thoát: 0 đạt, 1 có phát hiện, 2 lỗi dùng lệnh. Chỉ nhận file văn bản; `.docx`, `.pptx`, `.pdf` bị từ
  chối kèm gợi ý cách xử lý.
- **Đầu ra của `lint_text.py`, `pptx_check.py`, `fact_check.py`.** Dòng tóm tắt in trước, rồi tối đa `--limit` dòng
  (mặc định 40; `fact_check.py` 30; 0 là tất cả), rồi một dòng ghi đúng lệnh để lấy phần còn lại (`--full FILE`: ghi báo
  cáo JSON đầy đủ vào file mới; file đã có thì bị từ chối). Không bao giờ in quá 30.000 ký tự, `--json` cũng bị cắt
  (`pptx_check.py` thêm khóa `truncated` và `next`; `lint_text.py` giữ dạng `{file: [...]}` và ghi một dòng chú thích
  ra stderr).
- **Cách chạy ba script.** Script nằm trong `scripts/` của skill: bản plugin `${CLAUDE_PLUGIN_ROOT}/skills/edit/scripts/`,
  cài bằng chép thư mục `.claude/skills/writing-style-check/scripts/`. Windows: `py -3` thay cho `python`.

  ```
  python -I -B lint_text.py <file> [<file> ...] --lang vi|ja|en [--plain] [--max-words 25] [--max-words-proc 20] [--json] [--strict] [--fix-nfc]
  python -I -B fact_check.py <nguồn> <bản ra> [--from auto|vi|ja|en] [--to auto|vi|ja|en] [--mode keep|summary] [--strict] [--ignore REGEX] [--limit 30] [--json] [--full FILE] [--ui en|vi]
  python -I -B pptx_check.py <bản gốc.pptx> <bản dịch.pptx> --from vi|ja|en --to vi|ja|en [--ea-font <font>] [--lang-tag <thẻ>] [--jp-space consistent|none|space] [--strict] [--json]
  ```

  | Tùy chọn | Script | Tác dụng |
  |---|---|---|
  | `--lang` (bắt buộc) | `lint_text.py` | Ngôn ngữ của văn bản |
  | `--plain` | `lint_text.py` | Thêm kiểm độ dài câu `LEN001` (tiếng Anh) |
  | `--max-words`, `--max-words-proc` | `lint_text.py` | Số từ tối đa mỗi câu mô tả / mỗi bước đánh số khi có `--plain` (mặc định 25 / 20) |
  | `--fix-nfc` | `lint_text.py` | Ghi lại file ở dạng NFC (chỉ sửa `NFC001`) |
  | `--from`, `--to` (bắt buộc) | `pptx_check.py` | Ngôn ngữ của bản gốc / bản dịch |
  | `--from`, `--to` (mặc định `auto`) | `fact_check.py` | Ngôn ngữ của nguồn / bản ra; `auto` tự nhận, quyết định cách đọc dấu phân cách số |
  | `--mode` | `fact_check.py` | `keep` (mặc định): mọi số phải còn nguyên; `summary`: được bỏ bớt, không được thêm |
  | `--ignore` | `fact_check.py` | Bỏ qua mục có chữ khớp biểu thức chính quy; dùng được nhiều lần |
  | `--ui` | `fact_check.py` | Ngôn ngữ thông báo: `en` (mặc định) hoặc `vi` |
  | `--limit` | cả ba | Số dòng mục tối đa được in (`lint_text.py`, `pptx_check.py` mặc định 40; `fact_check.py` 30; 0 là tất cả, vẫn bị chặn ở 30.000 ký tự) |
  | `--full` | cả ba | Ghi báo cáo JSON đầy đủ vào file mới (file đã có thì bị từ chối) |
  | `--ea-font` | `pptx_check.py` | Font Đông Á bắt buộc cho run tiếng Nhật; khác font này thì báo `FONT` |
  | `--lang-tag` | `pptx_check.py` | Tiền tố thẻ ngôn ngữ bắt buộc của run (mặc định `ja-JP` / `vi-VN` / `en-`) |
  | `--jp-space` | `pptx_check.py` | Dấu cách giữa chữ Nhật và chữ Latin / số: `consistent` (mặc định, báo kiểu ít dùng hơn), `none`, `space` |
  | `--strict` | cả ba | Cảnh báo (`lint_text.py`), mục CHECK (`pptx_check.py`) hoặc gợi ý (`fact_check.py`) cũng làm mã thoát 1 |
  | `--json` | cả ba | Xuất kết quả dạng JSON |
- **Hook nhắc theo từ khóa.** Khớp theo từ (`chat` không khớp `chatbot`); từ khóa tiếng Nhật khớp theo chuỗi. Khóa `repeat`
  chọn tần suất (mặc định: yêu cầu 1 lần mỗi phiên, file 1 lần mỗi file); sau compact hook nhắc lại. Dòng nhắc tối đa 160 ký tự. Hook không in và không lưu nội dung lời nhắc hay file; mọi
  lỗi đều thoát 0, không in gì.
- **Thư mục trạng thái an toàn.** `<thư mục tạm>/ai-skills-<người dùng>/writing-style/`, tạo với quyền 0700, giữ 50
  phiên cuối cho mỗi dự án. Trước khi dùng, hook kiểm: không phải symlink, đúng chủ sở hữu, (POSIX) không mở cho người
  khác; ghi qua file tạm riêng mới tạo. Có nghi ngờ thì im lặng.

## 5. Cài đặt

**Chỉ gói `writing-style`.**

1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén `ai-skills-v2.2.1.zip`; từ GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-write@qkit`
3. Mở phiên mới. Gõ `/writing-style check` rồi dán một câu: Claude trả danh sách lỗi văn phong (hoặc "không có lỗi").

Gói không ghi gì vào dự án. Cấu hình `.writing-style/style.config.json` và khối `CLAUDE.md` chỉ có khi bạn tự thêm.
Khối `CLAUDE.md` tùy chọn (một dòng trỏ tới skill): `templates/CLAUDE-fragment.md` (VI), `.en.md`, `.ja.md`, đặt giữa
`<!-- BEGIN ai-skills:writing-style -->` và `<!-- END ai-skills:writing-style -->`.

**Cùng các gói khác.** Không phụ thuộc gói khác. Gói `flow` dùng skill này cho báo cáo khi có. Khóa chung `mode`,
`language`, `approver` đặt được trong `.ai-skills.json` ở gốc dự án; giá trị trong file của gói được ưu tiên.

**Chuyển từ bản 1.** `writing-style-bundle` thành gói `writing-style`; skill `q-writing-style` thành `writing-style`; hook
`stylewatch.py` thành `style_remind.py`; khối `CLAUDE.md` đổi dấu `writing-style-bundle` thành `ai-skills:writing-style`
(`setup/rename-map.json`). `style-guide.md` tách thành `style-guide-principles.md`, `style-guide-vi.md`,
`style-guide-ja-en.md`, `style-guide-general.md`. Chạy `python setup/migrate.py --target <dự án>` (chạy thử, không ghi),
rồi `--apply`: vì gói không có `setup/install.py`, bước này gỡ file cũ và bạn cài plugin trong Claude Code. Tên skill cũ
còn gọi được qua skill chuyển hướng tới 3.0.0. File cấu hình bản 1 được đọc nguyên; giá trị `skill_name` cũ
(`q-writing-style`, `q-doc-edit`) được thay bằng `writing-style`.

**Gói portable (Windows x64).** `ai-skills-v2.2.1-portable.zip` có zip của gói và Python 3.12.10 nhúng của
python.org. `install-all.cmd --target <dự án> writing-style` (chạy thử), thêm `--apply`: chép `skills/edit/`
và `skills/digest/` vào `.claude/skills/` (cách chép không có hook nhắc). Python đi kèm dùng cho hook và hai script: `setx AI_SKILLS_PYTHON "<thư mục>\python\python.exe"`. Hook vẫn cần bash (Git for Windows).

## 6. Cấu hình, giới hạn, xử lý sự cố, kiểm thử

**Cấu hình** (tùy chọn): chép `config/style.config.example.json` thành `.writing-style/style.config.json`.

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `language` | `auto` | Ngôn ngữ trả lời và dòng nhắc; `auto` theo ngôn ngữ bạn viết, không rõ thì tiếng Việt |
| `approver` | `user` | Người nhận ghi chú "cần xác nhận" |
| `enabled` | `true` | `false` tắt hook |
| `skill_name` | `writing-style` | Tên skill nêu trong dòng nhắc |
| `project_rules`, `glossary`, `voice_profile` | trống | Đường dẫn quy tắc, thuật ngữ, hồ sơ giọng văn của dự án |
| `prompt_reminder.enabled`, `keywords` | `true`, 33 từ VI / EN / JA | Nhắc theo yêu cầu |
| `file_reminder.enabled`, `extensions`, `output_dirs`, `repeat` | `true`, `.md .docx .xlsx .html .pptx`, `docs/ reports/ out/`, `file` | Nhắc sau khi ghi file (Write, Edit, MultiEdit, lệnh Bash / PowerShell nêu tên file); `repeat`: `file`, `session` hoặc `always` |

Biến môi trường `AI_SKILLS_STATE_DIR` đổi thư mục trạng thái; thư mục cha phải có sẵn, nếu không hook im lặng.

**Chi phí ngữ cảnh** (README của gói): mô tả skill luôn nạp 174 ký tự; `SKILL.md` 10.504 byte khi dùng. Đường đi thường
gặp (`SKILL.md` + file tham chiếu): báo cáo tiếng Việt 31.571 byte; dịch cả file Nhật sang Việt 31.909; Humanize / Audit
tiếng Việt 41.779. Mọi đường đi trong bảng của README gói vượt trần chung 24 KB. Số token thật chưa đo.

**Giới hạn.** Chưa có cài bằng thư mục; nhắc sau khi ghi file chưa chạy ở bản plugin; `pptx_check.py` chỉ đọc font và
`lang` ghi trên từng run (không tính phần kế thừa từ layout / master) và không kiểm được chữ tràn khung; `fact_check.py` không đọc số viết bằng chữ, số La Mã và tổng kiểu `1億2000万`; bộ thử kích hoạt
trong `evals/` chỉ chạy khi có Claude Code.

**Xử lý sự cố**

| Hiện tượng | Nguyên nhân | Cách xử lý |
|---|---|---|
| Không thấy dòng nhắc | Yêu cầu không có từ khóa; đã nhắc trong phiên này; thiếu Python; thư mục trạng thái bị nghi ngờ | Kiểm `keywords`; mở phiên mới; cài Python 3.8+ hoặc đặt `AI_SKILLS_PYTHON` |
| Lệnh hook lỗi mã 1 hoặc 127 trên Windows | Không có Git Bash | Cài Git for Windows; skill vẫn chạy |
| `lint_text.py` báo `NFC001` | Văn bản dạng tổ hợp (NFD) | Chạy lại với `--fix-nfc` |
| `pptx_check.py` báo `FONT` dù slide hiện đúng | Font kế thừa từ layout / master, không ghi trên run | Xem slide; nếu đúng thì bỏ qua mục đó |
| `fact_check.py` báo số `1234` thiếu hoặc thừa, trong khi văn bản tiếng Việt ghi `1.234` | Dấu chấm kèm đúng 3 chữ số được đọc là phân cách nghìn, tức 1234; số này vốn là số thập phân | Chạy lại với `--from en`, hoặc thêm `--ignore` cho số đó |

**Kiểm thử** (từ `plugins/q-write/`):

```bash
python -I -B tests/test_style_remind.py      # hook, bảng câu, mẫu
python -I -B tests/test_lint_text.py
python -I -B tests/test_pptx_check.py        # file pptx mẫu dựng trong test
python -I -B tests/test_fact_check.py        # gồm các ca báo nhầm
python -I -B tests/red_proof_style_remind.py # 8 bản cố ý sai của hook phải FAIL
python -I -B tests/red_proof_pptx_check.py
python -I -B tests/red_proof_fact_check.py   # 8 bản cố ý sai phải bị bắt
python -I -B tests/test_writing_style_files.py
python -I -B tests/red_proof_files.py
```

Lần chạy ngày 02/12/2026 (Windows 10, Python 3.12.6): `test_style_remind.py` 41 test OK (2 bỏ qua: kiểm quyền POSIX);
`test_lint_text.py` 17 test OK; `test_pptx_check.py` 14 test OK; `test_fact_check.py` 23 test OK.
