Tiếng Việt · [English](README.en.md)

# kb-request: gửi yêu cầu cập nhật KB cho người quản lý KB

Skill của gói `q-kb`, phiên bản 4.0.0. Đường dẫn trong README này tính từ thư mục gói (`plugins/q-kb/`), trừ khi ghi rõ là trong dự án.

## 1. Skill làm gì, khi nào dùng

Ở chế độ nhóm (`mode: team`), chỉ một người, người quản lý KB, ghi vào KB. Người khác không sửa trang KB mà gửi một file yêu cầu: thông tin cần thêm, trang đã cũ, hoặc nguồn mới cần nạp. `kb-request` viết file yêu cầu đó theo mẫu, mỗi dòng nội dung có nhãn nguồn. Người quản lý xử lý yêu cầu bằng `kb-update`.

Dùng khi: dự án ở chế độ nhóm và bạn không phải người quản lý KB; bạn có thông tin mới, thấy trang KB đã cũ, hoặc có tài liệu nguồn mới.
Không dùng khi: dự án ở chế độ `solo` (dùng thẳng `/q-kb:update` (cài kiểu thư mục: `/kb-update`)); bạn chỉ cần tra cứu (`kb-search`).

Skill **chỉ chạy khi bạn gõ lệnh** (`disable-model-invocation: true`); Claude không tự gọi (`evals/request.triggers.json`: mọi ca đều "không kích hoạt").

| Cách cài | Lệnh gọi |
|---|---|
| Plugin | `/q-kb:request <dự án>/<phần> <cần thêm hoặc sửa gì>` · `/q-kb:request sync <dự án>/<phần>` |
| Cài kiểu thư mục | `/kb-request …`; bộ cài chỉ chép skill này khi `--mode team` |

Ví dụ:
- `/q-kb:request demo/main Thêm quy tắc làm tròn tiền của module billing (quyết định họp 30/11)`
- `/q-kb:request sync demo/main` (có tài liệu mới trong `projects/demo/main/docs/`)

## 2. Cách hoạt động

```
/q-kb:request <dự án>/<phần> <nội dung>
   │ 0. đọc kb.config.json
   │    mode = solo           → nói dùng /q-kb:update, dừng
   │    máy người quản lý KB → nói /q-kb:update xử lý ngay được (chỉ viết yêu cầu nếu bạn vẫn muốn)
   │ 1. kiểm chính sách (quy tắc mặc định + policy_file)
   │ 2. viết MỘT file: .qkb/work/requests/REQ-YYYYMMDD-HHMM-<chủ-đề>.md
   ▼ 3. báo mã yêu cầu và nội dung chính; tiếp tục việc đang làm với KB hiện tại
```

Các bước (theo `skills/request/SKILL.md`):
1. **Cấu hình**: đọc `kb.config.json` (`mode`, `language`, `requests_folder`, `request_prefixes`, `policy_file`, `issue_id_patterns`, `source_labels`). Có `.qkb/local/kb-manager.json` nghĩa là máy này của người quản lý KB.
2. **Kiểm chính sách trước**: quy tắc mặc định trong `.qkb/engine/templates/kb-policy.default.md`, sau đó `policy_file`. Có điều bị cấm → không viết yêu cầu, báo cho bạn cái gì và ở đâu, không nhắc lại giá trị.
3. **Viết yêu cầu**: tên file `<requests_folder>/<tiền tố>YYYYMMDD-HHMM-<chủ-đề-ngắn>.md`, tiền tố là mục đầu của `request_prefixes`. Xem thư mục trước để tên không trùng. Mẫu: `.qkb/engine/templates/request.md`.
4. **Báo bạn**: mã yêu cầu và nội dung chính; KB chỉ đổi sau khi người quản lý phát hành phiên bản mới.

Đầu vào: lời bạn, `kb.config.json`, mẫu yêu cầu, chính sách. Đầu ra: đúng một file yêu cầu. Skill không sửa trang KB nào.

### Nội dung file yêu cầu (`templates/request.md`)

