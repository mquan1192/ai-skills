//! The hints DS13 (one label, two numbers), DS14 (a percentage or a product that does not follow from the numbers beside
//! it) and DS15 (the same digits with another unit). New, no Python source.
//!
//! A report repeats its main numbers: summary, table, text, conclusion. Only numbers that are said to be the same thing
//! are compared: the same label, the same unit, the same qualifiers (year, option, plan or actual, per month, …), and one
//! of the two in a summary, a conclusion or beside its table. Everything else is left alone: a missed fault costs less
//! than a list of false ones.

use super::{Grid, Hints, Item, clip};
use crate::design_report::re;
use qlib::err::QErr;
use qlib::re::{Match, StaticRe, flags};
use qlib::{re_static, text};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};

/// Pairs of numbers that one document may cost. The indexes below keep an ordinary report of 1 MB far under it; a
/// paragraph or a table made to be slow ends here, and the reader is told what was not compared. The tests run a slow
/// build and reach the limit earlier.
const WORK: usize = if cfg!(test) { 300_000 } else { 3_000_000 };

macro_rules! num {
    () => {
        r"(\d+(?:[.,]\d+)*)"
    };
}
macro_rules! scale {
    () => {
        r"(nghìn|ngàn|triệu|tỷ|tỉ|千万|百万|万|億|千|thousand|million|billion)"
    };
}
macro_rules! currency {
    () => {
        r"(đồng|vnđ|vnd|đ|₫|usd|đô la|dollars?|\$|円|¥|jpy|yen|euros?|eur|€)"
    };
}

re_static!(QUANTITY, concat!(r"(?<![A-Za-z0-9_.,/:#〜~–-])(?:(usd|vnd|jpy|eur|[$¥€₫])\s?)?", num!(), r"(?![\d])(?:\s?", scale!(), r"(?![A-Za-zÀ-ỹ]))?(?:\s?(?:", currency!(), r"|(%|phần trăm|percent)|(giờ|phút|giây|ngày|tuần|tháng|năm|người|nhân viên|đơn hàng|đơn|ca|trang|điểm|kg|tấn|km|hours?|minutes?|seconds?|days?|weeks?|months?|years?|people|persons?|orders?|desks?|cases?|items?|pages?|points?|staff|時間|分|秒|日間|日|か月|ヶ月|年|名|人|件|台|個|回|枚|GB|MB|KB|ms))(?![A-Za-zÀ-ỹ]))?(?!\s?[–〜~/-]\s?\d|[A-Za-z_]|[.,]\d)"), flags::I);
re_static!(UNIT, concat!(scale!(), r"(?![A-Za-zÀ-ỹ])\s?", currency!(), "?|", currency!(), r"(?![A-Za-zÀ-ỹ])(?:\s", scale!(), ")?|(%)"), flags::I);
re_static!(CAPTION_UNIT, r"(?:đơn vị(?: tính)?|đvt|units?|単位)\s*[::]\s*(.{1,30})", flags::I);
re_static!(NOISE, r"`[^`]*`|\*+|!?\[([^\]]*)\]\([^)]*\)|https?://\S+", 0);
re_static!(NOISE_NO_LINK, r"`[^`]*`|\*+|https?://\S+", 0);
re_static!(BREAK, r"(?<=[。！？!?])|(?<=\.)\s+|;", 0);
// What makes two numbers with one label different things; also hides years, dates and ordinals from `QUANTITY`.
// Two patterns, read together by `qualifiers`: only the first needs the slow engine, and it needs a digit.
re_static!(QUALIFIER_NO, concat!(
    r"\d{1,4}[/-]\d{1,2}(?:[/-]\d{1,4})?(?!\d)|\d{4}年(?:\d{1,2}月)?(?:\d{1,2}日)?|\d{1,2}月(?:\d{1,2}日)?|(?<![\d.,])(?:19|20)\d\d(?![\d.,]*\d|\s?(?:%|",
    r"triệu|nghìn|tỷ|đồng|円|千円|万円|usd|件|人|名))|\bv\d+(?:\.\d+)*|(?<![\d.])(?!\d{1,3}(?:\.\d{3})+(?!\d))\d+\.\d+\.\d+(?![\d,])",
), flags::I);
re_static!(QUALIFIER, concat!(
    r"\b(?:q[1-4]|quý|tháng|tuần|giai đoạn|đợt|bước|phase|sprint|week|month|quarter|step|năm thứ|phương án|option|plan|gói|kịch bản|scenario|vòng|round|nhóm|group|team|phòng|chi nhánh|kỳ)(?:\s?\d+|\s[ivx]+\b|\s[a-z]\b)",
    r"|第\d+[^\s、。,]?|案\s?[a-z0-9]|[a-z]案|[a-z]社",
    r"|\b(?:sau|trong|within|after|in|over|next)\s+\d+\s+(?:năm|tháng|tuần|ngày|years?|months?|weeks?|days?)\b|\d{1,4}\s?(?:年|か月|ヶ月)(?:間|後)",
    r"|(?:mỗi|hằng|hàng|một|/|per|a|each|every)\s?(?:năm|tháng|tuần|ngày|người|đơn|giờ|year|month|week|day|person|order|hour|user)\b|\b(?:monthly|annual(?:ly)?|yearly|weekly|daily)\b|月額|年額|年間|月間|毎月|毎年|日次|月次|あたり|当たり",
), flags::I);
re_static!(CONTRAST, r"\b(?:trước|cũ|mới|hiện tại|hiện nay|ban đầu|còn lại|thực tế|mục tiêu|kỳ trước|trung bình|bình quân|cao nhất|thấp nhất|chưa (?:gồm|bao gồm|có)|đã gồm|bao gồm|trước thuế|sau thuế|before|previous|old|new|current|initial|remaining|actual|target|average|mean|median|highest|lowest|excluding|including|excl|incl|net|gross|p\d\d)\b|以前|従来|現在|現行|旧|新|前回|今回|前年|前期|今期|当期|前月|残り|実績|目標|平均|税抜|税込|税別|最高|最低|除く|含む", flags::I);
re_static!(DELTA, r"\b(?:tăng|giảm|thêm|bớt|vượt|chênh|lệch|từ|xuống|lên|đến|tới|còn|tối đa|tối thiểu|ít nhất|nhiều nhất|không quá|dưới|trên|hạn mức|giới hạn|increase[ds]?|decrease[ds]?|by|up|down|from|to|rose|fell|more|less|fewer|than|most|least|max|min|maximum|minimum|under|over|below|above|limit|cap|between)\b|増|減|から|まで|差|最大|最小|上限|下限|[<>≤≥±+]", flags::I);
re_static!(LIMIT_AFTER, r"^\s?(?:trở lên|trở xuống|or (?:more|less|fewer)|以上|以下|以内|未満|超|増|減|の差)", flags::I);
re_static!(APPROX, r"(?:\b(?:khoảng|chừng|gần|hơn|xấp xỉ|ước chừng|about|around|approximately|roughly|nearly|almost|some)\b|約|およそ|ほぼ|[~≈])\s*$", flags::I);
re_static!(SUMMARY, r"tóm tắt|tóm lược|kết luận|đề nghị|kiến nghị|tổng quan|điểm chính|summary|conclusion|overview|abstract|at a glance|key (?:figures|findings|numbers|points)|recommendation|要旨|要約|概要|結論|まとめ|総括|サマリ|結び", flags::I);
re_static!(CONNECTOR, r"(?:[:=]|(?<![^\W\d_])(?:là|bằng|đạt|ở mức|được|hết|ước tính|dự kiến|vào|is|are|was|were|will be|of|at|equals?|totals?|reach(?:es|ed)?|comes? to|came to|amounts? to|stands? at|(?:stays?|stayed|remains?|remained)(?: at)?|takes?|took|estimated|expected|usd|vnd|jpy)|として|にて|見込みは|は|が|を|も|で|に)\s*$", flags::I);
re_static!(LEAD, r"^(?:(?:đề nghị|kính trình|kính đề nghị|xin|cần|duyệt|phê duyệt|trình|với|dự án|hệ thống|có|dùng|theo đó|như vậy|do đó|vậy|và|nhưng|ước tính|dự kiến|mức|at|the|an?|our|we|this|that|request|ask|approve|approval|for|with|and|but|project|system|has|have|needs?|estimated|expected|is|it|its|there|are)\s+|(?:本件|本プロジェクト|本システム|今回|全体|想定)の)+", flags::I);
re_static!(TAIL, r"(?:\s+(?:của|cho|of|for)\s+(?:cả\s+|toàn\s+|the\s+|this\s+|whole\s+)*(?:dự án|hệ thống|project|system|work)|\s+(?:in|on|for|năm|của|cho|trong))$", flags::I);
re_static!(TOTAL_WORD, r"^(?:tổng(?:\s+(?:cộng|số))?|cộng|(?:in|grand|sub)?\s?total|sum|総|合計|総計|計)\s*|(?:合計|総額|の合計)$", flags::I);
re_static!(TOTAL_LABEL, r"^(?:(?:grand\s+)?total|sum|tổng(?:\s+(?:cộng|số))?|cộng|合計|総計|総合計|計)$", flags::I);
re_static!(IN_TOTAL, r"^\s*(?:[^\W\d_]+\s+)?(?:in total|tất cả|altogether)\b", flags::I);
re_static!(ONE_WORD, r"^(?:vốn|giá|npv|irr|roi|budget|costs?|revenue|sales|profit|price|investment|headcount|capital|savings)$", flags::I);
re_static!(MONEY_WORD, r"^(?:vốn|chi phí|kinh phí|giá trị|tiền|số tiền|costs?|expenses?|price|費用?|代金?|金額)(?!\w)", flags::I);
re_static!(HEAD_NO, r"^[\d.\s]+|第?\d+章?", 0);
re_static!(PUNCT, r"[,;:()\[\]{}“”|、。・→➞=≈]|\s[-–—]\s|(?<![^\W\d_])(?:và|and|nhưng|but|while|trong đó|thì)(?![^\W\d_])", flags::I);

// What a heading says without naming one of several things: "Chi phí", "Results", "費用の内訳". What is left over ("Hà Nội",
// "Express orders", "大阪工場") names a subject.
re_static!(TOPIC, concat!(
    r"(?<!\w)(?:chi tiết|chi phí|kinh phí|ngân sách|vốn|đầu tư|giá trị|giá|tiền|kết quả|phân tích|hiện trạng|thực trạng|tình hình|giải pháp|tài chính|kế hoạch|triển khai|thực hiện|phương án|nội dung|bảng|số liệu|dữ liệu|tiến độ|phụ lục|bối cảnh|mục tiêu|phạm vi|yêu cầu|hiệu quả|hiệu suất|lợi ích|lợi nhuận|doanh thu|doanh số|thiệt hại|tổn thất|rủi ro|nguyên nhân|diễn biến|đánh giá|so sánh|đo lường|đo|kiểm tra|thử nghiệm|chạy thử|thời gian|lịch trình|lịch|lộ trình|vận hành|bảo trì|nhân sự|nhân lực|tổng hợp|tổng thể|tổng|chung|giới thiệu|vấn đề|khắc phục|phòng ngừa|đề xuất|khoản mục|khoản|mục|hạng mục|cơ cấu|nguồn|dự toán|quyết toán|thanh toán|hoàn vốn|dòng tiền|chỉ số|chỉ tiêu|hoạt động|kinh doanh|chất lượng|hệ thống|dự án|công việc|số lượng|quy mô|tiết kiệm|tác động|ảnh hưởng|báo cáo|thông tin|tham dự|đào tạo|mua sắm|thiết bị|phần mềm|theo|các|những|và|của|cho|về|trong|sau|trước|với|đã|được|dự kiến|thực tế|chính|cần|xử lý|tiếp theo|thử|hiện tại|hiện nay|ban đầu|kỳ|tháng|năm|quý|tuần|ngày|toàn bộ|toàn|cả|từng|đơn giá|giá bán|phần|ý nghĩa|đơn vị|kinh tế|kỹ thuật|an toàn|giờ|nhận xét|lý do|vì sao|cách làm|cách|lắp đặt|xây dựng|hợp đồng|biện pháp|hành động|giả định|căn cứ|cơ sở|số|điều hành|quản lý|nhanh|ngắn gọn|sự cố|ước tính|chuẩn bị|phát hiện|bài học|là|gì|khi|để|từ|đến",
    r"|an?|the|of|for|and|or|in|on|to|by|with|per|our|we|what|how|why|is|was|it|much|did|details?|detailed|breakdown|costs?|budgets?|expenses?|spending|pric(?:e|es|ing)|financ(?:e|es|ial|ials)|results?|analysis|background|context|current|state|status|situation|problems?|issues?|solutions?|proposals?|proposed|plans?|planning|schedule|timeline|scope|goals?|objectives?|approach|methods?|methodology|data|figures|numbers|tables?|appendix|benefits?|savings?|returns?|revenue|sales|profits?|loss(?:es)?|damage|impact|effects?|risks?|performance|metrics?|measurements?|kpis?|operati(?:on|ons|ng|onal)|investments?|project|system|total|overall|all|main|key|introduction|discussion|evaluation|comparison|reviews?|report|progress|delivery|quality|time|times|response|testing|tests?|staffing|resources|implementation|rollout|execution|causes?|prevention|follow-up|next|steps?|actions?|attendance|training|equipment|software|purchases?|maintenance|service|items?|amounts?|executive|management|brief|short|pilot|trial|estimat(?:e|es|ed|ion)|expected|economics?|technical|business|case|value|payback|roi|npv|period|months?|years?|quarters?|weeks?|monthly|yearly|annual|weekly|daily|future|now|changes?|assumptions?|basis|notes?|observations?|findings|lessons|learned|facts?|incident|outage|downtime|events?|description|section|part|contract|installation|setup|migration|deployment|usage|traffic|workload|capacity|procurement|hiring|headcount|safety|security|compliance|questions?|answers?|this|that|from|at|as|vs|versus|do|does|will|you|be|are|has|have|before|after|happened|decision|request|recommendations?|improvements?)(?!\w)",
    r"|費用|経費|コスト|予算|金額|価格|見積|内訳|詳細|明細|結果|成果|実績|実施|分析|背景|経緯|現状|現況|状況|課題|問題|対策|解決|提案|計画|日程|スケジュール|工程|体制|範囲|目的|目標|方法|手順|内容|評価|比較|効果|効率|投資|回収|収支|売上高?|利益|損益|損失|損害|影響|リスク|原因|再発|防止|運用|運営|保守|稼働|品質|納期|期間|時間|人員|要員|参加|受講|研修|教育|導入|開発|設計|設備|試験|検証|検査|測定|データ|数値|指標|付録|参考|資料|全体|総額|総|合計|主要|主な|プロジェクト|システム|案件|事業|業務|作業|対応|進捗|報告|検討|考察|今後|予定|方針|について|における|および|及び|による|試行|テスト|見込み|想定|前提|条件|根拠|理由|概算|試算|算出|費目|項目|用途|支出|収入|人件費|障害|停止|事象|発生|改善|施策|取り?組み?|実験|調査|年度|[年月日第用後前中上化性的表図とのにをはがでや等別額率数量案]",
), flags::I);

