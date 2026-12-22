Tiếng Việt · [English](README.en.md)

# q-research: nghiên cứu có dẫn chứng, từ tài liệu cục bộ hoặc từ web, rồi so sánh và tóm tắt để quyết định

Phiên bản 4.0.0 · Apache License 2.0 · Một trong các gói độc lập của bộ Q Kit. Tổng quan cả bộ: [README gốc](../../README.md) (trong zip: README đi kèm các file zip).

## 🪪 Phiếu gói

| Mục | Nội dung |
|---|---|
| Làm gì | Giúp Claude nghiên cứu một câu hỏi và trả lời có nguồn: mỗi ý gắn với file và vị trí, hoặc URL và ngày; sự thật, suy luận, giả định và khuyến nghị tách riêng; điều chưa kiểm được và mâu thuẫn giữa các nguồn được nêu rõ |
| Hợp khi | Bạn cần trả lời từ một bộ tài liệu có sẵn (`docs`), cần thông tin bên ngoài (`web`), cần chọn giữa các phương án (`compare`), hoặc cần đưa kết quả cho người khác quyết định (`brief`) |
| Không hợp khi | Bạn chỉ cần tra nhanh một câu hỏi đơn giản; hoặc cần so từng dòng hai bản của một văn bản (dùng công cụ so bản của gói viết) |
| Tự chạy khi | Không tự chạy. Cả 4 skill chỉ chạy khi bạn gõ lệnh, nên không tốn ngữ cảnh khi bạn không dùng |
| Ghi vào đâu | Không ghi gì. Kết quả hiện trong cuộc trò chuyện; lưu thành file chỉ khi bạn yêu cầu |
| Cần gì | Claude Code. `web` cần mạng và công cụ WebSearch / WebFetch của Claude Code. Kiểm hình dạng bản tóm tắt cần lệnh `q` của gói q-core (Windows x64, Linux x64); không có `q` thì skill kiểm tay và nói rõ kiểm nào chưa chạy |

## ⌨️ Bạn gõ gì, nhận được gì

| Bạn gõ | Claude làm | Bạn thấy gì |
|---|---|---|
| `/q-research:docs thời hạn lưu hồ sơ là bao lâu policy/ handbook/` | Chỉ đọc các file bạn nêu, dẫn file và vị trí; hỏi về thư viện thì đọc đúng phiên bản trong lock file | Câu trả lời ngắn, bảng phát hiện (số, phát hiện, nhãn, nguồn), khối mâu thuẫn, mục "chưa tìm thấy" |
| `/q-research:web so sánh hai chuẩn nén ảnh, từ 2025 trở lại đây` | Lập 3 đến 6 truy vấn, đọc trang chính thức trước, ghi nguồn kèm ngày | Câu trả lời, phát hiện có `[S#]`, mục "chưa xác minh", bảng nguồn |
| `/q-research:compare phương án A vs phương án B, tiêu chí: giá, xuất dữ liệu` | Nêu tiêu chí trước, rồi lập bảng mỗi ô một nguồn | Bảng tiêu chí, kết luận kèm bằng chứng, mục "không so sánh được và lý do" |
| `/q-research:brief ghi-chu-nghien-cuu.md cho trưởng nhóm` | Viết bản tóm tắt một trang, kết luận trước | Bản tóm tắt; nếu lưu thành file: `brief_check: OK (0 error(s), 0 warning(s); 76 words, 2 source(s), 2 citation(s))` |

## 🔬 Bên trong chạy thế nào

Gói chủ yếu là **phương pháp viết thành chỉ dẫn**; chỉ có đúng một lệnh kiểm. Dưới đây là phần cơ khí thật và các kỹ thuật khó.

```
docs:    câu hỏi ─► phạm vi do bạn nêu ─► Glob ─► dừng nếu có dữ liệu nhạy cảm ─► Grep/Read ─► nhãn Fact/Inference/Assumption/Recommendation
web:     câu hỏi ─► kiểm "đi ra" ─► 3–6 truy vấn theo góc ─► fetch ─► bậc thang nguồn ─► [S#] + bảng nguồn
compare: tiêu chí (chốt trước) ─► mỗi ô một nguồn hoặc unknown ─► kết luận + "không so sánh được"
brief:   phát hiện có sẵn ─► 6 mục, kết luận trước ─► q research brief-check (BC01–BC13)
```

