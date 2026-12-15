[English](semantic-model.en.md) · Tiếng Việt

# kb: tìm theo nghĩa bằng model tùy chọn (multilingual-e5-small)

Trang này nói về model cục bộ tùy chọn giúp `kb` tìm một mục theo nghĩa, không chỉ theo từ. Model **tắt theo mặc định**. Khi không có model, `kb` dùng tìm theo từ khóa và không có gì hỏng.

## Model là gì

- Một model embedding nhỏ chạy trên máy của anh, `multilingual-e5-small` (bản 20261118), qua ONNX (`onnxruntime`, chỉ CPU). Văn bản không rời khỏi máy và không có lời gọi mạng nào.
- Model giúp khi câu hỏi tự nhiên dùng từ khác với trang (diễn đạt khác, hoặc hỏi một ngôn ngữ mà trang viết ngôn ngữ khác). Câu hỏi có số, ngày, mã, đường dẫn, định danh hoặc mã lỗi luôn dùng tìm theo từ khóa.
- Dung lượng: khoảng 268 MB (file zip của bản phát hành). Model **không** nằm trong repo này và không nằm trong zip của plugin; model được giao riêng dưới tên `KB-Model_multilingual-e5-small_20261118.zip`.
- Giấy phép: MIT theo model card của dự án gốc. **Cần xác minh**: repo này không giữ file giấy phép của model; hãy kiểm file giấy phép trong zip model trước khi chia sẻ, và thêm vào thông báo bản quyền của riêng anh.

## Cần gì

1. Thư mục model (xem "Đặt model").
2. Gói Python `onnxruntime` và `numpy` (plugin không tự cài; anh tự cài nếu quyết định dùng model).
3. Python 3.10 trở lên có SQLite FTS5, như phần còn lại của plugin.

## Đặt model

Thư mục model nằm trong dự án, dưới `.qkb/models/<tên>/` (dự án là thư mục chứa `.qkb/`; model đặt theo từng dự án, không chia sẻ qua git, nên để ngoài quản lý phiên bản):

```text
.qkb/models/<tên>/
  onnx/model.onnx        (hoặc model.onnx ngay trong thư mục)
  tokenizer.json
  MODEL.txt              mỗi file một dòng: <đường dẫn tương đối>  sha256 <64 ký tự hex>
```

`MODEL.txt` là bản ghi đi kèm zip model. Engine từ chối model có file không khớp bản ghi này. Chỉ file `.onnx` và `.json` được mở; symlink và junction trong thư mục bị từ chối.

Vị trí được đặt bằng một khóa cấu hình, **không** dùng biến môi trường: `embedding.model` trong `.qkb/config.json` là tên thư mục `<tên>`. Mặc định: rỗng, nghĩa là "không có model".

## Bật

Trong `.qkb/config.json` thêm (các khóa khác giữ nguyên):

```json
{
  "embedding": {"backend": "onnx-local", "model": "<tên>", "mode": "auto"}
}
```

| Khóa | Giá trị | Ý nghĩa |
|---|---|---|
| `backend` | `none` (mặc định), `onnx-local` | `none` = tắt tìm bằng model |
| `model` | tên thư mục dưới `.qkb/models/` | không chứa `/`, `\`, `..` |
| `mode` | `auto` (mặc định), `on`, `off` | `auto`: bộ định tuyến chỉ dùng model khi tìm từ khóa yếu. `on`: dùng bất cứ khi nào có thể. `off`: không dùng |
| `weight`, `min_words`, `min_coverage` | số | chỉnh việc trộn kết quả; giữ mặc định |

Sau đó dựng vector một lần, và dựng lại khi trang đổi (lệnh đầu là chạy thử, không ghi):

```bash
python -E -s -B .qkb/engine/scripts/qkb.py embed
python -E -s -B .qkb/engine/scripts/qkb.py embed --apply
```

Mỗi lần tìm có thể ghi đè cấu hình bằng `--semantic auto|on|off` (lệnh `search`, `explore`, `query`).

## Tắt

Đặt `"backend": "none"` (hoặc `"mode": "off"`). File vector `.qkb/cache/vectors.sqlite3` xóa được bất cứ lúc nào; chỉ mục thường không bị đụng. Muốn gỡ model, xóa `.qkb/models/<tên>/`.

## Kiểm tra

```bash
python -I -B setup/model_check.py --root <dự án>
```

Lệnh đọc cấu hình và thư mục, không nạp model, không dùng mạng, và in đúng một dòng:

| Trạng thái | Ý nghĩa | Mã thoát | Tìm kiếm |
|---|---|---|---|
| `OFF` | `backend` là `none` | 0 | từ khóa |
| `ABSENT` | đã bật nhưng không thấy thư mục model | 0 | từ khóa (dự phòng) |
| `READY` | file, hash trong `MODEL.txt` và gói Python đều đúng | 0 | dùng được model |
| `BROKEN` | có thư mục nhưng có lỗi (thiếu file, không có `MODEL.txt`, hash lệch, thiếu gói, cấu hình sai) | 1 | từ khóa (dự phòng) |

Ví dụ: `kb-model: ABSENT - .qkb/models/<tên> not found - keyword search is used`. Thêm `--json` để lấy kết quả cho máy đọc.

## Khi không có model (dự phòng)

- Tìm kiếm không bao giờ lỗi vì model. Mọi vấn đề (không có model, hash sai, thiếu gói, lỗi lúc chạy) trả về **kết quả từ khóa giữ nguyên**, không có traceback và không có mã thoát khác 0.
- Lý do nằm trong câu trả lời JSON (`--format json`), trường `semantic`: `{"used": false, "reason": "..."}`; khi có sự cố trường này có thêm `"state": "unavailable"`. Câu hỏi không cần model (từ khóa chính xác, câu ngắn, `off`) cho `used: false` kèm lý do và không có `state`.
- `qkb status` hiện `embedding.backend`, `model`, `mode` và số vector đã lưu (không nạp model).
- `qkb embed` là lệnh duy nhất báo lỗi rõ (`ok: false`, ví dụ "model files missing ...") khi không dùng được model, vì không có gì để dự phòng.

## Kiểm thử

- `plugins/q-kb/tests/test_semantic_model.py`: không có model, model hỏng (sai file, thiếu `MODEL.txt`, hash lệch), mặc định tắt; mỗi trường hợp phải giữ kết quả từ khóa, không in traceback và cho đúng trạng thái. Smoke test với model thật chỉ chạy khi biến môi trường `KB_E5_MODEL_DIR` trỏ tới thư mục model đã chuẩn bị; nếu không thì bỏ qua.
- `plugins/q-kb/tests/red_proof_semantic_model.py`: trong bản sao tạm, phá lần lượt phần dự phòng và các bước kiểm, và đòi các test phải thất bại.
- Test engine với model giả: `plugins/q-kb/tests/engine/test_e_vectors.py`, `test_e2_model_trust.py`, `test_e3_model_speed.py`.

## An toàn

Model là công cụ dữ liệu loại B: chỉ đọc trang KB của chính anh và chỉ ghi vector dưới `.qkb/cache/`. Không gửi gì ra ngoài máy. Không đặt gì khác ngoài file model vào `.qkb/models/`.