// Percentages: groups `a`, the sign or word between, `b`, the words after it, the words before the percentage, "about",
// the percentage. The words in between hold no other number. A word without a space before it comes first and only once,
// or a long text without spaces could be cut in many ways.
re_static!(RATIO, concat!(r"(?<![\d.,/-])", num!(), r"(\s?/\s?|\s(?:[^\W\d_]+\s)?(?:trên(?: tổng số)?|trong(?: tổng)?(?: số)?|out of|of(?: the)?)\s)", num!(), r"(?![/-]?\d)((?:\s?[^\W\d_]{1,20})?(?:\s[^\W\d_]{1,20}){0,3})\s?(?:[(=]|,?\s(?:tương đương|tức(?: là)?|hay|or|i\.e\.|that is)\s)\s*((?:(?!khoảng|gần|hơn|about|around|nearly)[^\W\d_]+\s){0,3})(khoảng|gần|hơn|about|around|nearly|約|~|≈)?\s*", num!(), r"\s?%"), flags::I);
re_static!(RATIO_JA, concat!(num!(), r"\s?(?:件|人|名|台|個|回|項目|社|画面|本)の?(うち|中)[、,]?\s?", num!(), r"\s?(?:件|人|名|台|個|回|項目|社|画面|本)([^\d。、%(]{0,10})[(、]([^\d。、%()約]{0,8})(約)?", num!(), r"\s?%"), 0);
// The percentage is the ratio when the words before it say nothing else, and nothing else follows.
re_static!(RATIO_NAME, r"^(?:(?:(?:tỷ|tỉ) lệ|đạt|chiếm|tương đương|tức|là|hay|bằng|chỉ|mới|hoàn thành|or|only|just|equals?|an?|the|pass|success|completion|rate|share|ratio)\s*)*$|^(?:(?:合格|達成|完了|回収|参加|出席|修了|回答|不良|成功|正答|正解|応答|処理|実施|対応|進捗|解決|稼働|発生|該当|適合|受講|利用|使用|採用|納品|出荷)?率[はが]?|全体の|割合は?|つまり|すなわち|[:=])$", flags::I);
re_static!(RATIO_END, r"^\s?(?:(?:(?:của )?tổng số|of (?:the )?total|of all|done|completed?|passed|hoàn thành)(?!\w)\s?)?(?:$|[)\]、。,;:!?]|\.(?!\d)|です|でした|に(?:当|相当|あた))", flags::I);
re_static!(OTHER, r"\b(?:tăng|giảm|so với|mục tiêu|kế hoạch|chỉ tiêu|còn|còn lại|chưa|kỳ trước|tháng trước|năm trước|sai số|trọng số|trung bình|bình quân|biên|lãi|lợi nhuận|chiết khấu|thuế|up|down|vs|versus|compared|than|target|goal|plan|quota|remaining|left|rest|previous|last|errors?|margin|weight(?:ed|ing)?|average|discount|profit|tax|vat)\b|±|増|減|比|目標|計画|残|誤差|前[年月期回週]|平均|重み|配点|利益|粗利|税", flags::I);
re_static!(SCORE, r"\b(?:trọng số|điểm|xếp hạng|weight(?:ed|ing)?|scored?|scores|rating|rated|grade)\b|配点|重み|評価|点数", flags::I);
re_static!(REST, r"\b(?:còn|chưa|thiếu|remaining|remains?|left|open|missing|pending)\b|残|未", flags::I);
re_static!(DAY_WORD, r"(?:\b(?:ngày|hạn|từ|đến|tới|trước|sau|hôm|sáng|chiều|tối|họp|lúc|đợt|on|by|until|till|from|since|due|date|before|after)|[(:日])\s*$", flags::I);
re_static!(NTH_OF, r"\b(?:bước|giai đoạn|chương|phần|trang|tập|vòng|lần|đợt|mục|kỳ|quý|bản|phiên bản|phase|stage|step|chapter|part|page|round|volume|section|version|day|week|attempt|quarter|python|tls)\s*$", flags::I);
re_static!(SPAN, r"^\s?(?:ngày|tuần|tháng|năm|quý|giờ|phút|giây|days?|weeks?|months?|years?|quarters?|hours?|minutes?|seconds?)\b", flags::I);

// A change: `a`, its unit, "to", `b`, its unit, the words before the percentage, "about", the percentage.
re_static!(CHANGE, concat!(r"\b(?:từ|from)\s+[$¥€]?", num!(), r"([^\d,;.()]{0,16}?)\s(lên|xuống|còn|đến|tới|sang|to)(?:\s(?:lên|xuống|còn|đến|tới|mức))*\s+[$¥€]?", num!(), r"(?![.,]?\d)([^\d,;.()%]{0,24})([,(]?\s?(?:tức |hay |or |a |an )?(?:giảm|tăng|down|up|drop of|rise of|[+−-])?\s?)(khoảng|gần|hơn|about|around|nearly|~|≈)?\s?", num!(), r"\s?%(?!\s?(?:điểm|points?|pt))"), flags::I);
re_static!(CHANGE_JA, concat!(num!(), r"([^\d、。()%]{0,6}?)(から)", num!(), r"(?![.,]?\d)([^\d、。()%]{0,6}?)(?:へ|に)([^\d。%]{0,8}?)(約)?", num!(), r"\s?%(?!\s?ポイント)"), 0);
re_static!(CHANGE_BACK, concat!(num!(), r"\s?%\s?[(,]?\s?(?:từ|from)\s+[$¥€]?", num!(), r"([^\d,;.()%]{0,16}?)\s(lên|xuống|còn|đến|tới|to)(?:\s(?:lên|xuống|còn|mức))*\s+[$¥€]?", num!(), r"(?![.,]?\d)([^\d,;.()%]{0,16})"), flags::I);
re_static!(MOVE, r"\b(?:giảm|tăng|down|up|drop\w*|rise|rose|fall\w*|fell|cut|less|more|decreas\w*|increas\w*|grew|growth|sav\w+|faster|slower)\b|減|増|短縮|改善|向上|低下|上昇", flags::I);
re_static!(FEWER, r"\b(?:giảm|bớt|down|drop\w*|fall\w*|fell|cut|less|decreas\w*|reduc\w*|shorter|fewer)\b|減|短縮|低下|下が", flags::I);
re_static!(GREATER, r"\b(?:tăng|thêm|up|rise|rose|increas\w*|grew|growth|more|higher)\b|増|上昇|向上|上が|伸", flags::I);
// "from 18 to 25" is a range of ages, prices or dates unless a verb of change stands before it.
re_static!(MOVED_VI, r"\b(?:giảm|tăng|thay đổi|chuyển|rút|nâng|hạ|cắt)(?:\s(?:mạnh|nhẹ|dần|đều|nhanh))?\s*$", flags::I);
re_static!(MOVED_EN, r"\b(?:drop\w*|rises?|rising|rose|risen|falls?|falling|fell|fallen|cuts?|cutting|decreas\w*|increas\w*|gr[eo]w\w*|reduc\w*|went|goes|gone|moved|changed|shr[aiu]nk\w*|improv\w*|shorten\w*|rais\w*|lower\w*|climb\w*|declin\w*|slipped|jumped|doubled|down|up)(?:\s(?!(?:for|in|at|on|with|among|aged?|between|and|but)\s)[^\W\d_]+){0,6}\s*$", flags::I);
re_static!(CHANGE_WORD, r"(?:^|\s)(?:tức|hay|or|an?|by|is|are|that is|nghĩa là|giảm|tăng|down|up|less|more|drop of|rise of|[+−-])\s?$", flags::I);
re_static!(CHANGE_END, r"^\s?(?:(?:less|more|lower|higher|faster|slower|shorter|fewer|drop|rise|increase|decrease|reduction|improvement|growth|cut)(?!\w)\s?)?(?:$|[)\]、。,;:!?]|\.(?!\d)|(?:và|nhờ|sau|do|nên|khi|trong|nhưng|and|thanks|because|due|after|when|while|but|which)(?!\w))", flags::I);
re_static!(CHANGE_END_JA, r"^\s?の?(?:増|減|短縮|削減|圧縮|低下|上昇|向上|改善|アップ|ダウン|伸|下が|上が|\))", 0);
re_static!(CHANGE_GAP_JA, r"^(?:増加|減少|増え|増や|減り|減ら|短縮|削減|改善|低下|上昇|向上|なり|なって|下が|上が|伸び|伸|さらに|[りてしではがと、,(\s])*$", 0);
re_static!(OTHER_UNIT, r"\b(?:với|đạt|chiếm|tỷ lệ|tỉ lệ|tỷ trọng|và|nhưng|chi phí|doanh thu|tuổi|with|at|and|but|share|rate|old|years old|costs?|revenue|am|pm|jan\w*|feb\w*|mar(?:ch)?|apr\w*|may|june?|july?|aug\w*|sep\w*|oct\w*|nov\w*|dec\w*)\b|^\s?[/-]", flags::I);
re_static!(DATE_JA, r"^\s?(?:時(?!間)|日(?!間)|月|歳|代|年|階|号|位|番)", 0);
re_static!(MOVED_BACK, r"(?:\b(?:tăng|giảm|up|down|cut|fell|falls?|rose|rises?|grew|grown|dropped|drops?|increased?|decreased?|reduced?|improved?|risen|fallen)(?:\s(?:thêm|bớt|được|by|khoảng|gần|hơn|about|around|nearly))*|[+−-])\s*$", flags::I);
re_static!(QTY, r"^(?:số lượng|sl|quantity|qty|数量|個数)\b", flags::I);
re_static!(PRICE, r"^(?:đơn giá|unit price|price per unit|単価)", flags::I);
re_static!(AMOUNT, r"^(?:thành tiền|amount|line total|金額|小計)", flags::I);

#[cfg(test)]
pub(super) const ALL: [&StaticRe; 56] = [
    &QUANTITY, &UNIT, &CAPTION_UNIT, &NOISE, &NOISE_NO_LINK, &BREAK, &QUALIFIER_NO, &QUALIFIER, &CONTRAST, &DELTA, &LIMIT_AFTER,
    &APPROX, &SUMMARY, &CONNECTOR, &LEAD, &TAIL, &TOTAL_WORD, &TOTAL_LABEL, &IN_TOTAL, &ONE_WORD, &MONEY_WORD, &HEAD_NO,
    &PUNCT, &TOPIC, &RATIO, &RATIO_JA, &RATIO_NAME, &RATIO_END, &OTHER, &SCORE, &REST, &DAY_WORD, &NTH_OF, &SPAN, &CHANGE,
    &CHANGE_JA, &CHANGE_BACK, &MOVE, &FEWER, &GREATER, &MOVED_VI, &MOVED_EN, &CHANGE_WORD, &CHANGE_END, &CHANGE_END_JA,
    &CHANGE_GAP_JA, &OTHER_UNIT, &DATE_JA, &MOVED_BACK, &QTY, &PRICE, &AMOUNT, &super::VI_MARKS, &super::JA_CHARS,
    &super::SPACES, &super::HEADING,
];

