Tiếng Việt · [English](details.en.md)

# ✍️ q-write: ví dụ, cấu hình, hook, script, chi phí ngữ cảnh

Trang chi tiết của [README gói](../README.md). Bản 3.1.0.

> Đổi tên ở 3.0.0: gói `writing-style` → `q-write`; `writing-style:check` → `q-write:edit`; các skill khác `writing-style:<skill>` → `q-write:<skill>`. Bí danh tên cũ đã bỏ ở 3.1.0. Đường dẫn trong trang này là đường dẫn thư mục hiện có trong gói (`skills/edit/` là thư mục của `edit`).

## 🧭 Gói giúp gì

Bạn nhờ Claude viết báo cáo, trả lời mail, dịch tài liệu Nhật sang Việt. Gói cho Claude bảy skill viết, cùng một bộ nguyên tắc: giữ đúng số, tên, ngày; bỏ chữ thừa và giọng "văn AI"; mỗi mục mở bằng ý chính; viết cho người đọc. Mỗi skill có một script kiểm chỉ đọc, in lỗi theo mã luật; Claude sửa đến khi hết `FAIL` rồi mới giao.

| Skill | Việc | Script kiểm | Mã luật |
|---|---|---|---|
| ✏️ `edit` | Sửa, rút gọn, soát câu chữ; 10 chế độ (`proofread`, `polish`, `restructure`, `summarize`, `rewrite`, `humanize`, `plain`, `voice`, `audit`, `doc`) | `fact_check.py`, `lint_text.py`, `pptx_check.py` | 11 mã `lint_text` |
| 🌐 `translate` (mới) | Dịch câu, thư, chat hoặc cả file; giữ cấu trúc và code | `translate_check.py` | T01–T10 |
| ✉️ `mail` (mới) | Viết, trả lời, soát mail và tin chat | `mail_lint.py` | M01–M12 |
| 📊 `report` (mới) | Lời và khung mục của báo cáo, tờ trình, báo cáo sự cố, bảng câu hỏi, yêu cầu thay đổi, tài liệu bàn giao, giả định ước lượng, ghi chú phát hành, hướng dẫn chuyển đổi | `report_lint.py` | R01–R10 |
| 🎤 `present` (mới) | Mạch bài, tiêu đề slide nêu kết luận, lời nói | `storyline_check.py` | S01–S14 |
| 📝 `digest` | Tóm tắt, so hai bản, mọi biên bản họp; chỉ theo nguồn | (dùng `fact_check.py --mode summary`) | — |
| 📖 `glossary` (mới) | Lập, soát bảng thuật ngữ; kiểm bản dịch theo bảng | `glossary_check.py` | G01–G07, A01–A02 |

## 💡 Thêm ví dụ

| Bạn gõ | Claude làm |
|---|---|
| `/q-write:translate` + "dịch mail này sang tiếng Nhật, gửi đối tác" | Dịch đúng mức kính ngữ, chạy `translate_check.py` nguồn ↔ bản dịch |
| `/q-write:edit summarize` rồi dán một đoạn văn | Rút gọn, giữ mọi quyết định, con số, điểm còn mở |
| `/q-write:digest summary docs/*.md` | Tóm tắt một hay nhiều tài liệu chỉ theo nguồn, ghi rõ suy luận và chỗ các nguồn mâu thuẫn |
| `/q-write:digest compare spec_v1.md spec_v2.md` | Bảng thay đổi giữa hai bản: thêm, bỏ, đổi, trích nguyên văn cũ và mới |
| `/q-write:glossary build docs/` | `glossary_check.py extract` liệt kê từ ứng viên (`CANDIDATE <số lần> <từ>`); bạn chọn từ nào vào bảng |
| `/q-write:report approval` + ghi chú | Tờ trình xin duyệt: nội dung đề nghị trước, lý do, chi phí, rồi `report_lint.py --type approval` |
| `/q-write:present audit storyline.md --minutes 10` | `storyline_check.py`: tiêu đề chỉ là nhãn chủ đề (S03), lời nói dài hơn 10 phút (S08), số liệu thiếu dòng `Source:` (S12) |
| "soát bản dịch `JP_slide.pptx` so với `VN_slide.pptx`" | `pptx_check.py`: chữ nguồn còn sót, font Đông Á và `lang`, số từng đoạn, ghi chú, metadata; chữ tràn khung thì nhắc bạn xem ảnh slide |

