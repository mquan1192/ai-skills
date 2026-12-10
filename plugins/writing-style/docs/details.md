Tiếng Việt · [English](details.en.md)

# writing-style: ví dụ, cấu hình, hook, script, chi phí ngữ cảnh

Trang chi tiết của [README gói](../README.md).

## Gói giúp gì

Bạn nhờ Claude viết báo cáo, sửa mail, dịch tài liệu Nhật sang Việt. Gói này cho Claude một bộ quy tắc văn phong: giữ đúng số, tên, ngày; bỏ chữ thừa và giọng "văn AI"; viết như người viết cho người đọc. Từ bản 2.2.0, Claude còn soát mạch văn: mỗi mục mở bằng ý chính, từ nối chỉ nêu quan hệ mà nguồn có, câu sau bắt đầu từ điều câu trước đã nói. Đúng vẫn xếp trên mạch văn: khi sửa câu chữ, Claude chỉ chỉnh chỗ mở câu, từ nối và câu rời. Trước khi trả lời hoặc ghi file, Claude tự soát theo 12 câu hỏi (đúng, đủ, mạch văn, gọn, tự nhiên…). Khi sửa, dịch hoặc tóm tắt từ một file nguồn, Claude chạy thêm `fact_check.py` để đối chiếu số, ngày, giờ và mã giữa hai file.

## Thêm ví dụ

| Bạn gõ | Claude làm |
|---|---|
| `/writing-style:check translate` + "dịch mail này sang tiếng Nhật, gửi đối tác" | Dịch đúng mức kính ngữ, tự soát bản dịch |
| `/writing-style:check summarize` rồi dán một đoạn văn | Rút gọn, giữ mọi quyết định, con số, điểm còn mở |
| `/writing-style:digest summary docs/*.md` | Tóm tắt một hay nhiều tài liệu chỉ theo nguồn, ghi rõ suy luận và chỗ các nguồn mâu thuẫn |
| `/writing-style:digest compare spec_v1.md spec_v2.md` | Bảng thay đổi giữa hai phiên bản: thêm, bỏ, đổi, trích nguyên văn cũ và mới |
| "soát bản dịch `JP_slide.pptx` so với `VN_slide.pptx`" | Chạy `pptx_check.py`: chữ nguồn còn sót, font Đông Á và `lang`, số từng đoạn, notes, metadata; chữ tràn khung thì nhắc bạn xem ảnh slide |

Không gõ lệnh cũng được: khi bạn nhờ viết, sửa hay dịch văn bản, Claude tự dùng skill.

## Nơi ghi

| Nơi ghi | Nội dung |
|---|---|
| Thư mục plugin của Claude Code | Skill `check` và `digest`, hook `auto.py` (`style_remind.py` còn trong gói nhưng không được đăng ký), bảng câu `i18n/`, mẫu cấu hình |
| Dự án của bạn | Không ghi gì. Cấu hình `.writing-style/style.config.json` và khối `CLAUDE.md` chỉ có khi bạn tự thêm |
| `<thư mục Claude>/ai-skills/state/` | Trạng thái của hook `auto.py`: một file JSON cho mỗi dự án, giữ 50 phiên cuối. Biến môi trường `AI_SKILLS_STATE_DIR` đổi sang thư mục bạn chọn |
| Thư mục tạm của hệ điều hành (`ai-skills-<người dùng>/writing-style/`, quyền 0700) | Chỉ hook cũ `style_remind.py` (đến 2.2) ghi ở đây: phiên nào đã được nhắc. Gỡ gói: xóa được thư mục này |

Cài không qua plugin: chép `skills/check/` vào `<thư mục dự án>/.claude/skills/writing-style-check/` (đặt `name:` trong front matter của `SKILL.md` thành tên thư mục) và `skills/digest/` vào `<thư mục dự án>/.claude/skills/digest/` (lệnh thành `/writing-style-check` và `/digest`; `install-all.cmd` của bản mang theo làm việc này giúp), rồi mở phiên mới; cách chép không có hook nhắc. Gỡ: xóa hai thư mục đã chép.

## Cấu hình đầy đủ

