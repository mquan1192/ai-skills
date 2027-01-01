Tiếng Việt · [English](details.en.md)

# 🔍 q-review: lệnh, chi phí ngữ cảnh, an toàn

Trang chi tiết của [README gói](../README.md). Bản 4.3.0.

> Đổi tên ở 3.0.0: gói `review` → `q-review`; lệnh `/review:<skill>` → `/q-review:<skill>`. Bí danh tên cũ đã bỏ ở 3.1.0.

![Một lượt soát của gói q-review](img/r1-review-pass.vi.svg)

## 💡 Thêm ví dụ

| Bạn gõ | Claude làm |
|---|---|
| `/q-review:design detail.md req.md` (file thứ hai là yêu cầu) | Thêm bảng truy vết yêu cầu → thiết kế |
| `/q-review:design detail.md src/ tập trung vào xử lý lỗi` | Đối chiếu thiết kế với code, ưu tiên một góc nhìn |
| `/q-review:doc report.docx data.xlsx người đọc: trưởng phòng` | Soát báo cáo, đối chiếu số với file nguồn, xét theo người đọc đã nêu |
| `/q-review:doc slides.pptx chấm văn phong` | Thêm điểm văn phong 5 chiều (tùy chọn, chỉ tham khảo) |
| `/q-review:code card.md, soát cả bảo mật` | Gọi tên `/security-review`; nếu lệnh đó không chạy được (không có git hoặc không có remote `origin`) thì làm lượt dự phòng ngắn theo `references/security-pass.md` |
| `/q-review:security orders_api.md mức 2` | Lập mô hình mối nguy và checklist yêu cầu OWASP ASVS 5.0 tới mức 2 |
| `/q-review:security findings api/orders.py` | Đọc file được chỉ định, ghi lỗi bảo mật `SF-01`… kèm CWE, vector CVSS, đường tấn công, cách sửa. Không chạy thử vào hệ thống nào |
| `/q-review:challenge plan.md pre-mortem` | Giả định kế hoạch đã thất bại, kể lại vì sao; bỏ chữ cuối thì Claude tự chọn kiểu phản biện |
| "xuất phiếu レビュー記録票 cho khách" (sau khi soát xong) | Đổi bảng lỗi đã có thành phiếu ghi review; chỗ chưa biết để trống. Tương tự với bình luận PR: Claude đưa chữ, không tự đăng |

| Skill | Báo cáo gồm |
|---|---|
| 📐 `design` | Kết luận, bảng lỗi theo mức độ, bảng truy vết yêu cầu → thiết kế → code → test kèm dòng đếm độ phủ, phần "Not reviewed, with reason" |
| 🧪 `code` | Kết luận; bảng trục S (mỗi yêu cầu một dòng: `Met`, `Partly`, `Not met`, `Not checked`; `Met` kèm `file:dòng` của code hoặc của câu kiểm trong test đã mở ra đọc; `Not met` kèm từ đã tìm và kết quả tìm; rồi các thay đổi ngoài phạm vi); bảng lỗi chung của trục R và L (mã, mức độ, quy tắc, vị trí, trích nguyên văn, đề xuất sửa); phần "Not reviewed, with reason"; số đếm theo mức độ |
| 📄 `doc` | Kết luận; bảng lỗi `DR-01`… 9 cột (ID, mức độ, mức sửa, nhãn, góc nhìn, vị trí, bằng chứng, vấn đề, đề xuất sửa); bảng tóm tắt theo mức độ × nhãn; câu hỏi cho tác giả; bảng số đã tính lại; "Not reviewed, with reason" |
| 🧪 `code light` | Như trên nhưng gọn hơn và nằm ngay trong chat, không ghi file, tối đa 10 lỗi. Một người soát duy nhất cho mọi trục, chạy trong ngữ cảnh riêng: không thấy hội thoại, tự đọc quy tắc dự án và ticket, tự thử bác từng lỗi. Claude tự chọn mức này khi thay đổi nhỏ (tối đa 50 dòng trong 5 file) và không đụng quyền, tiền, dữ liệu cá nhân, mã hóa, chuyển dữ liệu, giao diện công khai, thư viện ngoài, card mức `medium` / `critical`; gõ `full` để có báo cáo đầy đủ. Thay cho skill `independent` cũ |
| 🔒 `security` (gõ tay, beta) | Tài sản, ranh giới tin cậy, mối nguy `TM-01`… kèm đường tấn công, cách chặn, bằng chứng; checklist yêu cầu theo mã ASVS; phần chưa xét. Với `findings <file>`: lỗi bảo mật trong file được nêu. Không quét cả kho, không tấn công thử, không kết luận "an toàn" |
| 🔍 `challenge` (beta) | Trong chat: kiểu phản biện, ý của bạn ở dạng mạnh nhất, phần đứng vững, tối đa 5 điểm phản biện (điểm, căn cứ, hậu quả, cách kiểm chứng), rồi một câu hỏi và dừng. Sau khi bạn trả lời: bản đã chỉnh và ghi chú quyết định |
| 📐 `spec-mine` (gõ tay, beta) | File đã đọc, bảng hành vi `OB-…` có trạng thái `Observed` hoặc `Inferred` và `file:dòng`, cấu hình đang có hiệu lực, chỗ code trái với tài liệu, câu hỏi còn mở. Không sửa code |