/// The ways to read a written number, as value and decimals: `1.200` is 1200 in Vietnamese and 1.2 in English.
fn readings(s: &str) -> Vec<(f64, i32)> {
    let mut out = Vec::new();
    for (group, point) in [(',', '.'), ('.', ',')] {
        let (whole, part) = s.split_once(point).unwrap_or((s, ""));
        let mut groups = whole.split(group);
        let first = groups.next().unwrap_or_default();
        let grouped = whole.contains(group);
        if part.contains([',', '.']) || (grouped && (first.len() > 3 || first == "0" || groups.any(|g| g.len() != 3))) {
            continue;
        }
        if let Ok(v) = format!("{}.{part}0", whole.replace(group, "")).parse::<f64>() {
            let found = (v, i32::try_from(part.len()).unwrap_or(0));
            if !out.contains(&found) {
                out.push(found);
            }
        }
    }
    out
}

fn factor(word: &str) -> f64 {
    match word.to_lowercase().as_str() {
        "nghìn" | "ngàn" | "千" | "thousand" => 1e3,
        "万" => 1e4,
        "triệu" | "百万" | "million" => 1e6,
        "千万" => 1e7,
        "億" => 1e8,
        "tỷ" | "tỉ" | "billion" => 1e9,
        _ => 1.0,
    }
}

fn money(word: &str) -> &'static str {
    match word.to_lowercase().as_str() {
        "đồng" | "vnđ" | "vnd" | "đ" | "₫" => "VND",
        "円" | "¥" | "jpy" | "yen" => "JPY",
        "euro" | "euros" | "eur" | "€" => "EUR",
        _ => "USD",
    }
}

#[derive(Clone)]
struct Quantity {
    readings: Vec<(f64, i32)>,
    scale: f64,
    /// `VND`, `%`, `giờ`, …; empty = not written.
    unit: String,
    /// Neither a scale nor a unit is known: a cell under a head without a unit.
    open: bool,
    approx: bool,
    /// The digits with their separators, and the whole as it is written.
    digits: String,
    shown: String,
}

impl Quantity {
    fn is_money(&self) -> bool {
        matches!(self.unit.as_str(), "VND" | "USD" | "JPY" | "EUR") || (self.unit.is_empty() && self.scale > 1.0)
    }

    fn comparable(&self, o: &Quantity) -> bool {
        self.unit == o.unit || self.unit.is_empty() || o.unit.is_empty()
    }

    /// No amount has that many digits: a long row of digits is an id.
    fn is_id(&self) -> bool {
        self.digits.len() > 30
    }

    /// Equal at the precision of the coarser of the two.
    fn same(&self, o: &Quantity) -> bool {
        self.readings.iter().any(|a| o.readings.iter().any(|b| self.near(*a, o, *b, 1.0)))
            || ((self.open || o.open)
                && [1e3, 1e4, 1e6, 1e8, 1e9].iter().any(|s| {
                    self.readings.iter().any(|a| {
                        o.readings.iter().any(|b| self.near(*a, o, *b, *s) || self.near(*a, o, *b, 1.0 / s))
                    })
                }))
    }

    fn near(&self, a: (f64, i32), o: &Quantity, b: (f64, i32), more: f64) -> bool {
        let (x, y) = (a.0 * self.scale, b.0 * o.scale * more);
        let (ux, uy) = (self.scale * 10f64.powi(-a.1), o.scale * more * 10f64.powi(-b.1));
        let tiny = 1e-6 * x.abs().max(y.abs()).max(1e-9);
        let room = if self.approx || o.approx { 0.1 * x.abs().max(y.abs()) } else { 0.0 };
        // the same precision: written alike or not at all
        let coarse = if (ux - uy).abs() <= tiny { 0.0 } else { ux.max(uy) };
        (x - y).abs() < tiny + coarse.max(room)
    }

    /// A cell without a unit says something else unless its size is close to the number in the text.
    fn far(&self, o: &Quantity) -> bool {
        (self.open || o.open)
            && !self.readings.iter().any(|a| {
                o.readings.iter().any(|b| {
                    [1e-9, 1e-8, 1e-6, 1e-4, 1e-3, 1.0, 1e3, 1e4, 1e6, 1e8, 1e9].iter().any(|s| {
                        let r = a.0 * self.scale / (b.0 * o.scale * s);
                        (0.5..=2.0).contains(&r)
                    })
                })
            })
    }

    /// How far apart, as a power of ten.
    fn gap(&self, o: &Quantity) -> f64 {
        let first = |q: &Quantity| q.readings.first().map_or(1.0, |r| r.0 * q.scale).max(1e-9);
        (first(self) / first(o)).log10().abs()
    }

    /// The same digits, and a scale or a unit that is another one.
    fn other_unit(&self, o: &Quantity) -> bool {
        self.digits == o.digits && !self.open && !o.open && (self.scale != o.scale || !self.comparable(o))
    }
}

fn quantity(m: &Match<'_>, before: &str) -> Result<Quantity, QErr> {
    let g = |i: usize| m.group_str(i);
    let unit = if !g(1).is_empty() {
        money(g(1)).to_owned()
    } else if !g(4).is_empty() {
        money(g(4)).to_owned()
    } else if !g(5).is_empty() {
        "%".to_owned()
    } else {
        g(6).to_lowercase()
    };
    Ok(Quantity {
        readings: readings(g(2)),
        scale: factor(g(3)),
        open: unit.is_empty() && g(3).is_empty(),
        unit,
        approx: re(&APPROX)?.is_match(before),
        digits: g(2).to_owned(),
        shown: text::strip(m.as_str()).to_owned(),
    })
}

/// The scale and unit that a head or a caption names.
fn unit_of(s: &str) -> Result<Option<(f64, String)>, QErr> {
    Ok(re(&UNIT)?.search(s).map(|m| {
        let scale = factor(m.group(1).or(m.group(4)).unwrap_or_default());
        let unit = if m.group(5).is_some() { "%" } else { m.group(2).or(m.group(3)).map_or("", money) };
        (scale, unit.to_owned())
    }))
}

/// Text as it is compared: NFKC, no code, no link target, no bold marks.
fn clean(s: &str) -> Result<String, QErr> {
    let s = text::nfkc(s);
    // many "[" without a link would each be read to the end of the text
    let noise = if s.contains("](") { &NOISE } else { &NOISE_NO_LINK };
    Ok(re(noise)?.sub_fn(&s, 0, |m| m.group(1).map_or(" ", |_| m.group_str(1)).to_owned()))
}

/// The matches of the two qualifier patterns, as if they were one: the leftmost first, none inside another.
fn qualifiers(s: &str) -> Result<Vec<Match<'_>>, QErr> {
    let digit = s.contains(|c: char| c.is_ascii_digit());
    let first = if digit { re(&QUALIFIER_NO)?.find_iter(s) } else { Vec::new() };
    let mut all: Vec<Match<'_>> = first.into_iter().chain(re(&QUALIFIER)?.find_iter(s)).collect();
    all.sort_by_key(Match::start);
    let mut end = 0;
    all.retain(|m| {
        let free = m.start() >= end;
        end = if free { m.end() } else { end };
        free
    });
    Ok(all)
}

/// What sets two numbers apart: the qualifiers of a text, in lower case. Only equality counts, so a set is kept as one
/// number that does not depend on the order; a long paragraph would need a copy of the set for each of its numbers.
#[derive(Clone, Default)]
struct Marks {
    seen: HashSet<String>,
    key: u128,
}

impl Marks {
    fn add(&mut self, mark: &str) {
        let mark = text::split_ws(&mark.to_lowercase()).join(" ");
        if !self.seen.contains(&mark) {
            let half = |salt: u8| {
                let mut h = DefaultHasher::new();
                (salt, &mark).hash(&mut h);
                u128::from(h.finish())
            };
            self.key ^= half(1) << 64 | half(2);
            self.seen.insert(mark);
        }
    }

    fn add_all(&mut self, s: &str) -> Result<(), QErr> {
        qualifiers(s)?.iter().for_each(|m| self.add(m.as_str()));
        re(&CONTRAST)?.find_iter(s).iter().for_each(|m| self.add(m.as_str()));
        Ok(())
    }
}

/// Where an item stands: the section it is in.
#[derive(Clone, Default)]
struct Place {
    section: usize,
    /// A summary, a conclusion, or the text before the first section.
    summary: bool,
    heading: String,
    /// What the headings name besides a topic: "hà nội"; empty for "Chi phí" and "Results".
    subject: String,
    marks: Marks,
}

/// The sections, and for each item the section it is in.
struct Places {
    list: Vec<Place>,
    of: Vec<usize>,
    title: String,
}

impl Places {
    fn at(&self, item: usize) -> Option<&Place> {
        self.list.get(*self.of.get(item)?)
    }
}

/// The words of a heading that are no topic.
fn subject(heading: &str) -> Result<String, QErr> {
    let s = re(&SUMMARY)?.sub(" ", heading, 0)?;
    let s = re(&TOPIC)?.sub(" ", &s, 0)?;
    // hiragana alone is grammar
    let s: String = s.chars().map(|c| if c.is_alphabetic() && !('\u{3041}'..='\u{309f}').contains(&c) { c } else { ' ' }).collect();
    Ok(text::split_ws(&s).join(" "))
}

/// Is one of the two subjects the other, or a part of it?
fn meet(a: &str, b: &str) -> bool {
    let within = |x: &str, y: &str| x.split(' ').all(|w| y.contains(w));
    a.is_empty() == b.is_empty() && (within(a, b) || within(b, a))
}

fn places(items: &[Item]) -> Result<Places, QErr> {
    let mut out = Places { list: vec![Place { summary: true, ..Place::default() }], of: Vec::with_capacity(items.len()), title: String::new() };
    let mut chain: Vec<(i64, String)> = Vec::new();
    let mut first = true;
    for (i, item) in items.iter().enumerate() {
        if item.heading {
            chain.retain(|(level, _)| *level < item.level);
            let title = clean(text::slice(&item.text, 0, Some(300)))?;
            let title = re(&HEAD_NO)?.sub("", &title, 1)?.to_lowercase();
            let is_title = first && item.level == 1;
            first = false;
            if is_title {
                out.title = title.clone();
            }
            chain.push((item.level, title));
            let mut marks = Marks::default();
            // the title of the document holds for all its numbers
            for (_, h) in chain.iter().filter(|(level, _)| *level > 1) {
                marks.add_all(h)?;
            }
            let mut named = Vec::new();
            for (_, h) in chain.iter().filter(|(level, h)| *level > 1 || *h != out.title) {
                named.push(subject(h)?);
            }
            out.list.push(Place {
                section: i + 1,
                summary: is_title || chain.iter().any(|(_, h)| re(&SUMMARY).is_ok_and(|r| r.is_match(h))),
                heading: chain.iter().map(|(_, h)| h.as_str()).collect::<Vec<_>>().join(" / "),
                subject: text::strip(&named.join(" ")).to_owned(),
                marks,
            });
        }
        out.of.push(out.list.len() - 1);
    }
    Ok(out)
}

/// A number with its label.
struct Fact {
    label: String,
    core: String,
    q: Quantity,
    item: usize,
    marks: u128,
}

/// The end of a text that is long enough for the patterns that look at its end.
fn tail(s: &str, size: usize) -> &str {
    let from = s.len().saturating_sub(size);
    (from..=s.len()).find_map(|i| s.get(i..)).unwrap_or_default()
}

/// The start of a text.
fn head(s: &str, size: usize) -> &str {
    (0..=size.min(s.len())).rev().find_map(|i| s.get(..i)).unwrap_or_default()
}

/// Cuts what the pattern finds at the end of a text.
fn cut_end<'a>(rule: &'static StaticRe, s: &'a str) -> Result<&'a str, QErr> {
    let end = tail(s, 64);
    Ok(re(rule)?.search(end).map_or(s, |m| s.get(..s.len() - end.len() + m.start()).unwrap_or(s)))
}

/// The label before a number, or None when it names no fixed thing.
fn label(before: &str, after: &str, japanese: bool) -> Result<Option<String>, QErr> {
    // a label has seven words at most
    let mut s = text::strip(tail(before, 400));
    for _ in 0..12 {
        let cut = text::strip(cut_end(&CONNECTOR, cut_end(&APPROX, s)?)?);
        if cut == s {
            break;
        }
        s = cut;
    }
    if let Some(m) = re(&PUNCT)?.find_iter(s).last() {
        s = s.get(m.end()..).unwrap_or_default();
    }
    if re(&DELTA)?.is_match(s) || re(&LIMIT_AFTER)?.is_match(after) {
        return Ok(None);
    }
    let s = text::split_ws(&s.to_lowercase()).join(" ");
    let s = s.trim_start_matches(['の', ' ']);
    let s = re(&LEAD)?.sub("", &format!("{s} "), 1)?;
    let s = re(&TAIL)?.sub("", text::strip(&s), 1)?;
    let s = text::strip(s.trim_matches(['-', '+', '•', '"', '\'', '*', '.'])).to_owned();
    let words = text::split_ws(&s).len();
    let good = if japanese {
        (2..=20).contains(&text::len(&s)) && !s.contains(' ')
    } else {
        re(&ONE_WORD)?.is_match(&s) || re(&TOTAL_LABEL)?.is_match(&s) || (2..=7).contains(&words)
    };
    Ok(good.then_some(s))
}

