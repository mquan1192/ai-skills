Tiếng Việt · [English](details.en.md)

# ✍️ q-write: ví dụ, cấu hình, dòng nhắc, lệnh kiểm, chi phí ngữ cảnh

Trang chi tiết của [README gói](../README.md). Bản 4.3.0.

> Đổi tên ở 3.0.0: gói `writing-style` → `q-write`; `writing-style:check` → `q-write:edit`; các skill khác `writing-style:<skill>` → `q-write:<skill>`. Bí danh tên cũ đã bỏ ở 3.1.0. Đường dẫn trong trang này là đường dẫn thư mục hiện có trong gói (`skills/edit/` là thư mục của `edit`).

## 🧭 Gói giúp gì

Bạn nhờ Claude viết báo cáo, trả lời mail, dịch tài liệu Nhật sang Việt. Gói cho Claude tám skill, cùng một bộ nguyên tắc: giữ đúng số, tên, ngày; bỏ chữ thừa và giọng "văn AI"; mỗi mục mở bằng ý chính; viết cho người đọc. Mỗi skill có một lệnh kiểm chỉ đọc, in lỗi theo mã luật; Claude sửa đến khi hết `FAIL` rồi mới giao.

| Skill | Việc | Lệnh kiểm | Mã luật |
|---|---|---|---|
| ✏️ `edit` | Sửa, rút gọn, soát câu chữ; 11 chế độ (`short`, `proofread`, `polish`, `restructure`, `summarize`, `rewrite`, `humanize`, `plain`, `voice`, `audit`, `doc`) | `q write fact-check`, `q write lint-text`, `q write pptx-check` | 15 mã `lint-text` |
| 🌐 `translate` (mới) | Dịch câu, thư, chat hoặc cả file; giữ cấu trúc và code | `q write translate-check` | T01–T12 |
| ✉️ `mail` (mới) | Viết, trả lời, soát mail và tin chat | `q write mail-lint` | M01–M13, JAK001 |
| 📊 `report` (mới) | Lời và khung mục của báo cáo, báo cáo một trang (`brief`), tờ trình, báo cáo sự cố, bảng câu hỏi, yêu cầu thay đổi, tài liệu bàn giao, giả định ước lượng, ghi chú phát hành, hướng dẫn chuyển đổi | `q write report-lint` | R01–R12 |
| 🎤 `present` (mới) | Mạch bài, tiêu đề slide nêu kết luận, lời nói; báo cáo miệng không slide, mở đầu, lời kết (`talk`); câu hỏi sẽ gặp kèm trả lời (`questions`) | `q write storyline-check`, `q write length-check` | S01–S14, N00–N06 |
| 📝 `digest` | Tóm tắt, so hai bản, mọi biên bản họp; chỉ theo nguồn | (dùng `q write fact-check --mode summary`) | — |
| 📖 `glossary` (mới) | Lập, soát bảng thuật ngữ; kiểm bản dịch theo bảng | `q write glossary-check` | G01–G07, A01–A03 |
| 🎙️ `transcribe` (mới) | Chép lời file ghi âm, video bằng engine có sẵn trên máy; tách người nói, nghe lại chỗ đáng ngờ, làm cả thư mục | `q write transcript-check` | TC01–TC11, TQ01–TQ02 |

## 💡 Thêm ví dụ

