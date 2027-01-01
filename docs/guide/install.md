Tiếng Việt · [English](install.en.md)

# Cài, nâng cấp và doctor

Một trang của [README](../../README.md) Q Kit.

Cài Q Kit bằng `/plugin` trong Claude Code, gói `q-core` trước. Lần mở phiên kế tiếp, `q-core` tải một file chương trình, kiểm tra rồi đặt vào chỗ. Không cần cài Python, không cần quyền admin. Q Kit chạy trên **Windows x64** và **Linux x64**. Máy macOS và Linux arm64 ở lại bản 3.1.0 ([`UPGRADING.md`](../../UPGRADING.md)).

## Bạn dùng Claude ở đâu

| Claude Code trên máy tính | Claude Code trên web (phiên cloud) | Cowork và chat claude.ai |
|---|---|---|
| Gõ các lệnh `/plugin` ở dưới, mỗi máy một lần | Chỉnh môi trường, hoặc thêm gói vào tài khoản claude.ai (mục "Claude Code trên web") | Bộ này không làm cho hai nơi đó. Skill chỉ dùng được khi nơi đó nhận plugin có skill và hook, và cho chạy chương trình; Q Kit chưa thử ở đó |

## Trên máy tính

1. Máy Windows: cài Git for Windows trước. Trên Windows bắt buộc có Git for Windows vì skill chạy lệnh trong Git Bash. Riêng câu nhắc tự động thì chỉ cần PowerShell.
2. Gõ trong Claude Code:

   ```text
   /plugin marketplace add mquan1192/ai-skills
   /plugin install q-core@qkit
   ```

3. Cài các gói bạn cần theo cách tương tự, ví dụ `/plugin install q-write@qkit`. Làm việc với code thì lấy `q-code`, `q-lang` và `q-stack`.
4. Mở phiên mới. Lần đầu máy tải file chương trình (khoảng 20 MB) nên chậm hơn; các phiên sau không tải gì. Đầu phiên chỉ chờ nhiều nhất 40 giây. Mạng chậm thì thông báo có sẵn một lệnh không giới hạn thời gian: chạy lệnh đó một lần.
5. Gõ `/q-core:doctor`. Dòng `program` phải là `OK`.

Muốn bật các gói cho mọi người cùng làm một dự án, commit nội dung sau thành `.claude/settings.json` của dự án. Claude Code sẽ hỏi từng người để cài:

```json
{
  "extraKnownMarketplaces": {
    "qkit": { "source": { "source": "github", "repo": "mquan1192/ai-skills" } }
  },
  "enabledPlugins": {
    "q-core@qkit": true, "q-kb@qkit": true, "q-flow@qkit": true, "q-write@qkit": true,
    "q-design@qkit": true, "q-review@qkit": true, "q-code@qkit": true, "q-lang@qkit": true,
    "q-stack@qkit": true
  }
}
```

File này chỉ có tác dụng trên máy tính. Phiên cloud không tự thêm marketplace ghi trong settings của repo (`Cloud sessions do not add marketplaces listed in a repository's settings.`).

**Máy cài nhiều plugin.** Claude Code dành cho mô tả của mọi skill một phần cửa sổ ngữ cảnh, mặc định 1%. Hết chỗ thì Claude không còn thấy mô tả của một số skill. Có hai khóa settings giúp việc này:

- `"skillListingBudgetFraction": 0.02` dành 2% cho danh sách.
- `"skillOverrides": { "<skill>": "name-only" }` chỉ liệt kê tên một skill của riêng bạn hoặc của dự án. Khóa này không tác động tới skill đến từ plugin; plugin nào không dùng thì tắt bằng `/plugin`.

## Claude Code trên web

Phiên cloud là một máy tạm. Chọn một trong ba cách:

