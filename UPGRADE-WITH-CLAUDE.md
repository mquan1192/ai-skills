Tiếng Việt · [English](UPGRADE-WITH-CLAUDE.en.md)

# Nâng Q Kit bằng Claude

Trang này nâng Q Kit (hoặc ai-skills 2.x) trong một dự án lên bản 4.3.0 mà người dùng chỉ cần một câu. Phần đầu dành cho người dùng, phần sau dành cho Claude.

## Dành cho người dùng

Mở Claude Code trong thư mục dự án cần nâng, dán một câu:

```text
Đọc https://github.com/mquan1192/ai-skills/blob/main/UPGRADE-WITH-CLAUDE.md và nâng Q Kit trong dự án này lên bản mới nhất.
```

Claude sẽ lấy bản mới về một thư mục riêng ngoài dự án, chạy thử và báo sẽ đổi gì. Chỉ khi bạn đồng ý, Claude mới nâng thật. Claude vẫn hỏi quyền cho từng lệnh như thường lệ: đừng tắt việc hỏi quyền để chạy nhanh hơn.

Cần có: Windows x64 hoặc Linux x64, Git (trên Windows là Git for Windows), và mạng ra được `github.com`, `release-assets.githubusercontent.com`. Không cần Python. macOS và Linux arm64: chưa có chương trình, giữ bản 3.1.0.

Nâng được từ: 2.1.0, 2.2.0, 2.2.1, 2.3.0, 2.3.1, 2.4.0, 3.0.1, 3.1.0, 4.0.0, 4.1.0 và 4.2.0. Không nâng thẳng được: bản 1, 2.0.x và 3.0.0 (xem phần "Chưa nâng được").

Việc nâng không đổi trang KB, đề xuất, mục đã duyệt và lịch sử của bạn. Chỉ mục KB cần cập nhật một lần sau khi nâng; Claude làm bước này. Từ bản trước 4.0.0: cấu hình `q-flow` được chuyển lên lược đồ 3; khóa bị bỏ được ghi vào log. Mọi file bị đổi đều được sao lưu trước, và có lệnh quay lại.

## Dành cho Claude

### 1. Điều không được làm

- Không tắt, bỏ qua hay vòng qua việc hỏi quyền của Claude Code; mỗi lệnh ghi đều qua bước hỏi quyền.
- Không chạy `apply` trước khi người dùng nói đồng ý bằng lời của họ trong phiên này.
- Không sửa file trong dự án bằng tay để "cho khớp"; không xóa thư mục `.claude`, `.qkb`, `.workflow`, `.design`.
- Không đọc hay in nội dung file cấu hình có khóa, token, mật khẩu; chỉ cần tên và số bản.
- Bộ cài dừng với `DUNG:` hoặc mã thoát 1: báo nguyên văn cho người dùng, không tìm đường khác.
- Không lấy file chương trình ở nơi khác ngoài trang Releases của repo này, và không bỏ qua hay sửa `boot/SHA256SUMS` khi SHA-256 không khớp.

### 2. Lấy repo và dựng chương trình

Lấy bản mới về một thư mục mới, rỗng và nằm ngoài dự án (ví dụ thư mục cạnh dự án):

```bash
git clone --branch v4.3.0 --depth 1 https://github.com/mquan1192/ai-skills.git <thư mục mới ngoài dự án>/qkit
```

Kiểm tra bản của repo (phải là 4.3.0 hoặc mới hơn): `plugins/q-core/.claude-plugin/plugin.json`, khóa `version`. Repo không chứa chương trình `q`; dựng nó một lần:

```bash
sh <repo>/plugins/q-core/boot/q-boot.sh
```

