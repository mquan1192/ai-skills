# Hướng dẫn văn phong — ngôn ngữ, số liệu và lỗi hay gặp (tiếng Nhật, tiếng Anh)

Phần của style-guide.md (tách thành 4 file: style-guide-principles.md, style-guide-vi.md, style-guide-ja-en.md, style-guide-general.md).

Chi tiết cho các nguyên tắc chính của `SKILL.md`. Glossary và quy tắc riêng của dự án (khóa `project_rules`, `glossary` trong `.writing-style/style.config.json`) được ưu tiên hơn file này.

## 2. Tiếng Nhật

- Tiếng Nhật công việc tự nhiên: です・ます và 敬語 phù hợp; lịch sự nhưng không khiêm quá mức; câu ngắn, dễ đọc.
- Không dịch từng chữ từ tiếng Việt; giữ đúng chủ ngữ và thứ bậc; không nâng mức cam kết.
- Khi rút gọn tin gửi cấp trên hay đối tác, giữ dạng khiêm nhường của động từ (ご報告します, 対応いたします), không đổi sang dạng thường.
- Không lặp ご確認 / ご対応 / いただけますでしょうか khi không cần.
- Các từ trạng thái không thay cho nhau được — giữ đúng từ nguồn muốn nói:

| Từ | Nghĩa |
|---|---|
| 予定 | dự kiến / theo kế hoạch |
| 検討中 | đang cân nhắc |
| 確認中 | đang xác nhận |
| 可能性があります | có thể, chưa xác nhận |
| 対応済み | đã xử lý xong |
| 対応中 | đang xử lý |

**Văn thể theo loại tài liệu** (`style-guide-principles.md` § 0 mục 7): thiết kế, đặc tả, slide → である調, dòng liệt kê có thể kết thúc bằng 体言止め; báo cáo, mail, chat gửi người → です・ます và các quy tắc ở trên. Sửa file tiếng Nhật có sẵn: giữ văn thể của file đó (`style-guide-principles.md` § 0 mục 8).

**Viết kỹ thuật tiếng Nhật** (phỏng theo skill `japanese-tech-writing`, giấy phép MIT; thông báo bản quyền ở `THIRD-PARTY-NOTICES.md` của gói và cuối `ng-vocab-ja.md`). Các mục 1–6 của `style-guide-principles.md` § 0 áp dụng nguyên; phần riêng cho tiếng Nhật:

- Lập luận: không 断定 khi chưa có căn cứ; điều chưa chắc thì ghi rõ chưa chắc ở chỗ nào và vì sao.
- Chủ thể: thay động từ kiểu dịch che chủ thể bằng câu nêu ai / cái gì làm gì (「この結果は X を示唆している」→「測定値が X であることから、Y と判断できる」). Không あなた — dùng 利用者, 担当者, 開発者. Không 「AI」「ツール」「システム」 mơ hồ khi đã có tên sản phẩm, mô-đun hay lớp.
- Thuật ngữ: glossary dự án (khóa `glossary`) trước, sau đó là từ dịch quen dùng trong ngành; katakana đã cố định trong glossary giữ nguyên.
- Không câu chỉ để nối như 「以上をまとめると」「ここまで見てきたように」 khi sau đó không có gì mới.
- **Mạch văn tiếng Nhật** (cách áp các file `flow-*.md` cho tiếng Nhật, kể cả bản dịch sang tiếng Nhật):
  - Câu chủ đề đứng đầu đoạn (木下是雄『理科系の作文技術』 4.3 トピック・センテンス).
  - Tránh 逆茂木型 ở hai cấp. Cấp câu (木下 5.2 文の構造－逆茂木型の文): không chồng nhiều mệnh đề bổ nghĩa dài trước một danh từ. Cấp bài văn (木下 5.3 文章の流れ－逆茂木型の文章): không đi từ các chuyện cành lá rồi mới tới thân; kết luận trước, rồi lý do và ví dụ.
  - Nói ý chính trước, chi tiết ở các câu sau; không gắn mệnh đề bổ nghĩa vào một từ đang nằm trong mệnh đề bổ nghĩa khác; mở câu sau bằng phần đã biết.
  - Thứ tự bổ ngữ và テン theo 本多勝一『日本語の作文技術』, chương 修飾の順序 và 句読点のうちかた (tiết 「テンの二大原則」を検証する): 「法則１ 節を先にし、句をあとにする」「法則２ 長い修飾語は前に、短い修飾語は後に。」「法則３ 大状況から小状況に、重大なものから重大でないものに」「法則４ 親和度（なじみ）の強弱による配置転換」; 「原則１ 長い修飾語が２つ以上あるとき、その境界にテンを打つ」「原則２ 語順が逆順の場合にテンを打つ」. Ở 原則２, テン đặt sau bổ ngữ ngắn được đưa lên.
  - Cách skill áp 法則４: khi hai từ dễ dính nghĩa với nhau mà không bổ nghĩa cho nhau, đổi chỗ để chúng không đứng cạnh nhau.
  - は cho phần đã biết; が hoặc vị trí ngay trước vị ngữ cho phần mới.
  - 接続詞 chọn theo quan hệ (bảng ở `flow-connectives.md` § 3); không xâu câu bằng 「そして」「また」 khi quan hệ thật là nhân quả hay tương phản. Cảnh giác với trợ từ nối 「が」: khi quan hệ không phải tương phản thì tách câu hoặc dùng từ đúng nghĩa. Lời đệm lịch sự trong mail (「恐れ入りますが」) giữ nguyên.