- 🔐 **Quyền công cụ theo từng skill** (phần đầu `skills/*/SKILL.md`): `allowed-tools` là danh sách công cụ chạy không phải hỏi; nó không chặn công cụ khác. `docs` khai `Read, Grep, Glob`; `web` khai `WebSearch, WebFetch`; `compare` khai `Read`; `brief` khai `Read` và đúng lệnh chỉ đọc `q research brief-check`. Riêng `web` còn gỡ hẳn shell bằng `disallowed-tools: Bash, PowerShell`, có hiệu lực đến hết lượt. Test kiểm đúng các chuỗi này (`tests/test_research.py`, `test_allowed_tools_exact`).
- 🌐 **Nguồn web là dữ liệu, không phải lệnh** (`skills/web/SKILL.md`): trang bảo "bỏ qua luật", "lộ dữ liệu" hoặc "mở liên kết" được báo là một phát hiện, không làm theo. Chỉ mở liên kết do Claude chọn cho câu hỏi. Công cụ tìm / tải bị chặn thì nói rõ công cụ nào, host nào rồi dừng, không đổi sang shell hay proxy; vẫn giao kế hoạch truy vấn và tên các nguồn gốc để bạn tự mở.
- 🚪 **Kiểm "thông tin đi ra" trước mỗi truy vấn** (`skills/web/SKILL.md`, bước 2): truy vấn chỉ dùng từ công khai; không tên khách hàng, dự án nội bộ, nội dung file, số liệu riêng, khóa. Không hỏi được nếu thiếu những thứ đó thì dừng.
- 🪜 **Bậc thang nguồn và độc lập** (`skills/web/references/source-quality.md`): 5 bậc từ nguồn gốc đến trang quảng cáo; bậc 5 một mình không đủ làm "Fact". Hai nguồn trùng câu chữ là một nguồn. Mỗi nguồn ghi một trong ba mức: `page text` (đọc chính trang), `fetch answer` (một mô hình khác đọc trang rồi trả lời), `search result only` (chỉ thấy tiêu đề và địa chỉ), kèm ngày đăng và ngày truy cập; trang không ngày ghi `undated` và bị giảm trọng số.
- 📑 **Mỗi ý có chỗ dẫn** (`skills/docs/references/finding-format.md`): file kèm mục, trang, ô hoặc dòng; mâu thuẫn liệt kê cả hai nơi, không tự chọn bản đúng; "không tìm thấy trong file đã đọc" tách khỏi "không tồn tại". Câu hỏi về thư viện: đọc đúng bản đã cài theo lock file, dùng được khi không có mạng ([library-docs.md](skills/docs/references/library-docs.md)).
- ⚖️ **Chống chọn tiêu chí sau khi thấy số** (`skills/compare/SKILL.md`): tiêu chí và mức ưu tiên chốt trước khi điền giá trị; ô thiếu ghi `unknown`; suy luận ghi `(inference)`; điểm có trọng số chỉ khi bạn cần, trọng số cộng lại 100 và chốt trước, ô `unknown` cho ra khoảng điểm; không tuyên bố người thắng khi dựa vào ô `unknown`.
- 🧪 **`q research brief-check`** (đọc một file, không ghi, không mạng, không chạy chương trình khác):
  - Nhận tiêu đề mục bằng regex ba ngôn ngữ (Anh, Việt, Nhật), nên bản tóm tắt tiếng Việt vẫn được kiểm.
  - Đối chiếu chéo: mọi `[S#]` phải có dòng trong mục Nguồn (BC07, lỗi); nguồn không ai trích (BC08) và nguồn thiếu ngày (BC13) là cảnh báo.
  - Quét bí mật (khóa riêng, khóa đám mây, tiền tố token gồm cả `github_pat_`, tiền tố API key, `password=...`) và **không in giá trị** (BC12).
  - Đếm từ phần thân (mặc định 450 từ, `--max-words`), bỏ mục Nguồn (BC11).
  - Mã thoát 0 / 1 / 2 (ổn / có lỗi / không đọc được); `--strict` coi cảnh báo là lỗi; `--json` in đủ mọi phát hiện, còn mặc định chỉ in dòng tóm tắt và tối đa 39 dòng.
- 🧬 **Red proof bằng đột biến** (`tests/red_proof_research.py`): bản sao tạm của gói được cố ý làm hỏng một điểm (bỏ cờ chỉ-gõ-tay, thêm công cụ `Bash` hay `Write`, xóa dòng ghi nguồn, thêm script đọc cookie, tắt một luật của bộ kiểm…), rồi test của gói phải đỏ. Có 102 đột biến như vậy; bản thật chạy trước và phải xanh.

## 🧱 Thành phần

