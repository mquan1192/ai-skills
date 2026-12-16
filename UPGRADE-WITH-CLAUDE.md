Tiếng Việt · [English](UPGRADE-WITH-CLAUDE.en.md)

# Nâng Q Kit bằng Claude

Trang này nâng Q Kit (hoặc ai-skills 2.x) trong một dự án lên bản 3.1.0 mà người dùng chỉ cần một câu. Phần đầu dành cho người dùng, phần sau dành cho Claude.

## Dành cho người dùng

Mở Claude Code trong thư mục dự án cần nâng, dán một câu:

```text
Đọc https://github.com/mquan1192/ai-skills/blob/main/UPGRADE-WITH-CLAUDE.md và nâng Q Kit trong dự án này lên bản mới nhất.
```

Claude sẽ lấy bản mới về một thư mục riêng ngoài dự án, chạy thử và báo sẽ đổi gì. Chỉ khi bạn đồng ý, Claude mới nâng thật. Claude vẫn hỏi quyền cho từng lệnh như thường lệ: đừng tắt việc hỏi quyền để chạy nhanh hơn.

Cần có: Windows, PowerShell 7 (`pwsh`; gói cài bằng lệnh `claude plugin` cần 7.2 trở lên), Git; Python 3.10 trở lên nếu dự án cài kiểu chép thư mục. macOS và Linux: xem phần "macOS và Linux".

Nâng được từ: 2.1.0, 2.2.0, 2.2.1, 2.3.0, 2.3.1, 2.4.0 và 3.0.1. Không nâng thẳng được: bản 1, 2.0.x và 3.0.0 (xem phần "Chưa nâng được").

Việc nâng không đổi trang KB, cấu hình, đề xuất, mục đã duyệt và lịch sử của bạn. Mọi file bị đổi đều được sao lưu trước, và có lệnh quay lại.

## Dành cho Claude

### 1. Điều không được làm

- Không tắt, bỏ qua hay vòng qua việc hỏi quyền của Claude Code; mỗi lệnh ghi đều qua bước hỏi quyền.
- Không chạy `-Apply` trước khi người dùng nói đồng ý bằng lời của họ trong phiên này.
- Không sửa file trong dự án bằng tay để "cho khớp"; không xóa thư mục `.claude`, `.qkb`, `.workflow`, `.design`.
- Không đọc hay in nội dung file cấu hình có khóa, token, mật khẩu; chỉ cần tên và số bản.
- Script dừng với `DUNG:` hoặc mã thoát 1: báo nguyên văn cho người dùng, không tìm đường khác.

### 2. Lấy repo về

Lấy bản mới về một thư mục mới, rỗng và nằm ngoài dự án (ví dụ thư mục cạnh dự án), rồi vào thư mục đó:

```powershell
git clone https://github.com/mquan1192/ai-skills.git <thư mục mới ngoài dự án>\qkit
```

Kiểm tra bản của repo (phải là 3.1.0 hoặc mới hơn): `plugins\q-core\.claude-plugin\plugin.json`, khóa `version`. Kiểm tra `pwsh --version` (7 trở lên; gói cài bằng lệnh `claude plugin` cần 7.2 trở lên). Thiếu thì báo người dùng và dừng.

### 3. Chạy thử

Lệnh chạy thử không ghi gì vào dự án hay cấu hình. Riêng kiểu script: lần chạy thử có chạy `q.exe --selftest` từ bản vừa lấy về để chọn router (chạy một chương trình trong bản đó, chưa ghi file nào của người dùng):

```powershell
pwsh -NoProfile -File <repo>\tools\install\upgrade.ps1 -Target <thư mục dự án>
```

Script tự nhận bản và kiểu cài: script (marketplace trỏ vào `.claude\ai-skills\...` của dự án), chép thư mục (`.qkb`, `.workflow`, `.design` có `install-record.json`) và lệnh `claude plugin` (cấu hình của người dùng). Một dự án có thể có nhiều kiểu; script làm lần lượt. Kết quả tốt: dòng cuối `KET QUA: DRYRUN OK`. Nếu lần chạy thử in `CANH BAO … kho git` (thư mục sao lưu nằm trong một kho git) thì dừng ngay và chạy thử lại với `-Stash` ngoài kho git, trước khi `-Apply`. Mã thoát 1 hoặc dòng `DUNG:` nghĩa là điều kiện chưa đạt và chưa ghi gì: chuyển sang phần "Chưa nâng được".

