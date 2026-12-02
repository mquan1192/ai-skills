Tiếng Việt · [English](CONTRIBUTING.en.md)

# Hướng dẫn đóng góp

Cảm ơn bạn đã quan tâm đến dự án. Issue và pull request có thể viết bằng tiếng Việt, tiếng Anh hoặc tiếng Nhật.

## Trước khi gửi PR

- Mỗi PR chỉ đổi một plugin.
- Chạy `python -I -B tools/check.py` và đảm bảo kết quả thoát với mã 0.
- Không thêm dependency mới, không gọi mạng, không dùng symlink.
- Không sửa tay các file sinh tự động:
  - `MANIFEST.json`: chạy `tools/build_manifest.py --write`.
  - Các bản sao từ `shared/`: chạy `tools/sync_shared.py --write`.

## Commit message

Dùng Conventional Commits bằng tiếng Anh, với scope là tên plugin, ví dụ `fix(kb): …`.

## Mô tả PR

- Nêu thay đổi gì và vì sao.
- Nêu các kiểm tra đã chạy và kết quả.
- Nếu có dùng công cụ AI, ghi rõ model hoặc công cụ nào, và tách phần "quyết định của con người" khỏi phần "đề xuất của AI".

## Quyền riêng tư

Không đưa tên dự án, công ty hoặc cá nhân thật, tên host nội bộ, IP, đường dẫn tuyệt đối, địa chỉ e-mail hay khóa vào code, ví dụ, test, commit message hoặc ảnh chụp màn hình. Hãy dùng ví dụ trung tính (đơn hàng, kho hàng, example.com).

CI chạy bộ quét quyền riêng tư với các mẫu tích hợp sẵn. Người bảo trì còn quét thêm bằng danh sách từ riêng, nên PR có thể được yêu cầu đổi cách diễn đạt mà không nêu từ cụ thể.

Hãy dùng địa chỉ e-mail noreply của GitHub cho commit.

## Người bảo trì

Xem `docs/maintainers/WORKFLOW.md` (git hook trong `tools/githooks/`, danh sách từ, các bước phát hành). Người đóng góp bên ngoài không cần cài các hook này.

## Giấy phép

Đóng góp của bạn được cấp phép theo Apache-2.0 (giấy phép nhận vào giống giấy phép phát hành ra).
