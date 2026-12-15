# tools/install - cài Q Kit 3.0.x bằng script (Windows, PowerShell 7)

English summary: `install-i3.ps1` installs Q Kit 3.0.x into one project folder: a machine without ai-skills (`fresh`),
or an upgrade from ai-skills 2.3.1 or 2.4.0 (a 2.4.0 marketplace declared in the project `settings.json`). Dry run by
default, `-Apply` writes, every change is backed up first and `rollback-i3.ps1 -Apply` restores the exact bytes.
Messages are in Vietnamese without diacritics. Standard PowerShell only, no network, no file is ever deleted.

## 1. Các file

| File | Việc |
|---|---|
| `install-i3.ps1` | Cài vào `<Target>\.claude\ai-skills\v<bản>\`, chọn router, sửa `settings.json`; sao lưu trước khi ghi |
| `rollback-i3.ps1` | Trả lại đúng byte từ bản sao lưu; thứ cài thêm được chuyển (không xóa) vào thư mục sao lưu |
| `i3-lib.ps1` | Hàm dùng chung (đọc bằng dot-source) |

Bản cài lấy theo `version` trong `plugins\q-core\.claude-plugin\plugin.json` của repo chứa script (mặc định `-Source`
là repo đó). Thư mục sao lưu mặc định: `qkit-i3-stash` cạnh thư mục repo (`-Stash` để đổi; nằm ngoài `.claude`).

## 2. Máy đang có gì, script làm gì

| Máy đang có | `-From` | Cài | Rollback |
|---|---|---|---|
| Chưa có ai-skills | `fresh` | Chép mọi gói; gói có tag `optional` chép nhưng tắt; tạo hoặc thêm marketplace `qkit` và khóa `q-<gói>@qkit` | Trả đúng byte; thư mục `.claude` do script tạo, còn rỗng thì bỏ |
| ai-skills 2.3.1 trong `.claude\ai-skills\v2.3.1` | `2.3.1` | Gói `q-*` theo gói đang bật; `ai-skills` thành bí danh tên cũ (chỉ gõ tay, tới 3.1.0) | Trả đúng byte |
| ai-skills 2.4.0 giải nén từ zip, khai trong `settings.json` | `2.4.0` | Như 2.3.1; thư mục 2.4.0 không chuyển, không sửa | `ai-skills` trỏ lại thư mục 2.4.0 |

`-From auto` (mặc định) tự nhận. 2.4.0 đăng ký bằng `claude plugin marketplace add` (không có trong `settings.json`):
script dừng ở exit 1, nâng tay theo `UPGRADING.md`.

## 3. Lệnh

```powershell
pwsh -NoProfile -File tools\install\install-i3.ps1 -Target '<thư mục dự án>'
```

```powershell
pwsh -NoProfile -File tools\install\install-i3.ps1 -Target '<thư mục dự án>' -Apply
```

```powershell
pwsh -NoProfile -File tools\install\rollback-i3.ps1 -Target '<thư mục dự án>' -Apply
```

Lệnh đầu chỉ chạy thử, phải in `KET QUA: DRYRUN OK`. Tham số thêm: `-EnableL4` (bật mọi gói `optional` và
`q-design:extract`), `-Enable q-video,q-design:extract`, `-Router auto|go|python`, `-SelftestTimeoutMs 10000`.

| Mã thoát | Nghĩa |
|---|---|
| 0 | Xong / chạy thử OK / đã cài |
| 1 | Điều kiện trước không đạt; chưa ghi gì (xem dòng `DUNG: ...`) |
| 2 | Nguồn sai (repo chưa đổi tên 3.0, thiếu skill); chưa ghi gì |
| 3 | Lỗi giữa chừng: chạy lệnh rollback script in ra |

## 4. Router Go (3.0.1, thử nghiệm; red proof 24/24)

- Zip `q-core` của bản phát hành có `go/bin/q.exe` (Go 1.27.5, SHA-256 trong `SHA256SUMS.txt` và trong
  `lib/aiskills/gorouter.py`). `hooks/run-hook.sh` cho `q.exe` trả lời hook trước; Python là dự phòng và cho cùng dòng nhắc.
- `q.exe` chỉ chạy sau khi hook đầu tiên kiểm SHA-256 và `q.exe --selftest` (ghi `go/bin/q.exe.ok`). Thiếu `q.exe`, SHA-256
  lạ, selftest hỏng, hoặc `q.exe` thoát khác 0: Python trả lời, không chặn gì.
- Tắt Go: biến môi trường `QKIT_ROUTER=python`, hoặc file `go/bin/q.exe.off`. Script cài ghi `q.exe.off` khi router được
  chọn là `python` (`-Router python`, selftest không đạt, quá giờ); xóa file đó để bật lại.
- `hooks/hooks.json` của q-core không đổi (4 lệnh Python qua `run-hook.sh`).

## 5. Sau khi cài

Claude Code còn nhớ đường dẫn marketplace cũ: gỡ rồi thêm lại marketplace (`claude plugin marketplace remove ai-skills`,
`claude plugin marketplace add "<Target>\.claude\ai-skills\v<bản>" --scope project`, và bản `-alias` khi có), rồi
`claude plugin install <gói>@qkit --scope project` cho từng gói đang bật. Kiểm: `claude plugin list`, `/q-core:doctor`.
Router đã chọn ghi ở `<Target>\.claude\ai-skills\v<bản>\qkit-install.json`, khóa `router`.