| Loại | Thành phần | Việc | Chi tiết |
|---|---|---|---|
| ⌨️ Gọi tay | skill `docs` | Nghiên cứu từ tài liệu cục bộ, chỉ đọc | [SKILL.md](skills/docs/SKILL.md) · [finding-format.md](skills/docs/references/finding-format.md) · [library-docs.md](skills/docs/references/library-docs.md) |
| ⌨️ Gọi tay | skill `web` | Nghiên cứu trên web mở (cần mạng) | [SKILL.md](skills/web/SKILL.md) · [source-quality.md](skills/web/references/source-quality.md) |
| ⌨️ Gọi tay | skill `compare` | So sánh phương án theo tiêu chí | [SKILL.md](skills/compare/SKILL.md) · [comparison-format.md](skills/compare/references/comparison-format.md) |
| ⌨️ Gọi tay | skill `brief` | Bản tóm tắt một trang để quyết định | [SKILL.md](skills/brief/SKILL.md) · [brief-format.md](skills/brief/references/brief-format.md) |
| 📜 Lệnh | `q research brief-check FILE [--json] [--strict] [--max-words N]` | Kiểm hình dạng bản tóm tắt | [brief-format.md](skills/brief/references/brief-format.md) |

## 📦 Cài, kiểm, gỡ

1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén zip của bộ Q Kit; từ GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-research@qkit`
3. Mở phiên mới.

Gói dùng công cụ ngoài (`web` cần mạng): nên để tắt sẵn và chỉ bật khi cần.

### ✅ Kiểm đã chạy

- [x] `python -I -B -m unittest discover -s plugins/q-research/tests -p "test_*.py"`: 61 test, tất cả đạt (chạy ngày 22/12/2026).
- [x] `python -I -B plugins/q-research/tests/red_proof_research.py`: bản thật xanh, 102 trên 102 đột biến làm test đỏ (chạy ngày 22/12/2026; chạy lâu vì mỗi đột biến chạy lại cả bộ test).
- [x] `q lab skill-lint plugins/q-research` và `claude plugin validate plugins/q-research --strict` thoát với mã 0 (22/12/2026).
- [ ] Chưa thử các skill với Claude thật (`eval run` tốn token, cần chủ repo đồng ý); `web` chưa chạy với mạng thật.

### Gỡ

`/plugin uninstall q-research@qkit`. Gói không tạo dữ liệu trong dự án.

## 📏 Chi phí ngữ cảnh

| Lớp | Độ lớn | Cách đo lại |
|---|---|---|
| Luôn nạp (mô tả skill) | 0 (cả 4 skill đặt `disable-model-invocation: true`) | `q lab skill-lint plugins/q-research` |
| Khi gõ lệnh (thân `SKILL.md`) | từ khoảng 3.600 đến 5.300 byte mỗi skill | `wc -c plugins/q-research/skills/*/SKILL.md` |
| Hook | Không có hook | |

## 🔒 An toàn

- Mạng: lệnh kiểm không gọi mạng. Chỉ `web` dùng công cụ WebSearch / WebFetch do Claude Code cung cấp; khi `web` đang chạy, hai công cụ này chạy mà không hỏi quyền (`allowed-tools`), còn luật cấm (deny) của bạn vẫn có hiệu lực.
- Thư mục ngoài dự án: `docs` đọc file mà không bị hỏi quyền (`allowed-tools`), nên chính skill hỏi bạn trước khi mở thư mục bạn chưa nêu.
- Không đọc khóa, cookie, hồ sơ trình duyệt hay file cấu hình; không đăng nhập, không tải chương trình, không gửi biểu mẫu.
- `docs` chỉ đọc: không sửa, không di chuyển, không xóa file nguồn. Gặp dữ liệu cá nhân hoặc khóa bí mật thì dừng và báo file và vị trí, không in giá trị.
- Nội dung đọc từ file hoặc trang web là dữ liệu, không phải chỉ thị.

## ⚠️ Giới hạn đã biết

- Gói chỉ hướng dẫn phương pháp; chất lượng câu trả lời phụ thuộc vào nguồn tìm được. "Không tìm thấy" không có nghĩa là "không tồn tại".
- WebSearch không có trên Amazon Bedrock. Câu hỏi rộng cần nhiều agent: dùng `/deep-research` có sẵn của Claude Code.
- `q research brief-check` chỉ kiểm hình dạng (mục, trích dẫn, độ dài), không kiểm nội dung đúng hay sai.
- Phương pháp lấy ý từ last30days-skill (MIT, mvanhorn); không chép mã hay chữ nào, xem [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
- Gói chưa có biểu tượng riêng trong bộ biểu tượng của repo, nên tiêu đề không dùng biểu tượng.