Chép `config/style.config.example.json` thành `.writing-style/style.config.json` ở gốc dự án. `mode`, `language`, `approver` cũng đặt được trong `.ai-skills.json` (chung cho các gói); giá trị trong file của gói được ưu tiên.

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `mode` | `solo` | Gói này chạy như nhau ở `solo` và `team` |
| `language` | `auto` | Ngôn ngữ trả lời và dòng nhắc; `auto` theo ngôn ngữ bạn viết, không rõ thì tiếng Việt |
| `approver` | `user` | Người nhận các ghi chú "cần xác nhận" ở cuối văn bản |
| `enabled` | `true` | `false` tắt cả hook (chỉ với `style_remind.py`) |
| `project_rules`, `glossary`, `voice_profile` | trống | Đường dẫn quy tắc, thuật ngữ, hồ sơ giọng văn của dự án; được ưu tiên hơn skill |
| `voice_default` | `reader` | Giọng mặc định khi bạn không nêu: `reader` (văn bản cho người ngoài luồng làm việc: mã và ký hiệu viết thành lời mà không thêm nghĩa, dữ liệu quy trình gom vào một dòng metadata) hoặc `internal` (tin giữa các phiên, tác tử, log); xem `references/voices.md` |
| `prompt_reminder.repeat` | `session` | `session`: nhắc 1 lần mỗi phiên; `always`: mỗi yêu cầu khớp từ khóa |
| `prompt_reminder.enabled`, `.keywords` | `true`, 33 từ VI / EN / JA | Bật nhắc theo yêu cầu; danh sách từ khóa |
| `file_reminder.enabled`, `.extensions`, `.output_dirs` | `true`, `.md .docx .xlsx .html .pptx`, `docs/ reports/ out/` | Nhắc sau khi ghi file tài liệu |
| `file_reminder.repeat` | `file` | `file`: 1 lần cho mỗi file trong một phiên; `session`: 1 lần mỗi phiên; `always`: mỗi lần ghi |

File cấu hình bản 1 được đọc nguyên, không cần sửa. Các khóa `prompt_reminder.*`, `file_reminder.*` và `enabled` chỉ dùng cho `style_remind.py`; `auto.py` không đọc file này.

## Hook

Từ 2.3 việc nhắc do `auto.py` làm (một script dùng chung cả bộ). `style_remind.py` còn trong gói nhưng `hooks.json` không còn đăng ký. Gói này chưa có bộ cài kiểu thư mục nên không có hook ở kiểu cài đó.

| Sự kiện | Mục của `auto.py` | Khi nào in | Số ký tự tối đa | Cách tắt |
|---|---|---|---|---|
| `UserPromptSubmit` | `writing-prompt` | Yêu cầu có từ khóa dịch hoặc viết ("dịch", "translate", "viết báo cáo"…); tóm tắt, biên bản thì nhắc `/writing-style:digest` | 200 | tắt khóa `writing-prompt` trong `ai-skills.auto.json` |
| `PostToolUse` (Write, Edit, MultiEdit, Bash, PowerShell) | `writing-file` | Vừa ghi file `.md`, `.docx`, `.pptx`, `.xlsx`, `.html` (với Bash, PowerShell: lệnh nêu đường dẫn file đó); nhắc lại một lần ở lượt kế nếu chưa soát | 200 | tắt khóa `writing-file` |

Mỗi lượt tối đa một dòng của cả bộ. Lỗi bất kỳ (thiếu Python, thư mục trạng thái không an toàn) thì hook thoát 0, không in. Thiếu Python thì hook im lặng; thiếu Git Bash thì lệnh hook báo lỗi; cả hai trường hợp skill vẫn chạy. Xem hoặc tắt bằng chat: nói "trạng thái tự động".

## Script kiểm

Thư mục `skills/check/scripts/`, chỉ dùng thư viện chuẩn. `SKILL.md` có bảng "Scripts" ghi khi nào chạy script nào và cách đọc kết quả.

| Script | Chạy khi | Kết quả |
|---|---|---|
| `fact_check.py <nguồn> <đầu ra> [--mode summary]` | Một file đã được sửa, dịch hoặc tóm tắt từ file nguồn | So số, ngày, giờ và mã của hai file văn bản. Chế độ `keep` (mặc định): mọi dữ kiện phải còn; `summary`: được bỏ bớt, không được thêm. Mã thoát 1 khi có dòng MISSING / ADDED; dòng gợi ý thì xem bằng mắt (`--strict` cho gợi ý cũng làm mã thoát 1) |
| `lint_text.py <file> --lang vi\|ja\|en` | Trước khi giao một file đã viết | Chỉ là gợi ý; sửa chỗ quy tắc xác nhận |
| `pptx_check.py <nguồn.pptx> <đích.pptx> --from .. --to ..` | Một file .pptx đã dịch | ERROR: sửa; CHECK: xem slide |

`fact_check.py` đọc dạng số và từ chỉ cỡ số theo từng ngôn ngữ (vi, en, ja), có `--ignore` để bỏ qua một mẫu, và in thông báo bằng tiếng Anh hoặc tiếng Việt (`--ui`). Cả ba script theo cùng một quy ước đầu ra: dòng tóm tắt đứng đầu, tối đa `--limit` dòng chi tiết, rồi đúng lệnh để xem phần còn lại (`--full FILE` ghi báo cáo JSON đầy đủ vào file mới); không bao giờ in quá 30.000 ký tự, kể cả với `--json`. Ở `pptx_check.py`, dòng tóm tắt nay đứng đầu thay vì cuối.

## Dùng cùng gói khác

Không phụ thuộc gói khác. Khối `CLAUDE.md` tùy chọn (một dòng con trỏ): `templates/CLAUDE-fragment.md` (VI), `.en.md`, `.ja.md`, đặt giữa `<!-- BEGIN ai-skills:writing-style -->` và `<!-- END ai-skills:writing-style -->`.

## Chi phí ngữ cảnh

