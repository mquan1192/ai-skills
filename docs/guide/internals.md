Tiếng Việt · [English](internals.en.md)

# Bên trong: công nghệ, chi phí ngữ cảnh, cấu hình

Một trang của [README](../../README.md) Q Kit.

## Công nghệ bên trong

| Thành phần | Làm gì | Ở đâu |
|---|---|---|
| Một chương trình, `q` | Hook, bộ cài, doctor và mọi lệnh mà skill gọi nằm trong một chương trình viết bằng Rust. Các việc này không cần Python hay chương trình nào khác; SQLite có sẵn bên trong. Vài skill dùng thứ máy đã có, ví dụ Edge hoặc Chrome để xuất PDF | `rust/crates/` |
| Bộ dựng | Gói không chứa file chương trình. Lúc mở phiên, `q-boot` tải đúng một file cho hệ của máy, so SHA-256 với danh sách trong gói rồi đặt vào `bin/`. Chi tiết: [`install.md`](install.md) | `plugins/q-core/boot/` |
| Hook của Claude Code | Claude Code gọi `q` ở một số thời điểm (mở phiên, gửi prompt, trước / sau khi dùng công cụ). Hook chỉ in một dòng nhắc, đưa vào nội dung một skill, hoặc chặn một việc nguy hiểm khi dự án đã bật | `plugins/q-core/hooks/hooks.json` |
| Nạp dần (progressive disclosure) | Phiên chỉ luôn nạp phần mô tả ngắn của skill. Thân `SKILL.md` nạp khi skill được gọi; `references/` chỉ nạp khi bước đó cần. Ngân sách được kiểm: mô tả ≤ 600 ký tự, thân mục tiêu 150 dòng / 6 KB, mỗi file `references/` ≤ 8 KB | `tools/budget.json` |
| Bảng câu nhiều ngôn ngữ | Mọi câu cố định (dòng hook, thông báo bộ cài) nằm trong bảng riêng cho từng ngôn ngữ; thiếu thì lùi tiếng Việt → tiếng Anh → tiếng Nhật | `rust/crates/<crate>/src/data/` |
| `MANIFEST.json` (SHA-256) | Mỗi gói có danh sách SHA-256 của từng file. Bộ cài dừng khi một file nó cần bị lệch | `plugins/<gói>/MANIFEST.json` |
| Bộ cài có hoàn tác | Chạy thử trước; sao lưu rồi mới ghi; không ghi đè file người dùng đã sửa (so ba chiều SHA-256); lỗi giữa chừng thì tự hoàn tác từng byte | `rust/crates/qsetup` |
| doctor | Kiểm chỉ đọc: file chương trình, cấu hình, bản cài kiểu thư mục, liên kết giữa các gói, cài trùng | `rust/crates/qhook/src/doctor.rs` |
| `qdev check` | Một lệnh chạy mọi bước kiểm của repo trước khi commit; chỉ dành cho người bảo trì | `rust/crates/qdev` |

## Các gói và skill

![Q Kit: 13 gói xếp thành ba nhóm: lõi, làm việc hằng ngày, tắt mặc định; nét đứt là liên kết giữa các gói](../img/h1-plugins.vi.svg)

![Biểu đồ cột chồng: số skill theo gói, chia skill tự gọi, skill vào theo file hoặc từ, và skill chỉ gõ tay](../img/h12-skills.vi.svg)

## Các kỹ thuật khó

File nguồn trong ngoặc.

| Kỹ thuật | Cách làm |
|---|---|
| 🪝 Router một tiến trình | Mỗi sự kiện một tiến trình trả lời cho mọi gói; router tự đọc gói đang bật; lỗi hay quá 2 giây thì im lặng, thoát 0 (`rust/crates/qhook/src/router.rs`) |
| 🪝 Một dòng hook cho hai shell | Mỗi lệnh hook là một dòng chạy được trong cả `sh` và PowerShell; thiếu chương trình thì kết thúc im lặng (`plugins/q-core/hooks/hooks.json`) |
| 🔒 Tải có kiểm | SHA-256 lấy từ gói, không lấy từ nơi tải; file lệch không bao giờ được cài, chương trình cũ vẫn giữ (`plugins/q-core/boot/q-boot.sh`) |
| 🔒 Quét từ riêng tư | Quét thư mục, zip, Office, chương trình, lịch sử git; chỉ in `term#n`, không in chính từ đó (`rust/crates/qdev/src/scan_terms.rs`) |
| 🌐 Render không ra mạng | Trình duyệt chạy với DNS trỏ "không tìm thấy" và proxy không dùng được; HTML tải từ mạng thì dừng, không ghi gì (`rust/crates/qdesign/src/html_to_pdf.rs`, `deck_pdf.rs`) |
| 📏 Ngân sách mô tả | Trần ký tự: mỗi skill 600, mỗi gói 1.800, cả bộ 5.200; tối đa 14 gói và 72 skill; chỉ mô tả của skill tự gọi tính vào trần ký tự (`tools/budget.json`) |
| 📦 Cài có hoàn tác | Chạy thử mặc định, sao lưu trước khi ghi, `q setup rollback` (`rust/crates/qsetup`) |
| 🧭 Bí danh tên cũ | `shared/rename-map.json` ghi mọi tên cũ kèm tên mới; doctor dùng bảng này để báo tên cũ còn trong dự án |

## Chi phí ngữ cảnh

