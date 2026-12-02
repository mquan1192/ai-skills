Tiếng Việt · [English](SECURITY.en.md)

# Chính sách bảo mật

## Phiên bản được hỗ trợ

Mỗi plugin (`kb`, `flow`, `writing-style`, `design`) được hỗ trợ ở phiên bản MAJOR mới nhất, hiện là v2.x. Phiên bản v1 (các tên bắt đầu bằng `q-…`) không còn được hỗ trợ; hãy chuyển sang v2.

## Cách báo cáo

- Dùng tính năng báo cáo lỗ hổng riêng tư của GitHub: vào tab Security của repository, chọn "Report a vulnerability".
- Không mở issue công khai cho lỗ hổng bảo mật.
- Không đưa bí mật, dữ liệu cá nhân hoặc nội dung dự án riêng tư vào báo cáo. Hãy mô tả bằng ví dụ trung tính.

## Những gì được coi là lỗ hổng

- Script cài đặt hoặc hook chạy mã ngoài những gì tài liệu đã mô tả.
- Hook hoặc script gửi dữ liệu qua mạng (các plugin không thực hiện cuộc gọi mạng nào).
- Ghi file ra ngoài các vị trí tài liệu đã nêu.
- Trình cài đặt ghi đè file mà người dùng đã chỉnh sửa.
- Làm lộ từ khóa riêng tư qua log (bộ quét quyền riêng tư chỉ in `term#<n>`).
- Bí mật bị commit vào repository.

## Thiết kế mặc định của các plugin

Phần này dành cho người rà soát:

- Chỉ dùng thư viện chuẩn của Python, chạy với `python -I`.
- Hook chạy qua một lớp bọc luôn thoát với mã 0 và chỉ in văn bản ngắn.
- Trình cài đặt có chế độ chạy thử (dry run), bản sao lưu kèm SHA-256 và thao tác hoàn tác.
- Không có dữ liệu nào được gửi qua mạng.

## Phản hồi

Báo cáo được xác nhận trong vòng 7 ngày. Việc sửa lỗi được thực hiện theo khả năng tốt nhất. Nếu muốn, bạn sẽ được ghi nhận trong phần ghi chú phát hành. Dự án không có chương trình thưởng.

## Dữ liệu riêng tư trong lịch sử repository

Nếu bạn thấy dữ liệu riêng tư (tên, đường dẫn, khóa) trong lịch sử repository, hãy báo cáo riêng tư theo cùng cách trên. Nêu mã commit và tên file, không nêu giá trị.
