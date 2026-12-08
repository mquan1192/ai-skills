Tiếng Việt · [English](README.en.md)

# digest: tóm tắt tài liệu, so sánh hai phiên bản, lập biên bản họp

Gói `writing-style` · có từ phiên bản 2.1.0 · skill do mô hình tự gọi hoặc người dùng gõ · chạy như nhau ở `solo` và `team`

## 1. Skill làm gì, khi nào dùng

`digest` biến tài liệu nguồn thành một bản người đọc dùng được ngay: bản tóm tắt một hay nhiều tài liệu (`summary`),
bảng thay đổi giữa hai phiên bản (`compare`), hoặc biên bản họp từ ghi chú hay transcript (`minutes`). Mọi câu trong kết
quả lấy từ nguồn. Thông tin nguồn không có thì ghi "not stated"; điều chỉ suy ra được thì đánh dấu là suy luận; chỗ các
nguồn nói khác nhau thì nêu ra, không tự chọn một bên.

**Dùng khi** cần tóm tắt, bản bàn giao, danh sách thay đổi giữa hai bản, hoặc biên bản họp. Ví dụ (từ
`evals/digest.triggers.json`):

- "Tóm tắt 3 file đặc tả trong thư mục specs/ thành một bản tổng quan, ghi rõ quyết định và câu hỏi còn mở."
- "So sánh spec_v1.docx với spec_v2.docx xem bản mới thêm, bỏ, đổi những yêu cầu nào."
- "Write meeting minutes from this call transcript: decisions, action items, owners and deadlines."

**Không dùng khi** chỉ rút gọn hoặc sửa câu chữ một đoạn văn dán vào: việc đó là chế độ `summarize` hoặc `polish` của
skill `writing-style`. Cũng không dùng để thiết kế giao diện hay trả lời câu hỏi chung.

| Cách cài | Lệnh gọi |
|---|---|
| Plugin (`/plugin install writing-style@ai-skills`) | `/writing-style:digest summary \| compare \| minutes [file…]` |
| Cài bằng thư mục | Chưa có ở bản 2.1.0 (gói không có `setup/install.py`). Suy luận: nếu có, thư mục skill sẽ là `writing-style-digest`, theo quy tắc `<plugin>-<skill>` ghi trong `setup/rename-map.json` |

Ví dụ trong README của gói: `/writing-style:digest summary docs/*.md`, `/writing-style:digest compare spec_v1.md spec_v2.md`,
`/writing-style:digest minutes transcript.txt`.

## 2. Cách hoạt động

```mermaid
flowchart TD
    A["Yêu cầu + file nguồn"] --> B{"Người dùng cần gì?"}
    B -->|"tóm tắt, tổng quan, bàn giao"| S["summary<br/>đọc references/summary.md"]
    B -->|"khác gì giữa các bản"| C["compare<br/>đọc references/compare.md"]
    B -->|"biên bản, quyết định, việc cần làm"| M["minutes<br/>đọc references/minutes.md"]
    B -->|"không rõ"| Q["Hỏi một câu, không đoán"]
    S --> R["Đọc hết mọi nguồn → viết theo khuôn → tự soát"]
    C --> R
    M --> R
```

Chỉ đọc file tham chiếu của chế độ đã chọn (mỗi file khoảng 1,1 KB).

**Quy tắc chung cho mọi chế độ** (`SKILL.md`):

1. Đọc hết mọi nguồn trước khi viết.
2. Chỉ theo nguồn: không thêm sự thật, người làm, hạn, nguyên nhân hay con số mà nguồn không có; thiếu thì ghi "not stated".
3. Đánh dấu suy luận: mở đầu bằng `Inference:` (kết quả tiếng Việt `Suy luận:`, tiếng Nhật `推測:`).
4. Nêu mâu thuẫn giữa các nguồn, ghi nguồn nào nói gì.
5. Giữ nguyên tên, ngày, con số, đơn vị, mã, phiên bản, thuật ngữ. Bảng thuật ngữ hoặc quy tắc của dự án (nếu người
   dùng có) được ưu tiên.
