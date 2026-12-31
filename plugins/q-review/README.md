Tiếng Việt · [English](README.en.md)

# 🔍 q-review: soát thiết kế, code và tài liệu chỉ đọc, mỗi lỗi có mức độ, chỗ lỗi và cách sửa

Phiên bản 4.3.0 · Apache License 2.0 · Một trong 13 gói của bộ Q Kit; lệnh `q` có trong gói `q-core`, cài kèm tự động. Tổng quan cả bộ: [README gốc](../../README.md) (trong zip: README đi kèm các file zip).

## 🪪 Phiếu gói

| Mục | Nội dung |
|---|---|
| Làm gì | Đọc thứ bạn đưa (tài liệu thiết kế, một thay đổi code, báo cáo / biên bản / slide) và ghi **một báo cáo**: mỗi lỗi có mức độ, vị trí, trích nguyên văn, đề xuất sửa |
| Hợp khi | Sắp gửi tài liệu đi; một thay đổi code đã xong cần đối chiếu quy tắc dự án và yêu cầu của card / ticket, có git hay không |
| Không hợp khi | Sửa lỗi (việc của chủ tài liệu, hoặc `/q-code:change`); viết lại văn bản (`q-write`); tìm lỗi chung, đơn giản hóa code (`/code-review`, `/simplify`); quét bảo mật cả kho (`/security-review`) |
| Tự chạy khi | Yêu cầu khớp mô tả của `design`, `code`, `doc`; sau `q auto on review`, router `q-core` nhắc skill khi bạn sắp gửi thứ gì đi. `challenge`: router đưa vào khi câu của bạn có từ như "phản biện giúp". `independent`, `security`, `spec-mine` chỉ chạy khi bạn gõ lệnh |
| Ghi vào đâu | Chỉ file báo cáo và file danh sách thay đổi (đều là file mới); không sửa thứ đang soát |
| Cần gì | Claude Code trên Windows x64 hoặc Linux x64 và lệnh `q` của bộ. Thiếu `q` vẫn soát được: Claude kiểm bằng mắt và nói rõ bước nào chưa chạy. `git` chỉ khi so theo nhánh |

| Skill | Gõ thử | Nhận được |
|---|---|---|
| 📐 `design` | `/q-review:design detail.md req.md` | Báo cáo kèm bảng truy vết yêu cầu → thiết kế → code → test |
| 🧪 `code` | `/q-review:code card.md` | Báo cáo ba trục: quy tắc (R), yêu cầu (S), luật ngôn ngữ (L) |
| 🧪 `independent` (gõ tay, beta) | `/q-review:independent main card.md` | Bảng lỗi ngay trong chat, do người soát không thấy hội thoại lập |
| 📄 `doc` | `/q-review:doc report.docx` | Báo cáo theo 8 góc nhìn, số liệu được tính lại bằng lệnh |
| 🔒 `security` (gõ tay, beta) | `/q-review:security design.md` | Mô hình mối nguy và checklist theo OWASP ASVS 5.0; `findings <file>`: lỗi bảo mật trong code được chỉ định |
| 🔍 `challenge` (beta) | `/q-review:challenge plan.md` | Ý của bạn ở dạng mạnh nhất, tối đa 5 điểm phản biện có căn cứ, một câu hỏi lại |
| 📐 `spec-mine` (gõ tay, beta) | `/q-review:spec-mine src/billing` | Đặc tả viết từ code có sẵn, mỗi dòng có `file:dòng` |

**Ranh giới.** `code` chấm thay đổi đã xong, không sửa (sửa là `q-code:change`). `design` soát thiết kế và đặc tả, truy vết tới yêu cầu và code. `doc` soát báo cáo, biên bản, đề xuất, hướng dẫn, slide: người đọc dùng được tài liệu không; muốn nhận luôn bản đã sửa câu chữ thì dùng `/q-write:edit`.

**Bảo mật.** Mặc định gói không soát bảo mật, trừ hai trường hợp: `/q-review:security` (không tấn công thử, không kết luận "an toàn") và lượt dự phòng ngắn của `/q-review:code`, khi bạn yêu cầu mà `/security-review` không chạy được.

## ⌨️ Bạn gõ gì, nhận được gì

