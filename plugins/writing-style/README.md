Tiếng Việt · [English](README.en.md)

# writing-style: viết và dịch tiếng Việt, Anh, Nhật rõ, gọn, giữ đúng số liệu

Phiên bản 2.1.0 · Apache License 2.0 · Một trong 4 gói độc lập của repo này. Tổng quan cả bộ: README.md ở gốc repo, hoặc README đi kèm các file zip.

## Phần 1. Đọc nhanh (cho mọi người)

### Gói này giúp gì

Bạn nhờ Claude viết báo cáo, sửa mail, dịch tài liệu Nhật sang Việt. Gói này cho Claude một bộ quy tắc văn phong: giữ đúng số, tên, ngày; bỏ chữ thừa và giọng "văn AI"; viết như người viết cho người đọc.
Trước khi trả lời hoặc ghi file, Claude tự soát theo 12 câu hỏi (đúng, đủ, rõ, gọn, tự nhiên…).

### Bạn gõ gì, nhận được gì

| Bạn gõ | Claude làm |
|---|---|
| `/writing-style polish` rồi dán một đoạn văn | Sửa câu chữ, giữ nguyên ý và hình thức |
| `/writing-style translate` + "dịch mail này sang tiếng Nhật, gửi đối tác" | Dịch đúng mức kính ngữ, tự soát bản dịch |
| `/writing-style summarize` rồi dán một đoạn văn | Rút gọn, giữ mọi quyết định, con số, điểm còn mở |
| `/writing-style:digest summary docs/*.md` | Tóm tắt một hay nhiều tài liệu chỉ theo nguồn, ghi rõ suy luận và chỗ các nguồn mâu thuẫn |
| `/writing-style:digest compare spec_v1.md spec_v2.md` | Bảng thay đổi giữa hai phiên bản: thêm, bỏ, đổi, trích nguyên văn cũ và mới |
| `/writing-style:digest minutes transcript.txt` | Biên bản họp: quyết định, việc cần làm, người làm, hạn (không có thì ghi "not stated") |
| "soát bản dịch `JP_slide.pptx` so với `VN_slide.pptx`" | Chạy `pptx_check.py`: chữ nguồn còn sót, font Đông Á và `lang`, số từng đoạn, notes, metadata; chữ tràn khung thì nhắc bạn xem ảnh slide |
| `/writing-style check report.md` | Không sửa; liệt kê lỗi, quy tắc và câu sửa đề xuất |

Không gõ lệnh cũng được: khi bạn nhờ viết, sửa hay dịch văn bản, Claude tự dùng skill.

**Sơ đồ: việc nào dùng skill nào**

```mermaid
flowchart LR
    A["Viết, sửa,<br/>rút gọn, dịch"] --> WS["writing-style<br/>9 chế độ"]
    B["Tóm tắt, so sánh,<br/>biên bản họp"] --> DG["digest<br/>summary, compare,<br/>minutes"]
    C["Soát bản dịch pptx"] --> P["pptx_check.py"]
    WS --> G["Cổng tự soát<br/>12 câu hỏi"]
    DG --> H["Chỉ theo nguồn,<br/>ghi rõ suy luận"]
```

### Cài trong 3 bước

1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén `ai-skills-v2.1.0.zip`; từ GitHub: `<owner>/ai-skills`)
2. `/plugin install writing-style@ai-skills`
3. Mở phiên mới.

Không qua plugin (gói này chưa có `setup/install.py`): chép thư mục `skills/writing-style/` và `skills/digest/` vào `<thư mục dự án>/.claude/skills/`, rồi mở phiên mới. Lệnh khi đó là `/writing-style`, `/digest`; cách chép không có hook nhắc. Gỡ: xóa hai thư mục đã chép.

### Kiểm đã chạy

Mở phiên mới, gõ `/writing-style check` rồi dán một câu bất kỳ; bạn sẽ thấy danh sách lỗi văn phong (hoặc "không có lỗi") kèm tên quy tắc, câu gốc không bị sửa. Danh sách skill hiện tên đầy đủ `writing-style:writing-style` và `writing-style:digest`.