```
# REQ-YYYYMMDD-HHMM-<chủ đề>
- Status: open
- From: <ai> · <ngày giờ>
- Target: <dự án>/<phần> · <tài liệu, nếu biết>
- Type: add-fact | sync-sources | rule-change | glossary | template | improvement | other
- Issue IDs: <ID, new, hoặc —>
- Content:
  - [USER] … | [CODE] … | [DOC] … | [INFER] …
- Policy check: done by requester
- Result:
```

Nhãn nguồn của mỗi dòng nội dung (khi `source_labels` là `true`, mặc định):

| Nhãn | Ghi gì |
|---|---|
| `[USER]` | Lời bạn, nguyên văn + ngày |
| `[CODE]` | `đường-dẫn:dòng` (tính từ gốc dự án) + phiên bản; đã đọc file |
| `[DOC]` | Tên tài liệu + mục / trang |
| `[INFER]` | Căn cứ, độ tin cao hoặc vừa, ai phải xác nhận. Độ tin thấp → không gửi |

- Nội dung định nghĩa, đóng hoặc đổi một vấn đề → ghi ID theo `issue_id_patterns` (`new` cho vấn đề mới), mỗi vấn đề một dòng: `**<ID>** · Status: <…> · Affects: <file> · Source: <tham chiếu>`.
- `sync <dự án>/<phần>` → loại `sync-sources`, liệt kê đường dẫn nguồn mới hoặc đã đổi.
- Loại `improvement` = ý tưởng đổi cách vận hành KB: vấn đề, đề xuất, lợi ích, chi phí. Không bao giờ áp dụng thẳng; người quản lý đánh giá rồi để người dùng chọn.

## 3. Công nghệ dùng

| Thành phần | Chi tiết | Nguồn |
|---|---|---|
| Công cụ Claude Code | `Read`, `Glob` (được cho phép sẵn); `Write` **không** cho phép sẵn: Claude Code hỏi bạn trước khi lưu file | `SKILL.md` (`allowed-tools`); `tests/test_skills.py` (`test_request_write_is_not_pre_approved`) |
| Mẫu, chính sách | `templates/request.md`, `templates/kb-policy.default.md` (bộ cài chép vào `.qkb/engine/templates/`) | `templates/` |
| Lệnh | Không chạy lệnh `q` nào | `SKILL.md` |

## 4. Điểm xử lý đáng chú ý

- **Chỉ ghi một file, có hỏi**: `Write` không nằm trong `allowed-tools`, nên mỗi lần lưu yêu cầu đều qua hộp xác nhận của Claude Code.
- **Tự nhận biết chế độ**: ở `solo` skill không viết gì, chỉ gợi ý `/q-kb:update`; trên máy người quản lý, skill nói `/q-kb:update` làm được ngay.
- **Chính sách trước khi viết**: thông tin đăng nhập → `[MASKED]`; không dữ liệu cá nhân; không chép nội dung giữa các dự án. Phát hiện điều cấm → không có yêu cầu nào được ghi.
- **Chỉ sự thật có nguồn**: chỉ ghi điều bạn nói hoặc skill đã kiểm. Phía người quản lý, dòng không có nhãn bị trả lại người gửi, và mỗi tham chiếu `[CODE]` được đọc lại trước khi ghi vào KB (`skills/update/references/add.md`, `team.md`).
- **Không đổi tên trùng**: thư mục yêu cầu được xem trước khi đặt tên; tên chứa ngày giờ đến phút.
- **Vòng đời yêu cầu** (`skills/update/references/team.md`): `open` → `in-progress` → `done` hoặc `rejected`; loại `improvement`: `open`, `chosen`, `rejected`, `parked`. Khi phát hành, người quản lý ghi `Status: done` và `Result: <phiên bản> + file`.
- **Hook liên quan**: `q hook kb-session` lúc mở phiên đếm yêu cầu đang mở (`Status: open` hoặc `in-progress`) và nhắc người quản lý chạy `/q-kb:update`; trên máy người khác, câu nhắc chỉ sang `/q-kb:request` (cài kiểu thư mục: `/kb-request`).

## 5. Cài đặt