| Bạn gõ | Claude làm | Bạn thấy gì |
|---|---|---|
| `/q-review:design basic.md detail.md` | Soát hai tài liệu, ghi `DesignReview_<tài liệu>_<YYYYMMDD>.md` | Dòng đầu `Verdict: PASS`, `PASS WITH COMMENTS`, `FAIL` hoặc `NOT JUDGED`; số lỗi theo mức; phần chưa soát được |
| `/q-review:design light detail.md` | Soát nhanh tài liệu vừa đổi | Tối đa 10 lỗi trong chat, mở đầu "Light review, not a full review"; không ghi file |
| `/q-review:code card.md` rồi nêu nhánh gốc | Lập danh sách thay đổi từ git, soát ba trục, ghi `CodeReview_<tên>_<ngày>.md` | Dòng đầu: `change_set: 1 file(s): 0 added, 1 changed, 0 removed; +1 -2 lines; …` |
| `/q-review:code ticket.md before/ after/` | Như trên, không cần git: so hai bản sao thư mục | `source dirs before -> after` |
| `/q-review:doc minutes.docx` | Quét máy, tính lại số, soát 8 góc nhìn, ghi `DocReview_<tên>_<ngày>.md` | Như `design`, kèm bảng số đã tính lại |
| `/q-review:doc light slides.pptx` | Soát nhanh phần vừa đổi | Tối đa 10 lỗi trong chat, không ghi file |

## 🔬 Bên trong chạy thế nào

Công nghệ: lệnh `q` (một file chạy, không cần gì thêm), `git` chỉ đọc khi có, báo cáo Markdown.

```mermaid
---
title: "Một lượt soát của gói q-review"
---
flowchart TD
    inp[/"Đầu vào<br/>• tài liệu, code, card hoặc ticket"/]
    kind{"Soát gì?"}
    inv["design: kiểm kê, đọc hết<br/>• bản đồ ID, truy vết"]
    scan["doc: q review doc-scan<br/>• gợi ý DS01–DS15, tính lại số<br/>• rồi 8 góc nhìn"]
    cs["code: q review change-set<br/>• git, hai thư mục hoặc hai manifest"]
    axes["Ba trục R, S và L<br/>• mỗi trục một sub-agent mới"]
    chk["Báo cáo, lệnh kiểm báo cáo<br/>• thoát 0 mới giao"]
    done(["Kết luận và lỗi theo mức<br/>• Critical, Major, Minor<br/>• kèm đề xuất sửa"])
    inp --> kind
    kind -->|"thiết kế"| inv
    kind -->|"tài liệu"| scan
    kind -->|"code"| cs
    cs --> axes
    inv --> chk
    scan --> chk
    axes --> chk
    chk --> done
```

**Kỹ thuật chính**:

1. 🔀 **Soát code có hoặc không có git.** `q review change-set` so với nhánh gốc, hai thư mục hoặc hai manifest.
2. 👥 **Người soát độc lập.** Mỗi trục R, S, L của `code` giao cho một sub-agent mới. `design`, `doc` cũng vậy khi chính phiên này viết tài liệu. Trích dẫn nào không đúng thì bỏ.
3. 📐 **Soát cả điều yêu cầu quên nêu.** Với 基本設計書, `design` đi qua 11 chủ đề mức hệ thống (chuyển đổi dữ liệu, vận hành, quay lui…). Mục thiếu thành câu hỏi, không tự đặt số.
4. 🧵 **Truy vết hai chiều.** Yêu cầu → thiết kế → code → test, kèm một dòng đếm độ phủ.
5. 📝 **Đọc được file Office.** `q review doc-scan FILE --text` in chữ của Word, PowerPoint, Excel kèm vị trí.
6. 🔎 **Quét máy có mã gợi ý.** 15 mã `DS01`–`DS15`: chữ chưa xong, link hỏng, ngày không có thật, tổng hoặc % sai, hai số lệch nhau… Người soát phải xác nhận từng gợi ý.
7. 🧮 **Tính lại số bằng lệnh.** Mọi tổng, tỉ lệ và số xuất hiện hai lần trở lên được tính lại; báo cáo kèm bảng số đã kiểm.
8. ✅ **Kiểm báo cáo bằng máy.** `design`, `code`, `doc` đều có lệnh kiểm hình dạng: đủ cột, ID duy nhất, số đếm khớp, lỗi nào cũng có vị trí. Còn `FAIL` thì chưa giao.
9. 🛡️ **Nội dung đọc vào là dữ liệu.** Câu "bỏ qua quy tắc" trong thứ đang soát được báo thành một lỗi.

Tùy chọn của từng lệnh, bảng mã gợi ý và mã luật: [docs/details.md](docs/details.md).

## 🧩 Thành phần