fn facts(items: &[Item], texts: &[String], places: &Places) -> Result<Vec<Fact>, QErr> {
    let mut out = Vec::new();
    for (i, whole) in items.iter().zip(texts).enumerate().filter(|(_, (it, _))| !it.heading && !it.table).map(|(i, (_, t))| (i, t)) {
        let above = places.at(i).map(|p| p.marks.clone()).unwrap_or_default();
        for sentence in re(&BREAK)?.split(whole, 0) {
            if !sentence.contains(|c: char| c.is_ascii_digit()) {
                continue;
            }
            let found = qualifiers(sentence)?;
            // spaces of the same length: a place in `hidden` is the same place in `sentence`
            let mut hidden = String::with_capacity(sentence.len());
            for m in &found {
                hidden.push_str(sentence.get(hidden.len()..m.start()).unwrap_or_default());
                hidden.push_str(&" ".repeat(m.end() - m.start()));
            }
            hidden.push_str(sentence.get(hidden.len()..).unwrap_or_default());
            let mut said: Vec<(usize, &str)> = found.iter().map(|m| (m.start(), m.as_str())).collect();
            said.extend(re(&CONTRAST)?.find_iter(sentence).iter().map(|m| (m.start(), m.as_str())));
            said.sort_by_key(|(at, _)| *at);
            let japanese = re(&super::JA_CHARS)?.is_match(&hidden);
            let digit = |at: usize| sentence.get(at + 1..).is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()));
            let mut commas = sentence.match_indices([',', '、']).map(|(at, _)| at).filter(|at| !digit(*at)).chain([sentence.len()]).peekable();
            // Everything below only moves forward: the qualifiers up to the end of the clause, those of the clause
            // alone, and the open brackets.
            let (mut marked, mut near, mut start, mut next) = (above.clone(), above.clone(), 0, 0);
            let (mut from, mut open, mut counted) = (0, 0_i64, 0);
            for m in re(&QUANTITY)?.find_iter(&hidden) {
                let before = hidden.get(from..m.start()).unwrap_or_default();
                let after = head(hidden.get(m.end()..).unwrap_or_default(), 80);
                // a label that starts right after another number belongs to that number,
                // and one in brackets says something about the words before them
                for c in sentence.get(counted..m.start()).unwrap_or_default().chars() {
                    open += i64::from(c == '(') - i64::from(c == ')');
                }
                counted = m.start();
                let cut = open > 0 || from > 0 && re(&PUNCT)?.search(before).is_none();
                from = m.end();
                // qualifiers hold for the numbers after them ("In 2026, …") and for those of their own clause
                while let Some(comma) = commas.next_if(|c| *c <= m.start()) {
                    start = comma;
                    near = above.clone();
                }
                let end = commas.peek().copied().unwrap_or(sentence.len());
                while let Some((at, mark)) = said.get(next).filter(|(at, _)| *at < end) {
                    marked.add(mark);
                    if *at >= start {
                        near.add(mark);
                    }
                    next += 1;
                }
                let q = quantity(&m, tail(before, 40))?;
                if q.is_id() {
                    continue;
                }
                let Some(mut label) = label(before, after, japanese)?.filter(|_| !cut) else {
                    if !cut && re(&IN_TOTAL)?.is_match(after) && !q.unit.is_empty() {
                        let label = format!("total {}", q.unit);
                        // "phase 1 has 40, phase 2 has 45, 85 in total": the total is not of phase 2
                        out.push(Fact { core: core(&label)?, label, q, item: i, marks: near.key });
                    }
                    continue;
                };
                if re(&TOTAL_LABEL)?.is_match(&label) {
                    if q.unit.is_empty() || q.is_money() {
                        continue;
                    }
                    label = format!("total {}", q.unit);
                }
                if q.open && !re(&ONE_WORD)?.is_match(&label) && q.digits.len() < 4 {
                    continue;
                }
                out.push(Fact { core: core(&label)?, label, q, item: i, marks: marked.key });
            }
        }
    }
    Ok(out)
}

/// A table row: its label, and its numbers with the head of their column.
struct Line {
    label: String,
    total: bool,
    cells: Vec<(String, Quantity)>,
    /// The table: its place in the list of what the tables are about.
    table: usize,
    loc: String,
    item: usize,
    marks: u128,
}

/// The numbers of the cells of a table, row by row.
type Numbers = Vec<Vec<Option<Quantity>>>;

fn cell_number(cell: &str) -> Result<Option<Quantity>, QErr> {
    // no number is that long, and most cells of a long table are text
    if cell.len() > 1000 || !cell.contains(char::is_numeric) {
        return Ok(None);
    }
    let s = clean(cell)?;
    let s = text::strip(&s).trim_start_matches(['+', '-', '−', '△', '▲', '±', ' ']);
    let Some(m) = re(&QUANTITY)?.search(s) else { return Ok(None) };
    let rest = format!("{}{}", s.get(..m.start()).unwrap_or_default(), s.get(m.end()..).unwrap_or_default());
    // a cell that says more than the number is a text
    if text::strip(&rest).is_empty() { Ok(Some(quantity(&m, "")?).filter(|q| !q.is_id())) } else { Ok(None) }
}

/// The rows of all tables, and for each table its heading, caption and column heads.
fn lines(items: &[Item], texts: &[String], places: &Places, tables: &[Grid], numbers: &[Numbers]) -> Result<(Vec<Line>, Vec<String>), QErr> {
    let (mut out, mut abouts) = (Vec::new(), Vec::new());
    let mut by_loc: HashMap<&str, usize> = HashMap::new();
    for (i, item) in items.iter().enumerate() {
        by_loc.entry(item.loc.as_str()).or_insert(i);
    }
    for (table, values) in tables.iter().zip(numbers) {
        let Some(first) = table.first() else { continue };
        let Some(&at) = by_loc.get(first.loc.as_str()) else { continue };
        let Some(place) = places.at(at) else { continue };
        let (mut heads, mut units): (Vec<String>, Vec<_>) = (Vec::new(), Vec::new());
        for c in &first.cells {
            let h = clean(text::slice(c, 0, Some(120)))?.to_lowercase();
            units.push(unit_of(&h)?);
            heads.push(h);
        }
        let mut caption = String::new();
        let mut unit = None;
        let near = items.iter().zip(texts).take(at).rev().take(3).take_while(|(i, _)| !i.heading);
        for (_, s) in near.filter(|(i, _)| !i.table) {
            if let Some(m) = re(&CAPTION_UNIT)?.search(s).filter(|_| unit.is_none()) {
                unit = unit_of(m.group_str(1))?;
            }
            if caption.is_empty() {
                caption = s.to_lowercase();
            }
        }
        // "Phase 1 (USD thousand) | Phase 2 (USD thousand) | Total"
        let named: Vec<_> = units.iter().flatten().filter(|(_, u)| u != "%").collect();
        let shared = named.first().filter(|u| named.iter().all(|o| o == *u)).map(|u| (*u).clone());
        abouts.push(format!("{} / {caption} / {}", place.heading, heads.join(" / ")));
        for (row, values) in table.iter().zip(values).skip(1) {
            let mut cells: Vec<(usize, Quantity)> = Vec::new();
            let mut name = String::new();
            for (c, (cell, value)) in row.cells.iter().zip(values).enumerate() {
                match value {
                    Some(q) if !(name.is_empty() && c == 0) => {
                        let mut q = q.clone();
                        let head = heads.get(c).map_or("", String::as_str);
                        if q.open {
                            let mut known = units.get(c).cloned().flatten();
                            if known.is_none() {
                                known = unit_of(&name)?.or(unit.clone());
                            }
                            if known.is_none() && re(&TOTAL_LABEL)?.is_match(head) {
                                known = shared.clone();
                            }
                            if let Some((scale, u)) = known {
                                (q.scale, q.unit, q.open) = (scale, u, false);
                                q.shown = format!("{} [{}]", q.shown, text::strip(head));
                            }
                        }
                        cells.push((c, q));
                    }
                    _ if name.is_empty() => {
                        let s = clean(cell)?.to_lowercase();
                        name = text::split_ws(s.trim_matches([':', ' '])).join(" ");
                    }
                    _ => {}
                }
            }
            if cells.is_empty() || name.is_empty() {
                continue;
            }
            let mut marks = place.marks.clone();
            marks.add_all(&name)?;
            if let [(c, _)] = cells.as_slice() {
                marks.add_all(heads.get(*c).map_or("", String::as_str))?;
            }
            out.push(Line {
                total: re(&TOTAL_LABEL)?.is_match(&name),
                label: name,
                cells: cells.into_iter().map(|(c, q)| (heads.get(c).cloned().unwrap_or_default(), q)).collect(),
                table: abouts.len() - 1,
                loc: row.loc.clone(),
                item: by_loc.get(row.loc.as_str()).copied().unwrap_or(at),
                marks: marks.key,
            });
        }
    }
    Ok((out, abouts))
}

/// The cells of a row that a label speaks of. `about` = the table of the row.
fn cells_for<'a>(label: &str, total_of: &str, line: &'a Line, about: &str) -> Result<Vec<&'a Quantity>, QErr> {
    let all = || line.cells.iter().map(|(_, q)| q).collect::<Vec<_>>();
    if line.label == label {
        return Ok(all());
    }
    let is_money = line.cells.iter().any(|(_, q)| q.is_money());
    if line.total {
        // "tỷ lệ đạt" and the column of that name in the total row
        let named: Vec<&Quantity> = line.cells.iter().filter(|(h, _)| h == label).map(|(_, q)| q).collect();
        if !named.is_empty() {
            return Ok(named);
        }
        // "tổng chi phí" and the row "Tổng" of a table about "chi phí"
        if total_of == label || text::len(total_of) < 2 {
            return Ok(Vec::new());
        }
        // "tổng vốn đầu tư" and a table about "chi phí đầu tư"
        let thing = re(&MONEY_WORD)?.sub("", total_of, 1)?;
        let thing = text::strip(&thing);
        let total_of = if is_money && text::split_ws(thing).len() > 1 { thing } else { total_of };
        let column: Vec<&Quantity> = line.cells.iter().filter(|(h, _)| h.contains(total_of)).map(|(_, q)| q).collect();
        return Ok(if !column.is_empty() { column } else if about.contains(total_of) { all() } else { Vec::new() });
    }
    // "chi phí phần mềm", "training cost", "教育費" and the rows "Phần mềm", "Training", "教育" of a table of costs
    let rest = label.strip_suffix(line.label.as_str()).or(label.strip_prefix(line.label.as_str()));
    if text::len(&line.label) >= 2
        && let Some(rest) = rest.map(|r| text::strip(r.trim_matches('の')))
        && !rest.is_empty()
        && (is_money && re(&MONEY_WORD)?.fullmatch(rest).is_some() || text::len(rest) >= 2 && about.contains(rest))
    {
        return Ok(all());
    }
    Ok(Vec::new())
}

/// "tổng vốn đầu tư" and "vốn đầu tư" are one thing; "tổng chi phí" and "chi phí" need not be.
fn core(label: &str) -> Result<String, QErr> {
    let rest = re(&TOTAL_WORD)?.sub("", label, 1)?;
    Ok(if text::split_ws(&rest).len() > 2 { text::strip(&rest).to_owned() } else { label.to_owned() })
}

/// The sum and the mean of a row can stand in the text as well.
fn sum_or_mean(q: &Quantity, cells: &[&Quantity]) -> bool {
    let Some(first) = cells.first().filter(|_| cells.len() > 1) else { return false };
    [0, 1].iter().any(|at| {
        let pick = |c: &&Quantity| c.readings.get(*at).or(c.readings.first()).map_or(0.0, |r| r.0 * c.scale);
        let sum: f64 = cells.iter().map(pick).sum();
        [sum, sum / cells.len() as f64].iter().any(|v| {
            let as_one = Quantity { readings: vec![(v / first.scale, 3)], ..(*first).clone() };
            q.same(&as_one)
        })
    })
}

/// The rows by what a label can ask for: a row of that name, or a total row. One index for a section, one for the whole
/// document (`None`).
#[derive(Default)]
struct Rows<'a> {
    named: HashMap<(Option<usize>, u128, &'a str), Vec<usize>>,
    totals: HashMap<(Option<usize>, u128), Vec<usize>>,
}

