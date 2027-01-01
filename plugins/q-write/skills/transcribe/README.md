Tiếng Việt · [English](README.en.md)

# transcribe: từ bản ghi âm đến lời chép đã soát

Gói `q-write` · skill gõ lệnh, router có nhắc khi yêu cầu nói tới gỡ băng, chép lời

## 1. Skill làm gì, khi nào dùng

`transcribe` chép lời một file ghi âm hay video (Việt, Nhật, Anh, kể cả nói lẫn) bằng engine nhận dạng tiếng nói đã cài trên máy, rồi soát lời chép trước khi giao. Âm thanh không rời máy.

Engine hay viết câu trôi chảy ở chỗ không ai nói, và bỏ mất chỗ không hiểu mà không báo. Vì vậy skill tìm chỗ đáng ngờ bằng lệnh, nghe lại riêng những chỗ đó, và đưa bạn danh sách phải tự nghe: số, ngày, tiền, tên.

**Dùng khi** có bản ghi âm cuộc họp, phỏng vấn, bài giảng, hoặc cả thư mục video cần lời chép.

**Không dùng khi** đã có lời chép: biên bản, tóm tắt là việc của `digest`; phụ đề là `q-video:subtitle`.

| Bạn gõ | Nhận được |
|---|---|
| `/q-write:transcribe hop.m4a --lang vi,ja --speakers 4` | Lời chép từng lượt nói `[mm:ss] Tên: lời`, kết quả soát, chỗ phải nghe lại |
| `/q-write:transcribe bai-giang/` | Lời chép cả thư mục; dừng giữa chừng thì lần sau làm tiếp |

## 2. Cần gì

- Một engine và mô hình đã có trên máy, cùng `ffmpeg`. Skill không tự cài, không tự tải: thiếu gì thì nói thiếu gì, lấy ở đâu, giấy phép nào, rồi dừng.
- Lệnh `q` để soát. Thiếu `q` thì Claude soát bằng mắt theo các dòng "Without q" và nói rõ kiểm nào chưa chạy.

Các engine, mô hình, câu lệnh: `references/engines.md`. Họp nhiều người: `references/turns.md`. Chạy cả thư mục: `references/batch.md`.

## 3. Cách làm

1. Hỏi ngôn ngữ, số người nói, tên riêng, dùng lời chép để làm gì.
2. Tìm engine đã cài; đổi âm thanh sang WAV 16 kHz một kênh trong thư mục làm việc.
3. Chạy thử 2 đến 3 phút giữa file, báo trước thời gian cho cả file.
4. Chép lời; họp nhiều ngôn ngữ thì tách lượt nói trước, chép từng lượt. Giọng tiếng Việt chép bằng mô hình chỉ biết tiếng Việt, thứ tiếng khác giữ mô hình chung.
5. Soát bằng `q write transcript-check`, nghe lại chỗ bị đánh dấu.
6. Hỏi bạn nhãn nào là ai, rồi mới ghi tên.

## 4. Giới hạn

- Không chương trình nào biết một câu có được nói thật hay không. Câu bịa đúng ngôn ngữ, đúng tốc độ thì lệnh soát không thấy.
- Đã chạy thật với sherpa-onnx: trên Linux với một cuộc họp tổng hợp bằng máy 4 phút; trên Windows với 5 phút giọng thật (hội thoại dạy tiếng Việt thập niên 1960 xen sách nói tiếng Nhật). Ở clip thật, phần tiếng Việt sai 30 % với mô hình chung, 6,5 % với mô hình tiếng Việt. Chưa thử trên một cuộc họp thật.
- Mô hình tiếng Việt không viết dấu câu và không viết hoa tên riêng.
- Trên cuộc họp thử có tiếng ồn, Claude chép đúng ngang nhau khi có và không có skill (3 lần và 2 lần chạy, engine đã chỉ sẵn). Skill thêm bước soát bằng lệnh, luật không tự đoán chữ, và cách làm cả thư mục.
- Tách người nói có thể nhầm khi nhiều người nói chồng nhau.

## 5. Kiểm thử

- `cargo test --locked -p qwrite --test transcript_check` (trong `rust/`): từng luật của lệnh soát.
- `evals/transcribe.triggers.json`: câu gọi skill và câu dễ nhầm, ba ngôn ngữ.
