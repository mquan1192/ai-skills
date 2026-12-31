Tiếng Việt · [English](UPGRADING.en.md)

# Nâng cấp Q Kit (trước là ai-skills)

Trang này chỉ cách lên bản mới nhất từ bản đang dùng, sao cho mỗi skill và mỗi hook chỉ còn một bản trong dự án. Đang dùng 4.2.0: mục "Từ 4.2.0 lên 4.3.0" ngay dưới đây. Đang dùng 4.1.0 hoặc 4.0.0: làm như vậy, rồi đọc thêm bảng của các bản ở giữa. Đang dùng 2.1.0 đến 2.4.0, 3.0.1 hoặc 3.1.0: mục "Lên 4.0.0", các bước ở đó đưa bạn lên thẳng 4.3.0; sau đó đọc các bảng "Việc cần xem lại" của 4.1.0, 4.2.0 và 4.3.0. Bản cũ hơn: tìm dòng của bạn ở bảng 1, làm theo mục mà dòng đó chỉ, rồi làm mục 6 "Sau khi nâng".

Từ 2.2.0, cả bộ có một số phiên bản chung: mọi gói mang cùng số với bộ (ví dụ `kb` 2.2.1, `flow` 2.2.1). Số này ghi ở `metadata.version` của `.claude-plugin/marketplace.json` và trên tên zip của bản phát hành.

## Từ 4.2.0 lên 4.3.0

Không phải chuyển đổi gì: không file cấu hình nào đổi dạng. Ba skill đã gộp vào skill khác, tên cũ không còn gọi được (các dòng cuối bảng). Có gì mới: [`CHANGELOG.md`](CHANGELOG.md).

### Cách nâng

**Cài bằng lệnh `claude plugin`** (đa số máy):

1. `claude plugin marketplace update qkit`
2. `claude plugin update q-core@qkit`, rồi làm tương tự với từng gói Q Kit khác đang dùng.
3. Mở phiên mới. `q-core` tải `q` của 4.3.0 một lần. Gõ `/q-core:doctor`: dòng `program` phải là `OK`.

Marketplace đã ghim vào một tag cũ, ví dụ `v4.2.0`, thì lệnh 1 vẫn ở lại tag đó: ghim sang `v4.3.0` theo hai bước ở mục "Ở lại 3.1.0", rồi làm từ lệnh 2.

**Cài vào dự án bằng `q setup`**: làm như mục "Cài bằng bộ cài hoặc chép thư mục" ở dưới, trong thư mục Q Kit 4.3.0. Gói đang tắt vẫn tắt, file cấu hình của bạn giữ nguyên, thư mục `v4.2.0` còn lại để quay về.

### Việc cần xem lại

| Nếu bạn | Thì |
|---|---|
| muốn có quy tắc cho ngôn ngữ, framework | `q-lang` và `q-stack` nay bật sẵn khi cài mới. Đã cài từ trước thì gói đang tắt, vì bản cũ cài xong để tắt: `claude plugin enable q-lang@qkit`. Chưa có: `claude plugin install q-lang@qkit`. `q-stack` làm tương tự. Cài bằng `q setup`: thêm `--enable q-lang,q-stack` vào `plan` và `apply`. Sau đó mở phiên mới |
| dùng thêm bộ skill quy trình khác | `q setup plugin core --target <dự án> --apply` ghi một đoạn vào `CLAUDE.md` để Claude mở cả skill Q Kit. `q setup apply` tự làm việc này (`--no-claude-md` để bỏ) |
| có chỉ mục KB | Chỉ mục có thể báo `STALE` một lần kèm `link_rules_old: true` hoặc `code_index_old: true`. Chạy `q kb update` là xong, không cần `build`; đề xuất, lượt duyệt và lịch sử giữ nguyên. Trước khi chạy, `q kb search` vẫn dùng được, còn `q kb brief` báo cần update |
| có code trong `source_paths` | Chỉ mục nay chứa cả hàm và nơi gọi nên lớn hơn. Không cần thì đặt `"skip_code_index": true` trong `.qkb/config.json` rồi chạy `q kb update` |
| không muốn thêm dòng nhắc khi Claude mở file code | Mục nhắc mới `kb-code` bật sẵn, chỉ chạy trong dự án có KB. Tắt bằng `q auto off kb-code` |
| có công cụ hoặc bước CI đọc `links.broken` của `q kb verify --links` | Tên file trong dấu nháy ngược không còn tính ở đó. Tên nào không dẫn tới file thì nằm ở `links.backtick_paths` và không đổi mã thoát |
| chạy `q design ui-lint` trong CI | Ba luật mới (QL29 đến QL31) có thể báo trang mà trước đây đạt: trang có giao diện tối cần `<meta name="darkreader-lock">` và `color-scheme: only light` hoặc `only dark` |
| đã chép `liquid-glass.css` vào dự án | File mới theo `color-scheme` của trang. Trang chỉ tối bằng `prefers-color-scheme` phải đặt `color-scheme: only light` cho `:root`, và `only dark` trong media query đó (`references/css-svg.md` của skill, mục 2a) |
| đã chép `micro-interactions.js` của `q-design:web` | Lấy file mới: ở file cũ, thao tác thất bại vẫn hiện như đã xong ở `E-DEL-1`, `E-ROW-4`, `E-HOLD-1`, `E-BULK-1` và `E-AI-4`. File mới chờ promise mà `confirm`, `commit` hoặc `act` của bạn trả về; hàm không trả về gì thì tính là xong, như trước |
| đã chép `tokens/effects.css` hoặc `examples/effects.css` của `q-design:web` | Bản đã chép giữ nguyên. Ở file mới, hộp thoại mở trong 280 ms thay vì 350, các thay đổi một lần khác cũng ngắn hơn |
| gõ `/q-review:independent` | Nay là mức nhẹ của skill review code: `/q-review:code light`. Thay đổi nhỏ thì tự dùng mức này |
| đọc mã thoát của `q review code-check-report`, `design-check-report`, `doc-check-report` | Nay thoát 1 khi thiếu dòng kết luận, kết luận trái với lỗi đã nêu (kể cả lỗi Critical hoặc Major viết ngoài bảng), hoặc báo cáo rỗng |
| đóng lượt review của card bằng báo cáo chỉ có một chữ | `q flow ticket done` từ chối `PASS` khi báo cáo nói ngược lại (còn mục `Not met` hoặc `FAIL`, còn lỗi Critical hoặc Major) hoặc không có `file:dòng` nào; thông báo nêu đúng dòng đó |
| chạy `q design render-check` hoặc `deck-pdf` trong CI | Trang tràn ở 375 px, slide có chữ quá nhỏ hoặc quá nhạt nay bị báo lỗi; trước đây vẫn qua |
| cài mới `q-kb` vào dự án đã có `docs/` | Chỉ mục đọc thẳng các tài liệu đó. `--docs kb` là cách cũ (viết trang vào `kb/`). Bản cài đang có không đổi |
| gõ `/q-research:docs` hoặc `/q-research:brief` | Hai skill này gộp vào hai skill còn lại, tên cũ không còn gọi được: `/q-research:web docs …` và `/q-research:compare brief …` |

### Quay về 4.2.0

- Cài bằng `claude plugin`: ghim marketplace vào `v4.2.0` theo cách ở mục "Ở lại 3.1.0" (thay `v3.1.0` bằng `v4.2.0`), rồi chạy `claude plugin update <gói>@qkit` cho từng gói.
- Cài bằng `q setup`: mục "Quay lại bản cũ" ở dưới. Nâng từ 4.2.0 thì lệnh này trả dự án về đúng 4.2.0.
- Bản 4.2.0 đọc được chỉ mục của 4.3.0; nhưng không có lệnh `q kb brief`, và báo `STALE` khi chỉ mục có loại file code mà nó không đọc (`.ps1`, `.java` …). Khóa `skip_code_index` thì 4.2.0 không biết: xóa khỏi `.qkb/config.json` trước khi quay về. Chạy `q kb update` bằng 4.2.0 thì các báo cáo link hỏng cũ trở lại, và sau đó 4.3.0 cần một lần `q kb update` nữa.

## Từ 4.1.0 lên 4.2.0

Không phải chuyển đổi gì. Các bước giống mục trên và đưa bạn lên thẳng 4.3.0; đọc thêm bảng dưới đây. Bản cài bằng `q setup` giữ thư mục `v4.1.0` để quay về. Trước khi quay về 4.1.0: kết thúc các task đang ở trạng thái `SUBMITTED`, hoặc nhận làm tiếp bằng `q flow task resume`; bản 4.1.0 không biết trạng thái này.

### Việc cần xem lại

