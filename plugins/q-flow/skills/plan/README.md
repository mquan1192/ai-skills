Tiếng Việt · [English](README.en.md)

# q-flow:plan: kế hoạch dự án và bảng vấn đề hằng tuần

Gói `q-flow` · phiên bản 4.3.0 · chỉ chạy khi người dùng gõ (`disable-model-invocation: true`)

## 1. Skill làm gì, khi nào dùng

| Bạn cần | Gõ | Nhận được |
|---|---|---|
| Lập kế hoạch từ đặc tả | `/q-flow:plan make dac-ta.md` | File CSV: WBS, người làm, công ước lượng kèm mức thấp và cao, ngày, việc trước; phần trả lời nêu ngày xong, việc quyết định ngày đó, tải từng người, giả định cần xác nhận |
| Soát một kế hoạch có sẵn | `/q-flow:plan check ke-hoach.csv` | Danh sách lỗi theo việc; file chỉ được sửa khi bạn yêu cầu |
| Cập nhật bảng vấn đề / rủi ro (課題管理表) | `/q-flow:plan weekly van-de.csv` kèm ghi chú họp | Bản mới của tuần này, tuần trước giữ nguyên; tóm tắt mới, đã đóng, dời hạn, quá hạn |

Kế hoạch này cho **người** làm trong nhiều tuần. Nhiều phiên AI chia việc: `/q-flow:tasks`. Một thay đổi code kèm bằng chứng: `/q-flow:card`. Hình Gantt từ cùng file CSV: `/q-design:chart`.

Chỉ có khi cài dạng plugin (`/plugin install q-flow@qkit`); bản cài bằng thư mục không kèm skill này.

## 2. Hai lệnh kiểm

Chương trình `q` tính, không phải Claude; hai lệnh chỉ đọc file. Tên cột tiếng Việt, Anh, Nhật đều được nhận.

- `q flow plan-check`: mã trùng, vòng lặp, bắt đầu trước khi việc trước xong, tổng sai, thiếu người làm hoặc công, công không vừa số ngày, một người quá tải, ngày nghỉ, trễ hạn. In thêm đường găng, độ trễ cho phép, tổng công và ngày xong.
- `q flow raid-check`: dòng biến mất so với tuần trước, hạn bị dời, quá hạn, lâu không cập nhật, mở lại, đóng mà không có kết quả, thiếu người hoặc hạn.

FAIL là lỗi chắc chắn, CHECK là chỗ cần người xem. Bảng mã: [docs/details.md](../../docs/details.md#kiểm-kế-hoạch-và-bảng-vấn-đề).

## 3. Những điều nên biết

- **Ngày nghỉ chỉ lấy từ file bạn đưa** (`ngày,tên,ai`, thêm `đến ngày` khi nghỉ nhiều ngày), mỗi nước một file. Không có file thì chỉ biết thứ bảy, chủ nhật, và lệnh nói rõ là chưa kiểm ngày lễ.
- **Đường găng tính cả người làm**: một người làm lần lượt các việc của mình. `--links-only` cho cách tính cổ điển, chỉ theo liên kết giữa các việc.
- **Làm nửa ngày** phải nói bằng `--capacity "Hoa=0.5"`, nếu không lệnh coi là làm cả ngày.
- **Mã nên bắt đầu bằng chữ** (`A1.10`): Excel đổi 1.10 thành 1.1.
- File mẫu: [plan.csv](assets/plan.csv), [issues.csv](assets/issues.csv).

## 4. Đã thử và giới hạn

Thử bằng một model Claude thật với một đặc tả bốn người và hạn gấp, 4 lần có skill và 3 lần không. Cả 7 kế hoạch đều nói đúng là không kịp hạn. Khác nhau:

- Trong 15 việc hay bị quên (chờ khách trả lời, sửa sau review, dịch phần sửa, hỗ trợ UAT, bàn giao, …), có skill nêu 14 đến 15 việc, không skill 6 đến 7. Danh sách này có trong chữ của skill nên một phần kết quả là đương nhiên.
- Chỉ bản có skill ghi mức thấp, cao và căn cứ của ước lượng.
- Quá tải trong một tuần mà không nói: 2 trong 3 bản không skill (135 % và 137 %), 1 trong 4 bản có skill (108 %).
- Một lần chạy có skill tốn khoảng 0,31 đến 0,39 USD, không skill 0,24 đến 0,27 USD.

Giới hạn:

- **Skill không làm ước lượng đúng hơn.** Ngày xong của các lần chạy cách nhau nhiều tuần, có skill hay không. Hãy sửa số theo kinh nghiệm của đội.
- Lệnh không biết việc nào còn thiếu; phần đó Claude đọc.
- Từ trạng thái không có trong danh sách được tính là đang mở và được nêu ra; `--closed` nhận thêm từ.
- Chưa đọc `.xlsx` (lưu thành CSV trước), cấp WBS chia ra nhiều cột (大項目, 中項目), công tính bằng giờ hoặc tháng, liên kết kiểu bắt đầu tới kết thúc.
- Chưa thử trên Windows và trên file thật của dự án.