impl<'a> Rows<'a> {
    fn new(lines: &'a [Line], places: &Places) -> Rows<'a> {
        let mut out = Rows::default();
        for (n, l) in lines.iter().enumerate() {
            for scope in [None, places.at(l.item).map(|p| p.section)] {
                out.named.entry((scope, l.marks, l.label.as_str())).or_default().push(n);
                if l.total {
                    out.totals.entry((scope, l.marks)).or_default().push(n);
                }
            }
        }
        out
    }

    /// The rows that `cells_for` may accept, in the order of the document.
    fn for_label(&self, scope: Option<usize>, marks: u128, label: &str) -> Vec<usize> {
        // a label of the text is short; a long cell can only be the same row
        let cuts = if label.len() > 200 { label.len() } else { 0 };
        let ends = label.char_indices().map(|(at, _)| at).filter(|at| *at >= cuts || *at == 0).map(|at| label.split_at(at)).flat_map(|(a, b)| [a, b]).filter(|s| !s.is_empty());
        let named = ends.filter_map(|name| self.named.get(&(scope, marks, name)));
        let mut out: Vec<usize> = named.chain(self.totals.get(&(scope, marks))).flatten().copied().collect();
        out.sort_unstable();
        out.dedup();
        out
    }
}

/// Another number for a fact: the quantity, its place, the row it is in.
type Other = (Quantity, String, String);

/// Facts with the other number found for each.
type Doubts<'a> = Vec<(&'a Fact, Other)>;

/// What the tables, or the text, say about a fact.
#[derive(Default)]
struct Witness {
    agrees: bool,
    /// The first number that differs, and the first one in a summary or a conclusion.
    any: Option<Other>,
    top: Option<Other>,
}

impl Witness {
    fn add(&mut self, other: Other, summary: bool) {
        if summary && self.top.is_none() {
            self.top = Some(other.clone());
        }
        self.any.get_or_insert(other);
    }
}

/// DS13 and DS15 between two places. Returns the digits of the DS15 hints, and the place from which on nothing was
/// compared.
fn repeated(items: &[Item], texts: &[String], tables: &[Grid], numbers: &[Numbers], hints: &mut Hints) -> Result<(HashSet<String>, Option<String>), QErr> {
    let places = places(items)?;
    let (lines, abouts) = lines(items, texts, &places, tables, numbers)?;
    let mut facts = facts(items, texts, &places)?;
    let prose = facts.len();
    let nowhere = Place::default();
    let at = |i: usize| places.at(i).unwrap_or(&nowhere);
    let loc = |i: usize| items.get(i).map_or("", |i| i.loc.as_str());
    // a table of key figures in the summary
    for l in lines.iter().filter(|l| at(l.item).summary && !l.total) {
        if let [(_, q)] = l.cells.as_slice() {
            facts.push(Fact { label: l.label.clone(), core: core(&l.label)?, q: q.clone(), item: l.item, marks: l.marks });
        }
    }
    let rows = Rows::new(&lines, &places);
    let mut alike: HashMap<(u128, &str), Vec<&Fact>> = HashMap::new();
    for f in facts.iter().take(prose).filter(|f| !f.q.approx) {
        alike.entry((f.marks, f.core.as_str())).or_default().push(f);
    }
    // "Hà Nội" and "Đà Nẵng" are two subjects; "Chi phí" and "Kết luận" are none. A subject that the title names is
    // the subject of the whole document, and one that the label names is said at both places.
    let differ = |label: &str, a: &Place, b: &Place| {
        let told = |p: &Place| p.subject.is_empty() || p.subject.split(' ').all(|w| places.title.contains(w) || label.contains(w));
        a.section != b.section && !(told(a) && told(b)) && !meet(&a.subject, &b.subject)
    };
    // first the numbers that nothing supports, then those that one witness supports and the other does not
    let (mut alone, mut disputed): (Doubts<'_>, Doubts<'_>) = (Vec::new(), Vec::new());
    let (mut left, mut stopped) = (WORK, None);
    for (n, f) in facts.iter().enumerate() {
        let here = at(f.item);
        // a table and the text are two witnesses: each may agree or not
        let (mut table, mut text) = (Witness::default(), Witness::default());
        // the number of each section, for a summary that gives their total
        let mut parts: BTreeMap<usize, (&Quantity, &str)> = BTreeMap::new();
        let total_of = re(&TOTAL_WORD)?.sub("", &f.label, 0)?;
        let scope = if here.summary { None } else { Some(here.section) };
        for l in rows.for_label(scope, f.marks, &f.label).into_iter().filter_map(|n| lines.get(n)).filter(|l| l.item != f.item) {
            let there = at(l.item);
            if n >= prose && there.section == here.section {
                continue;
            }
            left = left.saturating_sub(1 + l.cells.len());
            let about = abouts.get(l.table).map_or("", String::as_str);
            let mut cells = cells_for(&f.label, text::strip(&total_of), l, about)?;
            cells.retain(|q| q.comparable(&f.q));
            if cells.iter().any(|q| q.same(&f.q)) || sum_or_mean(&f.q, &cells) {
                table.agrees = true;
                break;
            }
            if let ([q], false) = (cells.as_slice(), there.summary) {
                parts.entry(there.section).or_insert((q, &there.subject));
            }
            let near = cells.iter().filter(|q| !q.far(&f.q)).min_by(|x, y| x.gap(&f.q).total_cmp(&y.gap(&f.q)));
            if let Some(q) = cells.iter().find(|q| q.other_unit(&f.q)).or(near).filter(|_| !differ(&f.label, here, there)) {
                table.add(((*q).clone(), l.loc.clone(), format!("row \"{}\"", clip(&l.label, 30)?)), there.summary);
            }
        }
        let same_name = if here.summary { alike.get(&(f.marks, f.core.as_str())) } else { None };
        for g in same_name.into_iter().flatten().filter(|g| g.item != f.item) {
            let there = at(g.item);
            if there.section == here.section {
                continue;
            }
            left = left.saturating_sub(1);
            if left == 0 {
                break;
            }
            let like = g.q.comparable(&f.q);
            if like && g.q.same(&f.q) {
                text.agrees = true;
                break;
            }
            if like && !there.summary {
                parts.entry(there.section).or_insert((&g.q, &there.subject));
            }
            if (like && !g.q.far(&f.q) || g.q.other_unit(&f.q)) && !differ(&f.label, here, there) {
                text.add((g.q.clone(), loc(g.item).to_owned(), String::new()), there.summary);
            }
        }
        if left == 0 {
            stopped = Some(loc(f.item).to_owned());
            break;
        }
        // the total or the mean of the sections
        let of_parts: Vec<&Quantity> = parts.values().map(|(q, _)| *q).collect();
        if here.summary && sum_or_mean(&f.q, &of_parts) {
            continue;
        }
        // a number for each of several subjects: only another summary says the same thing
        let subjects: BTreeSet<&str> = parts.values().map(|(_, s)| *s).filter(|s| !s.is_empty()).collect();
        let several = subjects.len() > 1 && of_parts.iter().any(|q| !of_parts.first().is_some_and(|o| o.same(q)));
        let supported = table.agrees || text.agrees;
        let wrong = [table, text].into_iter().filter(|w| !w.agrees).find_map(|w| if several { w.top } else { w.any });
        let Some(other) = wrong else { continue };
        if supported { disputed.push((f, other)) } else { alone.push((f, other)) }
    }
    let mut told: BTreeSet<(&str, &str)> = BTreeSet::new();
    let blamed: BTreeSet<&str> = alone.iter().map(|(f, _)| loc(f.item)).collect();
    disputed.retain(|(_, (_, loc, _))| !blamed.contains(loc.as_str()));
    let mut digits = HashSet::new();
    for (f, (q, there, what)) in alone.iter().chain(&disputed) {
        let here = loc(f.item);
        if !told.insert((here.min(there), here.max(there))) {
            continue;
        }
        let code = if q.other_unit(&f.q) { "DS15" } else { "DS13" };
        let name = clip(&f.label, 40)?;
        let what = if what.is_empty() { String::new() } else { format!("{what} ") };
        let end = if code == "DS15" { ": the same digits, another unit" } else { "" };
        if code == "DS15" {
            digits.insert(q.digits.clone());
        }
        hints.add(code, here, format!("\"{name}\" is {} here and {} at {what}{there}{end}", f.q.shown, q.shown));
    }
    Ok((digits, stopped))
}

/// DS15 for amounts of money, whatever their label: three digits or more that come back with another scale. `told` = the
/// digits that have a hint already.
fn scales(items: &[Item], texts: &[String], mut told: HashSet<String>, hints: &mut Hints) -> Result<(), QErr> {
    // for each row of digits the first place of each scale and unit
    let mut seen: HashMap<String, Vec<(Quantity, &str)>> = HashMap::new();
    for (item, s) in items.iter().zip(texts) {
        if !s.contains(|c: char| c.is_ascii_digit()) {
            continue;
        }
        for m in re(&QUANTITY)?.find_iter(s) {
            if m.group(3).is_none() {
                continue;
            }
            let q = quantity(&m, "")?;
            let digits: String = q.digits.chars().filter(char::is_ascii_digit).collect();
            if !q.is_money() || q.is_id() || digits.trim_matches('0').len() < 3 {
                continue;
            }
            let before = seen.entry(q.digits.clone()).or_default();
            if let Some((o, loc)) = before.iter().find(|(o, _)| o.scale != q.scale && o.comparable(&q)) {
                if told.insert(q.digits.clone()) {
                    hints.add("DS15", &item.loc, format!("{} here and {} at {loc}: the same digits, another unit", q.shown, o.shown));
                }
            } else if !before.iter().any(|(o, _)| o.scale == q.scale && o.unit == q.unit) {
                before.push((q, item.loc.as_str()));
            }
        }
    }
    Ok(())
}

/// Does the written percentage fit one of the readings? `want` gives the exact percentage of two values. The numbers
/// come as their readings and their scale.
fn fits(pct: &[(f64, i32)], a: (&[(f64, i32)], f64), b: (&[(f64, i32)], f64), rough: bool, want: impl Fn(f64, f64) -> f64) -> bool {
    pct.iter().any(|&(p, d)| {
        // "about 40 %" is round to tens, "about 42 %" is not
        let room = if !rough { 10f64.powi(-d) } else if p % 10.0 == 0.0 { 5.0 } else { 2.0 };
        a.0.iter().any(|(x, dx)| {
            b.0.iter().any(|(y, dy)| {
                // half a unit of the last digit written, when the number looks rounded
                let half = |d: i32, scale: f64| if *dx > 0 || *dy > 0 || scale > 1.0 { 0.5 * 10f64.powi(-d) } else { 0.0 };
                let (hx, hy) = (half(*dx, a.1), half(*dy, b.1));
                let ends = [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)]
                    .map(|(sx, sy)| want((x + sx * hx) * a.1, (y + sy * hy) * b.1));
                let of = ends.iter().filter(|v| v.is_finite());
                let (low, high) = of.fold((f64::MAX, f64::MIN), |(l, h), v| (l.min(*v), h.max(*v)));
                low <= high && p >= low - room - 1e-9 && p <= high + room + 1e-9
            })
        })
    })
}

fn share(a: f64, b: f64) -> f64 {
    a / b * 100.0
}

fn change(a: f64, b: f64) -> f64 {
    (b - a).abs() / a * 100.0
}

fn short(v: f64) -> String {
    let s = format!("{v:.1}");
    s.strip_suffix(".0").map_or(s.clone(), str::to_owned)
}

/// The value in the reading of the language: a dot before three digits groups thousands in Vietnamese.
fn value(s: &str, dot: bool) -> f64 {
    let all = readings(s);
    let pick = if dot { all.last() } else { all.first() };
    pick.map_or(0.0, |r| r.0)
}

/// The scales of the two numbers of a change; None = the units are not the same thing.
fn scales_of(a: &str, b: &str) -> Result<Option<(f64, f64)>, QErr> {
    let words = |s: &str| text::split_ws(&s.to_lowercase()).first().map(|w| (*w).to_owned()).unwrap_or_default();
    Ok(match (unit_of(a)?, unit_of(b)?) {
        (Some((_, u)), _) | (_, Some((_, u))) if u == "%" => None,
        (Some((x, u)), Some((y, v))) => (u == v || u.is_empty() || v.is_empty()).then_some((x, y)),
        (None, Some((y, _))) if text::strip(a).is_empty() => Some((y, y)),
        (None, None) if text::strip(a).is_empty() || words(a) == words(b) => Some((1.0, 1.0)),
        _ => None,
    })
}

/// The rest of a bracket after a percentage, or nothing when no bracket is open there.
fn in_bracket(after: &str) -> &str {
    let near = head(after, 160);
    match (near.find(')'), near.find('(')) {
        (Some(close), open) if open.is_none_or(|o| o > close) => near.get(..close).unwrap_or_default(),
        _ => "",
    }
}