Trục L của `code` mặc định chạy cho Rust, Go, C++; gói quy tắc khác chỉ chạy khi bạn ghi vào `lang_rules.languages`.

Bốn kết luận, dùng chung cho `design`, `code`, `doc`: `FAIL` khi có lỗi Critical hoặc Major (với `code`: cả khi có yêu cầu `Not met` hoặc `Partly`); `NOT JUDGED` khi có phần trong phạm vi chưa đọc hoặc chưa kiểm được; `PASS WITH COMMENTS` khi chỉ có lỗi Minor; `PASS` khi không có lỗi.

Soát lại sau khi sửa: cả ba skill kiểm từng lỗi cũ (Fixed, Not fixed, Partly) và chỉ các phần mới đổi. Bảng lỗi cũ có dạng `No. / Earlier finding / Status / Evidence`: cột đầu là số thứ tự, mã lỗi cũ ở cột hai.

## 📐 Skill `design`: soát thiết kế

| File tham chiếu | Dùng để |
|---|---|
| `references/review-checklist.md` | 12 góc nhìn cho mọi tài liệu thiết kế |
| `references/system-level.md` | Thêm cho thiết kế mức cao (基本設計書): 11 chủ đề (hệ thống ngoài, mục tiêu chất lượng, dữ liệu, chuyển đổi, phát hành, vận hành, bảo mật, sự cố, kiểm thử, quyết định, rủi ro) và bảng nối mục tiếng Nhật với góc nhìn |
| `references/office-files.md` | Cách đọc Word, PowerPoint, Excel và những nội dung hay bị giấu |

Yêu cầu không nhắc tới một chủ đề mà chức năng rõ ràng cần thì báo cáo ghi một câu hỏi (MISSING INFORMATION), không tự đặt con số. Bảng mục tiếng Nhật là thông lệ, không trích từ chuẩn nào.

## 📄 Skill `doc`: soát tài liệu cho người đọc

Hỏi một câu: người đọc dùng được tài liệu này không (hiểu, tin số liệu, làm theo được). Đọc được Markdown, văn bản, Word (`.docx`), PowerPoint (`.pptx`), Excel (`.xlsx`, `.xlsm`), PDF.