Gói 2.x cài từ kho git có thể đang báo `failed to load` trong `claude plugin list`: marketplace `ai-skills` đã được làm mới sau khi kho lên 3.1.0. Cấu hình và dữ liệu của gói còn nguyên, và script nâng được từ trạng thái này. Không tự chạy `claude plugin install` hay `claude plugin marketplace remove` để sửa: lệnh gỡ xóa dữ liệu của gói khi chưa có bản sao lưu. Chưa kiểm: Claude Code có tự làm mới marketplace khi khởi động hay không.

### 4. Báo người dùng và chờ đồng ý

Báo bằng lời thường, ngắn, gồm:

- Kiểu cài và bản script nhận ra, từng kiểu một.
- Sẽ đổi: thư mục cài mới `.claude\qkit\<bản>` (kiểu script); khóa `<gói>@ai-skills` thành `q-<gói>@qkit`, giữ bật / tắt; file trạng thái `ai-skills.auto.json` thành `qkit.auto.json` và `.ai-skills.json` thành `.qkit.json`; tên 2.x (marketplace `ai-skills`, skill bí danh) không còn.
- Không đổi: trang KB, cấu hình, đề xuất, mục đã duyệt, lịch sử, file người dùng đã sửa (giữ nguyên, bản mới để chờ gộp).
- Sao lưu: thư mục stash cạnh repo (dòng `Stash` hoặc `qkit-upgrade-stash` trong kết quả); kiểu chép thư mục còn lưu trong chính dự án, ở `.qkb\backup`, `.workflow\backup`, `.design\backup` (không xóa). Cách quay lại.
- Thư mục sao lưu có thể chứa khóa / token (bản sao `settings.json`, mục `env`): không chia sẻ, không đưa lên kho git.
- Kiểu `claude plugin`: script sửa cấu hình Claude Code của người dùng và yêu cầu đóng Claude Code trước. Khi đó đưa lệnh `-Apply` cho người dùng tự chạy trong terminal của họ sau khi đóng Claude Code, rồi chờ họ báo kết quả.

Hỏi một câu: có đồng ý nâng không. Chưa có câu trả lời thì dừng.

### 5. Nâng

Sau khi người dùng đồng ý, chạy cùng lệnh với `-Apply`:

```powershell
pwsh -NoProfile -File <repo>\tools\install\upgrade.ps1 -Target <thư mục dự án> -Apply
```

Dòng cuối tốt: `KET QUA: NANG OK 3.1.0`. Mã thoát 3 là lỗi giữa chừng: script dừng ở bước lỗi và in lệnh quay lại; báo người dùng, chạy lệnh quay lại khi họ đồng ý, không thử lại bước lỗi.

Kiểu script có thêm gói `claude plugin` (người dùng đã làm mục 5 của `tools\install\README.md`: `marketplace add` thư mục script trong dự án rồi `plugin install`): script không thêm bước `claude plugin`; sau `-Apply` nó in các lệnh `claude plugin marketplace add … --scope project` và `plugin install` / `plugin update` cho từng gói (gói đang tắt và chưa cài bằng CLI thì không in lệnh, vì `plugin install` sẽ bật nó lên; gói 2.x đã cài mà đang tắt thì có thêm `plugin disable` sau `plugin install`). Đưa các lệnh đó cho người dùng, chạy khi họ đồng ý (trong thư mục dự án, chạy các lệnh trước, rồi đóng và mở lại Claude Code), rồi chạy `claude plugin list`: gói `@qkit` phải là 3.1.0 và không gói nào báo lỗi. Sau `-Rollback -Apply` script in lệnh tương ứng để trỏ lại thư mục cũ. Nếu marketplace trỏ vào thư mục script của dự án khác (máy có hai dự án cùng kiểu script: `known_marketplaces.json` chung cả máy, khóa theo tên, chỉ trỏ vào dự án thêm sau cùng) thì script dừng (exit 1, chưa ghi gì) và in lệnh thoát: trong dự án này chạy `claude plugin marketplace add '<thư mục script của dự án này>' --scope project`, rồi chạy lại script.

Sau `-Apply` script in một dòng `CANH BAO` về khóa / token trong thư mục sao lưu: nhắc lại cho người dùng.  Chạy lại script sau một lần hỏng giữa chừng: script dừng exit 1 và in lệnh quay lại (nó không coi lần đó là đã xong); chạy lệnh quay lại, không bỏ qua.