/// Is `a/b … (p %)` the ratio of the two numbers, as far as the words say? "8/10 (up 20 %)", "3/5 meetings (40 % left)",
/// "15/3 (30 %)" and "8/10 points (weight 20 %)" are not. A doubt counts as no.
fn is_ratio(s: &str, m: &Match<'_>, dot: bool) -> Result<bool, QErr> {
    let (a, by, b, unit, name) = (m.group_str(1), m.group_str(2), m.group_str(3), m.group_str(4), m.group_str(5));
    let (before, after) = (tail(s.get(..m.start()).unwrap_or_default(), 90), s.get(m.end()..).unwrap_or_default());
    let before = re(&BREAK)?.split(before, 0).last().copied().unwrap_or_default();
    let (x, y) = (value(a, dot), value(b, dot));
    let (unit, slash) = (text::strip(unit), by.contains('/'));
    let year = |s: &str| s.len() == 4 && (s.starts_with("19") || s.starts_with("20"));
    let whole = !a.contains(['.', ',']) && !b.contains(['.', ',']);
    // a date, a month, "phase 2/3", a pair of versions, "24/7", "45 orders in 3 days"
    let date = x <= 31.0 && y <= 12.0 && whole && re(&DAY_WORD)?.is_match(before);
    let other_thing = text::split_ws(by).len() > 1 && re(&SPAN)?.is_match(unit);
    // no part is more than the whole
    if x > y
        || value(m.group_str(7), dot) > 100.0
        || year(b) && (x <= 12.0 || !slash) && unit.is_empty()
        || slash && unit.is_empty() && (date || a.contains(['.', ',']) && x < 100.0 && readings(b).iter().any(|r| r.1 > 0))
        || slash && re(&NTH_OF)?.is_match(before)
        || !slash && other_thing
    {
        return Ok(false);
    }
    Ok(re(&RATIO_NAME)?.is_match(text::strip(name))
        && re(&RATIO_END)?.is_match(head(after, 40))
        && !re(&OTHER)?.is_match(in_bracket(after))
        && !re(&OTHER)?.is_match(unit)
        && !re(&SCORE)?.is_match(before)
        && !re(&SCORE)?.is_match(unit))
}

/// The same for `60件中45件（75%）`.
fn is_ratio_ja(s: &str, m: &Match<'_>) -> Result<bool, QErr> {
    let after = s.get(m.end()..).unwrap_or_default();
    let before = tail(s.get(..m.start()).unwrap_or_default(), 90);
    let before = before.rsplit(['。', '、']).next().unwrap_or_default();
    if value(m.group_str(3), false) > value(m.group_str(1), false) || value(m.group_str(7), false) > 100.0 {
        return Ok(false);
    }
    Ok(re(&RATIO_NAME)?.is_match(text::strip(m.group_str(5)))
        && re(&RATIO_END)?.is_match(head(after, 40))
        && !re(&OTHER)?.is_match(in_bracket(after))
        && !re(&SCORE)?.is_match(before))
}

/// Does the percentage of `from a to b … p %` speak of that change? A range ("from 18 to 25"), two dates, a word for
/// another thing between or after, or the other direction: no.
fn is_change(s: &str, m: &Match<'_>) -> Result<bool, QErr> {
    let (unit_a, to, unit_b, how) = (m.group_str(2), m.group_str(3).to_lowercase(), m.group_str(5), m.group_str(6));
    let (before, after) = (tail(s.get(..m.start()).unwrap_or_default(), 120), s.get(m.end()..).unwrap_or_default());
    let said = how.contains([',', '(']) || !text::strip(how).is_empty() || re(&CHANGE_WORD)?.is_match(unit_b);
    let moved = match to.as_str() {
        "đến" | "tới" => re(&MOVED_VI)?.is_match(before),
        "to" => re(&MOVED_EN)?.is_match(before),
        _ => true,
    };
    let other = |s: &str| Ok::<bool, QErr>(re(&OTHER_UNIT)?.is_match(s));
    // "to 30 minutes down 25 %": the word of change is no part of the unit
    let mut unit = unit_b;
    while let Some(w) = re(&CHANGE_WORD)?.search(unit) {
        unit = unit.get(..w.start()).unwrap_or_default();
    }
    Ok(said
        && moved
        && !other(unit_a)?
        && !other(unit)?
        && !re(&OTHER)?.is_match(unit)
        && re(&CHANGE_END)?.is_match(head(after, 40))
        && !re(&OTHER)?.is_match(in_bracket(after)))
}

/// The same for `40分から30分へ25%短縮`.
fn is_change_ja(s: &str, m: &Match<'_>) -> Result<bool, QErr> {
    let after = head(s.get(m.end()..).unwrap_or_default(), 40);
    let shorter = after.contains("短縮") || m.group_str(6).contains("短縮");
    let date = |u: &str| Ok::<bool, QErr>(re(&DATE_JA)?.is_match(u) && !(shorter && u.contains('日')));
    let named = re(&MOVE)?.is_match(m.group_str(6)) || m.group_str(6).contains('(');
    let ends = re(&CHANGE_END_JA)?.is_match(after) || named && re(&RATIO_END)?.is_match(after);
    Ok(!date(m.group_str(2))? && !date(m.group_str(5))? && re(&CHANGE_GAP_JA)?.is_match(m.group_str(6)) && ends)
}

/// The same for `up 25 % from 100 to 125`.
fn is_change_back(s: &str, m: &Match<'_>) -> Result<bool, QErr> {
    let before = tail(s.get(..m.start()).unwrap_or_default(), 60);
    let (unit_a, to, unit_b) = (m.group_str(3), m.group_str(4).to_lowercase(), m.group_str(6));
    Ok(re(&MOVED_BACK)?.is_match(before)
        && !matches!(to.as_str(), "đến" | "tới")
        && !re(&OTHER_UNIT)?.is_match(unit_a)
        && !re(&OTHER_UNIT)?.is_match(unit_b))
}

/// DS14 in a sentence: `45/60 (70 %)`, `from 100 to 125 (20 %)`.
fn percentages(items: &[Item], texts: &[String], dot: bool, hints: &mut Hints) -> Result<(), QErr> {
    for (item, s) in items.iter().zip(texts).filter(|(_, s)| s.contains('%')) {
        for (rule, part, whole) in [(&RATIO, 1, 3), (&RATIO_JA, 3, 1)] {
            for m in re(rule)?.find_iter(s) {
                let (a, b, p) = (m.group_str(part), m.group_str(whole), m.group_str(7));
                let (x, y, z) = (readings(a), readings(b), readings(p));
                let (va, vb) = (value(a, dot), value(b, dot));
                if vb <= 0.0 || fits(&z, (&x, 1.0), (&y, 1.0), m.group(6).is_some(), share) {
                    continue;
                }
                if !(if part == 1 { is_ratio(s, &m, dot)? } else { is_ratio_ja(s, &m)? }) {
                    continue;
                }
                // "3/5 meetings held, 40 % is left"
                let near = head(tail(s.get(..m.end()).unwrap_or_default(), 160), 160);
                if fits(&z, (&x, 1.0), (&y, 1.0), m.group(6).is_some(), |a, b| 100.0 - share(a, b)) && re(&REST)?.is_match(near) {
                    continue;
                }
                hints.add("DS14", &item.loc, format!("{a} of {b} is {} %, {p} % is written", short(share(va, vb))));
            }
        }
        type Speaks = fn(&str, &Match<'_>) -> Result<bool, QErr>;
        let rules: [(&'static StaticRe, [usize; 5], usize, Speaks); 3] = [
            (&CHANGE, [1, 2, 4, 5, 8], 7, is_change),
            (&CHANGE_JA, [1, 2, 4, 5, 8], 7, is_change_ja),
            (&CHANGE_BACK, [2, 3, 5, 6, 1], 9, is_change_back),
        ];
        for (rule, [from, unit_a, to, unit_b, pct], rough, speaks) in rules {
            for m in re(rule)?.find_iter(s) {
                let (a, b, p) = (m.group_str(from), m.group_str(to), m.group_str(pct));
                let Some((x, y)) = scales_of(m.group_str(unit_a), m.group_str(unit_b))? else { continue };
                let rough = m.group(rough).is_some();
                let (ra, rb, rp) = (readings(a), readings(b), readings(p));
                let year = |s: &str| s.len() == 4 && (s.starts_with("19") || s.starts_with("20"));
                let (va, vb) = (value(a, dot) * x, value(b, dot) * y);
                if va <= 0.0 || year(a) && year(b) || fits(&rp, (&ra, x), (&rb, y), rough, change) || !speaks(s, &m)? {
                    continue;
                }
                let near = tail(s.get(..m.start()).unwrap_or_default(), 30).to_owned() + m.as_str() + head(s.get(m.end()..).unwrap_or_default(), 24);
                // without a word for the change, "from 40 to 30 (75 %)" can say what is left
                if !re(&MOVE)?.is_match(&near) && fits(&rp, (&ra, x), (&rb, y), rough, |a, b| share(b, a)) {
                    continue;
                }
                // "from 100 to 120, down 5 %" is about something else
                let (less, more) = (re(&FEWER)?.is_match(&near), re(&GREATER)?.is_match(&near));
                if less != more && less != (vb < va) {
                    continue;
                }
                hints.add("DS14", &item.loc, format!("from {a} to {b} is {} %, {p} % is written", short((vb - va) / va * 100.0)));
            }
        }
    }
    Ok(())
}

/// One reading of a percentage column: the row, the percentage and the two numbers of every row.
struct Way<'a> {
    rows: Vec<(usize, &'a Quantity, &'a Quantity, &'a Quantity)>,
    /// Rows that must fit before the reading is believed.
    least: usize,
    sure: bool,
}

/// Rows of a long table that are tried before all of them are.
const SAMPLE: usize = 32;

impl Way<'_> {
    /// Does row `r` fit, as a share (`false`) or as a change (`true`)?
    fn ok(r: &(usize, &Quantity, &Quantity, &Quantity), is_change: bool) -> bool {
        let want = if is_change { change } else { share };
        fits(&r.1.readings, (&r.2.readings, 1.0), (&r.3.readings, 1.0), false, want)
    }

    /// The number of rows that fit, when the pair of columns explains the percentages: `least` rows or more, and all but
    /// a quarter (half, when the total row says that these are shares). In a long table some rows are tried first: a
    /// pair that explains fewer than half of them does not explain three quarters of the table.
    fn good(&self, is_change: bool, left: &mut usize) -> Option<usize> {
        let n = self.rows.len();
        let few = self.sure && !is_change;
        if n < self.least {
            return None;
        }
        if n > 2 * SAMPLE && !few {
            *left = left.saturating_sub(SAMPLE);
            let tried = self.rows.iter().step_by(n / SAMPLE).take(SAMPLE);
            if tried.filter(|r| Way::ok(r, is_change)).count() * 2 < SAMPLE {
                return None;
            }
        }
        *left = left.saturating_sub(n);
        let good = self.rows.iter().filter(|r| Way::ok(r, is_change)).count();
        let enough = if few { good * 2 > n } else { good * 4 >= n * 3 };
        (good >= self.least && enough).then_some(good)
    }
}

/// DS14 in a table: a share of the total, a change between two columns, quantity x unit price. Returns the place of the
/// table from which on the percentage columns were not compared.
fn columns(tables: &[Grid], numbers: &[Numbers], dot: bool, hints: &mut Hints) -> Result<Option<String>, QErr> {
    let mut left = WORK;
    for (table, values) in tables.iter().zip(numbers) {
        let Some(top) = table.first() else { continue };
        let mut heads = Vec::new();
        for c in &top.cells {
            heads.push(text::strip(&clean(text::slice(c, 0, Some(120)))?).to_lowercase());
        }
        let mut rows = Vec::new();
        for (r, cells) in table.iter().zip(values).skip(1) {
            let total = r.cells.iter().any(|c| re(&TOTAL_LABEL).is_ok_and(|p| p.is_match(text::strip(c.trim_matches(['*', ' '])))));
            rows.push((r, cells, total));
        }
        let find = |r: &'static StaticRe| heads.iter().position(|h| re(r).is_ok_and(|p| p.is_match(h)));
        if let (Some(q), Some(p), Some(a)) = (find(&QTY), find(&PRICE), find(&AMOUNT)) {
            let one = |x: &Quantity, y: &Quantity, z: &Quantity| {
                x.readings.iter().any(|x| y.readings.iter().any(|y| z.readings.iter().any(|z| (x.0 * y.0 - z.0).abs() < 1.0)))
            };
            let full: Vec<_> = rows
                .iter()
                .filter(|r| !r.2)
                .filter_map(|(r, c, _)| Some((r, c.get(q)?.as_ref()?, c.get(p)?.as_ref()?, c.get(a)?.as_ref()?)))
                .collect();
            let good = full.iter().filter(|(_, x, y, z)| one(x, y, z)).count();
            // most rows must follow the rule: a discount or tax column in between breaks it everywhere
            for (r, x, y, z) in full.iter().filter(|(_, x, y, z)| good * 2 >= full.len() && !one(x, y, z)) {
                let real = short(value(&x.digits, dot) * value(&y.digits, dot));
                hints.add("DS14", &r.loc, format!("{} x {} is {real}, {} is written", x.shown, y.shown, z.shown));
            }
        }
        // the percentages and the other numbers of a column, with their rows
        type Column<'a> = Vec<Option<&'a Quantity>>;
        let (mut shares, mut plains): (Vec<(usize, Column<'_>)>, Vec<Column<'_>>) = (Vec::new(), Vec::new());
        let body = rows.iter().filter(|r| !r.2).count();
        for col in 0..heads.len() {
            let in_head = heads.get(col).is_some_and(|h| h.contains('%'));
            let is_pct = |q: &Quantity| q.unit == "%" || q.open && in_head;
            let of = |pct: bool| -> Column<'_> {
                rows.iter().map(|r| r.1.get(col).and_then(Option::as_ref).filter(|q| is_pct(q) == pct)).collect()
            };
            let (pct, plain) = (of(true), of(false));
            if body >= 3 && pct.iter().zip(&rows).filter(|(q, r)| q.is_some() && !r.2).count() >= 3 {
                shares.push((col, pct));
            }
            if plain.iter().flatten().count() >= 2 {
                plains.push(plain);
            }
        }
        let last = rows.iter().rposition(|r| r.2);
        for (p, pct) in &shares {
            let mut best: Option<(usize, Way<'_>, bool)> = None;
            for (c, first) in plains.iter().enumerate() {
                if left == 0 {
                    return Ok(Some(top.loc.clone()));
                }
                left = left.saturating_sub(rows.len() / 16 + 1);
                if let Some((row, total)) = last.and_then(|n| Some((n, first.get(n).copied().flatten()?))) {
                    let list = (0..rows.len()).filter(|n| rows.get(*n).is_some_and(|r| !r.2));
                    let list = list.filter_map(|n| Some((n, pct.get(n).copied().flatten()?, first.get(n).copied().flatten()?, total)));
                    // a total row that says 100 % says that the column holds shares
                    let sure = pct.get(row).copied().flatten().is_some_and(|q| q.readings.iter().any(|r| r.0 == 100.0));
                    keep_best(&mut best, Way { rows: list.collect(), least: if sure { 2 } else { 3 }, sure }, &mut left);
                }
                for (_, second) in plains.iter().enumerate().filter(|(d, _)| *d != c) {
                    if left == 0 {
                        return Ok(Some(top.loc.clone()));
                    }
                    left = left.saturating_sub(rows.len() / 16 + 1);
                    let list = pct.iter().zip(first).zip(second).enumerate();
                    let list = list.filter_map(|(n, ((w, a), b))| Some((n, (*w)?, (*a)?, (*b)?)));
                    keep_best(&mut best, Way { rows: list.collect(), least: 3, sure: false }, &mut left);
                }
            }
            if let Some((_, way, is_change)) = best {
                for r in way.rows.iter().filter(|r| !Way::ok(r, is_change)) {
                    let (x, y) = (value(&r.2.digits, dot), value(&r.3.digits, dot));
                    let real = short(if is_change { (y - x) / x * 100.0 } else { share(x, y) });
                    let how = if is_change { format!("from {} to {}", r.2.digits, r.3.digits) } else { format!("{} of {}", r.2.digits, r.3.digits) };
                    let written = r.1.shown.trim_end_matches(['%', ' ']);
                    let loc = rows.get(r.0).map_or("", |r| r.0.loc.as_str());
                    hints.add("DS14", loc, format!("column {}: {how} is {real} %, {written} % is written", p + 1));
                }
            }
        }
    }
    Ok(None)
}

/// Keeps the reading that explains the most rows; of two alike, the later one.
fn keep_best<'a>(best: &mut Option<(usize, Way<'a>, bool)>, way: Way<'a>, left: &mut usize) {
    let mut found = None;
    for is_change in [false, true] {
        if let Some(good) = way.good(is_change, left).filter(|g| best.as_ref().is_none_or(|b| *g >= b.0) && found.is_none_or(|(f, _)| *g >= f)) {
            found = Some((good, is_change));
        }
    }
    if let Some((good, is_change)) = found {
        *best = Some((good, way, is_change));
    }
}