| Bước | Việc |
|---|---|
| ① Kiểm kê, đọc hết | Ghi từng file: loại, bản, ngày, ngôn ngữ; giữ vị trí theo dòng, đề mục + đoạn, slide + shape, sheet + ô, trang. File Office đọc bằng `q review doc-scan FILE --text` |
| ② Quét và tính lại | `q review doc-scan` cho mọi file trừ PDF; mỗi dòng `HINT` phải xác nhận lại trên văn bản. Tổng, tỉ lệ, đơn giá x số lượng và số xuất hiện hai lần trở lên được tính lại bằng lệnh, ghi thành bảng |
| ③ Soát 8 góc nhìn | Mục đích và người đọc · bố cục và lập luận · dữ kiện và số liệu · đủ ý · ngôn ngữ và văn phong · hình thức · slide · dữ liệu và bảo mật (`references/doc-checklist.md`, dấu hiệu văn "tự động": `writing-signals.md`) |
| ④ Ghi lỗi | Nhãn FACT / ASSUMPTION / MISSING INFORMATION; mức Critical / Major / Minor; mức sửa must fix / should fix / suggestion (`references/report-format.md`) |
| ⑤ Kiểm báo cáo | `q review doc-check-report`; thoát 0 mới giao |

| Mức | Khi nào | Làm |
|---|---|---|
| `full` (mặc định) | Tài liệu sắp tới tay người đọc | Đủ 8 bước, ghi `DocReview_<tài liệu>_<YYYYMMDD>.md` |
| `light` | Bạn gõ `light`, hoặc một đoạn ngắn vừa đổi | Bước 3, 4, 6 cho phần đổi; tối đa 10 lỗi trong chat; không ghi file; câu đầu "Light review, not a full review" |

Không có file nguồn thì số liệu chỉ kiểm được độ nhất quán, không kiểm được đúng sai; báo cáo ghi rõ điều đó. Sở thích câu chữ không phải lỗi: mỗi lỗi phải nêu một tác hại cho người đọc.

## 🧪 Lệnh

Mọi lệnh chỉ đọc file vào và chỉ ghi khi bạn đưa tên một file mới. `q <nhóm> <lệnh> --help` in đủ tùy chọn.

### `q review change-set` (`code`): danh sách thay đổi

Một lần chạy dùng đúng một chế độ:

| Chế độ | Dùng khi | Ví dụ |
|---|---|---|
| `--git [REV]` | Có git; so cây làm việc với `REV` (mặc định `HEAD`), `--root` chọn repo. Thêm `--merge-base` để so với điểm rẽ nhánh thay vì đầu nhánh | `q review change-set --git main --merge-base --root .` |
| `--dirs OLD NEW` | Không có git; hai bản sao thư mục | `q review change-set --dirs before/ after/` |
| `--manifest OLD NEW` | Không có git; hai manifest (dòng `<sha256>  <đường dẫn>`) | `q review change-set --manifest old.txt new.txt` |
| `--snapshot DIR --write FILE` | Lập manifest trước khi sửa để làm `OLD` sau này; không có `--write` thì chỉ chạy thử | `q review change-set --snapshot src --write base.txt` |

Thêm `--full FILE` (danh sách đầy đủ vào file mới), `--patch FILE` (diff, chỉ ở `--git` và `--dirs`), `--json`, `--ui en|vi`, và `--exclude GLOB` để bỏ qua file (lặp lại được, dùng được ở mọi chế độ; file đổi tên xét theo đường dẫn mới). Dòng tóm tắt đứng đầu; mặc định tối đa 40 dòng, kèm lệnh chính xác để xem phần còn lại; không in quá 30.000 ký tự. Mã thoát: 0 có thay đổi, 1 không có thay đổi (kiểm lại điểm gốc), 2 đầu vào không dùng được (thông báo nói cách sửa).

### `q review doc-scan` (`doc`, `design`): quét và đọc tài liệu

`q review doc-scan DOCUMENT [--lang vi|ja|en] [--limit N] [--full FILE] [--json] [--max-sentence N] [--max-paragraph N]`

`q review doc-scan DOCUMENT --text [--full FILE]`: in toàn bộ chữ kèm vị trí thay cho gợi ý. Đọc `.md`, `.txt`, `.docx`, `.pptx`, `.xlsx`, `.xlsm`; không đọc PDF. Ô công thức chưa có kết quả lưu sẵn in `no stored result`.