Cần: Claude Code. Skill này không chạy lệnh nào; các skill khác và hook của `q-kb` cần lệnh `q` (của gói `q-core`) và `bash`.

**Cài gói `q-kb` ở chế độ nhóm**:
1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén của bộ Q Kit; từ GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-core@qkit` (gói này mang lệnh `q`), rồi `/plugin install q-kb@qkit`
3. Ghi chế độ nhóm vào dự án: nhờ Claude chạy `q setup plugin kb --target . --init-data --mode team` trong thư mục dự án (chạy thử), rồi thêm `--apply`.
4. Người quản lý KB chạy trên máy mình: `q setup plugin kb --target . --init-data --mode team --manager --apply`. Dấu `.qkb/local/kb-manager.json` chỉ ở máy đó, không chia sẻ. `--manager` thiếu `--mode team` thì lệnh cài dừng (mã 2).

Với `--init-data`, lệnh cài không chép skill vào `.claude/skills/` vì plugin đã có skill.

**Cài kiểu thư mục**: `<thư mục bộ>/plugins/q-core/bin/q setup plugin kb --target <dự án> --mode team` (chạy thử), thêm `--apply`. Ở chế độ `solo`, skill này không được chép.

**Cùng các gói khác**: skill này không cần gói khác.

**Chuyển từ bản 1**: tên cũ của skill → `kb-request` (bảng ở `setup/rename-map.json`). Nhãn nguồn cũ `[U]`, `[C]`, `[D]`, `[I]` vẫn được người quản lý hiểu như nhãn mới. Bản 1 không lên thẳng 4.0 được: lên 3.0.1 trước ([chi tiết](../../docs/details.md#nâng-cấp-và-chuyển-từ-tên-cũ)).

## 6. Cấu hình, giới hạn, xử lý sự cố, kiểm thử

### Cấu hình (`kb.config.json`)

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `mode` | `solo` | Phải là `team` thì skill mới viết yêu cầu |
| `language` | `auto` | Ngôn ngữ báo lại |
| `requests_folder` | `.qkb/work/requests` | Nơi lưu file yêu cầu |
| `request_prefixes` | `["REQ-"]` | Mục đầu là tiền tố tên file |
| `issue_id_patterns` | `["OPEN-\\d+", "OP-\\d+"]` | Dạng ID vấn đề |
| `source_labels` | `true` | Bắt buộc nhãn nguồn trên mỗi dòng |
| `policy_file` | trống | Quy định riêng của dự án |

### Giới hạn
- Yêu cầu không làm KB đổi ngay; KB đổi khi người quản lý phát hành. Trong lúc chờ, `kb-search` vẫn trả lời từ bản đã phát hành và cảnh báo nếu chủ đề có yêu cầu đang mở.
- Skill không gửi gì ra ngoài dự án; file yêu cầu nằm trong thư mục làm việc của dự án. Thư mục đó được chia sẻ thế nào giữa các máy là việc của nhóm (Suy luận: README của gói không mô tả cách đồng bộ `.qkb/work/` giữa các máy).

### Xử lý sự cố

| Hiện tượng | Cách xử lý |
|---|---|
| Skill nói "dùng `/q-kb:update`" và dừng | `mode` là `solo`. Chạy lại lệnh cài với `--mode team` nếu nhóm có người quản lý KB |
| Không thấy `/kb-request` sau khi cài kiểu thư mục | Bộ cài chỉ chép skill này ở chế độ nhóm |
| Yêu cầu bị từ chối ghi | Có phát hiện chính sách (thông tin đăng nhập, dữ liệu cá nhân); bỏ phần đó rồi gửi lại |
| Người quản lý trả lại dòng nội dung | Dòng thiếu nhãn nguồn, hoặc tham chiếu `[CODE]` không khớp file hiện tại |

### Kiểm thử

`tests/test_skills.py` kiểm skill chỉ gọi tay và `Write` không được cho phép sẵn; `cargo test -p qsetup` trong `rust/` kiểm việc chép skill theo chế độ. Câu thử kích hoạt: `evals/request.triggers.json`.