6. Có nhiều nguồn thì ghi nguồn của từng điểm quan trọng, ví dụ `(spec_v2.pdf)`.
7. Không sửa file nguồn. Trả lời trong chat, trừ khi người dùng muốn file; khi muốn file mà không nêu chỗ, file mới đặt
   cạnh nguồn.
8. Ngôn ngữ kết quả: ngôn ngữ người dùng yêu cầu, nếu không thì ngôn ngữ chính của nguồn. Sau đó soát câu chữ theo quy
   tắc lõi của skill `writing-style` (đúng > đủ > rõ > ngắn > tự nhiên).

**Riêng từng chế độ** (`skills/digest/references/`):

| Chế độ | Cách làm | Khuôn kết quả |
|---|---|---|
| `summary` | Tìm mục đích, điểm chính, quyết định, câu hỏi mở, rủi ro, việc cần làm; gom điểm lặp; phần tổng quan vừa một màn hình, đủ quan trọng hơn ngắn | `# Summary: <topic>`, Sources, Overview, Key points, Decisions, Open questions, Risks / issues, Action items, Notes / inferences |
| `compare` | Xác định thứ tự cũ → mới (từ tên file, số phiên bản, ngày; không rõ thì hỏi hoặc ghi giả định); ghép theo mục, tiêu đề hay mã, không theo số dòng; phân loại: thêm, bỏ, đổi yêu cầu, đổi số / ngày / điều kiện / mã, chỉ đổi câu chữ | `# Comparison: <old> → <new>`, bảng `# \| Section / ID \| Type \| Old \| New \| Possible impact`, mục chỉ đổi câu chữ, mục chưa rõ |
| `minutes` | Chỉ ghi điều đã nói hoặc đã ghi lại; transcript tự động hay nghe nhầm tên, số, thuật ngữ: giữ nguyên chữ và thêm ghi chú "to confirm", không tự sửa | `# Meeting minutes: <title>`, ngày, người dự, nguồn, Summary, Decisions, bảng `# \| Action \| Owner \| Deadline \| Notes`, Open questions, Risks / follow-up |

Ở `compare`, ảnh hưởng có thể có của một thay đổi là suy luận và phải đánh dấu; thay đổi quan trọng được trích nguyên văn
cũ và mới; mục không ghép được ghi vào "Unclear". Ở mọi khuôn, mục không có nội dung thì bỏ, không độn.

**Tự soát trước khi trả lời:** mọi số, ngày, tên, mã trong kết quả có trong nguồn và không đổi; không sót điều quan
trọng (quyết định, điểm mở, rủi ro, điều kiện, ngoại lệ); suy luận đã đánh dấu; mâu thuẫn đã liệt kê; mục rỗng đã bỏ.

## 3. Công nghệ dùng

- Skill là văn bản Markdown: `skills/digest/SKILL.md` (2.564 byte) và 3 file tham chiếu `summary.md`, `compare.md`,
  `minutes.md` (1.113 đến 1.173 byte). Skill không có script và không có hook riêng.
- Cách đọc file nguồn (Markdown, Word, PDF, transcript) dùng công cụ đọc file sẵn có của Claude Code; skill không kèm bộ
  chuyển định dạng. Suy luận: định dạng đọc được phụ thuộc vào công cụ của phiên Claude Code, không phụ thuộc gói.
- Hook nhắc `style_remind.py` của gói (sự kiện `UserPromptSubmit`) có thể in dòng nhắc văn phong khi yêu cầu có từ khóa
  như "biên bản", "minutes", "report"; hook này thuộc skill `writing-style`.
- Test: `tests/test_digest.py` (Python 3.8 trở lên; `json`, `os`, `re`, `unittest`).

## 4. Điểm xử lý đáng chú ý

- **Không đoán chế độ.** Yêu cầu không rõ thuộc chế độ nào thì hỏi đúng một câu.
- **Không bịa người làm hay hạn** trong biên bản: ghi `not stated`; người làm hay hạn chỉ được ngụ ý thì đánh dấu suy luận.
- **Ranh giới với `writing-style`.** Bộ thử kích hoạt có câu "gần" (`near: writing-style`): rút gọn một đoạn văn thuộc
  `writing-style`, không thuộc `digest` (`tests/test_digest.py`, `test_trigger_file`).