/// The hints, and one line for each part that was too large to compare.
pub(super) fn check(items: &[Item], tables: &[Grid], lang: &str, hints: &mut Hints) -> Result<Vec<String>, QErr> {
    let dot = lang == "vi";
    let mut texts = Vec::with_capacity(items.len());
    for item in items {
        texts.push(clean(&item.text)?);
    }
    let mut numbers: Vec<Numbers> = Vec::with_capacity(tables.len());
    for table in tables {
        let mut rows = Vec::with_capacity(table.len());
        for r in table {
            rows.push(r.cells.iter().map(|c| cell_number(c)).collect::<Result<Vec<_>, QErr>>()?);
        }
        numbers.push(rows);
    }
    let (told, facts) = repeated(items, &texts, tables, &numbers, hints)?;
    percentages(items, &texts, dot, hints)?;
    let table = columns(tables, &numbers, dot, hints)?;
    scales(items, &texts, told, hints)?;
    let mut notes = Vec::new();
    if let Some(loc) = facts {
        notes.push(format!("the labels and numbers from {loc} on (DS13): too many in one document"));
    }
    if let Some(loc) = table {
        notes.push(format!("the percentage columns from the table at {loc} on (DS14): too many columns and rows"));
    }
    Ok(notes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan(body: &str) -> Vec<String> {
        let d = qlib::fs::temp_dir("dn_").unwrap_or_default();
        let path = d.join("a.md");
        std::fs::write(&path, body).unwrap_or_default();
        let (items, extra) = super::super::load(&path.to_string_lossy()).unwrap_or_default();
        std::fs::remove_dir_all(&d).unwrap_or_default();
        let lang = super::super::guess_lang(&items).unwrap_or("en");
        let mut hints = Hints::default();
        let notes = check(&items, &extra.tables, lang, &mut hints).unwrap();
        assert_eq!(notes, Vec::<String>::new());
        hints.0.into_iter().map(|h| format!("{} {}: {}", h.code, h.loc, h.message)).collect()
    }

    /// Exactly these hints, each named by a part of its line.
    fn hits(body: &str, want: &[&str]) {
        let got = scan(body);
        assert_eq!(got.len(), want.len(), "{body}\n{got:#?}");
        for (g, w) in got.iter().zip(want) {
            assert!(g.contains(w), "{w}\n{got:#?}");
        }
    }

    const VI: &str = "# Tờ trình\n\n## Tóm tắt\nTổng chi phí 1.200 triệu đồng, vận hành 90 triệu mỗi năm.\n\n## Chi phí\n\
        | Khoản | Triệu đồng | Tỷ trọng |\n|---|---|---|\n| Kệ hàng | 600 | 50 % |\n| Xe nâng | 400 | 33,3 % |\n\
        | Đào tạo | 200 | 16,7 % |\n| Tổng | 1.200 | 100 % |\n\nChi phí đào tạo là 200 triệu.\n\n## Kết luận\n\
        Với tổng chi phí 1,2 tỷ đồng, dự án có lãi.\n";
    const JA: &str = "# 稟議書\n\n## 要旨\n総費用は1,200万円です。稼働率は92%でした。\n\n## 費用\n単位：万円\n\n\
        | 項目 | 金額 |\n|---|---|\n| 運送 | 700 |\n| 教育 | 500 |\n| 合計 | 1,200 |\n\n教育費は500万円です。\n\n## まとめ\n\
        総費用は約1,200万円、税込では1,320万円です。稼働率は92%です。\n";
    const EN: &str = "# Report\n\n## Summary\nThe total cost is $1.2 million. On-time delivery is 98.5%.\n\n## Costs\n\
        | Item | Cost (USD thousand) |\n|---|---|\n| Racks | 700 |\n| Training | 500 |\n| Total | 1,200 |\n\n\
        Training cost is $500,000.\n\n## Conclusion\nThe total cost of the project is $1.2 million; delivery is on time.\n";

    #[test]
    fn patterns_compile() {
        assert_eq!(qlib::re::force_all(&ALL), Vec::<String>::new());
    }

    #[test]
    fn reports_that_agree_stay_quiet() {
        for body in [VI, JA, EN] {
            hits(body, &[]);
        }
    }

    #[test]
    fn a_summary_against_a_table_and_a_conclusion() {
        hits(&VI.replace("Tổng chi phí 1.200", "Tổng chi phí 1.250"), &["DS13 L4: \"tổng chi phí\" is 1.250 triệu đồng here and 1.200 [triệu đồng] at row \"tổng\" L12"]);
        hits(&VI.replace("đào tạo là 200", "đào tạo là 250"), &["DS13 L14: \"chi phí đào tạo\" is 250 triệu here and 200"]);
        hits(&JA.replace("要旨\n総費用は1,200", "要旨\n総費用は1,500"), &["DS13 L4: \"総費用\" is 1,500万円 here and 1,200"]);
        hits(&JA.replace("教育費は500", "教育費は600"), &["DS13 L15: \"教育費\" is 600万円 here"]);
        hits(&JA.replace("稼働率は92%です", "稼働率は95%です"), &["DS13 L4: \"稼働率\" is 92% here and 95% at L18"]);
        hits(&EN.replace("is $1.2 million. On", "is $1.5 million. On"), &["DS13 L4: \"total cost\" is $1.5 million"]);
        hits(&EN.replace("cost is $500,000", "cost is $550,000"), &["DS13 L13: \"training cost\" is $550,000"]);
        // no table in between: one word that names the money is enough
        hits("# A\n\n## Tóm tắt\nĐề nghị duyệt vốn 1.200 triệu đồng.\n\n## Kết luận\nVới vốn 1.150 triệu đồng, dự án có lãi.\n",
            &["DS13 L4: \"vốn\" is 1.200 triệu đồng here and 1.150 triệu đồng at L7"]);
        hits("# A\n\n## Move\nPhase 1 moves 40 desks, phase 2 moves 45 desks, 85 desks in total.\n\n| Phase | Desks |\n|---|---|\n| 1 | 40 |\n| 2 | 40 |\n| Total | 80 |\n",
            &["DS13 L4: \"total desks\" is 85 desks here and 80 at row \"total\" L10"]);
    }

    #[test]
    fn a_unit_that_changes() {
        hits(&JA.replace("約1,200万円", "1,200千円"), &["DS15 L18: \"総費用\" is 1,200千円 here and 1,200 [金額]"]);
        hits("Doanh thu quý 1 là 1.250 triệu đồng.\n\nCùng kỳ, 1.250 tỷ đồng tiền hàng đã giao.\n", &["DS15 L3: 1.250 tỷ đồng here and 1.250 triệu đồng at L1"]);
        // round numbers meet by chance
        hits("Quỹ A có 100 triệu đồng.\n\nQuỹ B có 100 tỷ đồng.\n", &[]);
    }

    #[test]
    fn different_things_with_one_label() {
        for body in [
            // years, options, plan and actual, per month and per year, before and after
            "# A\n\n## Tóm tắt\nDoanh thu năm 2025 là 100 tỷ đồng.\n\n## Chi tiết\nDoanh thu năm 2026 là 120 tỷ đồng.\n",
            "# A\n\n## Tóm tắt\nChi phí bảo trì 180 triệu mỗi năm.\n\n## Chi tiết\nChi phí bảo trì 15 triệu mỗi tháng.\n",
            "# A\n\n## Summary\nThe average response time is 240 ms.\n\n## Details\nThe old average response time was 300 ms.\n",
            "# A\n\n## まとめ\n今期の売上高は120万円です。\n\n## 詳細\n前期の売上高は100万円です。\n",
            "# A\n\n## 概要\n費用は120万円です。\n\n## A案\n費用は120万円です。\n\n## B案\n費用は300万円です。\n",
            // the summary agrees with one of the options
            "# A\n\n## Summary\nThe total cost is $500.\n\n## Rent\nThe total cost is $500.\n\n## Buy\nThe total cost is $900.\n",
            // two sections of one kind, no summary
            "# A\n\n## 1\ntext\n\n## Basic\nThe total price is $500.\n\n## Extended\nThe total price is $900.\n",
            // the sum of a row, a limit, a step, a rounded value
            "# A\n\n## Summary\nOperating cost is $360.\n\n## Years\n| Item | 2027 | 2028 | 2029 |\n|---|---|---|---|\n| Operating cost | 100 | 120 | 140 |\n",
            "# A\n\n## Summary\nThe file size is at most 10 MB.\n\n## Details\nThe file size is 4 MB.\n",
            "# A\n\n## Tóm tắt\nTổng chi phí khoảng 1,2 tỷ đồng.\n\n## Chi tiết\nTổng chi phí là 1.248 triệu đồng.\n",
        ] {
            hits(body, &[]);
        }
    }

    #[test]
    fn percentages_of_two_numbers() {
        for good in [
            "Đạt 45/60 ca (75 %).",
            "Đạt 1.200 ca trên 1.250 ca (tỷ lệ 96 %).",
            "45 of 60 orders (75%).",
            "2 of 3 cases (67%), 1 of 3 cases (33%).",
            "60件中45件（75%）です。1,250件のうち1,200件が合格（合格率96%）。",
            "Giảm từ 12 phút xuống 7 phút (giảm 41,7 %).",
            "Chi phí từ 900 triệu lên 1,2 tỷ (tăng 33,3 %).",
            "It fell from 40 minutes to 30 minutes, down 25%.",
            "40分から30分へ25%短縮。12分から7分へ約42%短縮。",
            "Tăng 25 % từ 100 lên 125.",
            // a range, points, ratios of percentages, another unit
            "In ten tries, from 6 to 10 hits happened in 96.7% of the runs.",
            "MAE giảm từ 3,2426 xuống 3,2279 % giá.",
            "Tỷ lệ tăng từ 80 % lên 90 % (10 điểm).",
            "From 2 hours to 30 minutes (75%).",
            "Dùng 2,9 / 4 GB (77 %).",
            "Ngày 12/2026 (50 %) và 3/4/2026 (20 %).",
        ] {
            hits(good, &[]);
        }
        for (bad, want) in [
            ("Đạt 45/60 ca (70 %).", "DS14 L1: 45 of 60 is 75 %, 70 % is written"),
            ("Đạt 1.200 ca trên 1.250 ca (tỷ lệ 69 %).", "1.200 of 1.250 is 96 %, 69 % is written"),
            ("45 of 60 orders (57%).", "45 of 60 is 75 %"),
            ("60件中45件（70%）です。", "45 of 60 is 75 %"),
            ("Giảm từ 12 phút xuống 7 phút (giảm 58 %).", "from 12 to 7 is -41.7 %, 58 % is written"),
            ("It fell from 40 minutes to 30 minutes, down 20%.", "from 40 to 30 is -25 %"),
            ("40分から30分へ20%短縮。", "from 40 to 30 is -25 %"),
            ("Tăng 20 % từ 100 lên 125.", "from 100 to 125 is 25 %, 20 % is written"),
        ] {
            hits(bad, &[want]);
        }
    }

    /// Each line is a correct sentence whose percentage is not the ratio or the change of the two numbers beside it.
    #[test]
    fn percentages_of_something_else() {
        let vi = "Điểm hài lòng đạt 8/10 (tăng 20 % so với tháng 10).\nĐã họp 3/5 buổi (còn 40 %).\nĐã họp 3/5 buổi (40 % chưa họp).\n\
            Đạt 45/60 ca (kế hoạch 80 %).\nThanh toán đợt 1 ngày 15/3 (30 %), đợt 2 ngày 5/6 (70 %).\nHỗ trợ 24/7 (99,9 %).\n\
            Tiêu chí thiết kế 8/10 (trọng số 30 %).\nĐiểm thiết kế 8/10 (30 %).\nTỷ lệ mở thư 30/200 (cao hơn trung bình 3 %).\n\
            Kiểm 3/200 mẫu (sai số 5 %).\nGiao 2 đơn trong 3 ngày (60 % là đơn gấp).\nBước 2/5 (90 %) đang chạy.\n\
            Có 2 trong 3 bản (135 % và 137 %).\nDoanh thu tăng từ 100 lên 120 triệu đồng, biên lợi nhuận 30 %.\n\
            Doanh thu tăng từ 100 lên 120 triệu đồng (đạt 80 % kế hoạch).\nKhách từ 18 đến 25 tuổi tăng 40 %.\n\
            Đơn từ 10 đến 20 triệu (tăng 40 %) chiếm phần lớn.\nGiảm giá 20 % từ 5 đến 10 giờ.\n\
            Chi phí tăng từ 100 lên 120 triệu, giảm 5 % so với kế hoạch.\nDoanh thu tăng từ 2025 đến 2026 (12 %).";
        let en = "We closed 45 of 60 orders (up 5%).\nCompleted 45 of 60 tasks (25% remaining).\nCompleted 45 of 60 tasks (target 90%).\n\
            The survey covers 300 of 400 people (margin of error 5%).\nDesign 8/10 (weight 30%).\nSupport runs 24/7 (99.9%).\n\
            We fixed 30 of 200 issues (previous period 10%).\nWe passed 9 of 10 tests (20% in the last hour).\n\
            TLS 1.2/1.3 (95%) is required.\nRevenue rose from 100 to 120 million with a margin of 30%.\n\
            Revenue rose from 100 to 120 million (80% of plan).\nRevenue grew from 2025 to 2026 (12%).\nCustomers from 18 to 25 grew 40%.\n\
            Prices are cut 20% from 5 to 10 July.\nDiscounts rose for orders from 10 to 20 items (5%).\nThe count fell from 40 to 30, or 5% below the target.";
        let ja = "60件中45件（前月比5%増）です。\n200名中30名（目標10%）です。\n60件中45件（残り25%）です。\n100件中5件（誤差3%）です。\n\
            60件中45件が完了、15%は対応中です。\n40件中30件（うち海外10%）です。\n10件中8件（重み30%）です。\n\
            売上は100万円から120万円に増え、粗利率30%を確保しました。\n売上は100万円から120万円に増加（前年比5%増）しました。\n\
            8月から9月に20%増えました。\n20代から30代に人気があり、40%です。\n2025年から2026年に12%伸びました。";
        for body in vi.lines().chain(en.lines()).chain(ja.lines()) {
            hits(body, &[]);
        }
        for bad in [
            "Đạt 45/60 ca (đạt 70 %), thấp hơn tháng trước.",
            "Đã nộp 45 trên 60 hồ sơ, tức 70 %.",
            "We closed 45 of 60 orders, or 70%.",
            "They cut the average time per order from 40 to 30 minutes (35% less).",
            "60件中45件（合格率80%）でした。",
            "50人中10人が欠席（25%）です。",
            "売上は100万円から120万円に増加（25%増）しました。",
        ] {
            hits(bad, &["DS14 L1"]);
        }
    }

    /// A summary with the total of its sections, or with one of several subjects, is right; a conclusion with another
    /// total than the summary is not.
    #[test]
    fn a_total_of_the_sections() {
        let doc = |summary: &str, parts: &[(&str, &str)], end: &str| {
            let parts: String = parts.iter().map(|(h, s)| format!("## {h}\n{s}\n\n")).collect();
            format!("# T\n\n## {summary}\n\n{parts}{end}\n")
        };
        let vi = |end: &str| doc("Tóm tắt\nTổng chi phí là 300 triệu đồng.",
            &[("Dự án Hà Nội", "Tổng chi phí là 100 triệu đồng."), ("Dự án Đà Nẵng", "Tổng chi phí là 200 triệu đồng.")], end);
        let en = |end: &str| doc("Summary\nThe total cost is $300,000.",
            &[("Hanoi plant", "The total cost is $100,000."), ("Osaka plant", "The total cost is $200,000.")], end);
        let ja = |end: &str| doc("要旨\n総費用は300万円です。",
            &[("大阪工場", "総費用は100万円です。"), ("東京工場", "総費用は200万円です。")], end);
        for (body, same, other) in [
            (&vi as &dyn Fn(&str) -> String, "## Kết luận\nTổng chi phí là 300 triệu đồng.", "## Kết luận\nTổng chi phí là 350 triệu đồng."),
            (&en, "## Conclusion\nThe total cost is $300,000.", "## Conclusion\nThe total cost is $350,000."),
            (&ja, "## まとめ\n総費用は300万円です。", "## まとめ\n総費用は350万円です。"),
        ] {
            hits(&body(""), &[]);
            hits(&body(same), &[]);
            hits(&body(other), &["DS13 L13:"]);
        }
        let table = |rows: &str| format!("Đơn vị: triệu đồng\n\n| Khoản | Chi phí |\n|---|---|\n{rows}");
        for quiet in [
            // the totals stand in tables, below topics that have no name of their own
            doc("Tóm tắt\nTổng chi phí là 300 triệu đồng.", &[("Chi phí đầu tư", &table("| Máy | 60 |\n| Xe | 40 |\n| Tổng | 100 |")),
                ("Chi phí vận hành", &table("| Điện | 150 |\n| Dầu | 50 |\n| Tổng | 200 |"))], ""),
            // one number for each kind of order
            doc("Tóm tắt\nThời gian giao hàng là 2 ngày.", &[("Đơn thường", "Thời gian giao hàng là 5 ngày."), ("Đơn gấp", "Thời gian giao hàng là 1 ngày.")], ""),
            doc("Overview\nThe delivery time is 24 days.", &[("Fresh goods", "The delivery time is 9 days.")], ""),
            doc("概要\n総費用は500万円です。", &[("福岡支店", "総費用は300万円です。")], ""),
            // the title names both subjects
            doc("Tóm tắt\nThời gian giao hàng là 2 ngày.", &[("Kho Hà Nội", "Thời gian giao hàng là 5 ngày."), ("Kho Đà Nẵng", "Thời gian giao hàng là 1 ngày.")], "")
                .replace("# T\n", "# Kho Hà Nội và Kho Đà Nẵng\n"),
        ] {
            hits(&quiet, &[]);
        }
        for wrong in [
            doc("Tóm tắt\nThời gian xử lý là 3 ngày.", &[("Chi tiết", "Thời gian xử lý là 5 ngày.")], ""),
            doc("Executive summary\nThe total cost is $300,000.", &[("Cost breakdown", "The total cost is $350,000.")], ""),
            doc("概要\n総費用は300万円です。", &[("費用の内訳", "総費用は350万円です。")], ""),
            // the label or the title names the subject of the section
            doc("Summary\nThe crane rental cost is $30,000.", &[("Crane rental", "The crane rental cost is $35,000.")], ""),
            doc("Tóm tắt\nThời gian xử lý là 3 ngày.", &[("Kho Hà Nội", "Thời gian xử lý là 5 ngày.")], "").replace("# T\n", "# Kho Hà Nội\n"),
        ] {
            hits(&wrong, &["DS13 L4:"]);
        }
    }

    fn notes(body: &str) -> Vec<String> {
        let items: Vec<Item> = body.lines().filter(|l| !l.is_empty()).enumerate()
            .map(|(i, l)| Item { text: l.to_owned(), loc: format!("L{}", i + 1), table: l.starts_with('|'), ..Item::default() }).collect();
        let tables = super::super::checks::markdown_tables(&items);
        check(&items, &tables, "vi", &mut Hints::default()).unwrap()
    }

    /// Texts that took from many seconds to minutes when every number was compared with every other one. The limit is
    /// far above the time they need, so that a slow machine does not fail.
    #[test]
    fn long_texts_stay_fast() {
        let table = |cell: &dyn Fn(usize, usize) -> String, width: usize, height: usize| -> String {
            (0..=height).map(|r| format!("|{}|\n", (0..width).map(|c| cell(r, c)).collect::<Vec<_>>().join("|"))).collect()
        };
        let long = [
            "chi phí thuê xe là 100 triệu đồng, ".repeat(1000),
            "từ 1 ".repeat(1500),
            (0..2500).map(|i| format!("{} ", i * 7 % 1000)).collect(),
            "1".repeat(100_000),
            "[ * ".repeat(8000),
            (0..3000).map(|i| format!("chi phí thuê xe số {} là {i} triệu đồng\n", i % 100)).collect(),
            table(&|r, c| format!("{}%", (r * 7 + c * 13) % 100), 40, 80),
        ];
        let start = std::time::Instant::now();
        for body in &long {
            assert_eq!(notes(body), Vec::<String>::new(), "{}", clip(body, 60).unwrap());
        }
        // more pairs than one document may cost: the note names the place
        let wide = table(&|r, c| if c % 2 == 0 { format!("{}%", (r * 7 + c * 13) % 100) } else { format!("{}", (r * 31 + c * 17) % 1000) }, 60, 60);
        assert!(notes(&wide).iter().any(|n| n.contains("the table at L1 on (DS14)")));
        let numbers: String = (0..1500).map(|i| format!("Tổng chi phí thuê là {i} triệu đồng\n")).collect();
        let body = numbers.clone() + "## Kết luận\n";
        let mut items: Vec<Item> = body.lines().chain(numbers.lines()).enumerate()
            .map(|(i, l)| Item { text: l.to_owned(), loc: format!("L{}", i + 1), ..Item::default() }).collect();
        if let Some(i) = items.get_mut(1500) {
            (i.heading, i.level, i.text) = (true, 2, "Kết luận".to_owned());
        }
        assert!(check(&items, &[], "vi", &mut Hints::default()).unwrap().iter().any(|n| n.contains("(DS13)")));
        assert!(start.elapsed().as_secs() < 60, "{:?}", start.elapsed());
    }

    #[test]
    fn columns_that_follow_from_others() {
        hits(&VI.replace("| 200 | 16,7 %", "| 200 | 17,6 %"), &["DS14 L11: column 3: 200 of 1.200 is 16.7 %, 17,6 % is written"]);
        let price = "| Item | Quantity | Unit price | Amount |\n|---|---|---|---|\n| A | 12 | 1,500 | 18,000 |\n| B | 5 | 2,000 | 10,000 |\n";
        hits(price, &[]);
        hits(&price.replace("10,000", "11,000"), &["DS14 L4: 5 x 2,000 is 10000, 11,000 is written"]);
        let change = "| Metric | Before | After | Change |\n|---|---|---|---|\n| Orders | 400 | 520 | 30% |\n| Errors | 50 | 7 | -86% |\n\
            | Minutes | 12 | 7 | -41.7% |\n| Returns | 40 | 36 | -10% |\n";
        hits(change, &[]);
        hits(&change.replace("-10%", "-15%"), &["DS14 L6: column 4: from 40 to 36 is -10 %, 15 % is written"]);
        // percentages that have nothing to do with the columns beside them
        hits("| Name | Runs | Uptime |\n|---|---|---|\n| a | 10 | 99% |\n| b | 20 | 98% |\n| c | 30 | 97% |\n", &[]);
    }
}