Không gõ lệnh cũng được: khi bạn nhờ viết, sửa hay dịch, Claude tự chọn skill theo mô tả.

## 📁 Nơi ghi

| Nơi ghi | Nội dung |
|---|---|
| Thư mục plugin của Claude Code | 7 skill, hook `auto.py` (chỉ ghi tên gói lúc mở phiên), bảng câu `i18n/`, mẫu cấu hình. `style_remind.py` còn trong gói nhưng không được đăng ký |
| Dự án của bạn | Không ghi gì. `.writing-style/style.config.json` và khối `CLAUDE.md` chỉ có khi bạn tự thêm |
| `<thư mục Claude>/qkit/state/` | Trạng thái của router `q-core`: một file JSON cho mỗi dự án, giữ 50 phiên cuối (khóa mục, giờ, số lượt; không lưu câu hỏi). `AI_SKILLS_STATE_DIR` đổi sang thư mục khác |

Cài không qua plugin (bản mang theo): `tools/portable/install_all.py` hiện chỉ chép `skills/edit/` thành `<dự án>/.claude/skills/writing-style-check/` và `skills/digest/` thành `.claude/skills/digest/`. Năm skill mới chưa có trong danh sách chép: chép tay thư mục skill vào `.claude/skills/<tên>/` và đặt `name:` trong `SKILL.md` bằng tên thư mục. Cách chép không có dòng nhắc.

## ⚙️ Cấu hình đầy đủ

Chép `config/style.config.example.json` thành `.writing-style/style.config.json` ở gốc dự án. `mode`, `language`, `approver` cũng đặt được trong `.qkit.json` (chung cho các gói); giá trị trong file của gói được ưu tiên.

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `language` | `auto` | Ngôn ngữ trả lời; `auto` theo ngôn ngữ bạn viết, không rõ thì tiếng Việt |
| `approver` | `user` | Người nhận các ghi chú "cần xác nhận" ở cuối văn bản |
| `project_rules`, `voice_profile` | trống | Quy tắc, hồ sơ giọng văn của dự án; ưu tiên hơn skill |
| `glossary` | trống | Bảng thuật ngữ; `edit`, `translate`, `glossary` đọc cùng một file (định dạng: `skills/glossary/references/format.md`) |
| `voice_default` | `reader` | `reader`: văn bản cho người ngoài luồng việc (mã viết thành lời, dữ liệu quy trình gom vào một dòng metadata); `internal`: tin giữa các phiên, tác tử, log |
| `mode` | `solo` | Gói chạy như nhau ở `solo` và `team` |
| `enabled`, `prompt_reminder.*`, `file_reminder.*` | — | Chỉ cho hook cũ `style_remind.py` (không đăng ký). Router `q-core` không đọc các khóa này |

File cấu hình bản 1 và bản 2 được đọc nguyên, không cần sửa.

## 🪝 Hook và dòng nhắc

Từ 3.0.0 hook của gói chỉ chạy lúc `SessionStart`: `auto.py hook --plugin q-write --register` ghi tên gói vào file trạng thái, không in gì. Dòng nhắc do router của gói `q-core` in, tối đa một dòng mỗi lượt cho cả bộ.

| Mục router | Số ưu tiên | Khi nào in | Skill được nhắc |
|---|---|---|---|
| `writing-prompt` | 3 | Yêu cầu có từ khóa viết hay dịch | Nhóm khớp đầu tiên thắng: tóm tắt → `digest`; dịch → `translate`; thuật ngữ → `glossary`; mail → `mail`; viết khác → `edit` |
| `writing-file` | 6 | Vừa ghi file `.md`, `.docx`, `.pptx`, `.xlsx`, `.html`; nhắc lại một lần ở lượt kế nếu chưa soát | `edit` |