### Gỡ · Cần gì

`/plugin uninstall writing-style@ai-skills` · Claude Code; Python 3.8 trở lên và `bash` (Git Bash trên Windows) cho hook nhắc. Thiếu Python thì hook im lặng; thiếu Git Bash thì lệnh hook báo lỗi. Cả hai trường hợp skill vẫn chạy.

## Phần 2. Chi tiết (cho người làm kỹ thuật)

### Cài vào đâu

| Nơi ghi | Nội dung |
|---|---|
| Thư mục plugin của Claude Code | Skill `writing-style`, hook `style_remind.py`, bảng câu `i18n/`, mẫu cấu hình |
| Dự án của bạn | Không ghi gì. Cấu hình `.writing-style/style.config.json` và khối `CLAUDE.md` chỉ có khi bạn tự thêm |
| Thư mục tạm của hệ điều hành, phần riêng của bạn (`ai-skills-<người dùng>/writing-style/`, quyền 0700) | Một file JSON nhỏ cho mỗi dự án: phiên nào đã được nhắc; giữ 50 phiên cuối |

Biến môi trường `AI_SKILLS_STATE_DIR` đổi thư mục trạng thái sang thư mục bạn chọn. Thư mục cha của nó phải có sẵn; nếu chưa có, hook im lặng (không nhắc, không báo lỗi).

### Cấu hình

Tùy chọn. Chép `config/style.config.example.json` thành `.writing-style/style.config.json` ở gốc dự án. `mode`, `language`, `approver` cũng đặt được trong `.ai-skills.json` (chung cho các gói); giá trị trong file của gói được ưu tiên.

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `mode` | `solo` | Gói này chạy như nhau ở `solo` và `team` |
| `language` | `auto` | Ngôn ngữ trả lời và dòng nhắc; `auto` theo ngôn ngữ bạn viết, không rõ thì tiếng Việt |
| `approver` | `user` | Người nhận các ghi chú "cần xác nhận" ở cuối văn bản |
| `enabled` | `true` | `false` tắt cả hook |
| `project_rules`, `glossary`, `voice_profile` | trống | Đường dẫn quy tắc, thuật ngữ, hồ sơ giọng văn của dự án; được ưu tiên hơn skill |
| `prompt_reminder.enabled`, `.keywords` | `true`, 33 từ VI / EN / JA | Bật nhắc theo yêu cầu; danh sách từ khóa |
| `file_reminder.enabled`, `.extensions`, `.output_dirs` | `true`, `.md .docx .xlsx .html .pptx`, `docs/ reports/` | Nhắc sau khi ghi file tài liệu (chưa hỗ trợ ở bản plugin, xem Hook) |

File cấu hình bản 1 được đọc nguyên, không cần sửa.

### Hook

| Sự kiện | Khi nào in | Số ký tự tối đa | Cách tắt |
|---|---|---|---|
| `UserPromptSubmit` | Yêu cầu có từ khóa viết / dịch (khớp theo từ: `chat` không khớp `chatbot`); một lần mỗi phiên | 160 | `prompt_reminder.enabled: false` hoặc `enabled: false` |
| `PostToolUse` (Write, Edit, MultiEdit) | Ghi file tài liệu trong `output_dirs`; một lần mỗi phiên | 160 | Chưa hỗ trợ ở bản plugin |

Bản plugin chỉ đăng ký `UserPromptSubmit`. Nhắc sau khi ghi file: chưa hỗ trợ ở bản plugin, sẽ có qua `setup/install.py`. Lỗi bất kỳ (thiếu Python, cấu hình hỏng, thư mục trạng thái không an toàn) thì hook thoát 0, không in.

### Chế độ solo / team, dùng cùng gói khác

Không phụ thuộc gói khác. Khối `CLAUDE.md` tùy chọn (một dòng con trỏ): `templates/CLAUDE-fragment.md` (VI), `.en.md`, `.ja.md`, đặt giữa `<!-- BEGIN ai-skills:writing-style -->` và `<!-- END ai-skills:writing-style -->`.

