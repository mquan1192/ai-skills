Tiếng Việt · [English](SECURITY.en.md)

# Chính sách bảo mật

## Phiên bản được hỗ trợ

Chỉ bản phát hành mới nhất của cả bộ được hỗ trợ ([Releases](https://github.com/mquan1192/ai-skills/releases/latest)). macOS và Linux arm64 ở lại bản 3.1.0; bản này không còn được phát triển thêm. Bản cũ hơn: hãy nâng cấp ([UPGRADING.md](UPGRADING.md)).

## Cách báo cáo

- Dùng tính năng báo cáo lỗ hổng riêng tư của GitHub: vào tab Security của repository, chọn "Report a vulnerability".
- Không mở issue công khai cho lỗ hổng bảo mật.
- Không đưa bí mật, dữ liệu cá nhân hoặc nội dung dự án riêng tư vào báo cáo. Hãy mô tả bằng ví dụ trung tính.

## Những gì được coi là lỗ hổng

- Script cài đặt hoặc hook chạy mã ngoài những gì tài liệu đã mô tả.
- Hook hoặc script dùng mạng ngoài các trường hợp nêu ở dưới.
- Ghi file ra ngoài các vị trí tài liệu đã nêu.
- Trình cài đặt ghi đè file mà người dùng đã chỉnh sửa.
- Chạy một chương trình tải về có SHA-256 khác giá trị ghi trong gói.
- Làm lộ từ khóa riêng tư qua log (bộ quét quyền riêng tư chỉ in `term#<n>`).
- Bí mật bị commit vào repository.

## Thiết kế mặc định của các plugin

Phần này dành cho người rà soát:

- Một chương trình `q` viết bằng Rust; mã nguồn ở `rust/`, cả workspace cấm mã `unsafe`.
- Mạng: `q-core` tải `q` từ GitHub Release của đúng phiên bản ở phiên đầu tiên (`QKIT_BOOT=off` thì không tải) và chỉ cài khi SHA-256 khớp; `q setup fetch` làm việc này khi bạn gọi; `q flow ma-run` chỉ gọi Claude API sau khi bạn bật. Hai lệnh dùng công cụ bạn đã đăng nhập, chỉ khi bạn chạy chúng: `q flow repo-check` đọc thiết lập của repo bằng `gh`, và phép thử kích hoạt của `q-lab` gọi `claude -p`.
- Hook chỉ in văn bản ngắn, và lỗi trong hook không làm Claude Code dừng. Hook ghi vào thiết lập của dự án trong đúng một trường hợp: `.qkit.json` của dự án có `"auto_enable": true` thì hook bật gói Q Kit phù hợp (không bao giờ bật gói khác) trong `.claude/settings.local.json` và báo lại. Gói bạn đã tắt theo tên vẫn tắt.
- Trình cài đặt có chế độ chạy thử (dry run), bản sao lưu kèm SHA-256 và thao tác hoàn tác.
- Không gửi gì về dự án của bạn đi đâu, trừ phần việc bạn giao cho `q flow ma-run`.

## Phản hồi

Báo cáo được xác nhận trong vòng 7 ngày. Việc sửa lỗi được thực hiện theo khả năng tốt nhất. Nếu muốn, bạn sẽ được ghi nhận trong phần ghi chú phát hành. Dự án không có chương trình thưởng.

## Dữ liệu riêng tư trong lịch sử repository

Nếu bạn thấy dữ liệu riêng tư (tên, đường dẫn, khóa) trong lịch sử repository, hãy báo cáo riêng tư theo cùng cách trên. Nêu mã commit và tên file, không nêu giá trị.
