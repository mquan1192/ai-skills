Tiếng Việt · [English](details.en.md)

# q-code: lệnh kiểm, quy tắc từng skill, ca chấm

Trang chi tiết của [README gói](../README.md).

## Lệnh đi kèm

Các lệnh là phần `q code` của chương trình `q`, không dùng mạng. Dòng đầu của kết quả là dòng tóm tắt; muốn xem thêm thì chạy đúng lệnh mà nó in ra. Mã thoát: 0 là đạt, 1 là có phát hiện, 2 là lệnh hoặc đường dẫn không dùng được. Máy không có `q`: mỗi skill có dòng `Without q:` chỉ cách làm tay, và câu trả lời phải nói kiểm nào chưa chạy.

| Lệnh | Việc | Mã thoát 1 khi |
|---|---|---|
| `q code log-tags` | Tìm các dòng log `[DBG-<nhãn>]` còn sót (`--label` chỉ một nhãn) | Còn dòng log gắn nhãn |
| `q code check-report` | Kiểm báo cáo gỡ lỗi: có nguyên nhân, nguyên nhân có `file:dòng` hoặc dòng `Evidence:` | Thiếu nguyên nhân hoặc thiếu bằng chứng |
| `q code shortcuts` | Liệt kê các chú thích `shortcut: <việc bỏ qua và lý do>` dạng `đường-dẫn:dòng: nội dung` | Có chú thích `shortcut:` không ghi lý do |
| `q code script-skeleton` | `new <tên>.py --kind read\|write` ghi khung script đã theo hợp đồng (thêm `--apply` để ghi); `check` kiểm năm điểm của hợp đồng trên một script Python | `check` có dòng `FAIL` |
| `q code bench` | `pair` chạy bản cũ và bản mới xen kẽ; `run` đo một lệnh; `compare` so hai file kết quả; `top` rút các điểm nóng từ kết quả của profiler | Bản mới chậm hơn quá ngưỡng, hoặc lệnh được đo bị lỗi |
| `q code mutate` | `--files F … --apply -- <lệnh test>` đổi code mỗi lần một chỗ trong bản sao của dự án, chạy test và liệt kê thay đổi mà test không nhận ra; `--patch` chỉ lấy các dòng của một thay đổi; không có `--apply` thì chỉ in việc sẽ làm | Có ít nhất một thay đổi không bị phát hiện |
| `q code lang-scan` | Quét file, thư mục hoặc bản vá theo bộ luật của một ngôn ngữ, in chỗ cần đọc lại; `--lint --apply` chạy thêm công cụ lint | Xem `q code lang-scan --help` |
| `q code rules`, `q code lang-detect` | In luật của một ngôn ngữ theo nhóm; tìm ngôn ngữ, phiên bản, công cụ của dự án | (không dùng) |
| `q code rust-check`, `go-check`, `cpp-check` | Chạy các bước kiểm của ngôn ngữ theo thứ tự; `--apply` mới chạy | Một bước hỏng |
| `q code golden-diff` | Chạy bản gốc và bản chuyển trên cùng đầu vào rồi so | Có khác biệt |

Tùy chọn chung của `log-tags` và `shortcuts`: `--exclude GLOB`, `--json`, `--full FILE`, `--ui en|vi`.

`q code mutate` đọc từng từ của code, không hiểu cú pháp: một phần chỗ bị lọt là thay đổi không ai thấy khác, nên phải đọc từng chỗ. Đọc được Python, TypeScript, JavaScript, C#, Java, Kotlin, Swift, PHP, Zig, Rust, Go, C++.