- **Khoảng trắng giữa chữ Nhật và chữ / số La-tinh** là lựa chọn của từng nơi, và hai cẩm nang hay dùng nói ngược nhau: JTF 4.0 (ngành dịch) không đặt (「Pythonで書く」), Microsoft đặt một khoảng trắng nửa khổ (「Python で書く」). Chọn theo thứ tự:
  1. Quy tắc hoặc glossary của khách, của dự án. Chat, mail, ticket theo ví dụ giao tiếp của dự án.
  2. File đang dịch hoặc sửa: giữ cách file đó viết (`style-guide-principles.md` § 0 mục 8).
  3. Bản dịch giao cho khách Nhật mà không có quy tắc: hỏi, hoặc không đặt và nói rõ điều đó.
  4. Tài liệu mới của nhóm (thiết kế, đặc tả, slide, báo cáo): đặt khoảng trắng nửa khổ.

  Kiểu nào cũng không đặt khoảng trắng cạnh 約物 (「（API）」「API、」).
- **Khổ chữ và 長音.** Chữ số, chữ La-tinh nửa khổ; kana, chữ Hán và ký hiệu Nhật (！ ？ ： （ ）) toàn khổ; không dùng katakana nửa khổ. 長音 cuối từ: theo dự án, không có quy tắc thì giữ (サーバー, ユーザー, コンピューター). Công văn Nhật cho phép dùng 「，」 thay 「、」 trong văn bản ngang; một văn bản chỉ dùng một kiểu.
- Từ và cụm cần bỏ hoặc thay, bảng tự soát tiếng Nhật: `ng-vocab-ja.md`.

## 3. English (EN)

- Văn bản EN dùng ngôn ngữ công việc đơn giản: ngắn, rõ, chủ động; từ thông dụng; chỉ thuật ngữ ngành cần thiết; không biệt ngữ kinh doanh hay giọng quảng cáo. Hướng dẫn, runbook, thông báo lỗi, prompt cho AI và văn bản cho người đọc không phải bản ngữ: thêm `plain-language-general.md`, `plain-language-languages.md` (câu ngắn, can / will / must, điều kiện trước lệnh).
- Văn thể theo loại tài liệu (`style-guide-principles.md` § 0 mục 7): thiết kế, đặc tả, slide → câu ngắn, dòng liệt kê dạng cụm danh từ hoặc câu mệnh lệnh; yêu cầu bắt buộc viết "must" / "shall" theo quy ước sẵn có của tài liệu; báo cáo, mail → câu đầy đủ, chủ động, có chủ ngữ; hướng dẫn thao tác dùng câu mệnh lệnh thay cho "you". Từ và cụm rỗng EN: `ng-vocab-en.md`.