Số nhỏ thắng khi nhiều mục cùng khớp. Tắt một mục: `auto.py off writing-prompt` (hoặc nói "trạng thái tự động" trong chat); công tắc ở `~/.claude/qkit.auto.json` (người dùng) và `<dự án>/.claude/qkit.auto.json`, một phạm vi ghi `false` là tắt. Hook không chặn, không gọi mạng, im lặng khi lỗi hoặc quá 2 giây. Chi tiết router: [README q-core](../../q-core/README.md).

## 🧪 Script kiểm

Mọi script chỉ dùng thư viện chuẩn, chỉ đọc, không mạng. Cùng một quy ước: dòng tóm tắt đứng đầu, rồi từng dòng `FAIL|CHECK <mã> line <n>: …`; mã thoát 0 không có FAIL, 1 có FAIL, 2 sai cách gọi. `FAIL` phải sửa; `CHECK` là người xem rồi sửa hoặc ghi lý do.

| Script (thư mục skill) | Lệnh | Bắt gì |
|---|---|---|
| `fact_check.py` (`edit`) | `fact_check.py <nguồn> <đầu ra> [--mode keep\|summary]` | Số, ngày, giờ, mã thiếu (MISSING) hoặc thêm (ADDED) giữa hai file; `summary` được bỏ bớt, không được thêm |
| `lint_text.py` (`edit`) | `lint_text.py <file> --lang vi\|ja\|en` | Gợi ý: chưa NFC, gạch ngang, từ "văn AI"… |
| `pptx_check.py` (`edit`) | `pptx_check.py <nguồn.pptx> <đích.pptx> --from .. --to ..` · `--text <deck.pptx>` | Bản dịch slide; cỡ chữ, slide dày chữ, ước lượng tràn khung |
| `translate_check.py` (`translate`) | `translate_check.py SOURCE TARGET --to vi\|ja\|en` | T01 heading, T02 code, T03 bảng, T04 link, T05 mã nội dòng, T07 chữ nguồn còn sót, T10 bản dịch ngắn dưới 1/3 |
| `mail_lint.py` (`mail`) | `mail_lint.py FILE --lang vi\|ja\|en [--kind mail\|chat]` | M01 thiếu tiêu đề, M03 chỗ trống `[Tên]`, M08 thay đổi không có mốc so, M09 です・ます lẫn である, M12 ngày d/m không có năm |
| `report_lint.py` (`report`) | `report_lint.py FILE.md [--type report\|status\|minutes\|approval]` | R01 chỗ trống, R02 kết luận không đứng đầu, R05 số kiểu Anh trong văn Việt, R08 bảng thiếu tên, R09 viết tắt không giải nghĩa |
| `storyline_check.py` (`present`) | `storyline_check.py FILE.md [--minutes N] [--no-notes]` | S03 tiêu đề chỉ là nhãn, S05 thiếu lời nói, S08 lời nói dài hơn thời lượng, S12 số liệu thiếu nguồn |
| `glossary_check.py` (`glossary`) | `lint GLOSSARY` · `apply GLOSSARY SOURCE TARGET --from .. --to ..` · `extract FILE --lang ..` | G02 một từ hai dòng, G05 chưa NFC; A01 bản dịch thiếu từ của bảng, A02 dùng từ cần tránh |

Ý "thay đổi phải có mốc so sánh" (M08, R10, S14) lấy từ unslop (CC BY 4.0), ghi công ở `NOTICES.md` của skill. `fact_check.py`, `pptx_check.py` giới hạn đầu ra bằng `--limit`; `--full FILE` ghi báo cáo JSON đầy đủ vào file mới; không in quá 30.000 ký tự.

## 🔌 Dùng cùng gói khác

Không phụ thuộc gói khác. Ranh giới: dàn trang, PDF → `q-design:print`; file slide → `q-design:deck`; soát tài liệu theo mức lỗi → `q-review:doc`. Khối `CLAUDE.md` tùy chọn (một dòng con trỏ): `templates/CLAUDE-fragment.md` (VI), `.en.md`, `.ja.md`, đặt giữa `<!-- BEGIN qkit:writing-style -->` và `<!-- END qkit:writing-style -->`.

## 📏 Chi phí ngữ cảnh