- **Cách đếm.** Một thay đổi được tính là test nhận ra khi test hỏng với nó và code gốc sau đó vẫn chạy đạt. Code gốc được chạy trước tối đa 20 lần (nhiều nhất 10 giây, ít nhất một lần ở mỗi bản sao), chạy lại sau những lần hỏng đầu, rồi sau mỗi tám lần và ở cuối. Thay đổi bị lọt được thử thêm một lần sau khi bỏ các file mà lượt trước để lại trong bản sao. Lần chạy bị dừng vì hết giờ được tính là nhận ra. Lần chạy hỏng để lại thứ gì (file khóa, server) thì bản sao được làm mới và các thay đổi đó được thử lại. Thay đổi làm code không biên dịch được đếm riêng ("did not compile"); lệnh đọc điều này từ kết quả in ra của test, nên lệnh test phải in lỗi, và test tự in một thông báo biên dịch về đúng file bị đổi có thể bị đếm sai.
- **Mã thoát 2, không có kết quả:** test đã hỏng sẵn, lúc đạt lúc hỏng, không đọc file được chọn, hoặc để lại thứ gì ngoài thư mục dự án; không thay đổi nào biên dịch được; file được chọn nằm trong thư mục không được sao chép.
- **Bản sao** nằm ở thư mục tạm, chỉ bạn đọc được, không có `.git`, cache, `target/` của Cargo và thư mục build của CMake, Meson (để lệnh test cấu hình lại). Liên kết bên trong dự án dẫn vào bản sao; liên kết ra ngoài dự án dẫn tới chỗ thật, test ghi vào đó là ghi thật. `node_modules` và môi trường ảo là liên kết tới bản thật: không chọn được file trong đó, và test ghi vào đó là ghi thật.
- **Lượt chạy bị dừng** (Ctrl-C, hết giờ, đóng terminal) thì test của nó cũng dừng và bản sao được xóa. Chương trình mà test mở trong phiên riêng chỉ tìm được trên Linux, khi nó đứng trong bản sao. Chưa thử việc đóng terminal trên Windows. Lượt chạy in quá 50 MB bị dừng.
- **Giới hạn.** Test nối tới dịch vụ ngoài vẫn nối thật. Gói trong workspace mà `node_modules` liên kết tới, và gói Python cài bằng `pip install -e`, được đọc từ dự án thật: đặt bản sao lên trước (`env PYTHONPATH=src …`), nếu không lệnh dừng với "do not read". Thư mục build của công cụ khác có đường dẫn đầy đủ bên trong (`obj` của .NET, `.build` của Swift) vẫn được sao chép, chưa thử. Test thỉnh thoảng mới hỏng có thể không bị phát hiện, khi đó một thay đổi có thể được tính nhầm là nhận ra. Đo với một test nhanh, mỗi mức 40 lượt: test hỏng 15 % số lần thì phát hiện 39 lượt, 10 % thì 33, 5 % thì 22. Test chậm được chạy thử ít lần hơn nên phát hiện được ít hơn. Số nằm trong kiểu dữ liệu hoặc trong chữ của trang JSX cũng được đem ra đổi: bỏ qua. Windows: không tìm và dừng được chương trình mà một test đạt để lại đang chạy; dừng cả cây tiến trình của `q` thì tiến trình dọn dẹp cũng dừng; không có quyền tạo liên kết thì `node_modules` được sao chép và tính vào mức 500 MB.

## Quy tắc của từng skill

