Tiếng Việt · [English](ci.en.md)

# Kiểm tự động trên GitHub (CI) cho dự án dùng Q Kit

Một trang của [README](../../README.md) Q Kit. Mới ở 4.0.0.

Trang này dành cho chủ repo của một dự án đã cài gói `q-flow`. Q Kit chỉ đưa mẫu và hai lệnh kiểm; việc thêm workflow vào repo là quyết định của chủ repo, không phiên Claude nào tự làm.

## Có gì trong gói

| Thứ | Ở đâu | Việc |
|---|---|---|
| Mẫu workflow | `plugins/q-flow/templates/ci/qkit-check.yml.example` | Chạy khi có pull request và khi đẩy lên `main`; trên `ubuntu-latest` và `windows-latest`; một bước `flow.py ci-check`. Đuôi `.example` nên chưa có tác dụng |
| `flow.py ci-check` | `.workflow/scripts/` sau khi cài | Quét khóa trong cả dự án (trừ thư mục bỏ qua, thùng rác, nhật ký) và chạy các lệnh `gate.tests`. Không ghi gì. Mã thoát 0 đạt, 1 không đạt |
| `flow.py repo-check` | `.workflow/scripts/` sau khi cài | Chỉ đọc cấu hình repo trên GitHub qua `gh api` (lệnh GET): tự gộp, xóa nhánh sau khi gộp, bộ luật nhánh, kiểm tra bắt buộc của nhánh mặc định. Mỗi mục `OK`, `WARN` hoặc `UNKNOWN` |

## Các bước của chủ repo

1. Đặt ít nhất một lệnh test vào `gate.tests` của `.workflow/workflow.config.json`. Không có test thì `ci-check` báo không đạt và in cách sửa. Muốn chỉ quét khóa: thêm `--allow-no-tests` vào lệnh trong mẫu.
2. Chạy thử trên máy: `python .workflow/scripts/flow.py ci-check`. Dòng cuối phải là `PASS`.
3. Chép mẫu vào `.github/workflows/qkit-check.yml` của repo dự án.
4. Ghim từng action bằng SHA đầy đủ của commit, thay cho chỗ đánh dấu `pin` trong mẫu.
5. Giữ `.workflow/scripts/` trong repo: máy CI chạy script từ đó.
6. Đặt job `qkit-check` làm kiểm tra bắt buộc của nhánh mặc định (bộ luật nhánh trên GitHub).
7. Sau khi đẩy, chạy `python .workflow/scripts/flow.py repo-check` trên máy có `gh` để xem nhánh đã đòi kiểm tra này chưa.

Job bắt buộc trong mẫu cố ý không có bộ lọc `paths:`. Nếu có bộ lọc, kiểm tra bắt buộc có thể không chạy trên một pull request, và pull request đó bị kẹt ở trạng thái chờ (G1, chưa kiểm). Chỉ thêm bộ lọc cho job không bắt buộc.

## `repo-check` và tự gộp

- `repo-check` cần lệnh `gh` đã đăng nhập (`gh auth status`). Không có `gh`, hoặc GitHub trả 403 / 404, thì mục đó là `UNKNOWN` kèm lý do; script không đoán.
- Mã thoát: 0 khi mọi mục `OK`; 1 khi có `WARN` hoặc `UNKNOWN`.
- Ở mức tự chủ `standard`, phiên chỉ tự gộp khi mục `required_checks` là `OK`: `python .workflow/scripts/flow.py autonomy merge` trả `GO`. Mọi trường hợp khác trả `ASK` và phiên hỏi người duyệt. Ở mức `cautious` phiên luôn hỏi.

## Chưa kiểm

Mười nhận định về GitHub chưa được kiểm trên repo thật: bản 4.0.0 không đẩy repo nào. Script không dựa vào câu trả lời của nhận định nào: `repo-check` chỉ báo điều nó đọc được.

| Mã | Nhận định |
|---|---|
| G1 | Tự gộp (`allow_auto_merge`, `gh pr merge --auto`) chờ đủ review và kiểm tra bắt buộc; kiểm tra bắt buộc không chạy thì pull request bị kẹt |
| G2 | Tùy chọn xóa nhánh sau khi gộp (`delete_branch_on_merge`) |
| G3 | Bộ luật trên nhánh chính; repo riêng tư ở gói Free có thể không dùng được |
| G4 | Dependabot hằng tuần, tự gộp bản vá |
| G5 | Số phút Actions cho repo riêng tư gói Free |
| G6 | Environment giới hạn theo tag, khóa chỉ cho job khai báo |
| G7 | Chứng thực artifact, ký bản phát hành |
| G8 | Đọc cấu hình bằng `gh api` |
| G9 | Quét khóa và chặn khi đẩy |
| G10 | Hàng đợi gộp |

Mẫu được kiểm theo cấu trúc (khóa bắt buộc, hai hệ điều hành, không có `paths:`, không có quyền ghi, có bước `ci-check`), không phân tích YAML đầy đủ, vì thư viện chuẩn của Python không đọc YAML. Mẫu chưa chạy trên GitHub Actions thật.