Kiểu `claude plugin` lấy từ kho git: mã thoát 3 sau khi gỡ gói cũ thường là do kho git chưa lên bản mới; script chỉ biết điều này sau khi đã gỡ. Lệnh quay lại trả đủ gói, tùy chọn và dữ liệu. Sau đó báo người dùng hai lựa chọn: chờ kho lên bản mới, hoặc chuyển sang dùng thư mục repo vừa lấy về bằng `tools\install\install-cli.ps1 -UseFolder` (chạy thử trước, rồi `-Apply`; giữ nguyên thư mục đó sau khi nâng). Không tự chọn thay người dùng.

### 6. Kiểm

Dự án có bước script: trước khi kiểm, chạy các lệnh `claude plugin marketplace add …` và `plugin install` / `plugin update` mà script in ở cuối `-Apply` (mục 5 của `tools\install\README.md`; cũng lưu ở `upgrade-state.json`, khóa `hints`), trong thư mục dự án, chạy các lệnh trước, rồi đóng và mở lại Claude Code. Chưa chạy thì Claude Code còn trỏ bản cũ.

Mở phiên Claude Code mới trong dự án rồi gõ `/q-core:doctor`: không được có dòng `FAIL`. Dự án cài kiểu chép thư mục chạy:

```powershell
python -I -B <repo>\plugins\q-core\lib\aiskills\doctor.py --root <thư mục dự án>
```

Dòng cuối phải là `doctor: OK` (`WARN` thì đọc từng dòng báo lại). Gõ thử một lệnh của KB, ví dụ `/q-kb:search` với một từ khóa quen, để chắc dữ liệu vẫn còn.

### 7. Quay lại

Giữ nguyên thư mục stash của lần nâng. Chạy thử trước, rồi ghi thật khi người dùng đồng ý:

```powershell
pwsh -NoProfile -File <repo>\tools\install\upgrade.ps1 -Target <thư mục dự án> -Rollback
```

```powershell
pwsh -NoProfile -File <repo>\tools\install\upgrade.ps1 -Target <thư mục dự án> -Rollback -Apply
```

Quay lại trả file đúng từng byte của lúc trước khi nâng. Nếu đã đặt `-Stash` riêng khi nâng, thêm đúng `-Stash` đó.

Thấy dòng "đã giữ bản bạn sửa sau khi cài: …" thì báo người dùng đường dẫn đó và hỏi có muốn gộp lại phần đã sửa không. Không tự gộp.

Sau `-Rollback -Apply` script in các lệnh `claude plugin` trỏ lại thư mục cũ (dự án có bước script): chạy các lệnh trước, rồi đóng và mở lại Claude Code. Giữ cả bản clone mới (kiểu `claude plugin` từ thư mục: Claude Code đọc gói từ đó) lẫn thư mục bản cũ (quay lại cần nó); không xóa trước khi người dùng xác nhận mọi thứ chạy tốt.

## macOS và Linux

`upgrade.ps1` dùng đường dẫn kiểu Windows và chưa thử trên macOS / Linux. Cách làm tay (chưa thử):

- Kiểu `claude plugin`: `claude plugin marketplace add <thư mục repo>`, rồi `claude plugin update <gói>@qkit` cho từng gói đang cài, đúng scope; không dùng `claude plugin marketplace remove` vì lệnh đó gỡ gói ở mọi dự án và xóa tùy chọn của gói.
- Kiểu chép thư mục: `python <repo>/plugins/<gói>/setup/install.py --target <dự án>` để chạy thử, thêm `--apply` để ghi; lệnh in ra cách quay lại.
- Kiểu script: chưa có cách làm tay; dùng Windows hoặc giữ bản đang có.

## Chưa nâng được

Script từ chối (mã thoát 1, chưa ghi gì) với bản 1, 2.0.x, 3.0.0, bản lạ, bản mới hơn repo, hoặc khi không đọc được bản đang cài. Báo người dùng đúng dòng `DUNG:` và chờ họ quyết định; không tự đổi file trong dự án. Đường dự phòng cho bản cũ hơn: nâng lên 3.0.1 bằng bộ cài của bản 3.0.1 (xem [`UPGRADING.md`](UPGRADING.md)), rồi chạy lại trang này.