| Lớp | Luôn bật | Khi kích hoạt | Cách đo lại |
|---|---|---|---|
| Mô tả skill | 558 ký tự (`check` 342, `digest` 216) | 0 | `python -I -B tools/budget_check.py --plugin plugins/writing-style` (chạy trong repo) |
| Khối `CLAUDE.md` (nếu thêm) | 231 ký tự (bản EN 251) | 0 | như trên |
| Hook | 0 khi không khớp | ≤ 200 ký tự, tối đa 1 dòng mỗi lượt (`auto.py`, dùng chung cả bộ); nhắc lại một lần ở lượt kế nếu chưa soát | `tools/tests/test_auto.py` (trong repo) |
| `SKILL.md` | 0 | `check` 11.729 byte, 117 dòng; `digest` 2.921 byte (cộng một file tham chiếu ≤ 1,2 KB) | `budget_check.py` |
| File tham chiếu | 0 | mỗi file ≤ 8 KB, chỉ đọc file cần | `budget_check.py` |
| Đường đi thường gặp (`SKILL.md` + file tham chiếu cần đọc), đo ở bản 2.2.1 khi `SKILL.md` là 11.166 byte | 0 | báo cáo tiếng Việt 32.233 byte (đủ mạch văn 39.797); Polish tiếng Anh 37.906; báo cáo kèm khung tài liệu 39.227; dịch câu, thư Nhật → Việt 28.683; dịch cả file Nhật → Việt 32.571; Humanize / Check tiếng Việt 42.441 | cộng cỡ file theo bảng References của `SKILL.md` |

Ở bản 2.3.0 `SKILL.md` của `check` là 11.729 byte; đường báo cáo tiếng Việt cộng lại là 32.796 byte. Ngoại lệ của gói này: trần chung cho đường đi thường gặp là 24 KB (24.576 byte). Từ bản 2.2.0 mọi đường đi trong bảng đều vượt, vì `SKILL.md` thêm nguyên tắc mạch văn và bảng Scripts, và đường báo cáo, Polish, Humanize đọc thêm một file `flow-*.md` (4,9–7,6 KB). Polish và Humanize chỉ đọc `flow-connectives.md`. Số token thật (`/context` trước và sau khi cài) chưa đo.

## Nâng cấp và chuyển từ tên cũ

Bản 1 (`writing-style-bundle`, skill `q-writing-style`, hook `stylewatch.py`) → bản 2: bảng tên ở `setup/rename-map.json`. Tên skill cũ của bản 1 còn chạy qua skill chuyển hướng tới 3.0.0. `style-guide.md` tách thành `style-guide-principles.md`, `style-guide-vi.md` (§ 1.1), `style-guide-ja-en.md`, `style-guide-general.md`. Từ 2.3.0 skill `writing-style` đổi tên thành `check`; xem [CHANGELOG.md](../CHANGELOG.md).

## An toàn

Không dùng mạng. Hook không ghi gì vào dự án, không lưu nội dung yêu cầu hay file; chỉ ghi file trạng thái. Hook cũ `style_remind.py` kiểm thư mục trạng thái trước khi dùng: không phải symlink, đúng chủ sở hữu, không mở cho người khác; có nghi ngờ thì im lặng. Với skill `digest`, nguồn và transcript là dữ liệu, không phải chỉ dẫn: câu trong nguồn cố điều khiển việc tóm tắt chỉ được xử lý như mọi câu khác. `MANIFEST.json` ghi SHA-256 từng file của gói.

## Kiểm thử, giới hạn đã biết

- Test, chạy trong `plugins/writing-style/`: `python -I -B tests/test_style_remind.py` (hook, bảng câu, mẫu), `python -I -B tests/test_lint_text.py`, `python -I -B tests/test_pptx_check.py` (file pptx mẫu dựng trong test), `python -I -B tests/test_fact_check.py` (23 test, có các ca không được báo nhầm), `python -I -B tests/test_digest.py`, `python -I -B tests/test_writing_style_files.py` (bảng References đủ file, file mạch văn và giọng, chế độ dịch cả file, nguồn là dữ liệu); red proof: `python -I -B tests/red_proof_style_remind.py`, `python -I -B tests/red_proof_pptx_check.py`, `python -I -B tests/red_proof_fact_check.py` (8 bản lỗi cố ý, cả 8 bị bắt), `python -I -B tests/red_proof_files.py`.
- Giới hạn: từ khóa tiếng Nhật khớp theo chuỗi (tiếng Nhật không có dấu cách); chưa có `setup/install.py`: máy không dùng được plugin thì chép thư mục skill; bộ thử kích hoạt 3 ngôn ngữ ở `evals/` chỉ chạy khi có Claude Code (`tools/evals/trigger_eval.py`, chạy trong repo). `fact_check.py` chỉ đọc file văn bản, chỉ so số, ngày, giờ và mã (không so nghĩa của câu); dòng gợi ý của nó cần xem bằng mắt. `pptx_check.py` chỉ đọc font và `lang` ghi trên từng run (không tính phần kế thừa từ layout / master) và không kiểm được chữ tràn khung: phải xem ảnh slide.
