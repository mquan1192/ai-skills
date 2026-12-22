> Chỉ dùng ở chế độ multi (`mode: multi`). Chế độ solo không cần tệp này. / Multi mode only (`mode: multi`); solo mode does not use this file.

# Retro RETRO-YYYY-Www (nhìn lại sprint <dd/mm> → <dd/mm>)

Do LEAD viết cùng ngày với báo cáo sprint; tối đa 1 trang. Mỗi phiên có thể gửi ý kiến bất cứ lúc nào dưới dạng yêu cầu cải tiến (5 dòng: Vấn đề gặp · Điều làm tốt · Điều chưa tốt · Đề xuất · Chi phí / rủi ro). Cuối tuần LEAD hỏi từng phiên đang hoạt động một dòng "RETRO SPRINT-…: gửi ý trước <giờ>"; không có ý thì không cần trả lời.

## 1. Tốt
- <điều làm tốt, một dòng mỗi ý>

## 2. Chưa tốt
- <điều chưa tốt, một dòng mỗi ý>

## 3. Con số của tuần
Vé `OUTDATED` <n> · việc có hơn một vòng sửa <n> · việc chuyển sang tuần sau <n> · mẫu lặp của cảnh báo sai từ hook bảo vệ <n hoặc "không dùng">.

## 4. Đề xuất (tối đa 5)
Mỗi đề xuất liệt kê các lựa chọn với Ưu / Nhược; lựa chọn khuyến nghị ghi đầu tiên.

| # | Đề xuất | Lựa chọn | Ưu | Nhược | Chi phí / rủi ro |
|---|---|---|---|---|---|
| 1 | <đề xuất> | A (đề xuất): <…> / B: <…> | <…> | <…> | <…> |

## 5. Câu duyệt
Người duyệt trả lời một dòng:
```text
IDEA-YYYYMMDD: duyệt <số đề xuất, ví dụ 1, 3>; không duyệt <số>
```
Sau khi duyệt, LEAD mở **một** thẻ `retro-YYYY-Www` chứa mọi thay đổi quy tắc / kỹ năng, kèm **một** câu duyệt chung nêu tất cả đường dẫn được bảo vệ. Mỗi tuần tối đa một lần cập nhật quy trình, trừ việc mức đỏ.
