Tiếng Việt · [English](README.en.md)

# report: lời và khung mục của báo cáo, tờ trình, tài liệu dự án

Gói `q-write` · có từ phiên bản 3.0.1 · skill do mô hình tự gọi hoặc người dùng gõ · chạy như nhau ở `solo` và `multi`

## 1. Skill làm gì, khi nào dùng

`report` viết phần lời của báo cáo bằng tiếng Việt, Nhật, Anh: khung mục theo loại, kết luận đặt trước, số liệu đúng
nguồn, văn phong đúng loại văn bản. Dàn trang, in HTML / PDF là việc của `q-design:print`. Tóm tắt, so hai bản
và mọi biên bản họp thuộc `q-write:digest`.

**Dùng khi** viết báo cáo một trang để phát hay để trình bày miệng, báo cáo kỹ thuật / kiểm thử, báo cáo tiến độ, tờ trình hoặc 稟議書, báo cáo sự cố (障害報告書),
bảng câu hỏi gửi khách (質問票), yêu cầu thay đổi, tài liệu bàn giao, giả định của bản ước lượng, ghi chú phát hành, hướng dẫn chuyển đổi bản, hoặc soát một báo cáo có sẵn. Ví dụ (từ `evals/report.triggers.json`):

- "Viết báo cáo kết quả kiểm thử hiệu năng từ số liệu đính kèm: kết luận trước, có Nhận xét và Định hướng."
- "Write an approval request for buying two more servers, comparing the options and costs."
- "サーバー2台の追加購入の稟議書を作成してください。案の比較と費用も入れてください。"

| Cách cài | Lệnh gọi |
|---|---|
| Plugin (`/plugin install q-write@qkit`) | `/q-write:report report \| brief \| status \| approval \| incident \| qa \| change \| handover \| estimate \| release \| migration \| audit [file] [--lang vi\|ja\|en]` |

## 2. Cách hoạt động

1. Hỏi phần còn thiếu: người đọc, mục đích, loại, ngôn ngữ, nguồn, mẫu của tổ chức (mẫu có sẵn được ưu tiên).
2. Liệt kê những gì phải giữ: số liệu, ngày, tên, điều kiện, quyết định, điểm còn mở.
3. Viết phần tóm tắt sau cùng, đặt lên đầu; điền khung theo loại (`frames.md`; `incident`, `qa`, `change`,
   `handover`, `estimate`: `frames-project.md`). Tên mục của năm loại này theo thông lệ, không có chuẩn nào quy định.
   Loại `brief`: tối đa 350 chữ và một bảng (`frames.md` § 9); lời nói đi kèm do `/q-write:present talk` viết.
4. Đề mục là đại ý ngắn của phần dưới; liệt kê thành gạch đầu dòng; ➞ đầu dòng cho kết luận, suy luận, ※ cho ghi chú.
5. Chỉnh lời theo file ngôn ngữ (`vi.md`, `ja.md`, `en.md`), chạy `q write report-lint`, rồi bàn giao.

Quy ước tiếng Việt lấy Nghị định 30/2020/NĐ-CP làm mẫu (phạm vi pháp lý là cơ quan nhà nước); quy ước tiếng Nhật theo
「公用文作成の考え方」 (2022).

## 3. Kiểm bằng máy

`q write report-lint` (chạy trên máy, không ghi file) kiểm 12 luật R01–R12: còn chỗ trống, kết
luận không đặt trước, số mục nhảy cóc, lẫn kiểu ngày, số viết kiểu Anh trong văn bản tiếng Việt, lẫn です・ます với
である, câu quá dài, bảng thiếu chú thích đánh số, chữ viết tắt chưa có dạng đầy đủ, số thay đổi không có mốc so sánh (ý từ unslop, CC BY 4.0), đề mục quá dài, liệt kê từ ba mục trong một câu. Bỏ qua khối code. Mã thoát 1 khi
có FAIL. Loại không có trong `--type` (`brief`, năm loại dự án, `release`, `migration`): chạy `--type report`, khung xem bằng mắt.

## 4. Kiểm thử

- `cargo test --locked -p qwrite --test report_lint` (trong `rust/`): từng luật của lệnh.
