# Ví dụ: một card ở chế độ solo trên dự án mẫu "demo"

Dự án mẫu có script `tools/hello.py` cần sửa lời chào, kèm test `tools/test_hello.py`. Các lệnh chạy từ thư mục gốc
dự án, sau khi cài gói (README, mục "Cài từ GitHub (tự cập nhật)") và tạo thư mục card bằng `--init-data`. Cần Python 3.8 trở
lên; trên Windows có thể thay `python` bằng `py -3`. Xem tùy chọn của từng lệnh bằng
`python .workflow/scripts/flow.py <lệnh> --help` nếu một tham số bị từ chối.

## 1. Tạo card và baseline

```bash
cp -r docs/cards/_TEMPLATE docs/cards/001-demo-hello
# Sửa docs/cards/001-demo-hello/CARD.md: zones: [tools], Acceptance: "lời chào đổi, test PASS"
python .workflow/scripts/flow.py manifest 001-demo-hello --baseline --as SOLO
```

## 2. Làm tại chỗ và gate

```bash
# Sửa tools/hello.py trực tiếp trong dự án (vùng in-place), thêm hoặc cập nhật tools/test_hello.py
python .workflow/scripts/flow.py gate 001-demo-hello --as SOLO
```

Gate chạy mọi tệp `test_*.py` trong vùng (tệp phải tự chạy test khi được gọi: `if __name__ == "__main__":
unittest.main()`) và các lệnh khai trong `gate.tests` của config. Không có test nào thì gate báo FAIL.

## 3. Đóng băng và review độc lập

```bash
python .workflow/scripts/flow.py ticket send 001-demo-hello --as SOLO --to REVIEW --phase REVIEW
python .workflow/scripts/flow.py ticket accept 001-demo-hello --as SOLO
# sub-agent chỉ đọc review xong, ghi kết luận:
python .workflow/scripts/flow.py ticket done 001-demo-hello --as SOLO --agent "subagent:sonnet" --note "PASS no findings"
```

Claude khởi động một sub-agent chỉ đọc, đưa card và digest đã đóng băng; sub-agent đọc các file rồi trả `PASS` hoặc
`FAIL`. Trước và sau lượt review, Claude chạy `flow.py manifest 001-demo-hello` để chắc digest không đổi. Kết luận
được ghi vào vé.

## 4. Release

```bash
python .workflow/scripts/flow.py release 001-demo-hello --if-safe --as SOLO --dry-run
python .workflow/scripts/flow.py release 001-demo-hello --if-safe --as SOLO
```

`tools/` không phải đường dẫn bảo vệ nên không cần dòng duyệt. Nếu card đổi `.workflow/scripts/` hoặc `CLAUDE.md`, phần
Decisions của card phải có dòng do người duyệt tự gõ:

```text
- owner 05/01 10:30: "duyệt cài script mới" -> approves .workflow/scripts/
```

## 5. Khi file đổi sau khi đóng băng

Review thấy digest lệch thì đóng vé bằng ghi chú `OUTDATED`, không có kết luận. Chạy lại gate, đóng băng lại ở digest
hiện tại và review lại.