| Bạn gõ | Claude làm |
|---|---|
| `/q-write:translate` + "dịch mail này sang tiếng Nhật, gửi đối tác" | Dịch đúng mức kính ngữ, chạy `q write translate-check` nguồn ↔ bản dịch |
| `/q-write:edit summarize` rồi dán một đoạn văn | Rút gọn, giữ mọi quyết định, con số, điểm còn mở |
| `/q-write:digest summary docs/*.md` | Tóm tắt một hay nhiều tài liệu chỉ theo nguồn, ghi rõ suy luận và chỗ các nguồn mâu thuẫn |
| `/q-write:digest compare spec_v1.md spec_v2.md` | Bảng thay đổi giữa hai bản: thêm, bỏ, đổi, trích nguyên văn cũ và mới |
| `/q-write:glossary build docs/` | `q write glossary-check extract` liệt kê từ ứng viên (`CANDIDATE <số lần> <từ>`); bạn chọn từ nào vào bảng |
| `/q-write:report approval` + ghi chú | Tờ trình xin duyệt: nội dung đề nghị trước, lý do, chi phí, rồi `q write report-lint --type approval` |
| `/q-write:present talk --minutes 3` + ghi chú | Lời nói cho 3 phút, rồi `q write length-check` đo thời gian nói |
| `/q-write:transcribe hop.m4a --speakers 4` | Hỏi ngôn ngữ và tên riêng, chạy engine trên máy, soát bằng `q write transcript-check`, nghe lại chỗ bị đánh dấu, hỏi tên người nói rồi mới giao; biên bản thì chuyển cho `digest` |
| `/q-write:transcribe bai-giang/` | Chép lần lượt cả thư mục; dừng giữa chừng thì lần sau làm tiếp từ file còn thiếu |
| `/q-write:edit short` + số liệu, "khoảng 80 chữ" | Một đoạn đúng độ dài, câu đầu nêu kết quả |
| `/q-write:present audit storyline.md --minutes 10` | `q write storyline-check`: tiêu đề chỉ là nhãn chủ đề (S03), lời nói dài hơn 10 phút (S08), số liệu thiếu dòng `Source:` (S12) |
| "soát bản dịch `JP_slide.pptx` so với `VN_slide.pptx`" | `q write pptx-check`: chữ nguồn còn sót, font Đông Á và `lang`, số từng đoạn, ghi chú, metadata; chữ tràn khung thì nhắc bạn xem ảnh slide |

Không gõ lệnh cũng được: khi bạn nhờ viết, sửa hay dịch, Claude tự chọn skill theo mô tả.

## 📁 Nơi ghi

| Nơi ghi | Nội dung |
|---|---|
| Thư mục plugin của Claude Code | 8 skill, bảng câu `i18n/`, mẫu cấu hình; không đăng ký hook nào |
| Dự án của bạn | Không ghi gì. `.writing-style/style.config.json` và khối `CLAUDE.md` chỉ có khi bạn tự thêm |
| `<thư mục Claude>/qkit/state/` | Trạng thái của router `q-core`: một file JSON cho mỗi dự án, giữ 50 phiên cuối (khóa mục, giờ, số lượt; không lưu câu hỏi). `AI_SKILLS_STATE_DIR` đổi sang thư mục khác |

Gói không có cài bằng thư mục: cài bằng `/plugin` (`docs/guide/install.md` của bộ, trên GitHub).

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
| `enabled` | `true` | `false` tắt hai mục nhắc `writing-prompt` và `writing-file` |
| `skill_name` | `q-write:edit` | Skill được nêu ở `writing-file` và ở nhóm "viết khác" của `writing-prompt` |
| `prompt_reminder.enabled`, `.keywords` | `true`, trống | Bật / tắt nhắc theo yêu cầu; từ khóa ở đây được thêm vào danh sách có sẵn |
| `file_reminder.enabled`, `.extensions`, `.output_dirs` | `true`, danh sách có sẵn, mọi thư mục | Bật / tắt nhắc sau khi ghi file; danh sách đuôi file thay cho danh sách có sẵn; có `output_dirs` thì chỉ nhắc cho file trong các thư mục đó. Khóa `repeat` không được đọc |

File cấu hình bản 1 và bản 2 được đọc nguyên, không cần sửa.

## 🪝 Dòng nhắc

Từ 4.0.0 gói này không đăng ký hook nào. Dòng nhắc do router của gói `q-core` in, tối đa một dòng mỗi lượt cho cả bộ.

