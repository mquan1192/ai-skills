> Chỉ dùng ở chế độ multi (`mode: multi`). Chế độ solo không cần tệp này. / Multi mode only (`mode: multi`); solo mode does not use this file.

# Báo cáo sprint SPRINT-YYYY-Www (<dd/mm> → <dd/mm>)

Do LEAD viết vào cuối tuần (xem `sprint.report_day` trong `workflow.config.json`), thay cho báo cáo gom cuối ngày hôm đó; tối đa 1 trang. Các con số đếm bằng script hoặc mô hình nhỏ.

## 1. Mục tiêu của sprint
| Mục tiêu | Đạt / chưa đạt | Ghi chú |
|---|---|---|
| <mục tiêu 1> | đạt / chưa đạt | <một dòng> |

## 2. Đã xong
| TASK | Kết quả | Tệp |
|---|---|---|
| TASK-YYYYMMDD-NN | <kết quả một dòng> | `<đường dẫn>` |

## 3. Chưa xong
| TASK | Đang ở bước nào | Lý do | Chuyển sang tuần sau / dừng |
|---|---|---|---|
| TASK-YYYYMMDD-NN | <bước> | <lý do> | chuyển / dừng |

## 4. Đang chờ người duyệt
Danh sách mã INBOX-NN còn mở: <INBOX-NN, INBOX-NN>.

## 5. Con số
| Chỉ số | Giá trị |
|---|---|
| Việc xong / chuyển sang tuần sau / thêm giữa sprint | <n> / <n> / <n> |
| Giờ theo từng bước (nhật ký thời gian) | <BUILD n giờ, REVIEW n giờ …> |
| Số việc có hơn một vòng sửa | <n> |
| Vé `OUTDATED` | <n> |

## 6. Tuần sau
- Ứng viên cho sprint kế tiếp: <việc> · <việc>
- Việc cần người duyệt quyết trước thứ Hai: <việc hoặc "không có">