### Chi phí ngữ cảnh

| Lớp | Luôn bật | Khi kích hoạt | Cách đo lại |
|---|---|---|---|
| Mô tả skill | 653 ký tự (`writing-style` 465, `digest` 188) | — | `python tools/budget_check.py` |
| Khối `CLAUDE.md` (nếu thêm) | 231 ký tự | — | như trên |
| Hook | 0 khi không khớp | ≤ 160 ký tự, 1 lần / phiên | `tests/test_style_remind.py` |
| `SKILL.md` | — | 8.694 byte; `digest` 2.564 byte (cộng một file tham chiếu ≤ 1,2 KB) | `budget_check.py` |
| File tham chiếu | — | mỗi file ≤ 8 KB, chỉ đọc file cần | `budget_check.py` |
| Đường đi thường gặp (`SKILL.md` + file tham chiếu cần đọc) | — | báo cáo tiếng Việt 22.407 byte; Polish tiếng Anh 24.329; báo cáo kèm khung tài liệu 29.013; dịch Nhật → Việt 33.426; Humanize / Check tiếng Việt 38.869 | cộng cỡ file theo bảng References của `SKILL.md` |

Ngoại lệ của gói này: trần chung cho đường đi thường gặp là 24 KB (24.576 byte). Ba đường đi còn vượt: báo cáo kèm khung tài liệu, dịch Nhật → Việt, Humanize / Check (phải đọc đủ 3 file dấu vết AI). Số token thật (`/context` trước và sau khi cài) chưa đo.

### Nâng cấp và chuyển từ tên cũ

Bản 1 (`writing-style-bundle`, skill `q-writing-style`, hook `stylewatch.py`) → bản 2: bảng tên ở `setup/rename-map.json`. Tên skill cũ còn chạy qua skill chuyển hướng tới 3.0.0. `style-guide.md` tách thành `style-guide-principles.md`, `style-guide-vi.md` (§ 1.1), `style-guide-ja-en.md`, `style-guide-general.md`.

### An toàn

Không dùng mạng. Hook không ghi gì vào dự án, không lưu nội dung yêu cầu hay file; chỉ ghi file trạng thái trong thư mục tạm riêng của bạn. Trước khi dùng, hook kiểm thư mục đó: không phải symlink, đúng chủ sở hữu, không mở cho người khác; có nghi ngờ thì im lặng. `MANIFEST.json` ghi SHA-256 từng file của gói. Gỡ gói: xóa được thư mục `ai-skills-<người dùng>/writing-style/` trong thư mục tạm; cấu hình bạn tự thêm vẫn giữ.

### Kiểm thử · Giới hạn đã biết · Giấy phép và bên thứ ba

- Test: `python -I -B tests/test_style_remind.py` (hook, bảng câu, mẫu), `python -I -B tests/test_lint_text.py`, `python -I -B tests/test_pptx_check.py` (file pptx mẫu dựng trong test), `python -I -B tests/test_digest.py`; red proof: `python -I -B tests/red_proof_style_remind.py`, `python -I -B tests/red_proof_pptx_check.py`.
- Giới hạn: từ khóa tiếng Nhật khớp theo chuỗi (tiếng Nhật không có dấu cách); chưa có `setup/install.py`: máy không dùng được plugin thì chép thư mục skill (mục Cài); bộ thử kích hoạt 3 ngôn ngữ ở `evals/` chỉ chạy khi có Claude Code (`tools/evals/trigger_eval.py`). `pptx_check.py` chỉ đọc font và `lang` ghi trên từng run (không tính phần kế thừa từ layout / master) và không kiểm được chữ tràn khung: phải xem ảnh slide.
- Giấy phép Apache 2.0. Một số file tham chiếu phỏng theo tác phẩm MIT: `THIRD-PARTY-NOTICES.md`, `skills/writing-style/NOTICES.md`.