Mô tả của skill tự động và luật trong `CLAUDE.md` được nạp vào mọi phiên, kể cả khi không dùng tới. Bật hết các gói thì phần này là 5.189 ký tự mô tả (trần 5.200) và 900 ký tự luật (trần 1.600). Luật chỉ được ghi bởi các bộ cài mà bạn chạy (`q setup`). Gói đang tắt không tốn gì. Skill chỉ gõ tay và skill do router đưa vào thì không tính ở đây; skill do router đưa vào tốn khoảng 1.500 đến 2.000 token khi tới, tối đa năm skill mỗi ngữ cảnh.

| Gói | Mô tả skill | Luật `CLAUDE.md` | Cộng |
|---|---:|---:|---:|
| `q-write` | 1.800 | 284 | 2.084 |
| `q-design` | 1.092 | 0 | 1.092 |
| `q-code` | 707 | 0 | 707 |
| `q-review` | 773 | 0 | 773 |
| `q-flow` | 296 | 277 | 573 |
| `q-kb` | 521 | 0 | 521 |
| `q-core` | 0 | 339 | 339 |
| `q-lang`, `q-stack` và bốn gói tùy chọn | 0 | 0 | 0 |

Đo bằng `qdev budget-check` ngày 01/01/2027.

## Thời gian của hook

Một câu nhắc mất khoảng 14 ms trên một máy Linux, tính từ lúc mở shell đến khi chương trình xong: `UserPromptSubmit` có khớp, 20 lần, trung vị 13,5 ms, ngày 22/12/2026. Riêng chương trình mất 11,5 ms. Chưa đo trên Windows.

## Số đo của router

Đo ngày 24/12/2026 trên các câu và việc soạn mới. "Câu thường ngày" gần với câu thật; ở "bộ khó", một nửa số câu cố tình gây nhầm. Mục nào có dưới 90 % dòng nêu đúng skill trên câu thường ngày thì tắt sẵn; `review` tính trên cả hai bộ vì ít dòng.

| Mục | Dòng nêu đúng skill, câu thường ngày | Bộ khó | Mặc định |
|---|---|---|---|
| `writing-prompt` | 26 / 27 | 27 / 36 | bật |
| `figure` | 6 / 6 | 20 / 22 | bật |
| `debug` | 16 / 16; 14 / 30 lệnh test, build hỏng không được nhắc | | bật |
| `code-check` | hai bộ: 45 / 45 và 11 / 12 | | bật |
| `writing-file` | hai bộ: 20 / 22 và 11 / 17; bỏ file `.html` rồi tính lại trên cùng bộ: 20 / 20 và 11 / 13 | | bật |
| `review` | 2 / 2 | 4 / 7 | tắt |
| `kb-first` | 6 / 17 | dự án có KB: khoảng 10 đến 13 / 45 | tắt |

- Khoảng 64 trong 220 câu thường ngày hợp một skill mà không có dòng nhắc.
- **Bật và tắt router**, 25 câu, mỗi bên một lượt: Claude mở đúng skill 14 / 16 lần khi bật, 11 / 16 lần khi tắt. Với 9 câu có dòng nhắc sai, Claude không mở skill sai lần nào, nhưng cũng không mở skill đúng (0 / 9, so với 2 / 9 khi tắt router).
- **Mục 12 với việc code**: 14 việc, mỗi việc một lượt có và một lượt không, Claude Sonnet, Linux, một model khác chấm mà không biết lượt nào là lượt nào (đã chạy 15 việc, bỏ một việc vì lượt tắt không ghi được file). Đạt 58 / 58 tiêu chí khi bật, 51 / 58 khi tắt; tính cả 15 việc, lượt bật dùng nhiều hơn khoảng 14 % token. Với file do Claude tạo mới, skill của ngôn ngữ đó thường chỉ vào sau lần ghi đầu. Tiêu chí lấy từ chính quy tắc của các skill nên nghiêng về bên bật, và mỗi bên chỉ có một lượt.
- **Năm skill thay cho ba**: thử lại 12 dự án điển hình, giới hạn ba làm 9 việc thiếu skill của ít nhất một loại file, giới hạn năm không thiếu loại nào. Chưa đo được code tốt hơn: hai việc có nhiều loại file, mỗi bên hai lượt mỗi việc, đạt 36 / 36 tiêu chí với giới hạn ba và 35 / 36 với giới hạn năm.
- **`challenge`**: trong 120 câu, 60 câu thật sự nhờ phản biện, router nhận ra 5; không nhận nhầm câu nào. Các câu còn lại phải gõ lệnh. Tám câu cố tình gây nhầm ("đừng phản biện nữa") đều kéo theo nội dung skill, khoảng 5.200 ký tự; cả tám lần Claude vẫn làm đúng ý người dùng.

## Cấu hình dùng chung

File tùy chọn `.qkit.json` ở gốc dự án áp cho mọi gói (tên cũ `.ai-skills.json` vẫn đọc khi chưa có file mới). Thứ tự đọc: cấu hình của gói → `.qkit.json` → mặc định.

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `mode` | `solo` | `solo`: một phiên tự làm hết. `multi` (tên cũ `team`, bộ cài tự đổi): nhiều phiên không chia vai, nhận việc qua `/q-flow:tasks` |
| `language` | `auto` | Ngôn ngữ trả lời và câu nhắc; `auto` theo ngôn ngữ bạn viết, không rõ thì tiếng Việt |
| `approver` | `user` | Người duyệt các bước có rủi ro |

Câu cố định thiếu ở ngôn ngữ đã chọn thì lùi theo thứ tự tiếng Việt → tiếng Anh → tiếng Nhật.