| Mục router | Số ưu tiên | Khi nào in | Skill được nhắc |
|---|---|---|---|
| `writing-prompt` | 3 | Yêu cầu có từ khóa viết hay dịch | Luật khớp đầu tiên thắng: thuật ngữ → `glossary`; dịch → `translate`; mail → `mail`; dàn trang, file slide → `q-design:print`, `q-design:deck`; bài nói → `present`; tóm tắt, biên bản → `digest`; báo cáo → `report`; sửa câu chữ → `edit`. Câu về code hoặc về việc soát thì không có dòng nhắc |
| `writing-file` | 6 | Vừa ghi file `.md`, `.docx`, `.pptx`, `.xlsx`; mỗi lần ghi nhắc một lần | `edit` |

Số nhỏ thắng khi nhiều mục cùng khớp. Tắt một mục: `q auto off writing-prompt` (hoặc nói "trạng thái tự động" trong chat); công tắc ở `~/.claude/qkit.auto.json` (người dùng) và `<dự án>/.claude/qkit.auto.json`, một phạm vi ghi `false` là tắt. Router không chặn, không gọi mạng, im lặng khi lỗi hoặc quá 2 giây. Chi tiết router: [README q-core](../../q-core/README.md).

## 🧪 Lệnh kiểm

Mọi lệnh chạy trên máy bạn, không gửi gì ra ngoài và chỉ đọc (trừ `q write lint-text --fix-nfc`). Đọc được file UTF-8, UTF-16 có BOM, Shift_JIS, EUC-JP, ISO-2022-JP. Cùng một quy ước: dòng tóm tắt đứng đầu, rồi từng dòng `FAIL|CHECK <mã> line <n>: …`; mã thoát 0 không có FAIL, 1 có FAIL, 2 sai cách gọi. `FAIL` phải sửa; `CHECK` là người xem rồi sửa hoặc ghi lý do.

