# Ví dụ trước / sau (ví dụ 18–23)

Phần của before-after-examples.md (tách thành 4 file: examples-1-9.md, examples-10-14.md, examples-15-17.md, examples-18-23.md).

Các cặp sửa tốt và sửa sai, mỗi cặp có lý do trong một dòng. Mọi ví dụ đều là nội dung bịa, trung tính (Công ty A, máy quét M1, phần mềm Lịch kho, chị Lan …); tên trong ví dụ chỉ là dữ liệu minh họa, không phải quy tắc. Mỗi ví dụ nêu điều nó dạy và chế độ áp dụng. Quy tắc gốc: W-1 … W-5 ở `style-guide-general.md` và `style-guide-vi.md`; W-6, W-7 ở cổng tự soát của `SKILL.md`.

## 18. Bỏ dàn dựng và câu chốt (VI · Humanize)

Trước: "Bản cập nhật lần này không chỉ là một bản vá lỗi, mà là một bước ngoặt trong hành trình nâng tầm trải nghiệm người dùng. Thời gian tải trang giảm từ 3,2 giây xuống 1,1 giây. Đó mới là điều thực sự quan trọng."

Sau: "Bản cập nhật lần này giảm thời gian tải trang từ 3,2 giây xuống 1,1 giây."

Sai: "Bản cập nhật giúp trang tải nhanh hơn đáng kể." (mất con số)

Vì sao: phủ định để nâng (`ai-tells-a-b.md` mục 1), thổi phồng (`ai-tells-c-f.md` mục 13) và câu chốt (mục 2) không thêm sự thật; con số là thông tin duy nhất và phải giữ nguyên.

## 19. Humanize không đụng tin nhắn đã tự nhiên (VI · Humanize)

Trước: "a ơi build trên staging lại fail r, e đang xem log, chắc tầm 30p nữa e báo lại nhé"

Sau: (giữ nguyên)

Sai: "Anh ơi, bản build trên môi trường staging lại thất bại. Em đang kiểm tra log và sẽ báo lại sau khoảng 30 phút."

Vì sao: tin chat viết tắt, câu ngắn là văn người; không có dấu hiệu AI nào thì trả nguyên văn (`SKILL.md` § Quy tắc đầu ra).

## 20. Thông báo lỗi theo Plain (EN · Plain)

Trước: "Oops! Something went wrong while attempting to establish a connection. Please ensure your credentials are properly configured and try again."

Sau: "The connection to the database failed. The password for user `app` was not correct. Set `DB_PASSWORD` and connect again."

Sai: "Connection failed." (mất việc người dùng phải làm)

Vì sao: điều gì xảy ra → nguyên nhân → việc cần làm (`plain-language-templates.md` § 5). Chỉ dùng nguyên nhân khi nguồn (log) cho biết; không biết thì bỏ câu nguyên nhân, không đoán.

## 21. Dịch thư báo trễ hạn sang tiếng Nhật (VI → JA · Translate)

Trước: "Chào anh Tanaka, em báo anh là bản thiết kế màn hình đăng nhập dự kiến trễ 2 ngày, từ 03/12 sang 05/12, vì bên em đang chờ khách xác nhận yêu cầu mật khẩu. Nhờ anh xem giúp lịch review có dời được không ạ."

Sau: "田中さん

ログイン画面の設計書についてご報告します。お客様によるパスワード要件の確認待ちのため、提出が2日遅れ、12/3から12/5になる見込みです。
恐れ入りますが、レビュー日程を変更していただけるかご確認いただけますでしょうか。
よろしくお願いいたします。"

Sai: "…12/5に提出します。" (bỏ mất "見込み", biến dự kiến thành cam kết); "レビュー日程を変更してください。" (lời nhờ thành mệnh lệnh)

Vì sao: giữ mức chắc chắn (ngày mới còn phụ thuộc việc khách xác nhận → 見込み), giữ lý do và hai mốc ngày; cấp dưới gửi người Nhật dùng です・ます, 謙譲語 và câu đệm (`translation-tone.md` § 2–3). Thư không theo quy tắc khoảng trắng của tài liệu mới (`style-guide-ja-en.md` § 2).

## 22. Câu trả lời trong luồng: quyết định lên đầu (VI · Rewrite)

Trước: "Em đã xem lại vấn đề anh nêu. Lỗi xảy ra do hàm tính thuế làm tròn trước khi cộng. Em đã chạy lại 120 hóa đơn mẫu, 4 hóa đơn lệch 1 đồng. Vì hàm này dùng chung cho cả module báo cáo nên em nghĩ không nên sửa trong PR này. Em đề xuất tách ticket riêng."

Sau: "Em đề xuất không sửa trong PR này mà tách ticket riêng: hàm tính thuế dùng chung với module báo cáo, sửa ở đây phải kiểm lại cả phần đó. Lỗi do làm tròn trước khi cộng; 4 / 120 hóa đơn mẫu lệch 1 đồng."

Vì sao: người đọc đã có ngữ cảnh (`ai-tells-c-f.md` mục 26); đề xuất vẫn là đề xuất, giữ đủ số 4 / 120 và nguyên nhân.

## 23. Giữ thuật ngữ tiếng Anh trong chat kỹ thuật (VI · Polish)

Trước: "Sau khi xem xét xong thì mình sẽ hợp nhất nhánh vào nhánh chính rồi triển khai lên môi trường sản xuất."

Sau: "Review xong thì mình merge vào main rồi deploy lên production."

Sai: giữ "hợp nhất nhánh", "môi trường sản xuất" trong tin chat của nhóm dev.

Vì sao: chat kỹ thuật dùng thuật ngữ tiếng Anh với ngữ pháp tiếng Việt (`vietnamese-register-terms.md` § 3); tài liệu đặc tả chính thức thì có thể dùng từ tiếng Việt, theo glossary.

## Thêm ví dụ mới

Chỉ thêm ví dụ trung tính hoặc đã được duyệt dùng; không dữ liệu dự án, không tên thật. Khung mẫu:

```
## <n>. <điều ví dụ dạy> (<ngôn ngữ> · <chế độ>)

Trước: "<văn bản nguồn>"

Sau: "<văn bản đã sửa>"

Sai: "<cách sửa dễ gặp nhưng sai>"   (tùy chọn)

Vì sao: <một dòng - quy tắc mà ví dụ cho thấy>
```