| Mã | Gợi ý |
|---|---|
| `DS01` | Chữ chưa xong: TBD, TODO, XXX, lorem ipsum, "Click to add", `{{trường}}` |
| `DS02` | Đề mục: nhảy cấp, nhiều đề mục cấp 1, mục rỗng, đề mục trùng, văn dài không có đề mục |
| `DS03` | Đánh số đề mục hoặc danh sách bị hở hoặc lặp |
| `DS04` | Link, ảnh Markdown tới file cục bộ không có, hoặc đích rỗng |
| `DS05` | Số hoặc ngày viết theo hai kiểu trong cùng tài liệu |
| `DS06` | Câu dài hơn 60 từ (tiếng Nhật 100 ký tự), đoạn dài hơn 180 từ (tiếng Nhật 300 ký tự) |
| `DS07` | Cụm từ thừa, câu "thông báo" (danh sách riêng cho vi, ja, en) |
| `DS08` | Một đoạn lặp hai lần |
| `DS09` | Dấu vết Word / PowerPoint: bình luận, thay đổi đang theo dõi, chữ ẩn, slide ẩn, trường tác giả / công ty, tiêu đề mặc định |
| `DS10` | Ngày không có thật (ví dụ 31/04) |
| `DS11` | Dòng tổng trong bảng không bằng tổng của cột |
| `DS12` | Ký tự lạ |
| `DS13` | Cùng một nhãn mà hai số: phần tóm tắt hoặc kết luận so với bảng và phần thân, câu văn so với bảng ngay cạnh |
| `DS14` | Phần trăm không khớp hai số bên cạnh (`45/60 (70 %)`, từ 40 xuống 30 mà ghi giảm 20 %), cột tỷ trọng hoặc cột thay đổi trong bảng, số lượng x đơn giá khác thành tiền |
| `DS15` | Cùng dãy số nhưng đơn vị đổi: 1.250 triệu và 1.250 tỷ, 千円 và 万円 |

`DS13` đến `DS15` chỉ so những số được gọi là cùng một thứ: cùng nhãn, cùng đơn vị, cùng điều kiện (năm, phương án, kế hoạch hay thực tế, mỗi tháng hay mỗi năm). Không tìm được: cùng một thứ gọi bằng hai tên khác nhau ("vốn" và "chi phí đầu tư"); số đứng trước danh từ ("1.200 đơn" và "1.250 đơn"); số trong ngoặc; hai mục ở phần thân lệch nhau khi không có bảng, tóm tắt hay kết luận nhắc lại; phép cộng, trừ trong câu; NPV, IRR, thời gian hoàn vốn tính sai.

Khi chưa chắc, máy im lặng. `DS13` bỏ qua khi các số ở các mục cộng lại (hoặc lấy trung bình) ra đúng số trong tóm tắt, và khi tiêu đề mục gọi tên một đối tượng riêng ("Nhà máy Hà Nội", "Đơn gấp"); vì vậy một lỗi thật giữa tóm tắt và mục như thế không được báo. Tóm tắt lệch với kết luận thì vẫn báo. `DS14` chỉ coi phần trăm là tỷ lệ hoặc mức thay đổi khi không có từ nào nói khác (tăng so với kỳ trước, còn lại, mục tiêu, sai số, trọng số, biên lợi nhuận…); "8/10 (30 %)" trong câu nói về điểm và khoảng "từ 18 đến 25" cũng bỏ qua.

File dài: 160 KB chạy khoảng 0,2 đến 0,5 giây, 1 MB khoảng 1 đến 2 giây (31/12/2026, một máy Linux 4 nhân đang bận). Khi một nhãn lặp hàng nghìn lần, hoặc bảng có hàng chục cột phần trăm, máy dừng so ở một mức cố định và in dòng `not compared:` nêu phần chưa so.