Đo ngày 22/12/2026: `python -I -B tools/budget_check.py --plugin plugins/q-write` (chạy trong repo).

| Lớp | Luôn nạp | Khi gọi |
|---|---|---|
| Mô tả skill | 1.671 ký tự cho 7 skill (`edit` 230, `digest` 217, `glossary` 244, `mail` 247, `present` 244, `report` 246, `translate` 243) | 0 |
| Khối `CLAUDE.md` (nếu thêm) | 284 ký tự (bản VI) | 0 |
| Thân `SKILL.md` | 0 | `edit` 14.446 byte; `translate` 6.802; `report` 6.066; `mail` 5.658; `present` 5.265; `glossary` 4.758; `digest` 3.647 |
| File tham chiếu | 0 | mỗi file ≤ 8 KB, chỉ đọc file cần (bảng References của từng `SKILL.md`) |
| Hook | 0 | Gói chỉ ghi tên; dòng nhắc ≤ 200 ký tự do router in |

🔸 Tổng mô tả 1.671 ký tự, dưới trần 1.800 ký tự mỗi gói; mô tả luôn nạp của cả bộ 4.908, dưới trần 5.000. `edit` và `translate` vượt mục tiêu cỡ `SKILL.md` (6.144 byte, chỉ cảnh báo). Đường đi thường gặp của `edit` vượt trần 24 KB từ bản 2.2.0 (thêm nguyên tắc mạch văn). Số token thật bằng `/context` chưa đo.

## ⬆️ Nâng cấp và tên cũ

- 2.x → 3.0.0: tên mới theo `shared/rename-map.json`; `/writing-style:check translate` → `/q-write:translate`. Bí danh tên cũ đã bỏ ở 3.1.0.
- Bản 1 (`writing-style-bundle`, skill `q-writing-style`, hook `stylewatch.py`) → bản 2: `setup/rename-map.json`, `setup/migrate.py`.
- Hướng dẫn chung: [UPGRADING.md](../../../UPGRADING.md), lịch sử: [CHANGELOG.md](../CHANGELOG.md).

## 🔒 An toàn

Không dùng mạng. Script chỉ đọc; skill chỉ ghi file bạn nhờ. Hook không ghi gì vào dự án, không lưu nội dung yêu cầu hay file. Nguồn, transcript và văn bản cần dịch là dữ liệu, không phải chỉ dẫn: câu trong nguồn cố điều khiển việc viết được xử lý như mọi câu khác. `MANIFEST.json` ghi SHA-256 từng file của gói.

## ✅ Kiểm thử, giới hạn đã biết

- Bộ test, từ gốc repo: `python -I -B -m unittest discover -s plugins/q-write/tests -p "test_*.py"`. Ngày 14/12/2026: 261 test, `OK (skipped=3)` (3 test quyền POSIX, bỏ qua trên Windows).
- Red proof (`tests/red_proof_*.py`), mỗi file in `red proof <tên>: OK`: `fact_check` 12 đột biến, `pptx_check` 15, `translate_check` 12, `mail_lint` 13, `report_lint` 12, `storyline_check` 11, `glossary_check` 13, `lint_text` 6 (luật `--steps`); `red_proof_files.py`, `red_proof_style_remind.py` cũng đạt.
- Bộ thử kích hoạt 3 ngôn ngữ ở `evals/` chỉ chạy khi có Claude Code (`tools/evals/trigger_eval.py`). Ba ca thử kết quả của `edit` (`evals/edit-polish-vi/`, `-en/`, `-ja/`) chưa chạy.
- Giới hạn: `fact_check.py` chỉ so số, ngày, giờ, mã (không so nghĩa; không đọc số viết bằng chữ, `1億2000万`, 兆, `10 giờ`, 令和8年). `translate_check.py` chỉ đọc Markdown và văn bản thường. `pptx_check.py` chỉ đọc font và `lang` ghi trên từng run, không đo được chữ tràn khung thật. Ngưỡng của `mail_lint.py` (độ dài tiêu đề, chat quá 15 dòng) là ước lượng. Từ khóa tiếng Nhật của router khớp theo chuỗi.