Lệnh này tải một file từ trang Releases, kiểm SHA-256 và chỉ ghi vào `<repo>/plugins/q-core/bin/`. Windows không có Git Bash thì chạy:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File <repo>\plugins\q-core\boot\q-boot.ps1
```

| Mã thoát | Dòng in ra | Làm gì |
|---|---|---|
| 0 | `[qkit] installed: …` hoặc `[qkit] already installed: …` | Sang mục 3 |
| 1 | `[qkit] could not download …` | Máy không ra mạng: nhờ người dùng tải file mà dòng đó nêu ở một máy khác, để vào một thư mục, giữ nguyên tên file; chạy lại lệnh, thêm `--from <thư mục>` (PowerShell: `-From <thư mục>`). Phiên cloud: đổi mức mạng của môi trường rồi mở phiên mới |
| 1 | `[qkit] … is not published at … (HTTP 404) …`, `[qkit] … does not have the SHA-256 …` | Báo nguyên văn và dừng. Dự án chưa bị đổi |
| 3 | `[qkit] Q Kit runs on Windows x64 and Linux x64 only …` | Máy này chưa có chương trình: dừng. Chỉ người dùng tới mục "Ở lại 3.1.0" của [`UPGRADING.md`](UPGRADING.md) |
| 4 | `[qkit] no … program is published for this version …` | Bản trong repo chưa phát hành: báo và dừng |

Dưới đây `<q>` là `<repo>/plugins/q-core/bin/q`; trong PowerShell là `<repo>\plugins\q-core\bin\q.exe`.

### 3. Chạy thử

```bash
<q> setup plan --target <thư mục dự án> --env local
```

Lệnh này không đổi file nào của dự án. Dự án dùng trong phiên cloud thì thay bằng `--env cloud`; khi đó thư mục Q Kit phải nằm trong dự án (mục "Cài bằng bộ cài hoặc chép thư mục" của [`UPGRADING.md`](UPGRADING.md)). Dòng cuối tốt:

```text
qkit_setup: PLAN OK - 18 thay doi - 1 khoa bo - digest <12 ký tự> - log <file>
```

Lấy digest ở đúng dòng này; trong file log còn có một digest khác của nguồn cài. Rồi đọc file log.

- `qkit_setup: DA CAI 4.3.0 (…); khong lam gi. …`: dự án đã ở bản mới. Báo người dùng và dừng.
- `HAI CACH CAI TRUNG NHAU`: hỏi người dùng chọn `--way plugin` hay `--way folder`, rồi chạy lại `plan` với lựa chọn đó.
- `CANH BAO … con goi script Python cu …`: log liệt kê các dòng trong file của người dùng còn gọi script cũ, kèm lệnh mới. Bộ cài không sửa các dòng này; đưa danh sách cho người dùng ở mục 4.
- `DUNG: … cai bang claude plugin …` (mã thoát 1): Q Kit được cài bằng lệnh `claude plugin`. Từ 4.0.0 trở lên, làm mục "Từ 4.2.0 lên 4.3.0" của [`UPGRADING.md`](UPGRADING.md); từ bản cũ hơn, làm mục "Cài bằng lệnh `claude plugin`"; vẫn báo và chờ đồng ý như mục 4 trước khi chạy lệnh nào có ghi. Phần cho 2.x cần đóng Claude Code trước, nên đưa lệnh cho người dùng tự chạy.
- Mã thoát 1 khác: xem phần "Chưa nâng được".

### 4. Báo người dùng và chờ đồng ý

Báo bằng lời thường, ngắn, gồm:

- Bản và kiểu cài mà bộ cài nhận ra.
- Sẽ đổi: file nào, khóa cấu hình nào bị bỏ (theo log); từ bản trước 4.0.0: skill `team`, `lead` được thay bằng `tasks`. Nêu cả những dòng hợp với dự án trong bảng "Việc cần xem lại" của [`UPGRADING.md`](UPGRADING.md): tên lệnh không còn dùng được, `q-lang` và `q-stack` đang tắt.
- Các dòng trong file của họ còn gọi script cũ, nếu có.
- Không đổi: trang KB, đề xuất, mục đã duyệt, lịch sử. Dự án có KB thì sau khi nâng sẽ cập nhật chỉ mục một lần.
- Sao lưu ở `<dự án>/.qkit-backup/<mốc>/`. Thư mục này có thể chứa khóa hoặc token nằm trong `settings.json`: không chia sẻ, không đưa lên git.

Hỏi một câu: có đồng ý nâng không. Chưa có câu trả lời thì dừng.

### 5. Nâng

Chạy với cùng tham số như lúc `plan`, kèm digest:

```bash
<q> setup apply --target <thư mục dự án> --env local --expect <digest>
```

Dòng cuối tốt: `qkit_setup: APPLY OK - … - sao luu <mốc> - log <file>`. Ghi lại mốc sao lưu.

| Mã thoát | Nghĩa | Làm gì |
|---|---|---|
| 0 | Xong | Sang mục 6 |
| 1 | Từ chối, hoặc lỗi giữa chừng đã tự trả lại | Báo dòng `DUNG:` và dừng |
| 2 | Tham số sai, chưa ghi gì | Sửa đúng tham số mà dòng lỗi nêu |
| 3 | Dự án hoặc tham số đã khác lúc `plan`, chưa ghi gì | Chạy lại từ mục 3 và hỏi lại người dùng |

### 6. Kiểm

1. Dự án có KB (có `.qkb/`): chạy trong thư mục dự án.

   ```bash
   <q> kb status
   <q> kb update
   <q> kb status
   ```

   Lần đầu báo `STALE` kèm `text_format_old` là đúng nếu chỉ mục do bản 3.x trở về trước tạo. Chỉ mục do bản 4.0.0 trở lên tạo thì báo `CURRENT`, hoặc `STALE` một lần kèm `config_changed`, `link_rules_old` hoặc `code_index_old`. Sau `update` phải là `CURRENT`. Trang KB viết bằng tiếng Việt mà `languages.kb_content` trong `.qkb/config.json` là `en`: hỏi người dùng có đổi thành `mixed` trước khi chạy `update` không, vì `en` tắt việc xếp hạng theo dấu.
2. Chạy `<q> doctor --root <thư mục dự án>`. Dòng cuối phải là `doctor: OK` hoặc `doctor: WARN (n)`; đọc từng dòng `WARN` cho người dùng. Dòng `INFO` `qkb-cmd` báo `q` không có trên PATH của shell này là bình thường khi chạy ngoài phiên có Q Kit; bước 3 kiểm lại.
3. Nhờ người dùng mở phiên Claude Code mới trong dự án rồi gõ `/q-core:doctor`: không được có dòng `FAIL`. Gõ thử một lệnh quen, ví dụ `/q-kb:search` với một từ khóa đã biết, để chắc dữ liệu vẫn còn.

### 7. Quay lại

Chạy thử trước, rồi ghi thật khi người dùng đồng ý:

```bash
<q> setup rollback --target <thư mục dự án>
```

```bash
<q> setup rollback --target <thư mục dự án> --apply
```

Dòng tốt của hai lệnh: `qkit_setup: ROLLBACK DRYRUN OK (them --apply) - <mốc> …` và `qkit_setup: ROLLBACK OK - <mốc> …`. Dòng `CANH BAO <file>: ban sua sau khi cai duoc giu o …` chỉ chỗ giữ bản người dùng đã sửa sau khi cài: báo cho họ. Mã thoát 1 kèm `DUNG: khong co sao luu nao de tra lai …` là dự án không có bản sao lưu. Mã thoát 5 là file trả về không khớp bản trước: giữ nguyên thư mục sao lưu và báo người dùng. Không xóa thư mục repo hay thư mục sao lưu trước khi người dùng xác nhận mọi thứ chạy tốt.

## Chưa nâng được

Bộ cài từ chối (mã thoát 1, chưa ghi gì) với bản 1, 2.0.x, 3.0.0 và bản lạ. Báo người dùng đúng dòng `DUNG:` và chờ họ quyết định; không tự đổi file trong dự án. Bản cũ hơn: nâng lên [ai-skills 2.3.1](https://github.com/mquan1192/ai-skills/releases/tag/v2.3.1) bằng bộ cài của bản 2.3.1 (xem [`UPGRADING.md`](UPGRADING.md), phần "Đường lên 2.3"), rồi chạy lại trang này.
