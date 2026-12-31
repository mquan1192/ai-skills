//! Candidate terms that no capital letter shows: Japanese compounds of kanji (`出荷指示`, `在庫サーバー`) and repeated
//! Vietnamese phrases of two to four syllables (`tồn kho tối thiểu`). Counts only; a person chooses the terms.

use super::re;
use qlib::err::QErr;
use qlib::re_static;
use qlib::re::StaticRe;
use std::collections::{HashMap, HashSet};

// a run after a digit starts with a counter: 2日分, 5営業日; a run before さん is a name
re_static!(JA_RUN, r"(?<![0-9０-９一-鿿々〆ァ-ヺー])([一-鿿々〆ァ-ヺー]{2,})(?!さん|さま|くん)([きりみちけげ]?)");
re_static!(KANA_ONLY, r"^[ァ-ヺー]+$");
re_static!(JA_COUNT, r"^[一二三四五六七八九十百千万億]+.$");
re_static!(VI_MARK, "[ăâđêôơưàáảãạằắẳẵặầấẩẫậèéẻẽẹềếểễệìíỉĩịòóỏõọồốổỗộờớởỡợùúủũụừứửữựỳýỷỹỵ]");
re_static!(LINK_TARGET, r"\]\([^)]*\)");

/// General words: not the name of a thing of a product or a field.
const JA_STOP: &str = "場合 必要 可能 以上 以下 以外 以内 以前 以降 以後 今回 前回 次回 本日 今日 明日 昨日 同様 同時 一部 全部 \
全体 各種 自分 相手 自身 一方 他方 通常 基本 基本的 具体的 一般 一般的 部分 複数 最初 最後 最新 最大 最小 現在 時点 時間 方法 関係 \
問題 意味 説明 注意 参照 確認 使用 利用 実行 実施 対応 対象 内容 理由 目的 結果 状態 種類 程度 上記 下記 前述 後述 左記 右記 記載 \
指定 適切 重要 簡単 十分 大切 直接 間接 次第 途中 直前 直後 事前 事後 当日 翌日 前日 毎日 毎回 今後 従来 特定 該当 関連 不要 不明 \
存在 発生 開始 終了 何度 一度 一番 一覧 検討 連絡 残念 無事 当方 弊社 御社 貴社 皆様 各位 例外 不足 増加 減少 変更 追加 削除 項目 \
依頼 承知 了解 午前 午後 平日 土曜日 日曜日 月曜日 火曜日 水曜日 木曜日 金曜日";

/// A phrase that holds one of these is no term.
const VI_STOP: &str = "và của là có được cho các những một khi thì mà để với trên dưới từ đến tại theo về như nếu không đã đang sẽ \
này đó kia nào gì ai đây vào ra lên xuống lại cũng vẫn chỉ rất hơn hay hoặc nhưng vì do bởi nên phải cần bị mỗi mọi từng cả tất nhiều \
ít vài mấy hai ba bốn trong ngoài rồi chưa còn cùng hãy xin bạn anh chị em tôi mình ta họ nó đều qua giữa thế vậy ở ấy cứ đủ rằng đấy \
nhé ạ ngay luôn khác bằng muốn vừa kèm gồm";

/// A term neither begins nor ends with one of these.
const VI_EDGE: &str = "xem dùng thêm mới cũ sau trước chạy ghi đọc tự gọi mở số việc cách phần nhất lần làm nằm giữ bỏ hỏi sửa in \
biết thấy hết riêng chính đúng sai năm tháng ngày giờ phút dòng nêu gây cài bật tắt thiếu tải";

const VI_GENERAL: &str = "thông tin|nội dung|chi tiết|ví dụ|trường hợp|thời gian|tối đa|tối thiểu|trả lời|thay đổi|ban đầu|hoàn toàn|\
tương ứng|bình thường|đầy đủ|liên quan|kết quả|vấn đề|cụ thể|im lặng|hiện tại|lần đầu|sử dụng|thực hiện|bắt đầu|kết thúc|tiếp theo|\
bao gồm|đồng thời|tuy nhiên|ngoài ra|đặc biệt|quan trọng|cần thiết|toàn bộ|lý do|tác dụng|cố ý|cố tình|liệt kê|thử lại|giống nhau|\
khác nhau|lẫn nhau|đầu tiên|cuối cùng|thứ hai|thứ ba|thứ tư|thứ năm|thứ sáu|thứ bảy|chủ nhật|hôm nay|ngày mai|hôm qua";