| Cách | Các bước | Đã thử |
|---|---|---|
| Setup script của môi trường | Thêm các dòng ở dưới vào setup script của môi trường cloud, rồi mở phiên mới | Rồi |
| Tài khoản claude.ai | Thêm marketplace và các gói Q Kit ở phần plugin của tài khoản claude.ai; phiên cloud nạp từ đó | Chưa thử với bản 4.x |
| Chép vào dự án | Cài kiểu thư mục với `--env cloud` (mục "Cài vào một dự án") rồi commit | Đã thử cài và quay lại; chưa mở trong phiên mới |

```bash
claude plugin marketplace add mquan1192/ai-skills || true
claude plugin install q-core@qkit || true
claude plugin install q-write@qkit || true
claude plugin install q-code@qkit || true
claude plugin install q-lang@qkit || true
claude plugin install q-stack@qkit || true
```

Mỗi gói một dòng, lấy gói bạn dùng. Làm việc với code thì nên có `q-lang` và `q-stack`: hai gói này không đưa gì vào phiên cho đến khi gặp file đúng loại.

Môi trường phải ra được hai địa chỉ ở mục dưới. Mức mạng **Limited** có bật **Allow package managers** là đủ. Mức **None** thì tải lỗi: cho phép hai địa chỉ đó, hoặc dùng cách chép vào dự án. Chỉ dùng một cách: gói có mặt hai lần thì hook chạy hai lần (dòng D8 của doctor).

## Mạng

| Địa chỉ | Để làm gì | Khi nào |
|---|---|---|
| `github.com` | Marketplace và địa chỉ của file phát hành | Cài, cập nhật, phiên đầu của mỗi phiên bản |
| `release-assets.githubusercontent.com` | Chính file chương trình (`github.com` chuyển hướng sang đây) | Phiên đầu của mỗi phiên bản |

- File chương trình lấy từ GitHub Release của đúng phiên bản đang cài. SHA-256 của file phải bằng giá trị nằm sẵn trong gói; khác thì không cài gì. Giá trị này và chương trình đến từ cùng một nguồn, nên khớp chỉ cho biết file không hỏng, không cho biết ai làm ra file.
- Không hook nào khác dùng mạng, và không có gì về dự án của bạn được gửi đi.
- Đặt `QKIT_BOOT=off` trong môi trường thì máy không tự tải nữa.
- Mỗi ngày một lần, lúc mở phiên, và mỗi khi bạn chạy tay `q-boot`, chương trình đã cài được so lại với SHA-256 trong gói. File hỏng bị xóa và tải lại. Không xóa được (thư mục chỉ đọc) thì có dòng báo và cần bạn tự thay file. `QKIT_BOOT=off` cũng tắt việc này: đặt biến đó khi bạn dùng bản `q` tự dựng.

## Máy không có mạng hoặc sau proxy