| Nếu bạn | Thì |
|---|---|
| có công cụ so SHA-256 của `TASK.json` | File này nay có thể đổi: `q flow task edit` ghi lại file và giữ bản cũ trong `history/`. Sau mỗi lần sửa, lấy lại SHA-256 từ `STATUS.md` |
| có công cụ đọc `status.json` hoặc `STATUS.md` của các task | Task có thể mang trạng thái mới `SUBMITTED`: đã nộp, đang chờ kiểm |
| dùng chung một `.workflow/` cho nhiều phiên hoặc nhiều máy | Nâng hết các bên rồi mới dùng `q flow task submit`: bản 4.1.0 hiện task đã nộp là `CLAIMED` |
| muốn worker nêu lý do khi không biết ngữ cảnh đã dùng bao nhiêu | Đặt `context.require_tokens` là `true` trong `.workflow/workflow.config.json`; khi đó `task claim` và `task takeover` chỉ nhận `--context unknown` kèm `--reason`. Mặc định là `false`: không có gì đổi |
| có bảng thuật ngữ với cột tên `VN` | Cột này nay được đọc là tiếng Việt. `.qkb/config.json` của dự án đã có `glossary_columns` thì tự thêm `VN` vào đó. Chưa có khóa này thì chỉ mục báo `STALE` một lần; chạy `q kb update` là xong |
| có chỉ mục với file bị bỏ qua (`skip_secrets`) | Lần `q kb update` đầu tiên đọc lại các file đó một lần, vì nay ít dòng bị tính là bí mật hơn |
| có skill riêng thay cho một skill mà bản cài kiểu thư mục của `q-kb` chép vào | Ghi tên skill đó vào `skip_skills` trong `kb.config.json`, ví dụ `["request"]` |

## Từ 4.0.0 lên 4.1.0

Không có gì bị gỡ và không file cấu hình nào phải chuyển đổi. Các bước giống mục trên và đưa bạn lên thẳng 4.3.0; đọc cả ba bảng "Việc cần xem lại". Bản cài bằng `q setup` giữ thư mục `v4.0.0` để quay về.

### Việc cần xem lại

| Nếu bạn | Thì |
|---|---|
| dựa vào dòng nhắc tra KB, hoặc nhắc soát trước khi gửi | Hai mục này nay tắt sẵn. Bật: `q auto on kb-first`, `q auto on review`. File `qkit.auto.json` đã ghi `true` thì vẫn bật |
| không muốn Claude tự nhận nội dung skill khi gặp file code, chẳng hạn vì dự án có quy tắc mã riêng | `q auto off skill-hint` tắt cho bạn ở mọi dự án. Tắt cho một dự án: thêm `--scope project`, hoặc ghi `"items": {"skill-hint": false}` trong `.claude/qkit.auto.json`. File này chỉ có tác dụng với đúng thư mục mở phiên: mở phiên ở nhiều thư mục thì làm ở từng thư mục. Để bật thì tối đa năm skill vào mỗi ngữ cảnh, mỗi skill khoảng 1.500 đến 2.000 token; mỗi sub-agent tính riêng |
| đặt `lang_rules.languages` trong `.review/review.config.json` | Có `"typescript"`: thêm `"javascript"` thì file `.js`, `.jsx`, `.mjs`, `.cjs` mới được quét như trước. Có `"javascript"`, `"js"` hoặc `"jsx"`: thêm `"typescript"` cho file `.ts`, `.tsx` |
| muốn có dòng nhắc soát chữ sau khi ghi file `.html` | Dòng này không còn. Muốn có lại thì ghi `.html` vào `file_reminder.extensions` trong cấu hình văn phong của dự án; đúng cho cả plugin lẫn bản cài kiểu thư mục |
| dùng `q flow ma-run` với `api.key_env` riêng | Tên biến phải bắt đầu bằng `ANTHROPIC_` hoặc `CLAUDE_`. Đổi tên biến trong môi trường và trong `workflow.config.json` |
| đã chép `theme.js` của `q-design:web` vào dự án | Bản đã chép vẫn chạy. Muốn lấy bản mới thì lấy cùng lúc `theme.js`, `theme-switch.css` và nút ba vị trí trong `examples/dashboard.html`, vì nút không còn là `<select>`. `theme.js` đứng trong `<head>`, trước các file CSS. Trang chỉ lưu `light` hoặc `dark` ở khóa `qwd-theme`; giá trị cũ `system` tính là tự động |
| đã chép thẻ có ánh sáng theo chuột | Bản đã chép vẫn chạy với file token cũ. File token mới không còn `--q-spotlight`: bỏ hiệu ứng, hoặc tự khai biến đó |

### Quay về 4.0.0

- Cài bằng `claude plugin`: ghim marketplace vào `v4.0.0` theo cách ở mục "Ở lại 3.1.0" (thay `v3.1.0` bằng `v4.0.0`), rồi chạy `claude plugin update <gói>@qkit` cho từng gói.
- Cài bằng `q setup`: mục "Quay lại bản cũ" ở dưới. Nâng từ 4.0.0 thì lệnh này trả dự án về đúng 4.0.0.

## Lên 4.0.0

Mục này viết cho lần đổi lớn ở 4.0.0; các bước dưới đây nay cài 4.3.0. Cập nhật các gói rồi mở phiên mới: với đa số người đang ở 3.0.1 hoặc 3.1.0, chỉ cần vậy. Bản 4.0.0 không cần Python. Ở phiên đầu tiên, `q-core` tải một chương trình tên `q`, kiểm SHA-256; chương trình này làm việc của mọi script cũ.