| Lệnh (skill) | Cách gọi | Bắt gì |
|---|---|---|
| `q write fact-check` (`edit`) | `q write fact-check <nguồn> <đầu ra> [--mode keep\|summary]` | Số, ngày, giờ, mã thiếu (MISSING) hoặc thêm (ADDED) giữa hai file; `summary` được bỏ bớt, không được thêm, và bỏ qua mốc thời gian, số lượt lời của transcript. Đọc cả `.docx`. `CHECK unit`: số giữ nguyên mà đơn vị đổi |
| `q write lint-text` (`edit`) | `q write lint-text <file> --lang vi\|ja\|en` | Gợi ý: chưa NFC, gạch ngang, từ "văn AI"…; tiếng Nhật: lẫn khổ chữ và dấu câu, kính ngữ dùng sai, lẫn văn thể |
| `q write pptx-check` (`edit`) | `q write pptx-check <nguồn.pptx> <đích.pptx> --from .. --to ..` · `--text <deck.pptx>` | Bản dịch slide; cỡ chữ, slide dày chữ, ước lượng tràn khung |
| `q write translate-check` (`translate`) | `q write translate-check SOURCE TARGET --to vi\|ja\|en [--glossary FILE]` | T01 heading, T02 code, T03 bảng, T04 link, T05 mã nội dòng, T07 chữ nguồn còn sót, T07b đoạn tiếng Anh còn sót, T10 bản dịch ngắn dưới 1/3, T11 mục thiếu đoạn văn, T12 ô bảng trống mà nguồn có chữ. Đọc cả `.docx` |
| `q write mail-lint` (`mail`) | `q write mail-lint FILE --lang vi\|ja\|en [--kind mail\|chat] [--now YYYY-MM-DD]` | M01 thiếu tiêu đề, M03 chỗ trống `[Tên]`, M08 thay đổi không có mốc so, M09 です・ます lẫn である, M12 ngày d/m không có năm, M13 thứ không khớp ngày, JAK001 kính ngữ dùng sai (`--lang ja`) |
| `q write report-lint` (`report`) | `q write report-lint FILE.md [--type report\|brief\|status\|minutes\|approval]` | R01 chỗ trống, R02 kết luận không đứng đầu, R05 số kiểu Anh trong văn Việt, R08 bảng thiếu tên, R09 viết tắt không giải nghĩa, R11 đề mục dài quá 10 chữ (Nhật 25 ký tự), R12 từ ba mục trong một câu: đánh dấu bằng (1), 1), a), (i), ① hoặc `;`, hay từ ba con số cùng loại đứng cạnh nhau. Liệt kê chỉ bằng chữ và dấu phẩy thì máy không thấy, phải đọc |
| `q write storyline-check` (`present`) | `q write storyline-check FILE.md [--minutes N] [--no-notes]` | S03 tiêu đề chỉ là nhãn, S05 thiếu lời nói, S08 lời nói dài hơn thời lượng, S12 số liệu thiếu nguồn |
| `q write length-check` (`present`, `edit`) | `q write length-check FILE\|- [--target N] [--seconds N \| --minutes N]` | N01 dài quá, N02 ngắn quá, N03 chỗ không đọc thành lời được (`/`, ngoặc, ký hiệu), N04 danh sách hoặc bảng, N05 câu dài, N06 quá ba con số trong một câu. Không có đích thì chỉ đếm. Trong lời nói, phần sau dòng `---` là ghi chú: không đếm và có báo |
| `q write glossary-check` (`glossary`) | `lint GLOSSARY` · `apply GLOSSARY SOURCE TARGET --from .. --to ..` · `extract FILE --lang .. [--limit N]` | G02 một từ hai dòng, G05 chưa NFC; A01 bản dịch thiếu từ của bảng, A02 dùng từ cần tránh, A03 nguồn dùng từ 3 lần trở lên mà bản dịch dùng chưa tới một nửa. Từ nằm trong một từ dài hơn của bảng không tính. `extract` xếp từ lặp lại nhiều nhất trước (katakana, từ ghép chữ Hán, cụm 2–4 âm tiết tiếng Việt, viết tắt) |
| `q write transcript-check` (`transcribe`) | `FILE [--audio WAV] [--lang vi,ja] [--speakers N] [--diar FILE] [--glossary FILE] [--log FILE] [--second FILE --second-for NHÃN,…] [--out FILE] [--name NHÃN=TÊN]` | Đọc SRT, VTT, JSON của whisper.cpp / openai-whisper / faster-whisper / WhisperX, văn bản của sherpa-onnx, TSV của Whisper, dòng `[mm:ss] Tên: lời`. TC01 câu hoặc cụm lặp, TC02 có chữ mà bản ghi im lặng, TC03 câu kết hay bị bịa, TC04 có tiếng mà không có chữ, TC05 tốc độ nói không thể có hoặc mất lời, TC06 engine tự thấy không chắc, TC07 giờ lùi, chồng, quá cuối file, và lời không đọc được giờ (FAIL; `--out` giữ lại dạng `[--:--]`), TC08 chữ của ngôn ngữ không khai (chữ chỉ tiếng Trung có, cả khi khai tiếng Nhật), TC09 người nói: sai số người, thiếu nhãn, hai giọng hoặc hai ngôn ngữ trong một đoạn, một giọng bỗng đổi ngôn ngữ hoặc chỉ còn chữ Hán, TC10 engine báo lỗi hoặc cắt câu, TC11 vỡ chữ. Dòng `LISTEN`: số, ngày, tiền, tên gần giống bảng tên. `VOICES`: nhãn nào nói tiếng gì. `--second`: lời của các giọng ở `--second-for` lấy từ engine thứ hai, số mà hai engine nghe khác nhau thì liệt kê |
| như trên | `batch THƯ_MỤC_GHI_ÂM THƯ_MỤC_LỜI_CHÉP [--todo FILE]` | File ghi âm nào chưa có lời chép, hoặc lời chép trống, hỏng, quá ngắn, trùng, còn FAIL; một dòng nêu những gì đã bỏ qua (file loại khác, thư mục liên kết) |
| như trên | `quotes BÀI_VIẾT LỜI_CHÉP… [--tolerance GIÂY]` | TQ01 câu trích không có trong lời chép, đúng từng chữ và từng con số, TQ02 câu trích đứng ở giờ khác. CHECK: số viết kiểu khác (1.500, 1,500), số bị cắt đôi, hai phần cách nhau hơn 2 phút. Đọc dấu ngoặc kép của ba ngôn ngữ, câu trích nhiều dòng và khối `>` |