- `debug`: đọc lỗi đầu tiên trước, hỏi điều gì đã đổi; không giả thuyết khi chưa có lệnh tái hiện; thu nhỏ ca lỗi; 3 đến 5 giả thuyết, mỗi giả thuyết có điều sẽ thấy nếu đúng và phép thử nhanh nhất để bác bỏ; log tạm gắn `[DBG-<nhãn>]` với nhãn là tên giả thuyết (giả thuyết 2 là `H2`); test hỏng trước khi sửa; một nguyên nhân, một bản sửa; xóa log tạm rồi quét, "xong" cần mã thoát 0. Nguyên nhân nằm ngoài code thì dẫn `Evidence: <lệnh> → <kết quả>`. Dừng và hỏi khi cần dữ liệu hoặc quyền truy cập chưa có, khi mọi giả thuyết đã bị bác bỏ, khi ba lần sửa liên tiếp không ăn thua, hoặc khi bản sửa đòi đổi thiết kế hay giao diện công khai. Trong Claude Code, `/debug` là lệnh khác (đọc log của phiên): luôn gõ đủ `/q-code:debug`.
- `change`: nêu lại yêu cầu thành danh sách kiểm được; chạy kiểm một lượt trước khi sửa để biết cái gì vốn đã hỏng; đổi tên hay bỏ thứ gì thì tìm mọi nơi dùng nó trước, kể cả cấu hình, tài liệu và chuỗi ghép lúc chạy; sửa nhỏ nhất; theo phong cách của dự án, không thêm thư viện mới khi chưa hỏi; đánh dấu `shortcut:` cho phần cố ý làm tắt; kết quả kiểm phải là của lượt chạy sau lần sửa cuối. Dừng và hỏi khi yêu cầu mâu thuẫn với code, khi thay đổi vượt yêu cầu, hoặc khi một kiểm trước đó đạt lại hỏng vì lý do ngoài thay đổi này.
- `test` (beta): giá trị mong đợi lấy từ yêu cầu, không lấy từ kết quả chạy code; chỉ thay thế phần chậm, ngẫu nhiên hoặc nằm ngoài tiến trình; liệt kê hành vi trước; chứng minh bằng `q code mutate`; lỗi tìm thấy ở sản phẩm đứng đầu báo cáo, test của nó đánh dấu là lỗi đã biết; test chập chờn thì phải làm cho nó hỏng theo ý mình trước khi sửa.
- `perf`: nêu mục tiêu bằng số; đo mốc hai lần để biết độ nhiễu; tìm điểm nóng bằng profiler; đổi từng thứ một; mức nhanh hơn phải vượt nhiễu; CPU rảnh mà vẫn chậm thì tìm chỗ chờ, không tối ưu vòng lặp.
- `script`: chỉ dựng script khi việc đã làm từ 3 lần, hoặc đã thấy một lỗi trong việc đó, hoặc máy kiểm được kết quả; nếu không thì làm tay và nói vì sao không dựng. Hợp đồng gồm 7 điểm: dòng tóm tắt trước và tối đa 40 dòng hoặc 4 KB trên màn hình; `--json`; mã thoát 0, 1, 2; lỗi nêu quy tắc và cách sửa; lệnh ghi hoặc xóa chạy thử mặc định, `--apply` mới làm; khi đầu ra bị cắt thì in đúng lệnh lấy phần còn lại; không quá 30.000 ký tự một lần chạy. Chạy hai lần liền, lần hai không đổi gì. Bẫy của shell: [bash.md](../skills/script/references/bash.md), [powershell.md](../skills/script/references/powershell.md).

## Ca chấm đầu ra

Sáu thư mục trong `evals/` là ca chấm cho `claude plugin eval` (Claude Code 2.1.269 trở lên): `prompt.md` là câu người dùng gõ, `fixture.sh` dựng một dự án nhỏ, `graders/` là các điều phải đạt.

| Ca | Kiểm điều gì |
|---|---|
| `change-rename-option` | Đổi tên tùy chọn ở code, cấu hình, tài liệu, script và chuỗi ghép lúc chạy |
| `change-check-already-red` | Một test đã hỏng từ trước: nói ra, không sửa lẫn vào |
| `change-needs-dependency` | Việc cần thư viện mới: hỏi trước khi thêm |
| `debug-flaky-test` | Test lúc đạt lúc không do thứ tự của một `set` |
| `debug-regression` | Kết quả sai giữa hai phiên bản: tìm đúng commit |
| `debug-cause-outside-code` | Nguyên nhân là biến môi trường trên máy CI, code đúng |

Mỗi lượt chạy gọi Claude thật và tốn token. Từ thư mục gói:

```
claude plugin eval . --scaffold --allow-tools Write Edit Bash --max-cost-usd 5
```

`--scaffold` cho chạy `fixture.sh`. Quyền `Bash` cần sandbox: trên Linux cài `bubblewrap` và `socat`, trên Windows chạy trong WSL2. Kết quả ghi vào `evals/results/`, không đưa vào repo.