- **Không phụ thuộc dự án.** Test `test_no_project_specific_rules` kiểm rằng `SKILL.md` và các file tham chiếu không nhắc
  `kb/`, `CLAUDE.md`, `in/`, `out/` hay tên skill `q-doc-…`.
- **Chi phí ngữ cảnh** (README của gói): mô tả luôn nạp 188 ký tự; khi dùng thêm `SKILL.md` 2.564 byte và một file tham
  chiếu tối đa khoảng 1,2 KB.

## 5. Cài đặt

**Chỉ gói `writing-style`** (skill `digest` đi cùng skill `writing-style`, không cài riêng được):

1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén `ai-skills-v2.2.0.zip`; từ GitHub: `mquan1192/ai-skills`)
2. `/plugin install writing-style@ai-skills`
3. Mở phiên mới. Danh sách skill hiện `writing-style:writing-style` và `writing-style:digest`.

Gói không ghi gì vào dự án; skill không cần cấu hình riêng.

**Cùng các gói khác.** Không phụ thuộc gói khác. Ngôn ngữ kết quả theo quy tắc 8 của skill (ngôn ngữ người dùng yêu
cầu, nếu không thì ngôn ngữ chính của nguồn), không theo khóa `language`.

**Chuyển từ bản 1.** `setup/rename-map.json` không có dòng nào cho `digest`: skill mới có ở 2.1.0, không có tên cũ cần
chuyển. Chuyển gói từ bản 1: xem README của skill `writing-style`.

**Gói portable (Windows x64).** `ai-skills-v2.2.0-portable.zip`: `install-all.cmd --target <dự án> writing-style`
(chạy thử), thêm `--apply`: chép `skills/writing-style/` và `skills/digest/` vào `.claude/skills/`. Skill `digest`
không chạy Python nên không cần Python đi kèm.

## 6. Cấu hình, giới hạn, xử lý sự cố, kiểm thử

**Cấu hình.** Không có khóa riêng. Bảng thuật ngữ và quy tắc dự án được ưu tiên khi người dùng có (skill
`writing-style` nêu hai khóa `glossary`, `project_rules` trong `.writing-style/style.config.json`).

**Giới hạn**

- `compare` so hai phiên bản; tài liệu có nhiều hơn hai bản thì người dùng cần nêu cặp cần so. Suy luận: skill không mô
  tả cách so ba bản trở lên.
- Chất lượng biên bản phụ thuộc vào transcript: skill không sửa chỗ nghe nhầm, chỉ thêm ghi chú "to confirm".
- Không có bước kiểm máy (script) cho kết quả; việc giữ đúng số và tên dựa vào bước tự soát của mô hình.

**Xử lý sự cố**

| Hiện tượng | Cách xử lý |
|---|---|
| Claude dùng `writing-style` thay vì `digest` | Gõ thẳng `/writing-style:digest <chế độ> <file>` |
| Claude hỏi lại chế độ | Yêu cầu chưa rõ; nêu `summary`, `compare` hoặc `minutes` |
| Thứ tự cũ / mới bị đảo khi so | Đặt tên file có phiên bản hoặc ngày, hoặc nói rõ bản nào mới |
| Nhiều mục "not stated" | Nguồn không có thông tin đó; bổ sung nguồn thay vì yêu cầu Claude tự điền |

**Kiểm thử** (từ `plugins/writing-style/`):

```bash
python -I -B tests/test_digest.py
```

Kiểm frontmatter (tên, mô tả tiếng Việt trước, tiếng Anh sau, tối đa 600 ký tự, gọi được bởi mô hình), mỗi chế độ có
file tham chiếu, các quy tắc giữ đúng nguồn, khuôn kết quả, không có quy tắc riêng của dự án, và file thử kích hoạt
(mỗi ngôn ngữ vi / en / ja ít nhất 5 câu phải kích hoạt, 3 câu không). Lần chạy ngày 02/12/2026: 6 test, OK.
Bộ thử kích hoạt `evals/digest.triggers.json` chỉ chạy được khi có Claude Code.