Ý "thay đổi phải có mốc so sánh" (M08, R10, S14) lấy từ unslop (CC BY 4.0), ghi công ở `NOTICES.md` của skill. `q write fact-check`, `q write pptx-check` giới hạn đầu ra bằng `--limit`; `--full FILE` ghi báo cáo JSON đầy đủ vào file mới; không in quá 30.000 ký tự.

## 🔌 Dùng cùng gói khác

Chỉ cần `q-core` (có lệnh `q`), không cần gói nào khác. Ranh giới: dàn trang, PDF → `q-design:print`; file slide → `q-design:deck`; soát tài liệu theo mức lỗi → `q-review:doc`. Khối `CLAUDE.md` tùy chọn (một dòng con trỏ): `templates/CLAUDE-fragment.md` (VI), `.en.md`, `.ja.md`, đặt giữa `<!-- BEGIN qkit:writing-style -->` và `<!-- END qkit:writing-style -->`.

## 📏 Chi phí ngữ cảnh

Đo ngày 31/12/2026: `qdev budget-check --plugin plugins/q-write` (chạy trong repo).

| Lớp | Luôn nạp | Khi gọi |
|---|---|---|
| Mô tả skill | 1.800 ký tự cho 7 skill, `transcribe` không nạp sẵn (`edit` 303, `digest` 229, `glossary` 223, `mail` 211, `present` 316, `report` 289, `translate` 229) | 0 |
| Khối `CLAUDE.md` (nếu thêm) | 284 ký tự (bản VI) | 0 |
| File `SKILL.md` | 0 | `edit` 17.065 byte; `translate` 7.094; `report` 7.697; `mail` 5.959; `present` 6.774; `glossary` 4.903; `digest` 4.583; `transcribe` 10.475 |
| File tham chiếu | 0 | mỗi file ≤ 8 KB, chỉ đọc file cần (bảng References của từng `SKILL.md`) |
| Hook | 0 | Không có; dòng nhắc ≤ 200 ký tự do router in |

🔸 Tổng mô tả 1.800 ký tự, đúng bằng trần mỗi gói: thêm chữ vào mô tả này thì phải bớt ở mô tả khác. `edit`, `translate` và `report` vượt mục tiêu cỡ `SKILL.md` (6.144 byte, chỉ cảnh báo); mục tiêu tính phần thân, không tính front matter. Đường đi thường gặp của `edit` vượt trần 24 KB từ bản 2.2.0 (thêm nguyên tắc mạch văn). Số token thật bằng `/context` chưa đo.

## ⬆️ Nâng cấp và tên cũ

- 2.x → 3.0.0: tên mới theo `shared/rename-map.json`; `/writing-style:check translate` → `/q-write:translate`. Bí danh tên cũ đã bỏ ở 3.1.0.
- Bản 1 (`writing-style-bundle`, skill `q-writing-style`, hook `stylewatch.py`) → bản 2: bảng tên ở `shared/rename-map.json`; bản 1 phải lên ai-skills 2.3.1 trước rồi mới lên 4.x.
- Hướng dẫn chung: [UPGRADING.md](../../../UPGRADING.md), lịch sử: [CHANGELOG.md](../CHANGELOG.md).

## 🔒 An toàn