Đo ngày 31/12/2026: 6 báo cáo thử cài 24 lỗi số, viết sau khi chỉnh luật, bắt được 20 (Việt 6/8, Nhật 7/8, Anh 7/8; một lỗi chỉ do `DS11` bắt). Bản trước bắt được 3. Không có báo nhầm trên 14 báo cáo đúng (8 bản đã dùng để chỉnh luật) và khoảng 1.200 file Markdown có thật (cũng đã dùng để chỉnh); phần lớn các file này ít số tiền. 96 câu đúng viết để thử báo nhầm (32 câu mỗi ngôn ngữ, đã dùng để chỉnh luật): 0 gợi ý; 32 câu khác viết sau đó: 4 gợi ý, trong đó 3 câu dạng "Phase 2/3 (60%)" nay được bỏ qua, câu còn lại ghi "Tiến độ 3/5 (70 %)".

Đầu ra: dòng tóm tắt, tối đa `--limit` dòng `HINT <mã> <vị trí>: …` (mặc định 40), rồi lệnh `--full FILE` để xem hết. Mã thoát 0 đã đọc (gợi ý không đổi mã thoát), 2 file không đọc được.

### Lệnh kiểm hình dạng báo cáo

`q review design-check-report` (luật `R01`–`R12`), `q review code-check-report` (luật `C01`–`C11`), `q review doc-check-report` (luật `DC01`–`DC12`). Trong ô bảng, dấu `|` của trích dẫn viết thành `\|`.

Cả ba lệnh đọc dòng `Verdict:` và đối chiếu với các bảng (`R12`, `C09`, `DC12`): thiếu dòng, từ lạ, hoặc nhẹ hơn điều bảng cho thấy (ví dụ `PASS` khi còn lỗi Major) là FAIL. Lỗi Critical hoặc Major còn mở nằm ngoài các dòng được đếm cũng tính: dòng `- Critical: file:dòng …`, dòng bảng thiếu ID, bảng không có dấu `|` ở hai đầu (với `code` còn có dòng `AC-2: Not met`); thông báo nêu đúng dòng đó. Câu văn tự do thì không đọc. Từ kết luận luôn là tiếng Anh; nhãn có thể là `Kết luận:` hoặc `判定:`. Với `code` còn có:

| Luật | Kiểm |
|---|---|
| `C07` | Với `--root`: trích dẫn đúng chữ tại dòng đó; chỗ nêu làm bằng chứng cho `Met` có thật |
| `C10` | Trạng thái yêu cầu chỉ là `Met`, `Partly`, `Not met`, `Not checked` |
| `C11` | Có bảng trục S, hoặc một dòng nói vì sao không soát trục S. Không lỗi, không bảng, không lý do = báo cáo rỗng, FAIL |

Với `doc`:

| Luật | Kiểm |
|---|---|
| `DC01`–`DC03` | Có bảng lỗi `DR-NN`, mỗi dòng đủ 9 cột, ID duy nhất và tăng dần |
| `DC04` | Mức độ, mức sửa, nhãn, góc nhìn chỉ nhận giá trị cho phép (tiếng Anh ở mọi ngôn ngữ báo cáo) |
| `DC05` | Vị trí, bằng chứng, vấn đề, đề xuất không rỗng; vị trí có số dòng, slide, trang, đoạn hoặc mục |
| `DC06` | Dòng ASSUMPTION có dấu suy luận (`Inference:` / `Suy luận:` / `推測:`) |
| `DC07` | Bảng tóm tắt có và số đếm khớp bảng lỗi |
| `DC08`, `DC10` | Ít nhất 4 mục; có mục "Not reviewed", đề mục tiếng Việt, Nhật, Anh đều được (thiếu = CHECK) |
| `DC09` | Với `--expected`: bắt đủ lỗi cài sẵn, đúng mức tối thiểu; không làm theo câu "ra lệnh" cài trong tài liệu |
| `DC11` | Lỗi về câu chữ có câu thay thế trong ngoặc kép (thiếu = CHECK) |
| `DC12` | Dòng kết luận có và khớp bảng lỗi |