Nâng thẳng lên 4.0.0 được từ ai-skills 2.1.0, 2.2.0, 2.2.1, 2.3.0, 2.3.1, 2.4.0 và từ Q Kit 3.0.1, 3.1.0. Bản 1, 2.0.x và 3.0.0 bị từ chối (mã thoát 1, chưa ghi gì): lên 2.3.1 trước ([Release v2.3.1](https://github.com/mquan1192/ai-skills/releases/tag/v2.3.1), mục "Đường lên 2.3"), rồi lên thẳng 4.0.0.

### Máy nào dùng được

| Máy | 4.0.0 đến 4.3.0 |
|---|---|
| Windows x64 | Được. Cần Git for Windows cho các lệnh bên trong skill |
| Linux x64, gồm WSL và phiên cloud | Được |
| macOS, Linux arm64 | Chưa có chương trình. Ở lại 3.1.0 (mục kế tiếp) |

Phiên đầu tiên cần ra được `github.com` và `release-assets.githubusercontent.com`. Máy không có mạng, hoặc cần tra thông báo: [`docs/guide/install.md`](docs/guide/install.md).

### Ở lại 3.1.0

Trên macOS và Linux arm64, 4.0.0 vẫn cài được nhưng hook im lặng và lệnh trong skill không chạy. Hãy ghim marketplace vào tag của 3.1.0; bản 3.1.0 vẫn cần Python.

- Chưa cài Q Kit: `claude plugin marketplace add mquan1192/ai-skills#v3.1.0`, rồi cài các gói.
- Đã cài Q Kit mà không ghim tag: trong `~/.claude/settings.json`, ở `extraKnownMarketplaces`, `qkit`, `source`, thêm `"ref": "v3.1.0"` cạnh `"repo"`. Sau đó chạy đúng lệnh `marketplace add` ở trên; cần cả hai bước, theo đúng thứ tự này. Nếu đã cài 4.0.0 thì chạy thêm `claude plugin update <gói>@qkit` cho `q-core` và từng gói Q Kit khác: lệnh này đưa gói về 3.1.0. Đừng gỡ marketplace: việc đó xóa tùy chọn và dữ liệu của các gói.

Marketplace đã ghim vào một tag thì khi cập nhật vẫn ở tag đó.

### Trước khi bắt đầu

- Đóng mọi phiên Claude Code đang mở trong dự án.
- Dự án có KB: sao lưu chỉ mục bằng bản cũ trước (`qkb backup`, mục "Dữ liệu KB khi nâng cấp").
- Với cách dùng bộ cài: giải nén `qkit-v4.3.0.zip` vào một thư mục **mới**; không đè lên thư mục bản cũ. Không cần tự sao lưu: bộ cài lưu mọi file trước khi ghi vào `<dự án>/.qkit-backup/<mốc>/` và thêm dòng `.qkit-backup/` vào `.gitignore` khi dự án có `.git`. Bản sao lưu có thể chứa khóa hay token nằm trong `settings.json`: không chia sẻ thư mục này.

### Chọn cách nâng

| Q Kit đang cài bằng | Làm theo |
|---|---|
| `/plugin` hoặc `claude plugin install`, từ repo GitHub, bản 3.0.1 hoặc 3.1.0 | "Cài bằng lệnh `claude plugin`" |
| `/plugin` hoặc `claude plugin install`, ai-skills 2.1.0 đến 2.4.0 | "Cài bằng lệnh `claude plugin`", phần cho 2.x |
| Bộ cài của 2.x, 3.x hoặc 4.x, hoặc thư mục skill chép vào dự án | "Cài bằng bộ cài hoặc chép thư mục" |

### Cài bằng lệnh `claude plugin`

Từ 3.0.1 hoặc 3.1.0, trên mọi hệ mà 4.0.0 hỗ trợ:

1. `claude plugin marketplace update qkit`
2. `claude plugin update q-core@qkit`, rồi làm tương tự với từng gói Q Kit khác đang dùng.
3. Mở lại Claude Code, gõ `/q-core:doctor`.

Từ 2.x, trên Windows, có PowerShell 7.2 trở lên:

1. Đóng Claude Code.
2. Chạy thử trong thư mục Q Kit 4.3.0: `pwsh -NoProfile -File tools\install\install-cli.ps1`. Phải thấy `KET QUA: DRYRUN OK`.
3. Nâng: chạy lại lệnh trên, thêm `-Apply`.

Sau đó, với mỗi dự án có dùng `q-flow`, chuyển cấu hình của nó lên lược đồ 3. Chạy trong thư mục Q Kit 4.3.0, sau lệnh `sh plugins/q-core/boot/q-boot.sh`:

```bash
plugins/q-core/bin/q setup config --target <dự án>
plugins/q-core/bin/q setup config --target <dự án> --apply
```

Lệnh thứ nhất chỉ in những gì sẽ đổi.

### Cài bằng bộ cài hoặc chép thư mục

Chạy trong thư mục Q Kit 4.3.0. Windows không có Git Bash thì dựng chương trình bằng `powershell -NoProfile -ExecutionPolicy Bypass -File plugins\q-core\boot\q-boot.ps1`, rồi dùng `plugins\q-core\bin\q`.

1. Lấy chương trình:

   ```bash
   sh plugins/q-core/boot/q-boot.sh
   ```

2. Chạy thử, không ghi gì:

   ```bash
   plugins/q-core/bin/q setup plan --target <dự án> --env local
   ```

   Dòng cuối có dạng `qkit_setup: PLAN OK - <n> thay doi - <k> khoa bo - digest <12 ký tự> - log <file>`. File log liệt kê file đổi, khóa cấu hình bị bỏ, và các dòng trong file của bạn còn gọi script cũ, mỗi dòng kèm lệnh mới.
3. Nâng, dùng digest vừa in:

   ```bash
   plugins/q-core/bin/q setup apply --target <dự án> --env local --expect <digest>
   ```

   Nếu đĩa hoặc tham số khác lúc `plan`, bộ cài từ chối (mã 3) và không ghi gì. Lỗi giữa chừng thì nó tự trả lại và thoát 1.
4. Sửa tay các dòng mà bước 2 liệt kê. Bộ cài không sửa file riêng của bạn.
5. Mở lại Claude Code trong dự án và làm mục "Kiểm sau khi nâng" ở dưới.

**`--env local|cloud`** cho biết dự án chạy trên máy của bạn hay trong phiên cloud; giá trị được ghi vào `environment.kind` của `.workflow/workflow.config.json`. `cloud` dùng cách chép thư mục: thư mục Q Kit phải nằm trong dự án, chỉ đường dẫn tương đối được ghi vào `settings.json`, và bạn commit kết quả. `--env cloud --way plugin` bị từ chối.

**Hai cách cài trùng nhau.** Dự án vừa có skill / hook chép tay vừa bật plugin `q-core` thì mỗi câu nhắc ra hai lần. `plan` in `HAI CACH CAI TRUNG NHAU`, và `apply` từ chối cho tới khi bạn thêm `--way plugin` (giữ plugin, gỡ các dòng hook đã chép) hoặc `--way folder` (giữ bản chép thư mục, tắt khóa plugin bị trùng). Máy của mình chọn `plugin`; dự án cho phiên cloud chọn `folder`.

| Mã thoát | Nghĩa | Làm gì |
|---|---|---|
| 0 | Xong, chạy thử đạt, hoặc đã ở 4.3.0 | Sang bước kế |
| 1 | Từ chối, chưa ghi gì; hoặc lỗi giữa chừng đã tự trả lại | Đọc dòng `DUNG: …` |
| 2 | Tham số sai | Dòng lỗi nêu tên tham số |
| 3 | Đĩa đổi sau `plan` | Chạy lại `plan` |
| 5 | Quay lại không khớp SHA-256 bản trước | Giữ nguyên thư mục sao lưu, xem `setup.log` trong đó |

Mọi tham số: `tools/install/README.md`.

### Lệnh cũ và lệnh mới

Các script của 3.x không còn, kể cả bản chép trong `.workflow/scripts/` và `.qkb/engine/`. Hãy sửa script riêng, file CI và ghi chú của bạn.

| 3.1.0 | 4.0.0 |
|---|---|
| `python .workflow/scripts/flow.py <lệnh>` | `q flow <lệnh>` |
| `qkb <lệnh>`, `python … qkb.py <lệnh>` | `q kb <lệnh>` |
| `python … auto.py status`, `on`, `off` | `q auto status`, `on`, `off` |
| `python … doctor.py --root .` | `q doctor --root .` |
| `python setup/install.py` của `q-kb`, `q-flow`, `q-design` | `q setup plugin kb`, `flow`, `design` |
| `python setup/migrate.py` | `q setup migrate` |
| `tools\install\upgrade.ps1`, `install-i3.ps1`, `rollback-i3.ps1` | `q setup plan`, `apply`, `rollback` |
| Gói portable có Python bên trong | Không cần nữa; xem mục "Máy không có mạng hoặc sau proxy" trong [`docs/guide/install.md`](docs/guide/install.md) |

Trong phiên Claude Code, `q` tự được tìm thấy. Ở cửa sổ lệnh của bạn thì gọi bằng đường dẫn đầy đủ `<thư mục q-core>/bin/q`.

### Chuyển cấu hình `q-flow` lên lược đồ 3

Có `.workflow/workflow.config.json` thì bộ cài chuyển file đó: lược đồ 1 → 2 (như các bản trước), rồi 2 → 3. Khóa bị bỏ được ghi trong log kèm giá trị rút gọn; giá trị cũ nằm nguyên trong bản sao lưu. Khóa lạ được giữ và báo `WARN unknown key …`.

| Khóa cũ | Có ở bản | Lược đồ 3 |
|---|---|---|
| `approval_name`, `owner_name` | 2.2.x (lược đồ 1) | → `approver` |
| `writing_style_skill` | 2.2.x | → `integrations.writing_style_skill` |
| Khóa team ở cấp trên (lược đồ 1) | 2.2.x | → `team.*`, rồi đi tiếp các dòng dưới |
| `mode: team` | 2.2.0–3.1.0 | → `mode: multi` |
| `team.roles.<VAI>.writes` | 2.3.0–3.1.0 | → `write_set_templates.<vai>` (tên vai viết thường) |
| `team.roles.<VAI>.session_title`, `session_id`; `team.session_map_file` | 2.3.0–3.1.0 | Bỏ |
| `team.roles.<VAI>.model`; `models.*` | 2.3.0–3.1.0 | Bỏ; thay bằng `tiers.*` |
| `team.stale.sent_minutes` | 2.3.0–3.1.0 | Bỏ (`card` vẫn dùng giá trị mặc định trong mã) |
| `team.stale.accepted_hours` | 2.3.0–3.1.0 | → `tasks.lease_minutes` = số giờ × 60; giá trị không phải số dương thì bỏ |
| `team.report.max_waiting_items` | 2.3.0–3.1.0 | → `report.max_waiting_items` |
| `team.report.batch_minute`, `from`, `to`; `team.sprint.*`; `team.docs.publish_windows` | 2.3.0–3.1.0 | Bỏ |
| `team.steplog.*` | 3.0.1–3.1.0 | → `steplog.*` |
| `team.limits.*`, `team.policy_file`, `team.shared_paths`, `team.shared_paths_except` | 2.3.0–3.1.0 | Lên cấp trên, cùng tên |
| `donewatch.enabled` | 3.1.0 | Giữ |
| Khóa lạ | mọi bản | Giữ, báo `WARN unknown key` |

Khóa mới của lược đồ 3 (giá trị mặc định): `schema` 3, `environment.kind` `local`, `tasks.dir` `.workflow/tasks`, `tasks.lease_minutes` 120, `tasks.max_active_per_worker` 1, `tasks.max_active_total` 0 (không giới hạn), `tiers.default` `opus`, `tiers.table` `.workflow/models.json`, `tiers.max_age_days` 30, `autonomy.level` `standard`, `api.enabled` `false`, `api.key_env` `ANTHROPIC_API_KEY` (tên biến, không bao giờ là giá trị), `api.max_sessions` 1, `api.max_session_hours` 1. `context.warn_tokens` (200.000) là mốc clear duy nhất: skill, lệnh `task claim` và hook cùng đọc khóa này.

Hai điều cần biết:

- Giá trị đã có ở chỗ mới thì được giữ; giá trị cũ vào danh sách bỏ.
- `q flow` 4.0.0 vẫn đọc cấu hình lược đồ 2 (coi `team` như `multi`). Phần đọc ngược này sẽ gỡ ở bản MAJOR sau, nên hãy chuyển cấu hình ngay.

### `team` và `lead` thay bằng `tasks`

| 3.1.0 | 4.0.0 |
|---|---|
| `/q-flow:team`, `/q-flow:lead` (cài thư mục: `flow-team`, `flow-lead`) | `/q-flow:tasks` (cài thư mục: `flow-tasks`) |
| `mode: team`, các phiên chia vai LEAD, DOCS, BUILD, REVIEW, OPS | `mode: multi`, các phiên không chia vai; mỗi việc một thư mục `.workflow/tasks/<ID>/` |
| Giao việc bằng vé và tin nhắn | `q flow task new`, `claim`, `renew`, `note`, `done`, `release`, `stop`, `cancel`, `takeover`, `status`, `decide`, `tier`, `archive` |

- Mỗi file của một việc có đúng một người ghi: `TASK.json` (người tạo việc), `CLAIM.json` (người nhận), `RESULT.json` (người giữ việc), `STOP.json` (lệnh dừng). Nhận việc là nguyên tử; hai việc có tập file chồng nhau thì việc sau bị từ chối. Việc hết hạn giữ chỉ nhận lại được bằng `takeover`.
- **Mức tự chủ** `autonomy.level`: `standard` (mặc định) cho phiên làm việc trong `write_set` mà không hỏi; `cautious` hỏi trước mọi lệnh ghi, mọi lần sửa file và mọi lần merge. Ở cả hai mức, phiên luôn dừng hỏi khi việc không hoàn tác được, đụng dữ liệu nhạy cảm, ảnh hưởng ngoài vùng làm, hoặc kế hoạch đã hỏng. Lệnh kiểm: `q flow autonomy level|write|command|merge|env` (mã thoát 0 `GO`, 1 `ASK`, 2 tham số sai; lệnh này không ghi gì).
- **Bảng quyết định**: phiên làm xong ghi lựa chọn tự quyết (`CHOICE-n`) vào `RESULT.json`. Phiên điều phối xem bằng `q flow task decide <ID>`, rồi ghi nhận hay từ chối bằng `q flow task decide <ID> CHOICE-n accept|reject`.
- Luồng `card` (vé, gate, đóng băng, phát hành) không đổi. Ở chế độ `multi`, LEAD, BUILD, REVIEW… là nhãn bước của lệnh card, không phải vai của phiên.
- Hook `--donewatch` (tùy chọn): với lược đồ 3, hook chỉ nhận báo cáo gửi tới vai `LEAD` ("→ LEAD").
- Bản cài thư mục: lần nâng gỡ thư mục skill `flow-team`, `flow-lead` (có sao lưu; file bạn đã sửa thì giữ lại). Doctor báo nhóm `team-old` khi còn sót.

### Thay đổi khác cần biết

- **Hook**: chỉ `q-core` đăng ký hook. Router tự đọc gói đang bật, có 12 mục thay cho 9, và mỗi lần ghi file chỉ nhắc một lần. Router cũng đọc `.writing-style/style.config.json` của dự án. Chi tiết: [`docs/guide/auto.md`](docs/guide/auto.md).
- **Router Go**: `q.exe` của 3.1.0 và biến `QKIT_ROUTER` không còn; `q` làm việc này trên cả hai hệ.
- **`q-design:chart`** đọc CSV và xuất SVG. Skill này không tạo chart Excel; hãy lưu sheet thành CSV trước.
- **`q-kb`**: sau khi nâng, chạy `q kb update` một lần. Dạng chữ trong chỉ mục đã đổi, nên `q kb status` báo `STALE` (`text_format_old`) cho tới lúc đó. Lược đồ chỉ mục giữ nguyên, không phải dựng lại từ đầu. Ở chế độ nhiều phiên, `kb-update` chỉ được chép vào thư mục của người quản lý KB (`--manager-folder`).
- **Bộ cài `q-flow`** chép thêm bảng model `.workflow/models.json`, bảng giá `.workflow/prices.json` và mẫu agent `.workflow/agents/agent.json`. Bản bạn đã sửa được giữ, bản mới vào `.workflow/pending/`.
- **Doctor** có thêm các nhóm mới, trong đó có `program`, `path`, `team-old`, `schema`, `mkt-path`; các nhóm về Python đã bỏ. Bảng: [`docs/guide/install.md`](docs/guide/install.md).
- **Mới, tùy chọn**: chạy một việc qua API Managed Agents (trả phí, bạn tự đặt khóa): [`docs/guide/api-managed-agents.md`](docs/guide/api-managed-agents.md). Mẫu CI và lệnh `q flow ci-check`, `q flow repo-check`: [`docs/guide/ci.md`](docs/guide/ci.md).

### Quay lại bản cũ

```bash
plugins/q-core/bin/q setup backups --target <dự án>
plugins/q-core/bin/q setup rollback --target <dự án>
plugins/q-core/bin/q setup rollback --target <dự án> --apply
```

`backups` liệt kê các mốc trong `.qkit-backup/`. `rollback` không có `--apply` chỉ in việc sẽ làm; mặc định là lần cài mới nhất chưa trả lại, `--backup <mốc>` để chọn mốc khác. `rollback --apply` trả `settings.json`, file trạng thái, `workflow.config.json`, skill và script cũ về đúng từng byte; những gì bản mới tạo ra được chuyển vào bản sao lưu, không xóa. Trong `CLAUDE.md` chỉ khối của Q Kit được gỡ, phần bạn viết sau khi cài còn nguyên. Sau đó mở lại Claude Code. Bản 3.1.0 lại cần Python.

- Cài bằng `claude plugin` từ repo: ghim marketplace vào `v3.1.0` như mục "Ở lại 3.1.0", rồi chạy `claude plugin update q-core@qkit` và làm tương tự với từng gói Q Kit khác (`claude plugin install` chỉ trả lời là gói đã cài).
- Nâng bằng `install-cli.ps1`: `pwsh -NoProfile -File tools\install\install-cli.ps1 -Rollback -Apply`.

### Kiểm sau khi nâng

- Gõ `/q-core:doctor`: không có dòng `FAIL`, và dòng `program` là `OK`.
- `.workflow/workflow.config.json` có `"schema": 3` và `"mode"` là `solo` hoặc `multi`.
- Dự án có KB: `q kb status` báo `STALE` ở lần đầu; chạy `q kb update` một lần, sau đó phải là `CURRENT`.
- Gõ một câu bất kỳ: mỗi dòng nhắc chỉ in một lần, mở đầu bằng `[qkit]`.

### Chưa kiểm

| Điều | Hiện trạng |
|---|---|
| Windows arm64 | Nhận chương trình x64, Windows chạy giả lập; chưa thử |
| Gói thêm qua tài khoản claude.ai trong phiên cloud | Chưa thử với bản 4; đã thử là cách dùng setup script của môi trường |
| `install-cli.ps1` với 4.3.0, kể cả từ 4.0.0, 4.1.0 và 4.2.0 | Chưa chạy trên Windows; có vấn đề thì dùng `-Rollback -Apply` |
| Bộ chạy API Managed Agents | Chỉ test offline: [`docs/guide/api-managed-agents.md`](docs/guide/api-managed-agents.md) |
| Bản 2.0.1 | Không có bản phát hành để thử; bộ cài từ chối như 2.0.0 |

## Lên 3.1.0 (bản cũ)

Đường lên 3.1.0 dùng các script PowerShell đã bỏ ở 4.0.0; muốn lên đúng 3.1.0 thì dùng `UPGRADING.md` trong zip 3.1.0. Từ 2.1.0–3.0.1, nên lên thẳng 4.0.0 (mục trên). Ba phần dưới vẫn đúng với 4.0.0 và giữ ở đây. Mọi mục sau đó là lịch sử: lệnh trong đó thuộc gói của bản ấy, không phải của 4.0.0.

### Tên cũ và tên mới

Tên 2.x không còn gọi được sau khi nâng, và không có skill chuyển hướng. Marketplace `ai-skills` thành `qkit`; mỗi gói thêm tiền tố `q-`; lệnh gọi skill đổi theo tên gói.

| Gói cũ | Gói mới | Lệnh mới | Ghi chú |
|---|---|---|---|
| `kb` | `q-kb` | `/q-kb:search`, `:update`, `:index`, `:request` | Tên skill giữ nguyên |
| `flow` | `q-flow` | `/q-flow:card`, `:lead`, `:team` | Tên skill giữ nguyên |
| `writing-style` | `q-write` | `/q-write:edit`, `:digest` | `check` đổi thành **`edit`** |
| `design` | `q-design` | `/q-design:web`, `:chart`, `:diagram`, `:print` | `report` đổi thành **`print`** |
| `review` | `q-review` | `/q-review:design`, `:code` | Tên skill giữ nguyên |
| `code` | `q-code` | `/q-code:change`, `:debug`, `:script` | Tên skill giữ nguyên |

Dự án đang ở 2.1.0 đến 2.2.1 còn dùng tên dài hơn:

| Tên 2.1–2.2 | Tên 2.3–2.4 | Tên 3.1.0 |
|---|---|---|
| `kb:kb-search`, `kb:kb-update`, `kb:kb-request` | `kb:search`, `kb:update`, `kb:request` | `/q-kb:search`, `/q-kb:update`, `/q-kb:request` |
| `kb:kb-engine` | `kb:index` | `/q-kb:index` |
| `flow:flow-card`, `flow:flow-lead`, `flow:flow-team` | `flow:card`, `flow:lead`, `flow:team` | `/q-flow:card`, `/q-flow:lead`, `/q-flow:team` |
| `writing-style:writing-style` | `writing-style:check` | `/q-write:edit` |
| `code:tool` | `code:script` | `/q-code:script` |

Ba điểm dễ nhầm:

1. `/q-write:report` là skill viết lời và khung báo cáo. Skill in báo cáo ra PDF trước đây tên `design:report`, nay là `/q-design:print`.
2. Lệnh `/writing-style:check translate` không còn. Việc dịch dùng `/q-write:translate`.
3. Khóa bật gói trong file settings đổi từ `<gói>@ai-skills` sang `q-<gói>@qkit` (ví dụ `kb@ai-skills` → `q-kb@qkit`). Script cài đổi giúp.

Cài kiểu chép thư mục: thư mục skill giữ tên 2.x (`kb-search`, `flow-card`, `design-web`, `writing-style-check`); chỉ `design-report` thành `design-print`.

### Dữ liệu KB khi nâng cấp

Nâng lên 3.1.0 hoặc 4.0.0 từ 2.1.0–2.4.0, 3.0.1 hay 3.1.0 không sửa trang KB nào và không đổi lược đồ chỉ mục (lược đồ là 2 ở mọi bản từ 2.1.0; 4.0.0 có engine mới, `q kb`, đọc cùng chỉ mục đó). Không cần chạy `q kb migrate` hay `q kb build`. Lên 4.0.0 thì cần chạy `q kb update` một lần, vì dạng chữ trong chỉ mục đã đổi.

| Dữ liệu | Khi nâng hoặc lùi |
|---|---|
| Trang trong `kb/`, `.qkb/config.json` | Giữ nguyên |
| `kb.config.json` | Nâng: giá trị của bạn giữ nguyên; kiểu chép thư mục có thể ghi lại file. Lùi: nếu lần nâng đã ghi lại file thì file trở về bản trước khi nâng, phần bạn sửa sau đó có bản sao (mục "Quay lại bản cũ") |
| Đề xuất quan hệ, quyết định duyệt, lịch sử (trong `.qkb/cache/index.sqlite3`) | Giữ nguyên |
| Phần còn lại của chỉ mục | Vẫn trả lời được ngay; ở 4.0.0 cần `q kb update` một lần; dựng lại được từ trang KB |
| `.qkb/backups/`, `.qkb/proposals/` | Giữ nguyên |

1. Trước khi nâng, sao lưu chỉ mục bằng bản cũ: `qkb backup` (từ 4.0.0: `q kb backup`). Bản sao nằm trong `.qkb/backups/`. Đề xuất và quyết định duyệt chỉ có trong chỉ mục, nên đừng xóa file `index.sqlite3`.
2. Nâng theo mục "Lên 4.0.0".
3. Trang KB viết bằng tiếng Việt mà `languages.kb_content` trong `.qkb/config.json` là `en`: đổi thành `mixed`, vì `en` tắt việc xếp hạng theo dấu.
4. Chạy `q kb update` một lần. Trước đó `q kb status` báo `STALE` kèm `text_format_old`; sau đó phải là `CURRENT`.

**Quay lại bản cũ:** trang KB và chỉ mục giữ nguyên, kể cả đề xuất có điểm tin cậy; bản cũ chỉ không hiện điểm đó. Nếu đã thêm khóa `page_frontmatter` vào `.qkb/config.json` thì xóa khóa này trước khi lùi, vì 3.0.1 không nhận khóa lạ và sẽ dừng với lỗi.

**Chỉ mục rất cũ (engine 2.0.0):** `q kb` dừng và nhắc chạy `migrate`: chạy `q kb migrate`. Lệnh này sao lưu trước, giữ đề xuất, quyết định duyệt và lịch sử, rồi dựng lại phần còn lại. Nếu hỏng giữa chừng, chỉ mục cũ được trả lại.

**Gỡ bản cài thư mục:** `q setup plugin kb --target <dự án> --uninstall` (chạy thử; thêm `--apply`) chỉ gỡ file của gói. Trang KB, hai file cấu hình, chỉ mục và bản sao lưu ở lại.

### Thay đổi phá vỡ

- `[BREAKING]` **Bỏ tên 2.x.** Marketplace bí danh `ai-skills`, các skill bí danh dưới tên 2.x và khóa `<gói>@ai-skills` không còn. Tên mới: mục "Tên cũ và tên mới". Cài kiểu thư mục giữ tên thư mục (`kb-search`, `flow-card` …).
- `[BREAKING]` **Tên zip mới.** `qkit-v3.1.0.zip`, `qkit-v3.1.0-portable.zip`; gói con `q-<gói>-v3.1.0.zip`. Script hay tài liệu riêng dùng tên `ai-skills-v….zip` phải đổi.
- `[BREAKING]` **Tên trạng thái mới.** Bảng ngay dưới danh sách này. Script cài đổi tên file trong dự án và rollback đổi lại. File trong thư mục người dùng không bị đổi tên: 3.1.0 đọc tên cũ khi chưa có file mới. Công cụ riêng đọc các tên cũ phải đổi.
- `[BREAKING]` **Mã thoát mới của `q-kb`** cho `related`, `path`, `impact`, `read`, `export --node`: 3 = tên trùng nhiều mục (kèm tối đa 10 ứng viên), 4 = không thấy; trước đây cả hai là 2. Script nào so đúng số 2 ở các trường hợp này thì nhận thêm 3 và 4; script chỉ kiểm "khác 0" không phải đổi.

| Tên cũ | Tên mới |
|---|---|
| `.claude/ai-skills.auto.json` (dự án và thư mục người dùng) | `.claude/qkit.auto.json` |
| `.ai-skills.json` (dự án) | `.qkit.json` |
| `~/.claude/ai-skills/state/` | `~/.claude/qkit/state/` |
| Dấu khối `<!-- BEGIN ai-skills:<gói> -->` trong `CLAUDE.md` | `<!-- BEGIN qkit:<gói> -->` |
| Tiền tố dòng nhắc `[ai-skills]` | `[qkit]` |

Router Go `q.exe` được build lại để đọc tên trạng thái mới; SHA-256 ghi trong `SHA256SUMS.txt`.

## Lên 3.0.1

3.0.1 là bản đầu tiên mang tên Q Kit; 3.0.0 không phát hành, và 3.0.1 không có trên trang Releases của GitHub (ở đó dùng 2.3.1 hoặc 3.1.0). Mục này dành cho người có sẵn zip của bản đó. Các mục "Từ 2.3.1 hoặc 2.4.0 lên 3.0.0" bên dưới dùng cho 3.0.1 (tên mới giống hệt). Ba cách lên bằng script, chạy thử trước rồi mới `-Apply`, có rollback trả đúng byte: `tools/install/install-i3.ps1` trong zip `ai-skills-v3.0.1.zip`, hướng dẫn `tools/install/README.md`.

| Máy đang có | Lệnh (chạy thử; thêm `-Apply` để cài) |
|---|---|
| Chưa có ai-skills | `pwsh -NoProfile -File tools\install\install-i3.ps1 -Target <dự án> -From fresh` |
| ai-skills 2.4.0 giải nén từ zip, khai trong `.claude/settings.json` của dự án | `... -From 2.4.0` |
| ai-skills 2.3.1 trong `.claude/ai-skills/v2.3.1` | `... -From 2.3.1` |

2.4.0 cài bằng `claude plugin marketplace add` (không có trong `settings.json`): script dừng ở exit 1, làm tay theo mục "Các bước" bên dưới.

**Router Go chạy trước (thử nghiệm; red proof 24/24), Python dự phòng.** Zip `q-core` kèm `go/bin/q.exe` (Go 1.27.5; SHA-256 `642f40b649e144996be157204ca658294c76791c7bbdae2002b656e9c44cc957` trong `SHA256SUMS.txt`). Trên Windows, hook đầu tiên kiểm SHA-256 và `q.exe --selftest`, đạt thì `q.exe` trả lời các hook sau; thiếu `q.exe`, SHA-256 lạ, selftest hỏng hay `q.exe` lỗi khi chạy thì Python trả lời, không chặn gì. Tắt Go: `QKIT_ROUTER=python` hoặc file `go/bin/q.exe.off`. `hooks/hooks.json` không cần sửa tay.

## Từ 2.3.1 hoặc 2.4.0 lên 3.0.0

Bản 3.0.0 đổi tên cả bộ thành **Q Kit** (trước là ai-skills). Nội dung 18 skill cũ giữ nguyên; việc nâng cấp chủ yếu là đổi tên và cài thêm gói `q-core`. Cách làm giống nhau cho 2.3.1 và 2.4.0. Các mục "Đường lên 2.3" trở xuống giữ tên của thời đó.

### Tên cũ và tên mới

Marketplace đổi từ `ai-skills` sang `qkit`. Mỗi gói thêm tiền tố `q-`; lệnh gọi skill đổi theo tên gói. Bảng lấy từ các dòng `"since": "3.0.0"` của `shared/rename-map.json`.

| Gói cũ | Gói mới | Lệnh mới | Ghi chú |
|---|---|---|---|
| `kb` | `q-kb` | `/q-kb:search`, `:update`, `:index`, `:request` | Tên skill giữ nguyên |
| `flow` | `q-flow` | `/q-flow:card`, `:lead`, `:team` | Tên skill giữ nguyên |
| `writing-style` | `q-write` | `/q-write:edit`, `:digest` | `check` đổi thành **`edit`** |
| `design` | `q-design` | `/q-design:web`, `:chart`, `:diagram`, `:print` | `report` đổi thành **`print`** |
| `review` | `q-review` | `/q-review:design`, `:code` | Tên skill giữ nguyên |
| `code` | `q-code` | `/q-code:change`, `:debug`, `:script` | Tên skill giữ nguyên |

Ba điểm dễ nhầm:

1. `/q-write:report` là skill **mới** (viết lời và khung báo cáo). Skill in báo cáo ra PDF trước đây tên `design:report`, nay là `/q-design:print`.
2. Lệnh `/writing-style:check translate` không còn. Việc dịch dùng skill riêng `/q-write:translate`.
3. Khóa bật gói trong file settings đổi từ `<gói>@ai-skills` sang `q-<gói>@qkit` (ví dụ `kb@ai-skills` → `q-kb@qkit`).

Tên cũ được ghi trong `rename-map.json` đến 3.1.0. Cài bằng plugin: chỉ còn tên mới ngay sau khi nâng, vì tên cũ thuộc gói đã gỡ; hãy chuyển sang tên mới ngay. Cài bằng chép thư mục: thư mục giữ tên 2.x (`kb-search`, `flow-card`, `design-web`, `writing-style-check`), chỉ `design-report` thành `design-print`; bảng tên ghi thư mục thật ở khóa `folder`, không có skill chuyển hướng.

### Các bước

1. Đóng các phiên Claude Code đang mở trong dự án.
2. Giải nén zip 3.0.0 vào một thư mục **mới**. Không giải nén đè lên thư mục của bản cũ: thư mục đó còn cần nếu phải quay lại.
3. Gỡ các gói cũ, rồi gỡ marketplace cũ: `claude plugin uninstall <gói>@ai-skills` cho từng gói đang dùng, sau đó `claude plugin marketplace remove ai-skills`. Chỉ chạy lệnh thứ hai khi đã gỡ hết gói `@ai-skills`: lệnh đó xóa cả tùy chọn và dữ liệu của gói còn lại. Không để `ai-skills` và `qkit` cùng bật: mỗi lệnh sẽ có hai bản (ví dụ `/kb:search` và `/q-kb:search`), và các dòng nhắc in hai lần.
4. Thêm marketplace mới và cài gói: `claude plugin marketplace add <thư mục 3.0.0>`, rồi `claude plugin install q-core@qkit` và `claude plugin install q-<gói>@qkit` cho từng gói cần dùng.
5. Dự án bật gói trong `.claude/settings.json` dùng chung: đổi mỗi khóa `<gói>@ai-skills` thành `q-<gói>@qkit` (ví dụ `kb@ai-skills` → `q-kb@qkit`).
6. Mở phiên mới, gõ `/q-core:doctor` (chỉ đọc). Kết quả không có dòng `FAIL` là xong.
7. Giữ thư mục của bản cũ đến khi đã dùng 3.0.0 vài ngày mà không cần quay lại, sau đó mới xóa.

Từ 3.0.1, cài mới và nâng từ 2.4.0 cũng làm được bằng script (mục "Lên 3.0.1"); cả ba đường và rollback đã kiểm trên thư mục thử.

### Skill và gói mới

| Nhóm | Có gì | Mặc định |
|---|---|---|
| Tài liệu, slide | `/q-design:deck` (slide 16:9 HTML → PDF), `/q-write:present`, `/q-write:report`, `/q-review:doc` | Bật |
| Viết | `/q-write:translate`, `/q-write:mail`, `/q-write:glossary` | Bật |
| Lõi | `q-core`: `help`, `setup`, `doctor`, `status` | Bật, chỉ gõ tay |
| Skill cần công cụ ngoài | `/q-code:perf`, `:rust`, `:go`, `:port`; `/q-design:extract` | Có trong gói đang bật, chỉ gõ tay |
| Gói tùy chọn | `q-lab` (`new`, `lint`, `eval`, `import`, `pack`), `q-motion` (`gsap`), `q-video` (`script`, `cut`, `subtitle`, `render`), `q-research` (`docs`, `web`, `compare`, `brief`) | **Tắt**, chỉ gõ tay |

Skill chỉ gõ tay không tự chạy và không tốn phần mô tả luôn nạp. Ở 3.0 bộ có 11 gói, giới hạn 12 gói và 50 skill; từ 4.0.0 là 13 gói, giới hạn 14 gói và 70 skill; 4.1.0 nâng giới hạn lên 72 skill.

### Bật gói tùy chọn

Bốn gói `q-lab`, `q-motion`, `q-video`, `q-research` mang thẻ `optional` trong `marketplace.json`: chỉ chạy khi bạn tự cài.

1. Cài công cụ mà gói hoặc skill cần:

   | Gói / skill | Công cụ |
   |---|---|
   | `q-video` | ffmpeg; Edge hoặc Chrome |
   | `q-motion` | Node.js |
   | `/q-design:extract` | Node.js và playwright-cli |
   | `/q-code:rust`, `/q-code:go`, `/q-code:port` | Rust hoặc Go |

2. Bật gói: `claude plugin install q-video@qkit` (tương tự cho ba gói còn lại), rồi mở phiên mới.
3. PATH không bị sửa. Skill hỏi đường dẫn công cụ khi không tìm thấy.

### Router Go và model e5 (tùy chọn)

- **Router Go.** Từ 3.0.1 router Go chạy trước, Python dự phòng (mục "Lên 3.0.1"); không đổi `hooks/hooks.json` sang lệnh `q.exe` trực tiếp, vì lệnh đó bỏ mất đường dự phòng. Máy có Go dựng lại `q.exe` bằng `go/build.ps1 -Go <go.exe>`; bản dựng có SHA-256 khác bản phát hành thì Python trả lời. Số đo trên một máy đang quá tải (20 lần, trung vị): bản Go trả lời sớm hơn Python gọi thẳng 1,3–2,1 giây mỗi sự kiện; số này chỉ để so tương đối. Bước `router` của doctor có thêm một dòng cho biết router nào đang trả lời.
- **Model e5.** Gói `q-kb` tìm theo từ khóa như cũ. Model multilingual-e5-small (268 MB) không đi kèm và tắt mặc định; cách đặt model, bật, tắt nằm ở `docs/semantic-model.md` của gói. `python setup/model_check.py --root <dự án>` in một dòng trạng thái `OFF`, `ABSENT`, `READY` hoặc `BROKEN` (chỉ `BROKEN` thoát 1). Model thiếu hoặc không chạy được thì kết quả vẫn là tìm theo từ khóa.

### Xuất PDF và ảnh: dùng Edge / Chrome cài sẵn

- `deck`, `print` và `q-video` dùng trình duyệt Edge hoặc Chrome đã cài trên máy, tìm theo đường dẫn chuẩn. Bản 3.0.0 không kèm trình duyệt riêng.
- Máy không có trình duyệt, hoặc trình duyệt không in được ở chế độ không cửa sổ: lệnh dừng với mã thoát 3 và một dòng hướng dẫn. Đây không phải lỗi của tài liệu.
- Trường hợp đó: mở file HTML bằng trình duyệt và in ra PDF bằng tay.

### Quay lại bản cũ

1. Gỡ các gói mới: `claude plugin uninstall q-<gói>@qkit` cho từng gói (cả `q-core`). Marketplace `qkit` không còn gói thì để lại cũng không ảnh hưởng.
2. Thêm lại thư mục đã giải nén của bản cũ (2.3.1 hoặc 2.4.0): `claude plugin marketplace add <thư mục cũ>`, rồi `claude plugin install <gói>@ai-skills` cho từng gói. Thư mục cũ đã bị xóa thì giải nén lại zip của bản cũ.
3. Đã đổi khóa trong `.claude/settings.json` ở bước 5: đổi ngược lại thành `<gói>@ai-skills`.
4. Mở phiên mới. File do skill tạo ra (báo cáo, slide, glossary) không bị đụng tới.

## Từ 2.3.x lên 2.4.0

Không đổi tên skill nào. Cài bằng plugin: `claude plugin marketplace add <thư mục đã giải nén ai-skills-v2.4.0.zip>` (lệnh này đổi đường dẫn của tên `ai-skills`), rồi `claude plugin update <gói>@ai-skills` cho từng gói đang dùng, và mở phiên mới. Phải chạy `marketplace add` trước: nếu không, CLI còn nhớ đường dẫn cũ và gói vẫn ở bản cũ. Cài bằng chép thư mục (`kb`, `flow`, `design`): chạy lại `python setup/install.py --target <thư mục dự án>` (chạy thử), thêm `--apply` để ghi. Sau đó làm mục 6. Quay lại: cài lại zip 2.3.1 theo cùng cách.

Kết quả kiểm có thể khác bản cũ:

| Chỗ | Thay đổi | Cách xử lý |
|---|---|---|
| `design:report`, `report_check.py` | Luật mới H13–H17: phần bắt buộc theo loại báo cáo, ký hiệu không kèm chữ, class ngoài bộ class, `style` viết tay, lý do miễn trừ quá ngắn. Báo cáo HTML làm bằng 2.3.1 có thể ra `FAIL` | Sửa theo bảng của `quality-gates.md`; luật tầng 2 được miễn trừ có lý do (ít nhất 10 ký tự) trong `<meta name="report-check-waive">`; tầng 1 không miễn trừ được. Thiếu khối meta chỉ là `CHECK` |
| `design:web` | Cổng kiểm có mã và tầng: W1–W8, E1–E6, L1–L6; tên cũ "Effects gate n" / "Landing gate n" vẫn dùng được đến 2.5.0 | Báo cáo bàn giao ghi mã cổng và dòng `Waived: <mã>: <lý do>` |
| `review:design`, `review:code`, `code:debug` | Mục "Not reviewed, with reason"; phát hiện không trích nguồn bị bỏ | Tiêu đề cũ "NOT CHECKED" vẫn nhận, kèm `CHECK`, đến bản sau |
| `writing-style`, `fact_check.py --mode summary` | Kiểm thêm tên file và trích dẫn | Dòng `ADDED` mới: sửa hoặc ghi vào phần cần xác nhận |

## Đường lên 2.3

Mỗi bản cũ có một đường riêng; mọi đường đều kết thúc bằng doctor. Từng bước, cách quay lại và ý nghĩa các dòng doctor nằm ở các mục dưới.

<!-- diagram made by diagram.py from h3-upgrade.vi.json: change the spec and build again, not this block -->
```mermaid
---
title: "Từ bản đang dùng lên 2.3"
---
flowchart TD
    q{"Đang dùng bản nào?"}
    v1["Bản 1 (tên q-…)<br/>• migrate.py, chạy thử<br/>• --apply, --drop-redirects"]
    vdir["2.0 / 2.1 / 2.2.0 chép thư mục<br/>• install.py --apply"]
    vplug["Cài bằng plugin<br/>• /plugin marketplace update<br/>• /plugin update"]
    doc["doctor.py --root ."]
    ok{"doctor: OK?"}
    done(["Xong"])
    warn["Đọc dòng WARN, xem mục 6"]
    q --> v1
    q --> vdir
    q --> vplug
    v1 --> doc
    vdir --> doc
    vplug --> doc
    doc --> ok
    ok -->|"có"| done
    ok -->|"không"| warn
```

Bảng tên cũ → mới của bản 1 nằm ở `shared/rename-map.json`.

**Tên skill đổi ở 2.3.** Từ 2.3, tên skill ngắn hơn và đồng dạng `<gói>:<skill>`. Tên cũ không còn gọi được và không có skill chuyển hướng; doctor (dòng `rename`) liệt kê tên cũ còn dùng trong dự án. Bảng tên cũ → mới ở mục "Luật tương thích" (cuối trang) lấy từ các dòng `"since": "2.3.0"` của `shared/rename-map.json`; thư mục là tên khi cài kiểu chép thư mục.

## 1. Bạn đang dùng bản nào

Cách nhanh nhất là chạy doctor của bản mới (mục 6): các dòng `dup` và `install` nói dự án đang có gì. Hoặc xem bảng sau.

| Dấu hiệu trong dự án | Bản đang dùng | Làm theo |
|---|---|---|
| `.claude/skills/` có thư mục tên `q-…` (ví dụ `q-wf-card`, `q-kb-search`); `.claude/hooks/` có `stylewatch.py`, `turnlog.py` hoặc `kbwatch.py` | Bản 1 (các bundle `…-skill-bundle`) | Mục 2 |
| `<thư mục trạng thái>/install-record.json` ghi `"version": "2.0.…"`, `"2.1.…"` hoặc `"2.2.0"` | 2.0, 2.1, 2.2.0 cài bằng chép thư mục | Mục 3 |
| `/plugin` liệt kê `kb@ai-skills`, `flow@ai-skills`… | 2.0, 2.1, 2.2.0 cài bằng plugin | Mục 4 |
| Cùng một gói vừa có thư mục skill trong `.claude/skills/` vừa được bật dạng plugin | Lẫn hai đường | Mục 5 |

| Gói | Thư mục trạng thái |
|---|---|
| `kb` | `.qkb/` |
| `flow` | `.workflow/` |
| `design` | `.design/` (bản 1: `.webdesign/`, `migrate.py` chuyển giúp) |
| `writing-style`, `review`, `code` | không có (không cài bằng bộ cài thư mục) |

## 2. Từ bản 1

1. Giải nén zip bản mới.
2. Với từng gói `kb`, `flow`, `writing-style`, `design`, trong thư mục gói đó chạy `python setup/migrate.py --target <thư mục dự án>`. Lệnh này chỉ in kế hoạch. Đọc kế hoạch, rồi chạy lại với `--apply`.
   - `migrate.py` gỡ thư mục skill cũ, file hook cũ trong `.claude/hooks/`, dòng hook và quyền cũ trong `.claude/settings.json`, đổi dấu khối trong `CLAUDE.md` và chuyển `.webdesign/` sang `.design/`. File bạn đã sửa được giữ nguyên và ghi vào mục "For you to do" của `<thư mục trạng thái>/MIGRATE-REPORT.md`.
   - `kb`, `flow`, `design`: `migrate.py` tự cài bản mới bằng `setup/install.py`.
   - `writing-style`: gói chưa có bộ cài thư mục, nên sau bước này dự án chưa có skill `writing-style`. Cài plugin `/plugin install writing-style@ai-skills` (báo cáo migrate nhắc bước này), hoặc chép hai thư mục `skills/check/` và `skills/digest/` của gói vào `.claude/skills/`.
3. Bỏ skill chuyển hướng. Bước 2 để lại một skill chuyển hướng dưới mỗi tên cũ (ví dụ `/q-wf-card` chỉ sang `/flow-card`), giữ đến bản 3.0.0. Muốn dự án chỉ còn tên mới, chạy cho từng gói `python setup/migrate.py --target <thư mục dự án> --drop-redirects`, rồi thêm `--apply`.
4. Cài `review` và `code`: hai gói này chỉ có dạng plugin, `/plugin install review@ai-skills` và `/plugin install code@ai-skills`.

Hoàn tác: `python setup/migrate.py --target <thư mục dự án> --rollback <mốc>`. Mốc được in ở cuối mỗi lần chạy `--apply` và ghi trong `MIGRATE-REPORT.md`.

## 3. Từ 2.0, 2.1, 2.2.0 cài bằng chép thư mục

1. Giải nén zip bản mới. Không cần gỡ bản cũ trước.
2. Với `kb`, `flow`, `design`, trong thư mục gói chạy `python setup/install.py --target <thư mục dự án>` (chạy thử), rồi thêm `--apply`. Bộ cài so từng file với bản ghi cài `<thư mục trạng thái>/install-record.json`:
   - file chưa sửa được thay bằng bản mới;
   - file mà bản mới không còn dùng, nếu bạn chưa sửa, thì bị gỡ (ví dụ các script `.ps1` của `flow` 2.0);
   - file bạn đã sửa được giữ nguyên, bản mới của nó nằm ở `<thư mục trạng thái>/pending/` để bạn tự gộp.
3. `writing-style`: xóa hai thư mục cũ `.claude/skills/writing-style/` và `.claude/skills/digest/`, rồi chép `skills/check/` của gói mới thành `.claude/skills/writing-style-check/` (sửa dòng `name:` trong `SKILL.md` thành `writing-style-check`) và `skills/digest/` thành `.claude/skills/digest/`; `install-all.cmd` của gói portable làm đúng việc này. Chép đè mà không xóa trước thì file bản cũ có thể còn sót.
4. `review`, `code`: cài bằng plugin như bước 4 của mục 2.

Trước khi ghi, bộ cài sao lưu vào `<thư mục trạng thái>/backup/<mốc>/`. Hoàn tác bằng `--rollback <mốc>`; `--list-backups` liệt kê các mốc. Máy Windows không có Python: dùng `install-all.cmd --target <thư mục dự án>` của gói portable, chạy thử trước, thêm `--apply` để ghi. Với bản cài kiểu chép thư mục: file bạn đã sửa sau khi nâng cũng được trả về bản cũ, nhưng bản đã sửa được giữ trong `<thư mục trạng thái>/backup/<mốc>/changed-after/` và script in ra từng đường dẫn. Cần lại phần đã sửa thì tự chép từ đó.

## 4. Từ 2.0, 2.1, 2.2.0 cài bằng plugin

1. Lấy bản mới cho marketplace. Marketplace từ GitHub: `claude plugin marketplace update ai-skills`. Marketplace là thư mục trên máy: giải nén zip mới đè lên thư mục đó, rồi chạy cùng lệnh.
2. Cập nhật từng gói: `claude plugin update <gói>@ai-skills` (ví dụ `claude plugin update kb@ai-skills`), rồi mở phiên mới. Lệnh in "restart required": gói mới chỉ có hiệu lực ở phiên mở sau đó.
3. Thiếu `review` hoặc `code` thì cài thêm: `/plugin install review@ai-skills`, `/plugin install code@ai-skills`.

Hai lệnh ở bước 1 và 2 lấy từ `claude plugin --help` của Claude Code; chưa thử trên bản Claude Code của nhóm, nhất là trường hợp marketplace là thư mục trên máy bị chép đè. Nếu gói không lên bản mới, gỡ rồi cài lại gói: `claude plugin uninstall <gói>@ai-skills`, rồi `claude plugin install <gói>@ai-skills`.

Từ 2.2.1, plugin `writing-style` tự đăng ký hook nhắc sau khi ghi file (README của gói, mục Hook). Nếu `.claude/settings.json` của dự án vẫn còn dòng chạy `stylewatch.py` (bản 1) hoặc `style_remind.py` thì lời nhắc hiện hai lần; doctor báo trường hợp này ở dòng `dup` D3 hoặc D4.

## 5. Lẫn hai đường

Một gói vừa cài bằng chép thư mục vừa bật dạng plugin thì mỗi skill của gói được nạp hai lần. Giữ một đường:

- Giữ plugin: trong thư mục gói chạy `python setup/install.py --target <thư mục dự án> --uninstall` (chạy thử), rồi thêm `--apply`. Với `writing-style`: xóa `.claude/skills/writing-style-check/` (trước 2.3: `.claude/skills/writing-style/`) và `.claude/skills/digest/`.
- Giữ thư mục: `/plugin uninstall <gói>@ai-skills`.

## 6. Sau khi nâng

1. Chạy doctor ở gốc dự án: `python -I -B <thư mục gói>/lib/aiskills/doctor.py --root .`. Doctor có trong 4 gói có thư mục `lib/` (`kb`, `flow`, `writing-style`, `design`); `review` và `code` không có, nên chạy doctor từ một trong 4 gói này. Doctor chỉ đọc, không sửa gì. Dòng cuối là `doctor: OK`, `doctor: WARN (n)` hoặc `doctor: FAIL (n)`.
2. Đọc các dòng `WARN` và `FAIL`:
   - `install … is older than the plugin`: bản cài trong dự án cũ hơn gói; chạy lại `setup/install.py` (chạy thử rồi `--apply`).
   - `copies … copied from an older plugin version`: script đã chép vào dự án là bản cũ; chạy lại bộ cài như trên.
   - `install … file(s) missing`: file đã cài bị xóa; chạy lại bộ cài.
   - `no-python`: hook không tìm thấy Python 3.8 trở lên; cài Python hoặc đặt `AI_SKILLS_PYTHON`, rồi xóa file đánh dấu mà dòng đó nêu.
3. Đọc các dòng `dup`. Dự án đã nâng đúng thì chỉ có một dòng `OK dup no skill or hook installed twice`.

   | Dòng | Nghĩa | Cách sửa (dòng `dup` có in lệnh) |
   |---|---|---|
   | D1 | Còn skill bản 1 dưới tên cũ, không phải skill chuyển hướng | Mục 2, bước 2 |
   | D2 | Một gói vừa cài thư mục vừa bật plugin | Mục 5 |
   | D3 | Còn file hook bản 1 trong `.claude/hooks/`, hoặc dòng trong file settings còn chạy hook đó | Mục 2, bước 2; hoặc xóa dòng đó trong file settings |
   | D4 | Hook của một gói đang bật dạng plugin còn được đăng ký thêm trong file settings, nên chạy hai lần | Xóa dòng đó trong file settings |
   | `INFO` … redirect skill(s) | Còn skill chuyển hướng dưới tên cũ; cố ý, giữ đến 3.0.0 | Mục 2, bước 3, nếu muốn bỏ |

4. Dòng `INFO couple` cho biết gói nào đang dùng được gói nào trong dự án này (ví dụ `flow:card -> writing-style: in effect`), và khi thiếu gói kia thì skill tự làm phần tối thiểu ra sao. Đây chỉ là thông tin; mỗi gói vẫn chạy một mình.
5. Mở phiên mới, gõ `/` và kiểm đủ skill của 6 gói, rồi làm mục "Kiểm đã chạy" trong README của từng gói.

Các đường ở mục 2 và 3 có test tự động `tools/tests/test_upgrade_paths.py` (U1–U5) và đã chạy thử một lần trên bản sao từ các bản phát hành 1, 2.0.0, 2.1.0, 2.2.0: sau khi nâng, doctor in `doctor: OK` và không có dòng `dup` nào khác dòng OK.

## Luật tương thích

- Bản MINOR không đổi tên gói, không bỏ khóa cấu hình. Khóa mới luôn có giá trị mặc định.
- Ngoại lệ có chủ ý ở 2.3: đổi tên 9 skill, không giữ skill chuyển hướng ở tên cũ; tên cũ hết gọi được ngay sau khi nâng. Mỗi tên đổi có một dòng trong `shared/rename-map.json` (`"since": "2.3.0"`), và doctor in bảng tên cũ → mới khi dự án còn dùng tên cũ (dòng `rename`).

  | Tên cũ (2.0–2.2) | Tên 2.3 | Thư mục khi cài bằng chép thư mục |
  |---|---|---|
  | `kb:kb-search`, `kb:kb-update`, `kb:kb-request` | `kb:search`, `kb:update`, `kb:request` | không đổi (`kb-search`, `kb-update`, `kb-request`) |
  | `kb:kb-engine` | `kb:index` | `kb-engine` → `kb-index` |
  | `flow:flow-card`, `flow:flow-lead`, `flow:flow-team` | `flow:card`, `flow:lead`, `flow:team` | không đổi |
  | `writing-style:writing-style` (chế độ Check) | `writing-style:check` (chế độ `audit`) | `writing-style` → `writing-style-check` |
  | `code:tool` | `code:script` | (chỉ cài bằng plugin) |

- Ngoài ngoại lệ trên, bỏ hoặc đổi tên một thứ đi qua hai bước: báo trước ở một bản MINOR (CHANGELOG của gói và bảng tên `shared/rename-map.json`, cột `remove_in`), rồi mới gỡ ở bản MAJOR. Bản MAJOR có mục Migration trong CHANGELOG.
- 4.0.0 là bản MAJOR: bỏ skill `q-flow:team`, `q-flow:lead` (thay bằng `q-flow:tasks`, không có skill chuyển hướng), giá trị `mode: team` (thay bằng `multi`) và các khóa `team.*` (bảng ở mục "Lên 4.0.0"). Bộ cài chuyển cấu hình; doctor báo nhóm `team-old` khi còn sót.
- `rename-map.json` chỉ thêm dòng, không sửa hay xóa dòng cũ. Một tên đi qua nhiều lần đổi thì nối thành chuỗi: skill chuyển hướng `q-…` của bản 1 do `migrate.py` tạo trỏ thẳng tới tên cuối (từ 3.0.1: `q-kb-search` → `/q-kb:search`, cài bằng chép thư mục `/kb-search`), còn đến bản ghi ở `remove_in`.
- File cấu hình cũ đọc được như cũ, không cần sửa.