1. Trên một máy có mạng, mở trang Releases của repo và tải file hợp với hệ của bạn: `q-windows-x64.exe` hoặc `q-linux-x64`, ở bản phát hành cùng số với gói. Giữ nguyên tên file.
2. Chép file vào một thư mục trên máy không có mạng.
3. Chạy lệnh dựng với thư mục đó. Thông báo ở phiên đầu tiên có sẵn lệnh đầy đủ cho máy bạn:

   ```bash
   sh "<thư mục q-core>/boot/q-boot.sh" --from <thư mục>
   ```

   Windows không có Git Bash:

   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File "<thư mục q-core>\boot\q-boot.ps1" -From <thư mục>
   ```

Biến `QKIT_BIN_SOURCE=<thư mục>` có tác dụng tương tự cho mọi phiên. Các gói cũng lấy được từ đĩa: giải nén `qkit-v4.3.0.zip` rồi thêm thư mục đó bằng `/plugin marketplace add <thư mục>`.

## Thông báo có thể gặp

Mọi thông báo bắt đầu bằng `[qkit]` và viết bằng tiếng Anh. Tải lỗi không làm Claude Code dừng. Thông báo ra một lần, sau đó im lặng và thử lại sau một giờ. Chương trình đã có sẵn vẫn được dùng.

| Thông báo | Cần làm |
|---|---|
| `… is not published at … (HTTP 404), so Q Kit is off` | Bản phát hành chưa có file này. Thử lại sau, hoặc báo ở trang Issues |
| `could not download …, so Q Kit is off; check the proxy or firewall …` | Cho phép hai địa chỉ ở trên, hoặc làm theo mục không có mạng |
| `… set the network access of this environment to Limited with package managers …` | Phiên cloud: đổi mức mạng của môi trường, rồi mở phiên mới |
| `… does not have the SHA-256 that this version expects …` | Chưa cài gì. Thử lại sau; vẫn vậy thì báo lỗi |
| `Q Kit runs on Windows x64 and Linux x64 only …` | Máy này ở lại bản 3.1.0 |
| `cannot write to …` | Cấp cho mình quyền ghi vào thư mục gói |
| `this machine refuses to run …` | Thư mục gói nằm trên phân vùng `noexec` hoặc bị một quy tắc bảo mật chặn: cho phép chạy ở đó, rồi chạy lệnh trong thông báo |
| `the Q Kit program is not installed yet; run: …` | Chạy lệnh ghi trong thông báo |

Trường hợp không có thông báo rõ ràng, trên Windows:

- **Q Kit im hẳn trên máy không có Git Bash.** Claude Code khi đó chạy hook bằng Windows PowerShell; chính sách nhóm (Group Policy) của công ty có thể cấm chạy script, và chính sách này mạnh hơn `-ExecutionPolicy Bypass`. Xem bằng `Get-ExecutionPolicy -List`: dòng `MachinePolicy` hoặc `UserPolicy` là `Restricted` hoặc `AllSigned` thì cài Git for Windows, hoặc nhờ quản trị viên.
- **Mỗi phiên lại tải chương trình.** Phần mềm diệt virus có thể đã cách ly `q.exe`, vì file không có chữ ký số. Xem nhật ký của phần mềm đó, so SHA-256 của file với `boot/SHA256SUMS`, rồi xin ngoại lệ cho thư mục gói. Để không tải lại qua mạng, đặt file vào một thư mục nội bộ và trỏ `QKIT_BIN_SOURCE` tới đó.
- **Phiên đầu không có Git Bash thì lệnh `q` chưa có trên `PATH`.** Mở phiên mới.

## Cài vào một dự án

`q setup` cài hoặc nâng cả bộ trong một dự án, từ một bản Q Kit nằm trên đĩa. Dùng cách này khi dự án do bộ cài của 3.x cài, hoặc khi cần đặt skill vào dự án cho phiên cloud. Giải nén `qkit-v4.3.0.zip` hoặc clone repo, rồi chạy ở thư mục đó:

```bash
sh plugins/q-core/boot/q-boot.sh
plugins/q-core/bin/q setup plan --target <dự án>
plugins/q-core/bin/q setup apply --target <dự án> --expect <digest plan in ra>
```

| Lệnh | Làm gì |
|---|---|
| `q setup plan --target <dự án>` | Chạy thử: in kế hoạch và digest, không ghi gì |
| `q setup apply --target <dự án> --expect <digest>` | Sao lưu vào `<dự án>/.qkit-backup/<mốc>/` rồi ghi; lỗi giữa chừng thì trả lại hết |
| `q setup rollback --target <dự án>` | In việc sẽ làm khi quay lại; thêm `--apply` để làm |
| `q setup backups --target <dự án>` | Liệt kê các bản sao lưu |

`apply` còn ghi một đoạn tối đa 400 ký tự vào `CLAUDE.md` của dự án, `plan` có nêu: Claude mở skill Q Kit hợp việc, kể cả khi đã mở skill quy trình của bộ khác. Chữ của bạn giữ nguyên. Không muốn thì thêm `--no-claude-md`. Đã cài bằng `/plugin` thì một lệnh là thêm được, `--uninstall` để gỡ:

```bash
q setup plugin core --target <dự án>            # chạy thử
q setup plugin core --target <dự án> --apply
```

Cho phiên cloud: thư mục Q Kit phải nằm trong dự án; thêm `--env cloud` vào `plan` và `apply`, rồi commit các file. Cách này chép skill của `q-kb`, `q-flow`, `q-design` vào `.claude/skills/` và chép chương trình vào `.claude/qkit/bin/`. Làm trên Windows thì chạy `plugins\q-core\bin\q setup fetch --target linux-x64` trước, để chép cả chương trình Linux. Từ đó hook của dự án chạy một file chương trình nằm trong git: người duyệt pull request phải soát mọi thay đổi trong `.claude/qkit/bin/`, bằng cách so SHA-256 của file với `plugins/q-core/boot/SHA256SUMS` của đúng phiên bản đó trong repo Q Kit. Mọi tham số và mã thoát: `tools/install/README.md`.

Cài cho máy của mình (không có `--env cloud`) thì `.claude/settings.json` ghi đường dẫn tuyệt đối của máy này: đừng commit thay đổi đó. Dự án có `.git` thì bộ cài thêm `.qkit-backup/` và `.claude/qkit/` vào `.gitignore`. Thư mục sao lưu giữ bản gốc của `settings.json`, có thể có khóa hoặc token: đừng chia sẻ.

Nâng từ bản cũ: [`UPGRADING.md`](../../UPGRADING.md), mục "Từ 4.2.0 lên 4.3.0", "Từ 4.1.0 lên 4.2.0", "Từ 4.0.0 lên 4.1.0" hoặc "Lên 4.0.0".

## Doctor

Gõ `/q-core:doctor` trong Claude Code, hoặc chạy `q doctor --root .` ở cửa sổ lệnh tìm thấy `q`. Doctor chỉ đọc. Dòng cuối là `doctor: OK`, `doctor: WARN (n)` hoặc `doctor: FAIL (n)`.

| Nhóm | Báo khi |
|---|---|
| `program` | Thiếu file chương trình, hoặc SHA-256 không phải của bản phát hành |
| `path` | Một chương trình khác cũng tên `q` đứng trước trong `PATH` |
| `bash` | Windows không có Git Bash |
| `config`, `schema`, `env` | File cấu hình hỏng, `.workflow/workflow.config.json` chưa ở lược đồ 3, hoặc `environment.kind` không phải `local` hay `cloud` |
| `install`, `copies` | Bản cài kiểu thư mục thiếu file, hoặc file cũ hơn gói |
| `couple` | Cho biết các gói nào của bộ đang phối hợp trong dự án này |
| `dup` | Một thứ chạy hai lần (bảng dưới) |
| `rename`, `team-old` | Dự án còn dùng tên skill của 2.2, hoặc chế độ `team` cũ |
| `models`, `tasks` | Bảng model thiếu hoặc quá cũ; file việc quá lớn hoặc việc mở quá lâu |
| `mkt-path`, `qkb-cmd` | Thư mục marketplace không còn; `qkb_command` của `kb.config.json` không chạy được trên máy này |
| `auto`, `router` | File bật / tắt `qkit.auto.json` hỏng; router không qua được bài tự kiểm |

| Dòng | Một thứ chạy hai lần |
|---|---|
| D1 | Còn skill cũ của bản 1 không phải skill chuyển hướng |
| D2 | Gói đang bật dạng plugin, mà thư mục skill của gói cũng được chép vào dự án |
| D3 | Còn hook cũ trong `.claude/hooks/` hoặc trong `.claude/settings.json` |
| D4, D5 | Một hook đăng ký ở hai nơi |
| D6 | Hook nhắc của bản cài thư mục còn đăng ký cạnh `q-core`. Chạy `q setup plan --target . --way plugin` (hoặc `folder`). Với `--way plugin`, skill chép thư mục của gói chưa bật dạng plugin ở lại dự án; thêm `--enable <gói>` để bật gói đó |
| D7 | Marketplace cũ `ai-skills` và marketplace mới `qkit` cùng bật |
| D8 | Một gói bật hai lần: từ marketplace và từ tài khoản claude.ai |