/// Every pattern of this file, for the `force_all` test (R-3).
pub(super) fn statics() -> Vec<&'static StaticRe> {
    vec![&JA_RUN, &KANA_ONLY, &JA_COUNT, &VI_MARK, &LINK_TARGET]
}

type Counts = HashMap<String, usize>;

/// Leave out the short form of a longer candidate that is found as often: only the longest form is a term.
fn longest(counts: &Counts, inside: impl Fn(&str) -> Vec<String>) -> Counts {
    let mut in_longer: HashMap<String, usize> = HashMap::new();
    for (long, n) in counts {
        for part in inside(long) {
            let slot = in_longer.entry(part).or_insert(0);
            *slot = (*slot).max(*n);
        }
    }
    let kept = counts.iter().filter(|(k, n)| in_longer.get(*k).is_none_or(|m| m < n));
    kept.map(|(k, n)| (k.clone(), *n)).collect()
}

/// Runs of kanji, or of kanji and katakana. Katakana alone has its own pattern in the parent module.
pub(super) fn japanese(prose: &str) -> Result<Counts, QErr> {
    let stop: HashSet<&str> = JA_STOP.split_whitespace().collect();
    let mut runs: Counts = HashMap::new();
    for m in re(&JA_RUN)?.find_iter(prose) {
        if re(&KANA_ONLY)?.is_match(m.group_str(1)) {
            continue;
        }
        let mut run: Vec<char> = m.group_str(1).chars().collect();
        if run.len() >= 3 && !m.group_str(2).is_empty() {
            // 箇条書き: the ending belongs to the word
            run.extend(m.group_str(2).chars());
        }
        while run.len() > 2 && run.last().is_some_and(|c| "時後前中内等毎".contains(*c)) {
            run.pop();
        }
        while run.len() > 2 && run.first().is_some_and(|c| "各毎ー".contains(*c)) {
            run.remove(0);
        }
        let run: String = run.into_iter().collect();
        if !stop.contains(run.as_str()) && !re(&JA_COUNT)?.is_match(&run) {
            *runs.entry(run).or_insert(0) += 1;
        }
    }
    let parts = |long: &str| -> Vec<String> {
        let c: Vec<char> = long.chars().take(20).collect();
        let all = (0..c.len()).flat_map(|a| (a + 2..=c.len()).map(move |b| (a, b))).filter(|(a, b)| b - a < c.len());
        all.filter_map(|(a, b)| c.get(a..b).map(|s| s.iter().collect())).collect()
    };
    // 在庫 is counted in 在庫管理 too
    let mut total = runs.clone();
    for (long, n) in &runs {
        for part in parts(long).into_iter().collect::<HashSet<_>>() {
            if let Some(t) = total.get_mut(&part) {
                *t += n;
            }
        }
    }
    Ok(longest(&total, parts))
}

/// Phrases of two to four syllables without a function word. Phrases of five are counted too: a piece of one is no
/// term when it never stands without it.
pub(super) fn vietnamese(prose: &str, minimum: usize) -> Result<Counts, QErr> {
    let stop: HashSet<&str> = VI_STOP.split_whitespace().collect();
    let edge: HashSet<&str> = VI_EDGE.split_whitespace().collect();
    let general: HashSet<&str> = VI_GENERAL.split('|').collect();
    let text = re(&LINK_TARGET)?.sub_fn(prose, 0, |_| "|".to_owned());
    let mark = re(&VI_MARK)?;
    let mut counts: Counts = HashMap::new();
    let text = qlib::text::nfc(&text).to_lowercase();
    // a term does not reach over a mark, a digit or the end of a line
    for piece in text.split(|c: char| c == '\n' || !(c.is_alphabetic() || c.is_whitespace())) {
        let words: Vec<&str> = piece.split_whitespace().collect();
        for n in 2..=5 {
            for w in words.windows(n) {
                let ends = [w.first(), w.last()];
                if w.iter().any(|x| stop.contains(x)) || ends.iter().flatten().any(|x| edge.contains(**x)) {
                    continue;
                }
                let phrase = w.join(" ");
                if !general.contains(phrase.as_str()) && mark.is_match(&phrase) {
                    *counts.entry(phrase).or_insert(0) += 1;
                }
            }
        }
    }
    counts.retain(|_, n| *n >= minimum);
    let mut kept = longest(&counts, |long| {
        let w: Vec<&str> = long.split(' ').collect();
        (2..w.len()).flat_map(|n| w.windows(n).map(|x| x.join(" ")).collect::<Vec<_>>()).collect()
    });
    kept.retain(|k, _| k.split(' ').count() < 5);
    Ok(kept)
}