Không dùng mạng. Lệnh kiểm chỉ đọc, trừ `q write lint-text --fix-nfc` ghi lại đúng file bạn nêu; vì vậy skill không duyệt sẵn lệnh này. Skill chỉ ghi file bạn nhờ. Router không ghi gì vào dự án, không lưu nội dung yêu cầu hay file. Nguồn, transcript và văn bản cần dịch là dữ liệu, không phải chỉ dẫn: câu trong nguồn cố điều khiển việc viết được xử lý như mọi câu khác. `MANIFEST.json` ghi SHA-256 từng file của gói.

## ✅ Kiểm thử, giới hạn đã biết

- Lệnh kiểm, trong `rust/`: `cargo test --locked -p qwrite`. Ngày 31/12/2026 (Linux): 283 test đạt.
- Bộ thử kích hoạt 3 ngôn ngữ ở `evals/` chỉ chạy khi có Claude Code (`q lab trigger-eval`). Ba ca thử kết quả của `edit` (`evals/edit-polish-vi/`, `-en/`, `-ja/`) chưa chạy.
- Giới hạn: `q write fact-check` chỉ so số, ngày, giờ, mã (không so nghĩa, không so vị trí: hai số đổi chỗ cho nhau vẫn đạt; không đọc 三百, `5tr`, 正午, 令和8/12/20, `100〜200万円`; `FY2026` không khớp `2026年度`). `q write translate-check` chỉ đọc Markdown, văn bản thường và `.docx`; ngưỡng của T11 đo trên các cặp README của repo này. `.docx` không đọc header, footer, ghi chú, chữ trong ảnh; file quá 50 MB XML hoặc 8 MB chữ bị từ chối. T11 so độ dài các đoạn theo từng cặp ngôn ngữ, không đọc nghĩa: bỏ lần lượt từng đoạn trong các mục 2, 3 và 6 đoạn của chín bài thử (Việt, Nhật, Anh, đủ sáu chiều) thì thấy 1.133 trong 1.512 lần (68 đến 85% tùy chiều). Đoạn ngắn hơn nửa đoạn liền kề phần lớn không thấy (sót 225 trong 290); đoạn dài từ 3/4 đoạn liền kề trở lên sót 7%. 1.472 lần gộp hai đoạn làm một không bị báo nhầm; gộp mà rút ngắn thêm 20% thì khoảng 4% bị báo CHECK. Từ ứng viên của `extract` tách theo tần suất, không theo từ điển: phải đọc lại từng từ. M13 lấy năm gần nhất khi ngày không ghi năm; cạnh một khoảng thứ ("thứ Hai đến thứ Sáu 4/1-8/1") ngày khớp một trong hai đầu là đạt; không đọc `T6`, `CN`; "thứ hai" viết thường sau từ đếm được (lần, báo cáo, vòng…) coi là số thứ tự. `q write pptx-check` chỉ đọc font và `lang` ghi trên từng run, không đo được chữ tràn khung thật. Ngưỡng của `q write mail-lint` (độ dài tiêu đề, chat quá 15 dòng) là ước lượng; `JAK001` và ngưỡng của A03 chưa đo trên mail, bản dịch thật. Từ khóa tiếng Nhật của router khớp theo chuỗi.
- `q write transcript-check` không biết một câu có được nói thật hay không: câu bịa trôi chảy, đúng ngôn ngữ, đúng tốc độ thì không lệnh nào thấy. Ngưỡng chỉnh trên một cuộc họp tổng hợp bằng máy 4 phút (bốn giọng, ba ngôn ngữ) và thử lại trên 5 phút giọng thật, chưa đo trên họp thật. File chỉ có giờ bắt đầu thì khoảng trống là ước lượng (mỗi từ nhiều nhất một giây). `quotes` bỏ qua khoảng trắng trong câu trích, không thấy một từ tiếng Nhật bị cắt đôi, và coi `14:00` không có ngoặc là giờ trong ngày khi nó muộn hơn bản ghi.
