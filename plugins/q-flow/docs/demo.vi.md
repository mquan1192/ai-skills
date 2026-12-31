# Ví dụ: một card ở chế độ solo trên dự án mẫu "demo"

Dự án mẫu có script `tools/hello.py` cần sửa lời chào, kèm test `tools/test_hello.py`. Các lệnh chạy từ thư mục gốc
dự án, sau khi cài gói (README, mục "Cài, kiểm, gỡ") và tạo thư mục card bằng
`q setup plugin flow --target . --init-data --apply`. Test của dự án mẫu viết bằng Python nên máy cần có Python 3. Xem
tùy chọn của từng lệnh bằng `q flow <lệnh> --help` nếu một tham số bị từ chối.

## 1. Tạo card và baseline

```bash
cp -r docs/cards/_TEMPLATE docs/cards/001-demo-hello
# Sửa docs/cards/001-demo-hello/CARD.md: card: 001-demo-hello, zones: [tools], Acceptance: "lời chào đổi, test PASS"
q flow manifest 001-demo-hello --baseline --as SOLO
```

Chụp baseline trước khi sửa file. Dự án không có git thì thêm `--keep-copy` để giữ một bản chép của vùng, dùng khi cần
quay lui.

## 2. Làm tại chỗ và gate

```bash
# Sửa tools/hello.py trực tiếp trong dự án (vùng in-place), thêm hoặc cập nhật tools/test_hello.py
q flow gate 001-demo-hello --as SOLO
```

Test nằm cạnh file nó kiểm thì phải tự thêm thư mục của mình vào `sys.path` trước dòng `import hello`, vì gate gọi Python
với `-I`: `sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))`.

Gate chạy mọi tệp `test_*.py` trong vùng (tệp phải tự chạy test khi được gọi: `if __name__ == "__main__":
unittest.main()`) và các lệnh khai trong `gate.tests` của config. Không có test nào thì gate báo FAIL. Không có file nào
đổi so với baseline thì gate từ chối: thường là do baseline chụp sau khi đã sửa, hoặc khai sai vùng.

## 3. Đóng băng và review độc lập

```bash
q flow review start 001-demo-hello --as SOLO
# sub-agent chỉ đọc review xong; Claude lưu nguyên văn báo cáo vào receipts/review-01.md của card, rồi ghi kết luận:
q flow review done 001-demo-hello --as SOLO --agent "subagent:sonnet" --report receipts/review-01.md --note "PASS no findings"
```

`review start` làm liền bốn việc: xem file đổi ngoài vùng, chạy gate, gửi vé review, nhận vé. Đã chạy `q flow gate` ở mục 2 thì
nó chạy gate lại. `review done` ghi kết luận rồi in luôn những gì `release` sẽ kiểm. Các lệnh rời (`scope-check`, `gate`,
`ticket send`, `ticket accept`, `ticket done`) vẫn dùng được.

Claude khởi động một sub-agent chỉ đọc, đưa card và digest đã đóng băng; sub-agent đọc các file rồi trả `PASS` hoặc
`FAIL`. File đổi sau khi đóng băng thì vé thành `OUTDATED`. Kết luận được ghi vào vé; `PASS` phải kèm file báo cáo có ít nhất một
`file:line` và không trái với `PASS`.

## 4. Release

```bash
q flow release 001-demo-hello --if-safe --as SOLO --dry-run
q flow release 001-demo-hello --if-safe --as SOLO
```

`tools/` không phải đường dẫn bảo vệ nên không cần dòng duyệt. Nếu card đổi `CLAUDE.md` hoặc `.github/workflows/`, phần
Decisions của card phải có dòng do người duyệt tự gõ, nêu 12 ký tự đầu của digest:

```text
- owner 05/01 10:30: "duyệt workflow mới, digest 62cbbd8c6017" -> approves .github/workflows/
```

## 5. Khi file đổi sau khi đóng băng

Review thấy digest lệch thì đóng vé bằng ghi chú `OUTDATED`, không có kết luận. Chạy lại gate, đóng băng lại ở digest
hiện tại và review lại.
