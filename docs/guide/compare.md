Tiếng Việt · [English](compare.en.md)

# So sánh với ba bộ skill công khai

Một trang của [README](../../README.md) ai-skills.

Bảng dưới so ai-skills 2.3 với ba bộ skill công khai. Chỉ ghi điều đọc được từ file; mỗi ô nêu nguồn. Dữ liệu của ba bộ kia lấy từ một bản sao đọc lúc phát triển (không chạy mã của họ), ở các commit: `SP` = obra/superpowers `22f0b463e7a5`; `OS` = Fission-AI/OpenSpec `4c2da48f1e43`; `AN` = anthropics/skills `c82f95bc9d46`. Đường dẫn trong ô tính từ gốc repo của họ. "chưa rõ" nghĩa là bản sao đã đọc không có file để kết luận; không phải khẳng định về repo thật, và README của họ có thể đã đổi từ commit đó.

| Tiêu chí | ai-skills 2.3 | obra/superpowers | Fission-AI/OpenSpec | anthropics/skills |
|---|---|---|---|---|
| Quy mô | 6 gói, 18 skill (`tools/budget_check.py`) | 15 thư mục skill (`skills/`; SP) | 13 thư mục skill (`skills/`; OS) | 19 thư mục skill và 1 `template/SKILL.md` (`skills/`, `template/`; AN) |
| Giấy phép | Apache 2.0 (`LICENSE`) | MIT (`LICENSE`; SP) | MIT (`LICENSE`; OS) | Apache 2.0 ở 18 trong 19 thư mục skill (`skills/*/LICENSE.txt`; AN); `skills/doc-coauthoring/` không có file giấy phép: chưa rõ |
| Phải cài thêm | Chỉ Python (thư viện chuẩn); `kb` cần Python 3.10 có SQLite FTS5; gói portable cho Windows không có Python (README gốc, mục "Cài và kiểm") | Cài riêng cho từng harness, 16 harness (`README.md`, mục Installation; SP) | CLI `openspec`, Node.js 22.20.0 trở lên (`README.md`; OS) | Tùy skill, ví dụ `docx` gọi `scripts/office/soffice.py` (`skills/docx/SKILL.md`; AN) |
| Ngôn ngữ | Mô tả skill Việt và Anh kèm từ khóa Nhật; câu nhắc và ca thử VI / EN / JA (`plugins/*/skills/*/SKILL.md`, `plugins/*/evals/`) | Tiếng Anh (`skills/*/SKILL.md`; SP) | Tiếng Anh (`skills/*/SKILL.md`; OS) | Tiếng Anh (`skills/*/SKILL.md`; AN) |
| Tự gọi skill | Hook `auto.py`: một dòng nhắc mỗi lượt, 9 mục, im lặng khi không khớp (`docs/guide/auto.md`) | Skill mồi `using-superpowers` chèn bằng hook `SessionStart` (`README.md`, mục Muse; SP) | Skill cửa vào `openspec` ("The starting point for anything OpenSpec") (`skills/openspec/SKILL.md`; OS); hook: chưa rõ | Description của từng skill (`skills/*/SKILL.md`; AN); hook: chưa rõ |
| Bật / tắt từng mục | File `ai-skills.auto.json`, phạm vi người dùng và dự án; xem, bật, tắt bằng chat | chưa rõ | Profile mặc định và mở rộng, chọn bằng `openspec config profile` (`README.md`; OS) | chưa rõ |
| Trần token có script kiểm | Có: 4.000 ký tự mô tả luôn nạp, 1.800 mỗi gói, thân skill đích 6 KB (`tools/budget.json`, `tools/budget_check.py`) | Lời khuyên: description dưới 500 ký tự nếu được (`skills/writing-skills/references/discovery.md`; SP); script kiểm: chưa rõ | chưa rõ | Lời khuyên: thân `SKILL.md` dưới 500 dòng (`skills/skill-creator/SKILL.md`; AN); script kiểm: chưa rõ |
| Đo kích hoạt | Ca thử 3 ngôn ngữ, mỗi ca chạy 3 lần (mặc định `--runs 3`), chạy tay vì tốn token (`tools/evals/trigger_eval.py`); không có tập kiểm tách riêng | Kiểm bằng tình huống áp lực với sub-agent (`skills/writing-skills/SKILL.md`; SP) | chưa rõ | Vòng tối ưu description: chia 60 % luyện / 40 % kiểm, mỗi câu chạy 3 lần, tối đa 5 vòng (`skills/skill-creator/SKILL.md`; AN) |
| Nâng cấp, quay lại | `doctor`, `UPGRADING.md`, `rename-map.json`, `MANIFEST.json`; bộ cài sao lưu và tự hoàn tác | Lệnh cập nhật theo từng harness, ví dụ `devin plugins update superpowers` (`README.md`; SP) | `openspec update`, trang "Upgrade to 2.0" (`README.md`; OS); thư mục `test/fixtures/released-output/` (đường dẫn thư mục; OS) | chưa rõ |
| Chạy không git | Có: `MANIFEST.json` thay commit; `q-flow:card` đóng băng bằng manifest (README gói `flow`) | Skill `using-git-worktrees` giả định git (`skills/using-git-worktrees/SKILL.md`; SP) | Chia sẻ spec giữa nhiều repo qua `git push` (`README.md`, mục Stores; OS) | chưa rõ |
| Bộ mình yếu hơn ở | Chỉ Claude Code; không có skill tạo file docx / pdf / pptx / xlsx; chưa đo kích hoạt bằng tập kiểm tách riêng | Cài được trên 16 harness (`README.md`; SP) | Quản lý spec và thay đổi bằng CLI, kể cả lưu trữ thay đổi (`/openspec-archive-change`, `README.md`; OS) | Có skill docx, pdf, pptx, xlsx kèm script (`skills/{docx,pdf,pptx,xlsx}/`; AN) và vòng đo kích hoạt có tập kiểm riêng (`skills/skill-creator/SKILL.md`; AN) |

Chưa kiểm: mã hook của ba bộ kia (bản sao đã đọc không có thư mục `hooks/`), kết quả thử nghiệm mà họ nêu, và việc README của họ có khớp hành vi thật hay không.