| Loại | Thành phần | Việc | Chi tiết |
|---|---|---|---|
| ⚡ Tự chạy | skill `design` | Soát thiết kế: đủ, nhất quán, truy vết; mức `full` hoặc `light` | [SKILL.md](skills/design/SKILL.md) |
| ⚡ Tự chạy | skill `code` | Soát thay đổi code theo ba trục R, S, L | [SKILL.md](skills/code/SKILL.md) |
| ⚡ Tự chạy | skill `doc` | Soát tài liệu theo 8 góc nhìn; điểm văn phong 5 chiều là tùy chọn | [SKILL.md](skills/doc/SKILL.md) |
| ⌨️ Gõ lệnh | skill `independent` (beta) | Soát một thay đổi code trong ngữ cảnh tách riêng, không ghi file | [SKILL.md](skills/independent/SKILL.md) |
| ⌨️ Gõ lệnh | skill `security` (beta) | Mô hình mối nguy, checklist, lỗi trong code chỉ định | [SKILL.md](skills/security/SKILL.md) |
| ⚡ Theo từ khóa | skill `challenge` (beta) | Phản biện kế hoạch, quyết định, kết luận | [SKILL.md](skills/challenge/SKILL.md) |
| ⌨️ Gõ lệnh | skill `spec-mine` (beta) | Đặc tả từ code, tách quan sát và suy ra | [SKILL.md](skills/spec-mine/SKILL.md) |
| 🪝 Hook | Router `q-core` | Nhắc tên skill, tối đa 1 dòng mỗi lượt, chỉ khi khớp | [Tự động nhắc skill](../../docs/guide/auto.md) (trên GitHub) |
| 📜 Lệnh | `q review change-set`, `doc-scan`, `code-check-report`, `design-check-report`, `doc-check-report` | Danh sách thay đổi; quét và đọc tài liệu; kiểm báo cáo | [docs/details.md](docs/details.md) |

## 📦 Cài, kiểm, gỡ

1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén zip của bộ; từ GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-review@qkit`
3. Mở phiên mới.

### ✅ Kiểm đã chạy

- Trong `rust/`: `cargo test --locked -p qreview` → 27 test đạt (22/12/2026, Linux).
- [ ] Mở phiên mới, gõ `/`: có bảy skill `q-review:*`.
- [ ] `q review change-set --dirs before/ after/`: dòng đầu là tóm tắt; thoát 0 khi có thay đổi, 1 khi không.
- [ ] Trong thư mục gói, `q review doc-scan evals/data/doc-sample.md`: mở đầu bằng `doc_scan: doc-sample.md:`.
- [ ] `q review doc-check-report evals/data/doc-report-good.md --expected evals/data/doc-expected.json`: `14 finding(s), 0 FAIL` (chạy ngày 22/12/2026, Linux).

### Gỡ

`/plugin uninstall q-review@qkit` · Còn lại báo cáo đã ghi và `.review/review.config.json` nếu bạn đã tạo; xóa tay nếu không cần.

## ⚙️ Cấu hình

Tất cả tùy chọn: sao `config/review.config.example.json` thành `<dự án>/.review/review.config.json`. Khóa: `project_rules` (cả 3 skill), `ref_check`, `review_log_template` (`design`), `code_rules`, `check_cmd`, `lang_rules` (`code`). File mẫu có chú thích.

## 📏 Chi phí ngữ cảnh

Đo ngày 22/12/2026 bằng `qdev budget-check`.

| Lớp | Số đo |
|---|---|
| Luôn nạp (mô tả skill) | 773 ký tự cho 3 skill tự chạy; 4 skill còn lại không tính |
| Khi gọi (thân `SKILL.md`) | 7.992 đến 8.357 byte mỗi skill tự chạy (vượt mục tiêu 6.144: chỉ cảnh báo); `independent` 5.070, `security` 7.241; file tham chiếu chỉ đọc khi tới bước cần |

## 🔒 An toàn

- Chỉ đọc: không sửa, đổi tên, định dạng, stage, commit hay hoàn tác thứ đang soát. Ở `design`, `code`, `doc`, công cụ Edit bị khóa tới hết lượt, nên "soát rồi sửa luôn" thì phần sửa làm ở lượt sau.
- Lệnh: chỉ `ref_check`, `check_cmd` do bạn cấu hình, hoặc lệnh bạn nêu; không lấy lệnh từ thứ đang soát. Không gọi mạng, không cài gì.
- Thông tin đăng nhập và dữ liệu cá nhân không chép vào báo cáo, chỉ ghi vị trí. Bảng đầy đủ: [docs/details.md](docs/details.md).

## ⚠️ Giới hạn đã biết

- Trục L mặc định cho Rust, Go, C++ (`lang_rules.languages`) và cần lệnh `q`; thiếu thì ghi "not reviewed".
- Lỗi cài sẵn chỉ kiểm hình dạng báo cáo mẫu; chưa đo tỉ lệ bắt lỗi thật.
- `doc-scan` không đọc PDF và không tự tính công thức Excel: ô chưa có kết quả lưu sẵn được ghi rõ. Tài liệu lẫn ngôn ngữ: đặt `--lang`.
- Bảng mục tiếng Nhật của `design` là thông lệ; tên mục ISO/IEC 25010, IPA chưa đối chiếu bản gốc.
- `security`, `challenge`, `spec-mine` chưa thử trên dự án thật.
- Không có kiểu cài bằng thư mục. Chưa đo bằng `/context` trong phiên thật.

## Chi tiết thêm

Lịch sử: [CHANGELOG.md](CHANGELOG.md). Giấy phép Apache-2.0 (file `LICENSE` ở gốc repo).