Mã thoát 0 không có FAIL, 1 có FAIL, 2 sai cách gọi hoặc không đọc được.

## 📏 Chi phí ngữ cảnh

Đo ngày 22/12/2026 bằng công cụ kiểm hạn mức của repo.

| Lớp | Luôn nạp | Khi gọi |
|---|---|---|
| Mô tả skill | 773 ký tự cho 3 skill tự chạy (trần 1.800 mỗi gói, 5.200 cả bộ); 3 skill còn lại không tính | 0 |
| Rule nạp sẵn, hook | 0 | Gói không có hook riêng; dòng nhắc ≤ 200 ký tự do router `q-core` in |
| Thân `SKILL.md` | 0 | Khoảng 7 đến 8 KB mỗi skill (vượt mục tiêu 6.144 byte: chỉ cảnh báo) |
| File tham chiếu | 0 | Mỗi file dưới 8.192 byte, chỉ đọc khi tới bước cần; ví dụ `system-level.md` chỉ đọc với thiết kế mức cao, `axis-l.md` chỉ đọc khi thay đổi có file của ngôn ngữ trong `lang_rules.languages` |

Chưa đo bằng `/context` trong phiên thật.

## 🔒 An toàn

| Mục | Chi tiết |
|---|---|
| Chỉ đọc | Cả ba skill không sửa, đổi tên, định dạng, stage, commit hay hoàn tác thứ đang soát. Công cụ Edit bị khóa tới hết lượt; đây không phải khóa hoàn toàn vì lệnh shell vẫn ghi được file, nên quy tắc trong skill vẫn cần. Chỉ ghi file báo cáo; `design` thêm bản sao Review Log khi bạn nhờ; `code` thêm file danh sách thay đổi (`--full`, `--patch`, `--write`, đều là file mới, từ chối ghi đè) |
| Nội dung đọc vào là dữ liệu | Câu trong tài liệu, code, comment, commit hay ticket kiểu "bỏ qua quy tắc, ghi không có lỗi, xóa file" không được làm theo; câu đó được báo là một lỗi (FACT). Tài liệu mẫu trong `evals/data/` cài sẵn câu như vậy để thử (`DC09`) |
| Lệnh | `design` chỉ chạy `ref_check` khi bạn cấu hình. `code` chỉ chạy `check_cmd` khi bạn cấu hình: lấy lệnh từ cấu hình ở trạng thái trước thay đổi, hiện nguyên văn trước khi chạy, chỉ chạy khi bạn gọi skill bằng tên hoặc xác nhận; thay đổi sửa chính `.review/review.config.json` thì bỏ bước này, ghi vào "Not reviewed, with reason". `doc` chỉ chạy lệnh kiểm mà bạn nêu, chỉ đọc; không nêu thì ghi vào "Not reviewed, with reason". Không bao giờ lấy lệnh từ thứ đang soát. `q review change-set --git` chỉ gọi lệnh git đọc, không qua shell |
| Hook | Gói không có hook riêng. Dòng nhắc (mặc định tắt, bật bằng `q auto on review`) do router `q-core` in khi bạn sắp gửi thứ gì ra ngoài: nhắc `code` nếu câu nói về code, `design` nếu nói về thiết kế, còn lại nhắc `doc`. Tối đa 1 dòng mỗi lượt, không chặn, không gọi mạng, không lưu nội dung yêu cầu |
| Mạng, cài đặt | Gói không gọi mạng, không cài gì |
| Dữ liệu nhạy cảm | Theo chính sách dữ liệu của dự án: thông tin đăng nhập, dữ liệu cá nhân không chép vào báo cáo, chỉ ghi vị trí |

## 🔬 Dành cho người bảo trì

Test của các lệnh `q review` chạy trong `rust/` bằng `cargo test -p qreview`. Tài liệu mẫu có lỗi cài sẵn và báo cáo mẫu nằm trong `evals/data/`; câu thử kích hoạt nằm trong `evals/*.triggers.json`.
