//! `q write transcript-check`: each rule on a wrong and on a correct transcript, the forms, the compact file,
//! `batch` and `quotes`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use common::{Tmp, json, rules};
use std::fmt::Write as _;

/// `transcript-check` on one text with options.
fn run(text: &str, args: &[&str]) -> (i32, String) {
    let tmp = Tmp::new();
    let path = tmp.write("t.txt", text);
    let mut argv = vec!["transcript-check", path.as_str()];
    argv.extend_from_slice(args);
    let (out, err, code) = common::run(&argv);
    (code, out + &err)
}

fn codes(text: &str, args: &[&str]) -> String {
    rules(&run(text, args).1).into_iter().collect::<Vec<_>>().join(",")
}

/// `start -- end: text` for each row.
fn sherpa(rows: &[(f64, f64, &str)]) -> String {
    rows.iter().fold(String::new(), |mut s, (a, b, t)| {
        writeln!(s, "{a:.3} -- {b:.3}: {t}").unwrap();
        s
    })
}

/// PCM16 mono WAV of 8 kHz: a tone where `loud` says so, faint noise elsewhere.
fn wav(seconds: f64, loud: &[(f64, f64)]) -> Vec<u8> {
    let rate = 8000u32;
    let n = (seconds * f64::from(rate)) as u32;
    let mut b = Vec::new();
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + n * 2).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&rate.to_le_bytes());
    b.extend_from_slice(&(rate * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&(n * 2).to_le_bytes());
    for i in 0..n {
        let t = f64::from(i) / f64::from(rate);
        let level = if loud.iter().any(|(a, z)| t >= *a && t < *z) { 8000.0 } else { 20.0 };
        b.extend_from_slice(&((level * (t * 1500.0).sin()) as i16).to_le_bytes());
    }
    b
}

const VI: &str = "Chúng ta họp về hệ thống quản lý kho.";
const JA: &str = "本日は在庫一覧の画面について確認します。";
const EN: &str = "We ran the export tests again last week.";

/// A correct meeting in three languages: no rule may speak.
fn good() -> String {
    sherpa(&[
        (0.5, 3.4, VI),
        (4.0, 7.2, JA),
        (7.9, 10.8, EN),
        (11.4, 14.9, "Phần nhập kho còn mười hai lỗi chưa sửa."),
        (15.3, 18.6, "目標は二秒以内です、よろしくお願いします。"),
        (19.0, 21.9, "Vâng, tôi sẽ sửa xong trước thứ sáu."),
    ])
}

#[test]
fn test_correct_meeting_has_no_finding() {
    let tmp = Tmp::new();
    let audio = tmp.write("a.wav", wav(23.0, &[(0.5, 3.4), (4.0, 7.2), (7.9, 10.8), (11.4, 14.9), (15.3, 18.6), (19.0, 21.9)]));
    let (code, out) = run(&good(), &["--lang", "vi,ja,en", "--audio", &audio]);
    assert_eq!((code, rules(&out).len()), (0, 0), "{out}");
    assert!(out.starts_with("transcript_check: sherpa-onnx text, 6 segments, 00:23, no speaker labels; 0 FAIL, 0 CHECK"), "{out}");
    assert!(out.contains("NOTE no program can tell"), "{out}");
}

#[test]
fn test_every_form_gives_the_same_two_segments() {
    let forms = [
        ("SRT", "1\n00:00:01,000 --> 00:00:04,000\n[SPEAKER_00]: Xin chào mọi người.\n\n2\n00:00:05,000 --> 00:00:08,500\n[SPEAKER_01]: 佐藤です。\n"),
        ("SRT", "\u{feff}1\r\n00:00:01,000 --> 00:00:04,000\r\nSPEAKER_00: Xin chào\r\nmọi người.\r\n2\r\n00:00:05,000 --> 00:00:08,500\r\nSPEAKER_01: 佐藤です。\r\n"),
        ("WebVTT", "WEBVTT\n\n00:01.000 --> 00:04.000\n<v SPEAKER_00>Xin chào mọi người.\n\n00:05.000 --> 00:08.500\n<v SPEAKER_01>佐藤です。</v>\n"),
        ("sherpa-onnx text", "1.000 -- 4.000: speaker_00: Xin chào mọi người.\n5.000 -- 8.500: speaker_01: 佐藤です。\n"),
        ("whisper.cpp text", "\n[00:00:01.000 --> 00:00:04.000]   (speaker 0) Xin chào mọi người.\n[00:00:05.000 --> 00:00:08.500]  (speaker 1) 佐藤です。\n"),
        ("plain", "[00:01] Lan: Xin chào mọi người.\n[00:05] Sato: 佐藤です。\n"),
        ("whisper JSON", r#"{"text":"", "language":"vi", "segments":[{"id":0,"start":1.0,"end":4.0,"text":" Xin chào mọi người.","speaker":"SPEAKER_00","avg_logprob":-0.2},{"start":5.0,"end":8.5,"text":"佐藤です。","speaker":"SPEAKER_01"}]}"#),
        ("whisper JSON", "{\"start\":1.0,\"end\":4.0,\"text\":\"Xin chào mọi người.\",\"speaker\":\"A\"}\n{\"start\":5.0,\"end\":8.5,\"text\":\"佐藤です。\",\"speaker\":\"B\"}\n"),
        ("whisper.cpp JSON", r#"{"result":{"language":"vi"},"transcription":[{"timestamps":{"from":"00:00:01,000","to":"00:00:04,000"},"offsets":{"from":1000,"to":4000},"text":" Xin chào mọi người.","speaker":"0"},{"offsets":{"from":5000,"to":8500},"text":"佐藤です。","speaker":"1"}]}"#),
    ];
    for (form, text) in forms {
        let (code, out) = run(text, &["--json", "--speakers", "2"]);
        assert_eq!(code, 0, "{form}: {out}");
        let v = json(&out);
        assert_eq!(v["form"].as_str(), Some(form), "{out}");
        assert_eq!(v["segments"].as_i64(), Some(2), "{form}: {out}");
        assert_eq!(v["speakers"].as_array().unwrap().len(), 2, "{form}: {out}");
        assert_eq!(v["findings"].as_array().unwrap().len(), 0, "{form}: {out}");
        assert!(["8.5", "5.0", "5"].contains(&qlib::pyjson::dumps(&v["seconds"], qlib::pyjson::Opts::utf8()).as_str()), "{form}: {out}");
    }
}

#[test]
fn test_whisper_cpp_json_with_letters_cut_in_two() {
    // `-ojf` writes each token on its own, also the halves of one letter
    let mut raw = br#"{"transcription":[{"offsets":{"from":0,"to":4000},"text":" Kho "#.to_vec();
    raw.extend_from_slice("đã kiểm xong, 在庫です。".as_bytes());
    raw.extend_from_slice(b"\",\"tokens\":[{\"text\":\"[_BEG_]\",\"p\":0.01},{\"text\":\" Kho\",\"p\":0.9},{\"text\":\"\xe1\xbb\",\"p\":0.2},{\"text\":\"\x83\",\"p\":0.2}]}]}");
    let tmp = Tmp::new();
    let path = tmp.write("t.json", raw);
    let (out, err, code) = common::run(&["transcript-check", &path]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("CHECK TC06 [00:00] mean probability 0.43: 'Kho đã kiểm xong, 在庫です。'"), "{out}");
}

#[test]
fn test_nothing_to_read_is_an_error() {
    for (text, why) in [
        ("", "the file is empty"),
        ("  \n", "the file is empty"),
        ("Creating recognizer ...\nStarted\n", "no line with a time"),
        ("1\n00:00:01,000 --> 00:00:04,000\n\n", "no line with a time"),
        ("{\"segments\": [{\"start\": 1.0, \"te", "not valid JSON"),
        ("{\"text\": \"abc\"}", "texts without times"),
        ("{\"model\": \"abc\"}", "JSON without `transcription`"),
        ("{\"segments\": []}", "no line with a time"),
    ] {
        let (code, out) = run(text, &[]);
        assert_eq!(code, 2, "{text:?}: {out}");
        assert!(out.contains(why) && out.contains("cannot read"), "{text:?}: {out}");
    }
    let (_, err, code) = common::run(&["transcript-check", "no-such-file.srt"]);
    assert_eq!(code, 2, "{err}");
}

#[test]
fn test_tc01_loops() {
    let again = |n: usize, t: &str| sherpa(&(0..n).map(|i| (i as f64 * 3.0, i as f64 * 3.0 + 2.9, t)).collect::<Vec<_>>());
    for (text, want) in [
        (again(3, VI), "CHECK TC01 [00:00] 3 times in a row: 'chúng ta họp về hệ thống quản lý kho'"),
        (again(5, VI), "FAIL TC01"),
        (again(5, JA), "FAIL TC01"),
        (again(6, EN), "FAIL TC01"),
        (sherpa(&[(0.0, 9.0, "Tôi cũng cần có cơ hội sử dụng sử dụng sử dụng sử dụng sử dụng sử dụng trước thứ năm.")]), "FAIL TC01"),
        (sherpa(&[(0.0, 9.0, "はい、そうですねそうですねそうですねそうですねそうですね、次に進みます。")]), "FAIL TC01"),
    ] {
        let (_, out) = run(&text, &[]);
        assert!(out.contains(want), "{want}: {out}");
        assert_eq!(out.matches("TC01").count(), 1, "one line for one loop: {out}");
    }
    // people do repeat short answers, and say a sentence twice
    for text in [
        sherpa(&[(0.0, 1.0, "Vâng."), (1.5, 2.5, "Vâng."), (3.0, 4.0, "Vâng."), (4.5, 5.5, "Vâng, vâng, vâng.")]),
        sherpa(&[(0.0, 1.0, "はい。"), (1.5, 2.5, "はい。"), (3.0, 4.0, "はい、はい。")]),
        again(2, VI),
        sherpa(&[(0.0, 6.0, "No, no, no, no, that is not what I said about the export.")]),
    ] {
        assert_eq!(codes(&text, &[]), "", "{text}");
    }
}

#[test]
fn test_tc02_text_over_silence() {
    let tmp = Tmp::new();
    let audio = tmp.write("a.wav", wav(30.0, &[(0.0, 9.0), (20.0, 29.5)]));
    let rows = [(0.2, 4.0, VI), (4.5, 8.8, JA), (11.0, 14.0, "Hẹn gặp lại các bạn trong những video tiếp theo."), (20.2, 24.0, EN), (24.5, 29.0, VI)];
    let (code, out) = run(&sherpa(&rows), &["--audio", &audio]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("FAIL TC02 [00:11] text over silence"), "{out}");
    assert_eq!(out.matches("TC02").count(), 1, "{out}");
    // the same text where something can be heard
    let audio = tmp.write("b.wav", wav(30.0, &[(0.0, 9.0), (11.0, 14.0), (20.0, 29.5)]));
    let (code, out) = run(&sherpa(&rows), &["--audio", &audio]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("TC02"), "{out}");
}

#[test]
fn test_tc03_phrases_that_engines_invent() {
    for t in [
        "ご視聴ありがとうございました",
        "チャンネル登録をお願いいたします。",
        "Thank you for watching!",
        "Subtitles by the Amara.org community",
        "Hãy subscribe cho kênh để không bỏ lỡ những video hấp dẫn",
        "Cảm ơn các bạn đã theo dõi.",
    ] {
        assert_eq!(codes(&sherpa(&[(0.0, 4.0, t)]), &[]), "TC03", "{t}");
    }
    for t in ["ありがとうございました。失礼いたします。", "Thank you, see you on Thursday.", "Cảm ơn mọi người, cuộc họp kết thúc.", "Đăng ký tài khoản mới cho nhân viên kho."] {
        assert_eq!(codes(&sherpa(&[(0.0, 4.0, t)]), &[]), "", "{t}");
    }
}

#[test]
fn test_tc04_sound_without_text() {
    let tmp = Tmp::new();
    let rows = [(0.2, 3.8, VI), (16.0, 19.5, JA)];
    let audio = tmp.write("a.wav", wav(30.0, &[(0.0, 4.0), (6.0, 14.0), (16.0, 20.0)]));
    let (_, out) = run(&sherpa(&rows), &["--audio", &audio]);
    assert!(out.contains("CHECK TC04 [00:03] 8 s of sound without text, 00:03 to 00:16"), "{out}");
    // a silent pause and a silent end are no loss
    let audio = tmp.write("b.wav", wav(90.0, &[(0.0, 4.0), (16.0, 20.0)]));
    assert_eq!(codes(&sherpa(&rows), &["--audio", &audio]), "");
    // without a recording only a long hole is named
    assert_eq!(codes(&sherpa(&rows), &[]), "");
    assert_eq!(codes(&sherpa(&[(0.2, 3.8, VI), (40.0, 43.5, JA)]), &[]), "TC04");
}

#[test]
fn test_tc05_pace() {
    let long = "chúng ta họp về hệ thống quản lý kho và phần nhập kho còn mười hai lỗi chưa sửa";
    assert!(run(&sherpa(&[(0.0, 2.0, long)]), &[]).1.contains("CHECK TC05"));
    assert!(run(&sherpa(&[(0.0, 0.8, long)]), &[]).1.contains("FAIL TC05"));
    assert_eq!(codes(&sherpa(&[(0.0, 3.0, long)]), &[]), "");
    assert_eq!(codes(&sherpa(&[(0.0, 1.0, "本日は在庫一覧の画面について確認します")]), &[]), "TC05");
    assert_eq!(codes(&sherpa(&[(0.0, 2.0, "本日は在庫一覧の画面について確認します")]), &[]), "");
    assert_eq!(codes(&sherpa(&[(0.0, 1.0, "we ran the export tests again last week")]), &[]), "TC05");
    // much less text than the rest of the file has
    let mut rows: Vec<(f64, f64, &str)> = (0..8).map(|i| (f64::from(i) * 5.0, f64::from(i) * 5.0 + 3.0, [VI, EN, "Kho hàng mở cửa lúc tám giờ sáng."][i as usize % 3])).collect();
    assert_eq!(codes(&sherpa(&rows), &[]), "");
    rows.push((41.0, 61.0, "Ai sẽ làm việc kiểm kê? Tốt, để sang tháng ba nhé."));
    let (_, out) = run(&sherpa(&rows), &[]);
    assert!(out.contains("CHECK TC05 [00:41] only 12 words or characters for 20 s of voice"), "{out}");
}

#[test]
fn test_tc06_low_confidence() {
    let seg = |rest: &str| format!(r#"{{"segments":[{{"start":0,"end":3,"text":"Kho đã kiểm xong rồi nhé",{rest}}}]}}"#);
    for (rest, want) in [
        (r#""avg_logprob":-1.3,"no_speech_prob":0.1,"compression_ratio":1.2"#, "TC06"),
        (r#""avg_logprob":-0.3,"no_speech_prob":0.8,"compression_ratio":1.2"#, "TC06"),
        (r#""avg_logprob":-0.3,"no_speech_prob":0.1,"compression_ratio":2.9"#, "TC06"),
        (r#""words":[{"word":"Kho","score":0.3},{"word":"đã","score":0.4}]"#, "TC06"),
        (r#""avg_logprob":-0.3,"no_speech_prob":0.1,"compression_ratio":1.2,"words":[{"probability":0.9}]"#, ""),
        (r#""avg_logprob":NaN"#, ""),
    ] {
        assert_eq!(codes(&seg(rest), &[]), want, "{rest}");
    }
}

#[test]
fn test_tc07_times() {
    let tmp = Tmp::new();
    let audio = tmp.write("a.wav", wav(20.0, &[(0.0, 19.0)]));
    for (rows, level, what) in [
        (vec![(5.0, 8.0, VI), (1.0, 4.0, JA)], "FAIL", "times go back"),
        (vec![(5.0, 3.0, VI)], "FAIL", "ends before it starts"),
        (vec![(0.0, 6.0, VI), (3.0, 8.0, JA)], "CHECK", "overlaps the segment before it by 3.0 s"),
        (vec![(0.0, 6.0, VI), (25.0, 28.0, JA)], "FAIL", "starts after the end of the recording"),
        (vec![(0.0, 6.0, VI), (16.0, 26.0, JA)], "CHECK", "runs past the end of the recording"),
    ] {
        let (_, out) = run(&sherpa(&rows), &["--audio", &audio]);
        assert!(out.contains(what) && out.contains(&format!("{level} TC07")), "{what}: {out}");
    }
    // two people may speak at once, and a half second is the grain of the engines
    let two = "0.000 -- 6.000: speaker_00: Chúng ta họp về kho hàng hôm nay.\n4.000 -- 8.000: speaker_01: Vâng, tôi nghe rõ rồi chị.\n";
    assert_eq!(codes(two, &[]), "");
    assert_eq!(codes(&sherpa(&[(0.0, 4.0, VI), (3.6, 8.0, JA)]), &[]), "");
}

#[test]
fn test_tc08_script_of_another_language() {
    for (t, langs, want) in [
        ("Chúng ta họp 감사합니다 về kho.", "vi,ja", "TC08"),
        ("Спасибо за внимание, до свидания.", "vi,en", "TC08"),
        ("今天我们说这个问题。", "ja", "TC08"),
        ("本日の会議を始めます。", "vi", "TC08"),
        // Vietnamese that an engine took for Chinese, in a meeting with Japanese
        ("我覺得我笨了。", "vi,ja", ""),
        ("业态特点。", "vi,ja", "TC08"),
        ("那都别在那。", "vi,ja", "TC08"),
        ("係咪？係。", "vi,ja", "TC08"),
        ("関係者に係長が説明した。", "vi,ja", ""),
        ("Phần nhập kho đã xong rồi.", "ja,en", "TC08"),
        ("本日の会議を始めます。", "vi,ja", ""),
        ("今天我们说这个问题。", "zh", ""),
        ("Điện trở 5 Ω, góc α.", "vi", ""),
        ("Résumé and naïve café", "en", ""),
        ("Спасибо за внимание.", "", ""),
    ] {
        let args: Vec<&str> = if langs.is_empty() { vec![] } else { vec!["--lang", langs] };
        assert_eq!(codes(&sherpa(&[(0.0, 4.0, t)]), &args), want, "{t} ({langs})");
    }
    assert_eq!(run(&good(), &["--lang", "tiếng"]).0, 2);
}

#[test]
fn test_tc09_two_languages_in_one_segment() {
    for (t, want) in [
        ("sẽ làm dự kiến mất hai tuần. データ移行のテストは田中さんが担当します。", "vi and ja in one segment"),
        ("Hi everyone, this is the testing team. Việc đầu tiên là lịch phát hành.", "vi and en in one segment"),
        ("We checked the list and this is fine. ありがとうございました。", "ja and en in one segment"),
        // names, terms and a borrowed word are no second language
        ("Emma chạy test case cho module Export, anh Sato xem ダム nhé.", ""),
        ("API の response が遅いので、cache を確認します。", ""),
        ("Mr. Tuấn and the team will move to Bình Dương.", ""),
    ] {
        let (_, out) = run(&sherpa(&[(0.0, 9.0, t)]), &[]);
        assert_eq!(out.contains("in one segment"), !want.is_empty(), "{t}: {out}");
        assert!(out.contains(want), "{t}: {out}");
    }
}

#[test]
fn test_tc09_a_voice_that_changes_its_language() {
    let vi = |n: usize| (0..n).map(|i| format!("[00:{:02}] Minh: Phần {} chưa kiểm xong, tôi sẽ sửa.\n", i * 5, ["kho", "xuất", "nhập", "in"][i % 4])).collect::<String>();
    let ja = "[00:40] Minh: データ移行のテストは田中さんが担当します。\n[00:46] Sato: はい、わかりました。\n";
    let (_, out) = run(&(vi(4) + ja), &[]);
    assert!(out.contains("CHECK TC09 [00:40] Minh speaks ja here and vi elsewhere"), "{out}");
    assert!(!out.contains("[00:46]"), "{out}");
    // too few to know, or somebody who speaks both
    assert!(!run(&(vi(2) + ja), &[]).1.contains("elsewhere"));
    let both = vi(4) + ja + "[00:50] Minh: 来週までに確認しておきます。\n";
    assert!(!run(&both, &[]).1.contains("elsewhere"));
}

#[test]
fn test_tc09_vietnamese_written_as_chinese() {
    let vi = |n: usize| (0..n).map(|i| format!("[00:{:02}] Minh: Phần {} chưa kiểm xong, tôi sẽ sửa.\n", i * 5, ["kho", "xuất", "nhập", "in"][i % 4])).collect::<String>();
    let han = "[00:40] Minh: 我覺得我笨了。\n[00:44] Minh: 大家都。\n[00:48] Sato: 了解。\n";
    let (_, out) = run(&(vi(4) + han), &["--lang", "vi,ja"]);
    assert!(out.contains("CHECK TC09 [00:40] Minh speaks vi elsewhere, here only Chinese characters"), "{out}");
    assert!(out.contains("TC09 [00:44]") && !out.contains("[00:48]"), "{out}");
    // somebody who also speaks Japanese, and a turn that is a number
    let both = "[00:50] Minh: 来週までに確認しておきます。\n[00:55] Minh: はい、わかりました。\n[00:58] Minh: 2026.\n";
    let (_, out) = run(&(vi(4) + han + both), &["--lang", "vi,ja"]);
    assert!(!out.contains("only Chinese characters"), "{out}");
}

#[test]
fn test_second_engine_for_some_voices() {
    let tmp = Tmp::new();
    let text = |all: &[&str]| all.iter().map(|t| format!("{{\"text\": \"{t}\"}}\n")).collect::<String>();
    let diar = tmp.write("spk.txt", "0.0 -- 3.0 speaker_00\n3.5 -- 6.0 speaker_01\n6.5 -- 9.0 speaker_00\n9.5 -- 12.0 speaker_00\n12.5 -- 16.0 speaker_00\n");
    let first = text(&["Theo kế hoạch, bản hai trăm ba sẽ phát hành.", "本日はよろしくお願いいたします。", "我覺得我笨了。", "はい、ありがとうございました。", "tả một nghìn hai"]);
    let other = tmp.write("vi.txt", &text(&["THEO KẾ HOẠCH BẢN HAI CHẤM BA SẼ PHÁT HÀNH", "HÔN DI CHI WA", "TÔI ĐÓI BỤNG RỒI ĐẤY", "HAI A RI GA TÔ", "MỘT NGHÌN HAI"]));
    let out = tmp.path("out.txt");
    let args = ["--diar", &diar, "--lang", "vi,ja", "--second", &other, "--second-for", "speaker_00", "--out", &out];
    let (code, said) = run(&first, &args);
    assert_eq!(code, 0, "{said}");
    let got = std::fs::read_to_string(&out).unwrap_or_default();
    assert!(got.contains("Theo kế hoạch bản hai chấm ba") && got.contains("Tôi đói bụng rồi đấy") && got.contains("Một nghìn hai"), "{got}");
    // another voice, and a turn in another language, stay with the first engine
    assert!(got.contains("speaker_01: 本日は") && got.contains("はい、ありがとう") && !got.contains("Hai a ri"), "{got}");
    assert!(said.contains("NOTE 3 turn(s) of speaker_00") && said.contains("not taken, another language: 00:09"), "{said}");
    assert!(said.contains("LISTEN engines differ (1): 00:00 'hai trăm ba' or no number"), "{said}");
    assert!(said.contains("VOICES speaker_00 vi") && said.contains("speaker_01 ja 1"), "{said}");
    // without a voice: only compared
    let (_, said) = run(&first, &["--diar", &diar, "--second", &other]);
    assert!(said.contains("only compared") && said.contains("engines differ"), "{said}");
    for bad in [vec!["--second-for", "speaker_00"], vec!["--second", &other], vec!["--diar", &diar, "--second", &other, "--second-for", "speaker_09"]] {
        assert_eq!(run(&first, &bad).0, 2, "{bad:?}");
    }
}

#[test]
fn test_capital_letters_only() {
    let big = "[00:00] Lan: TÔI SẼ GỬI BÁO GIÁ TRƯỚC THỨ TƯ\n[00:05] Lan: CHỢ BẾN THÀNH\n";
    let tmp = Tmp::new();
    let out = tmp.path("out.txt");
    let (_, said) = run(big, &["--lang", "vi", "--out", &out]);
    assert!(said.contains("capital letters only") && std::fs::read_to_string(&out).unwrap_or_default().contains("Tôi sẽ gửi báo giá trước thứ tư Chợ bến thành"), "{said}");
    assert!(!run(&good(), &[]).1.contains("capital letters only"));
}

const TURNS: &str = "Started\n\n0.318 -- 3.600 speaker_00\n3.900 -- 7.300 speaker_01\n7.800 -- 10.900 speaker_02\n11.300 -- 14.900 speaker_00\n15.200 -- 18.700 speaker_01\n18.900 -- 22.000 speaker_00\nElapsed seconds: 3.1 s\n";

#[test]
fn test_tc09_speakers() {
    let tmp = Tmp::new();
    let diar = tmp.write("spk.txt", TURNS);
    let (code, out) = run(&good(), &["--diar", &diar, "--speakers", "3"]);
    assert_eq!((code, rules(&out).len()), (0, 0), "{out}");
    assert!(out.contains("3 speaker(s)"), "{out}");
    let (_, out) = run(&good(), &["--diar", &diar, "--speakers", "4"]);
    assert!(out.contains("CHECK TC09 3 speaker label(s), expected 4: speaker_00, speaker_01, speaker_02"), "{out}");
    assert!(run(&good(), &["--speakers", "2"]).1.contains("0 speaker label(s), expected 2: none"));
    // RTTM, a segment that no turn touches, a segment with two voices
    let rttm = tmp.write("a.rttm", "SPEAKER a 1 0.3 3.3 <NA> <NA> lan <NA> <NA>\nSPEAKER a 1 3.9 1.9 <NA> <NA> lan <NA> <NA>\nSPEAKER a 1 5.8 5.0 <NA> <NA> sato <NA> <NA>\nSPEAKER a 1 11.0 8.0 <NA> <NA> lan <NA> <NA>\n");
    let (_, out) = run(&good(), &["--diar", &rttm]);
    assert!(out.contains("[00:04] two voices in one segment: lan, sato"), "{out}");
    // a voice that is always the lesser one of a segment counts, and gets its name
    let less = tmp.write("less.txt", "0.3 -- 5.8 speaker_00\n5.8 -- 7.3 speaker_01\n7.8 -- 22.0 speaker_00\n");
    let (_, named) = run(&good(), &["--diar", &less, "--speakers", "2", "--name", "speaker_01=Sato"]);
    assert!(named.contains("two voices in one segment: speaker_00, Sato") && !named.contains("expected 2"), "{named}");
    assert!(out.contains("[00:19] no speaker: 'Vâng, tôi sẽ"), "{out}");
    let empty = tmp.write("none.txt", "Started\n");
    assert_eq!(run(&good(), &["--diar", &empty]).0, 2);
}

#[test]
fn test_tc10_messages_of_the_engine() {
    let tmp = Tmp::new();
    let cut = tmp.write("cut.log", "decoder.cc:307 Warning: the decode stopped at the token limit (30 tokens for 2.90 s of audio, max_tokens_per_second=6)\n");
    let (code, out) = run(&good(), &["--log", &cut]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("FAIL TC10") && out.contains("2.9 s"), "{out}");
    // segments of one length: the messages stand in the order of the segments
    let t = sherpa(&[(0.0, 3.0, "Chào mọi người"), (4.0, 6.0, "Chúng ta bắt"), (7.0, 9.0, "Vâng ạ, em nghe"), (10.0, 13.02, "Còn mười lỗi chư")]);
    let warn = |s: &str| format!("Warning: the decode stopped at the token limit (9 tokens for {s} s of audio)\n");
    let two = tmp.write("two.log", warn("2.00") + &warn("3.00"));
    let (_, out) = run(&t, &["--log", &two]);
    assert!(out.contains("TC10 [00:04]") && out.contains("TC10 [00:10]"), "{out}");
    let lost = tmp.write("lost.log", "Caught exception:\nGot invalid dimensions\nReturn an empty result. Number of input frames: 621.\n");
    assert!(run(&good(), &["--log", &lost]).1.contains("FAIL TC10 the engine reported 2 time(s)"));
    let fine = tmp.write("fine.log", "Creating recognizer ...\nElapsed seconds: 45.680 s\n");
    assert_eq!(codes(&good(), &["--log", &fine]), "");
    let nothing = tmp.write("nothing.log", "");
    assert_eq!(codes(&good(), &["--log", &nothing]), "");
}

#[test]
fn test_tc11_broken_letters() {
    // UTF-8 read as Windows-1252 and as code page 437
    for t in ["ChÃºng ta há»p vá» há»‡ thá»‘ng quáº£n lÃ½ kho.", "Ch├║ng ta hß╗ìp vß╗ü hß╗ç thß╗æng", "æœ¬æ—¥ã¯åœ¨åº«ä¸€è¦§ã‚’ã€ã‚", "Kho đã kiểm xo\u{fffd}ng"] {
        let one = sherpa(&[(0.0, 9.0, t)]);
        assert!(run(&one, &[]).1.contains("CHECK TC11"), "{t}");
        let three = sherpa(&[(0.0, 9.0, t), (10.0, 19.0, &format!("a {t}")), (20.0, 29.0, &format!("b {t}"))]);
        assert!(run(&three, &[]).1.contains("FAIL TC11"), "{t}");
    }
    for t in ["Ông nói «cá», «má» và «ổ» rồi.", "São Paulo và Ährenfeld", JA, VI] {
        assert_eq!(codes(&sherpa(&[(0.0, 9.0, t)]), &[]), "", "{t}");
    }
}

#[test]
fn test_list_to_hear_again() {
    let tmp = Tmp::new();
    let names = tmp.write("names.txt", "Tuấn\nBình Dương\nEmma\n田中一郎\nバーコード\n");
    let text = sherpa(&[
        (0.0, 4.0, "Mỗi tháng tốn 45 triệu đồng, còn mười tám lỗi, ngày 15 tháng một."),
        (5.0, 9.0, "契約の更新は1月31日まで、二十三件です。"),
        (10.0, 14.0, "Two hundred and forty cases failed by Thursday, 18%."),
        (15.0, 19.0, "Nhóm kho của anh Tuân làm trong hai tuần, Emna gửi về kho Bình Đương."),
        (20.0, 24.0, "バーコートの読み取りは田中二郎さんです。"),
        (25.0, 29.0, "Emma đã gửi rồi."),
    ]);
    let (code, out) = run(&text, &["--glossary", &names, "--all"]);
    assert_eq!(code, 0, "{out}");
    for want in [
        "LISTEN numbers: 00:00 45 triệu đồng, mười tám lỗi, ngày 15 tháng một",
        "LISTEN numbers: 00:05 1月31日, 二十三件",
        "LISTEN numbers: 00:10 Two hundred and forty, Thursday, 18%",
        "'Tuân' for 'Tuấn'?",
        "'Emna' for 'Emma'?",
        "'Bình Đương' for 'Bình Dương'?",
        "'バーコート' for 'バーコード'?",
        "'田中二郎' for '田中一郎'?",
    ] {
        assert!(out.contains(want), "{want}: {out}");
    }
    // a week is no name, and a name that was heard right is no near miss
    assert!(!out.contains("'tuần'") && !out.contains("'Emma' for"), "{out}");
    let (_, out) = run(&good(), &["--glossary", &names]);
    assert!(out.contains("LISTEN never heard (5): "), "{out}");
}

#[test]
fn test_compact_transcript() {
    let tmp = Tmp::new();
    let diar = tmp.write("spk.txt", TURNS);
    let out_file = tmp.path("t.out.txt");
    let text = "0.500 -- 3.400: Chúng ta họp về kho.\n3.410 -- 3.800: Hôm nay có ba việc.\n4.200 -- 7.200: 本日は在庫を\n7.210 -- 7.290: 確認します。\n7.900 -- 10.800: Cảm ơn các bạn đã theo dõi.\n";
    let args = ["--diar", &diar, "--name", "speaker_00=Lan", "--name", "speaker_01=Sato", "--out", &out_file];
    let (code, out) = run(text, &args);
    assert_eq!(code, 0, "{out}");
    let made = std::fs::read_to_string(&out_file).unwrap();
    let lines: Vec<&str> = made.lines().collect();
    assert!(lines[0].starts_with("# q write transcript-check: t.txt, 00:10"), "{made}");
    assert_eq!(lines[1..], ["[00:00] Lan: Chúng ta họp về kho. Hôm nay có ba việc.", "[00:04] Sato: 本日は在庫を確認します。", "[00:07] speaker_02: Cảm ơn các bạn đã theo dõi. [? TC03]"], "{made}");
    assert!(out.contains("3 turns"), "{out}");
    // the file is read again without the mark, and may be written again by the command
    let (out, err, code) = common::run(&["transcript-check", &out_file, "--json"]);
    assert_eq!(code, 0, "{out}{err}");
    let v = json(&out);
    assert_eq!((v["form"].as_str(), v["segments"].as_i64()), (Some("plain"), Some(3)), "{out}");
    assert_eq!(v["speakers"].as_array().unwrap().len(), 3, "{out}");
    assert!(!out.contains("[?"), "{out}");
    assert_eq!(run(text, &["--out", &out_file]).0, 0);
    // never over a file of somebody else, nor over an input
    let mine = tmp.write("notes.txt", "my notes");
    assert_eq!(run(text, &["--out", &mine]).0, 2);
    assert_eq!(std::fs::read_to_string(&mine).unwrap(), "my notes");
    assert_eq!(run(text, &["--diar", &diar, "--out", &diar, "--force"]).0, 2);
    assert_eq!(run(text, &["--out", &mine, "--force"]).0, 0);
    // a name for a label that is not there
    assert_eq!(run(text, &["--diar", &diar, "--name", "speaker_09=Lan"]).0, 2);
}

#[test]
fn test_long_monologue_keeps_its_times() {
    let rows: Vec<(f64, f64, String)> = (0..60).map(|i| (f64::from(i) * 4.0, f64::from(i) * 4.0 + 3.8, format!("Câu số {i} nói về một bước khác của việc nhập kho."))).collect();
    let rows: Vec<(f64, f64, &str)> = rows.iter().map(|r| (r.0, r.1, r.2.as_str())).collect();
    let tmp = Tmp::new();
    let file = tmp.path("o.txt");
    assert_eq!(run(&sherpa(&rows), &["--out", &file]).0, 0);
    let made = std::fs::read_to_string(&file).unwrap();
    assert_eq!(made.lines().count(), 1 + 6, "{made}");
}

#[test]
fn test_output_stays_short() {
    let rows: Vec<(f64, f64, String)> = (0..400).map(|i| (f64::from(i) * 4.0, f64::from(i) * 4.0 + 0.5, format!("Mục {i} có {i} thùng hàng ở kho số {} hôm nay, Спасибо", i * 7))).collect();
    let rows: Vec<(f64, f64, &str)> = rows.iter().map(|r| (r.0, r.1, r.2.as_str())).collect();
    let tmp = Tmp::new();
    let full = tmp.path("full.txt");
    let (_, out) = run(&sherpa(&rows), &["--lang", "vi", "--full", &full]);
    assert!(out.lines().count() <= 40 && out.len() < 6000, "{out}");
    assert!(std::fs::read_to_string(&full).unwrap().lines().count() > 800);
}

/// `ftyp` + `mdat` + `moov/mvhd`, as a phone writes it: the length stands at the end.
fn m4a(seconds: u32) -> Vec<u8> {
    let bx = |kind: &[u8], body: &[u8]| [&(body.len() as u32 + 8).to_be_bytes(), kind, body].concat();
    let mvhd = [&[0u8; 12][..], &1000u32.to_be_bytes(), &(seconds * 1000).to_be_bytes(), &[0u8; 80]].concat();
    [bx(b"ftyp", b"M4A \0\0\0\0"), bx(b"mdat", &[1u8; 5000]), bx(b"moov", &bx(b"mvhd", &mvhd))].concat()
}

fn mkv(seconds: f64) -> Vec<u8> {
    let info = [&[0x2A, 0xD7, 0xB1, 0x83, 0x0F, 0x42, 0x40, 0x44, 0x89, 0x88][..], &(seconds * 1000.0).to_be_bytes()].concat();
    let head = [0x1A, 0x45, 0xDF, 0xA3, 0x84, 1, 2, 3, 4, 0x18, 0x53, 0x80, 0x67, 0x01, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF];
    [&head[..], &[0x15, 0x49, 0xA9, 0x66, 0x80 | info.len() as u8], &info, &[0x1F, 0x43, 0xB6, 0x75, 0x81, 0]].concat()
}

#[test]
fn test_batch() {
    let tmp = Tmp::new();
    let (media, texts) = (tmp.path("media"), tmp.path("texts"));
    std::fs::create_dir_all(format!("{media}/part 2")).unwrap();
    std::fs::create_dir_all(format!("{texts}/part 2")).unwrap();
    let long = |last: f64, word: &str| {
        let rows: Vec<(f64, f64, String)> = (0..20).map(|i| (f64::from(i) * last / 20.0, f64::from(i) * last / 20.0 + 3.0, format!("Câu {word} số {i} nói về việc nhập kho"))).collect();
        sherpa(&rows.iter().map(|r| (r.0, r.1, r.2.as_str())).collect::<Vec<_>>())
    };
    let put = |p: String, b: Vec<u8>| std::fs::write(p, b).unwrap();
    put(format!("{media}/01 mở đầu.mp4"), m4a(600));
    put(format!("{texts}/01 mở đầu.txt"), long(590.0, "một").into());
    put(format!("{media}/02.m4a"), m4a(600));
    put(format!("{texts}/02.txt"), long(300.0, "hai").into());
    put(format!("{media}/03.mkv"), mkv(600.0));
    put(format!("{texts}/03.mkv.srt"), vec![]);
    put(format!("{media}/04.webm"), mkv(600.0));
    put(format!("{texts}/04.vi.txt"), long(595.0, "một").replace("590", "595").into());
    put(format!("{media}/05.mp3"), vec![0; 10]);
    put(format!("{media}/part 2/05.mp3"), vec![0; 10]);
    put(format!("{texts}/part 2/05.json"), br#"{"segments": [{"start": 0"#.to_vec());
    put(format!("{media}/part 2/06.mp4"), m4a(30));
    put(format!("{texts}/part 2/06.txt"), sherpa(&(0..6).map(|i| (f64::from(i) * 4.0, f64::from(i) * 4.0 + 3.0, VI)).collect::<Vec<_>>()).into());
    put(format!("{media}/part 2/06.wav"), wav(1.0, &[]));
    put(format!("{media}/part 2/06.b.mp4"), m4a(30));
    put(format!("{media}/notes.pdf"), vec![0; 10]);
    let todo = tmp.path("todo.txt");
    let (out, err, code) = common::run(&["transcript-check", "batch", &media, &texts, "--todo", &todo]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(out.starts_with("transcript_check batch: 8 recordings, 1 with a usable transcript; 2 missing, 1 empty, 1 unreadable, 1 short, 1 duplicate, 1 fail"), "{out}");
    for want in ["short", "/02.m4a: text ends at 04:48 of 10:00", "TODO empty", "/03.mkv: 0 bytes", "/04.webm: same text as", "TODO missing", "/media/05.mp3", "TODO unreadable", "/part 2/05.mp3", "TODO fail", "1 FAIL, first TC01 at 00:00", "/part 2/06.b.mp4", "NOTE the length of 2 recording(s)"] {
        assert!(out.contains(want), "{want}: {out}");
    }
    let list = std::fs::read_to_string(&todo).unwrap();
    assert_eq!(list.lines().count(), 7, "{list}");
    assert!(list.lines().next().unwrap().ends_with("/02.m4a"), "{list}");
    // a list is somebody's file from the second time on
    assert_eq!(common::run(&["transcript-check", "batch", &media, &texts, "--todo", &todo]).2, 2);
    // all there
    std::fs::remove_dir_all(format!("{media}/part 2")).unwrap();
    for f in ["02.m4a", "03.mkv", "04.webm", "05.mp3"] {
        std::fs::remove_file(format!("{media}/{f}")).unwrap();
    }
    let (out, _, code) = common::run(&["transcript-check", "batch", &media, &texts]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("1 recordings, 1 with a usable transcript; nothing left to do"), "{out}");
    // the messages of the engine lie beside the text
    put(format!("{texts}/01 mở đầu.log"), "Warning: the decode stopped at the token limit (30 tokens for 2.90 s of audio)\n".into());
    let (out, _, code) = common::run(&["transcript-check", "batch", &media, &texts]);
    assert!(code == 1 && out.contains("first TC10"), "{out}");
    assert_eq!(common::run(&["transcript-check", "batch", &texts, &media]).2, 2);
}

fn quotes(text: &str, transcript: &str, args: &[&str]) -> (i32, String) {
    let tmp = Tmp::new();
    let (a, b) = (tmp.write("text.md", text), tmp.write("t.txt", transcript));
    let mut argv = vec!["transcript-check", "quotes", a.as_str(), b.as_str()];
    argv.extend_from_slice(args);
    let (out, err, code) = common::run(&argv);
    (code, out + &err)
}

#[test]
fn test_quotes() {
    let talk = sherpa(&[
        (0.5, 5.4, "Chúng ta quyết định chuyển sang gói máy chủ mới,"),
        (6.0, 9.2, "và Minh gửi báo giá trước thứ tư."),
        (70.0, 75.8, "契約の更新は、1月31日までに決めなければなりません。"),
        (130.0, 135.0, "The user manual still shows the old screens on pages 14 to 20."),
    ]);
    for text in [
        "Chị Lan nói: “Chúng ta quyết định chuyển sang gói máy chủ mới” [00:01].",
        // over two segments, other case, other punctuation
        "[00:02] \"chuyển sang gói máy chủ mới và Minh gửi báo giá trước thứ tư\"",
        "佐藤さん(01:12):「契約の更新は １月３１日までに決めなければなりません」",
        "“The user manual … shows the old screens” (2:11)",
        "«the user manual still shows» at 0:02:10",
        "[00:01] “Chúng ta quyết định chuyển sang” rồi [02:10] “The user manual still shows the old screens”",
        "“Chúng ta quyết định chuyển sang” [00:01], “The user manual still shows the old screens” [02:10]",
    ] {
        let (code, out) = quotes(text, &talk, &[]);
        assert_eq!((code, rules(&out).len()), (0, 0), "{text}: {out}");
    }
    for (text, want) in [
        ("“Chúng ta quyết định hủy gói máy chủ mới” [00:01]", "FAIL TQ01 line 1: not in the transcript: 'Chúng ta quyết định hủy gói máy chủ mới'; closest at 00:00"),
        ("「契約の更新は1月13日までに決めなければなりません」(01:12)", "FAIL TQ01"),
        ("“Chúng ta quyết định chuyển sang gói máy chủ mới” [01:40]", "FAIL TQ02 line 1: stands at 00:00, the text says 01:40"),
        ("Theo sách: “một câu không có trong buổi nói này”", "CHECK TQ01"),
        ("“The old screens … shows the user manual” (2:11)", "FAIL TQ01"),
    ] {
        let (code, out) = quotes(text, &talk, &[]);
        assert_eq!(code, i32::from(want.starts_with("FAIL")), "{text}: {out}");
        assert!(out.contains(want), "{want}: {out}");
    }
    let off = "“Chúng ta quyết định chuyển sang gói máy chủ mới” [00:30]";
    assert_eq!(quotes(off, &talk, &[]).0, 1);
    assert_eq!(quotes(off, &talk, &["--tolerance", "30"]).0, 0);
    // terms in quotation marks are no quotes: nothing to check is not OK
    let (code, out) = quotes("Nút “Lưu” và 「在庫」", &talk, &[]);
    assert_eq!(code, 2, "{out}");
}

#[test]
fn test_one_text_for_each_turn() {
    let tmp = Tmp::new();
    // sherpa-onnx-offline writes neither times nor file names
    let rows = |all: &[&str]| all.iter().map(|t| format!("{{\"lang\": \"\", \"text\": \"{t}\", \"timestamps\": []}}\n")).collect::<String>();
    let texts = rows(&["Chào mọi người, ta bắt đầu.", "本日はよろしくお願いします。", "", "Còn mười hai lỗi chưa sửa.", "はい、対応します。", "Vâng."]);
    let diar = tmp.write("spk.txt", TURNS);
    let (code, out) = run(&texts, &["--diar", &diar, "--lang", "vi,ja", "--speakers", "3", "--out", &tmp.path("o.txt")]);
    assert!(code == 0 && out.contains("one text for each turn, 5 segments, 00:22, 2 speaker(s)"), "{out}");
    assert!(out.contains("CHECK TC04 [00:07] no text for a turn of 3 s by speaker_02"), "{out}");
    let compact = std::fs::read_to_string(tmp.path("o.txt")).unwrap();
    assert!(compact.contains("[00:03] speaker_01: 本日は") && compact.contains("[00:15] speaker_01: はい"), "{compact}");
    // one line: still a list of one
    let one = tmp.write("one.txt", "0.3 -- 3.6 speaker_00\n");
    assert_eq!(run(&rows(&["Chào mọi người, ta bắt đầu."]), &["--diar", &one]).0, 0);
    // without the turns, or with other turns, there is no transcript
    let (code, out) = run(&texts, &[]);
    assert!(code == 2 && out.contains("--diar"), "{out}");
    let (code, out) = run(&texts, &["--diar", &one]);
    assert!(code == 2 && out.contains("6 texts for 1 speaker turns"), "{out}");
}

/// Files of one test, then the command on them.
fn with(files: &[(&str, &str)], args: &[&str]) -> (i32, String, Tmp) {
    let tmp = Tmp::new();
    for (name, text) in files {
        tmp.write(name, text);
    }
    let argv: Vec<String> = args.iter().map(|a| a.strip_prefix('@').map_or_else(|| (*a).to_owned(), |p| tmp.path(p))).collect();
    let mut all = vec!["transcript-check"];
    all.extend(argv.iter().map(String::as_str));
    let (out, err, code) = common::run(&all);
    (code, out + &err, tmp)
}

#[test]
fn test_tc07_a_text_without_a_time_is_never_dropped() {
    let hello = "Xin chào mọi người";
    let price = "Giá hợp đồng là hai tỷ đồng";
    let end = "Cảm ơn mọi người đã đến họp";
    let whisper = |mid: &str| format!(r#"{{"segments":[{{"start":0,"end":4,"text":"{hello}"}},{mid},{{"start":8,"end":12,"text":"{end}"}}]}}"#);
    let cpp = |mid: &str| format!(r#"{{"transcription":[{{"offsets":{{"from":0,"to":4000}},"text":"{hello}"}},{mid},{{"offsets":{{"from":8000,"to":12000}},"text":"{end}"}}]}}"#);
    let srt = |mid: &str| format!("1\n00:00:00,000 --> 00:00:04,000\n{hello}\n\n{mid}\n\n3\n00:00:08,000 --> 00:00:12,000\n{end}\n");
    for text in [
        whisper(&format!(r#"{{"start":null,"end":null,"text":"{price}"}}"#)),
        whisper(&format!(r#"{{"text":"{price}"}}"#)),
        whisper(&format!(r#"{{"start":"abc","end":8,"text":"{price}"}}"#)),
        whisper(&format!(r#"{{"start":NaN,"end":8,"text":"{price}"}}"#)),
        whisper(&format!(r#"{{"start":-4,"end":8,"text":"{price}"}}"#)),
        cpp(&format!(r#"{{"text":"{price}"}}"#)),
        cpp(&format!(r#"{{"offsets":{{"from":null}},"timestamps":{{"from":"??"}},"text":"{price}"}}"#)),
        srt(&format!("2\n00:00:04,000 -> 00:00:08,000\n{price}")),
        srt(&format!("2\n00:00:04,000 –> 00:00:08,000\n{price}")),
        srt(&format!("2\n00:00:0x,000 --> 00:00:08,000\n{price}")),
        srt(&format!("00:00:04,000 --> \n{price}")),
        format!("1\n00:00:00,000 --> 00:00:04,000\n{hello}\n2\n00:00:04,000 -> 00:00:08,000\n{price}\n3\n00:00:08,000 --> 00:00:12,000\n{end}\n"),
        format!("WEBVTT\n\nNOTE made by hand\n\n00:00.000 --> 00:04.000\n{hello}\n\n00:04.000 -> 00:08.000\n{price}\n\n00:08.000 --> 00:12.000\n{end}\n"),
        format!("[00:00:00.000 --> 00:00:04.000] {hello}\n[00:00:04.000 --> ] {price}\n[00:00:08.000 --> 00:00:12.000] {end}\n"),
        format!("0.000 -- 4.000: {hello}\nnan -- 8.000: {price}\n8.000 -- 12.000: {end}\n"),
        format!("[00:00] {hello}\n[00:75] {price}\n[00:08] {end}\n"),
        format!("start\tend\ttext\n0\t4000\t{hello}\n\t\t{price}\n8000\t12000\t{end}\n"),
    ] {
        let (code, out, tmp) = with(&[("t.txt", &text)], &["@t.txt", "--out", "@o.txt", "--all"]);
        assert_eq!(code, 1, "{text}: {out}");
        assert!(out.contains(", 2 segments, "), "{text}: {out}");
        assert!(out.contains("FAIL TC07 1 segment(s) without a time that can be read, not checked: 'Giá hợp đồng"), "{text}: {out}");
        assert!(out.contains(&format!("WITHOUT TIME after 00:00: {price}")), "{text}: {out}");
        // at its place, and still there when the compact transcript is read
        let made = std::fs::read_to_string(tmp.path("o.txt")).unwrap();
        let lines: Vec<&str> = made.lines().skip(1).collect();
        assert_eq!(lines, [format!("[00:00] {hello}"), format!("[--:--] {price} [? TC07]"), format!("[00:08] {end}")], "{text}");
        let again = common::run(&["transcript-check", &tmp.path("o.txt")]);
        assert!(again.2 == 1 && again.0.contains("2 segments") && again.0.contains("FAIL TC07 1 segment(s)"), "{}", again.0);
        // and a quote from it is found
        let text = tmp.write("q.md", format!("“{price}” (00:05)"));
        let found = common::run(&["transcript-check", "quotes", &text, &tmp.path("t.txt")]);
        assert_eq!(found.2, 0, "{}{}", found.0, found.1);
    }
    // more than three: the count, and all of them in the full list
    let many: Vec<String> = (0..5).map(|i| format!(r#"{{"text":"câu số {i} không có giờ"}}"#)).collect();
    let (_, out, tmp) = with(&[("t.json", &whisper(&many.join(",")))], &["@t.json", "--full", "@f.txt"]);
    assert!(out.contains("FAIL TC07 5 segment(s)") && out.contains("and 2 more: --all, or --full FILE"), "{out}");
    assert_eq!(std::fs::read_to_string(tmp.path("f.txt")).unwrap().matches("WITHOUT TIME").count(), 5);
    let (code, out) = run(r#"{"segments":[{"text":"không có giờ"}]}"#, &[]);
    assert!(code == 2 && out.contains("none of the 1 text(s) has a time"), "{out}");
}

#[test]
fn test_what_is_no_lost_text() {
    for (text, segments) in [
        // a blank line inside a cue, a cue without a text, settings behind the times, the style block of WebVTT
        ("1\n00:00:00,000 --> 00:00:04,000\nXin chào mọi người\n\nta bắt đầu nhé\n\n2\n00:00:04,000 --> 00:00:08,000\n\n3\n00:00:08,000 --> 00:00:12,000\nCảm ơn\n", 2),
        ("WEBVTT - họp\nKind: captions\n\nSTYLE\n::cue { color: red }\n\nintro\n00:00.000 --> 00:04.000 align:start position:0%\nXin chào mọi người\n\nNOTE\nghi chú dài\n\nhai\n00:04.000 --> 00:08.000\nCảm ơn\n", 2),
        // whole seconds, text on the line of the times
        ("1\n00:00:00 --> 00:00:04\nXin chào\n\n2\n00:00:04 --> 00:00:08\nCảm ơn\n", 2),
        ("00:00:00,000 --> 00:00:04,000 Xin chào mọi người\n\n00:00:04,000 --> 00:00:08,000 Cảm ơn\n", 2),
        // messages of the engines
        ("Creating recognizer ...\n----\n0.000 -- 4.000: Xin chào\n4.000 -- 8.000: Cảm ơn\nElapsed seconds: 3.1 s\n", 2),
        ("whisper_init_from_file: loading model\n\n[00:00:00.000 --> 00:00:04.000]  Xin chào\n[00:00:04.000 --> 00:00:08.000]  Cảm ơn\nwhisper_print_timings: total time = 1.2 ms\n", 2),
        // a line that goes on
        ("［00:00］ Lan：Xin chào mọi người,\nta bắt đầu\n【00:04】 Lan：Cảm ơn\n", 2),
        ("start\tend\ttext\n0\t4000\tXin chào\n4000\t8000\tCảm ơn\n", 2),
    ] {
        let (code, out) = run(text, &["--json"]);
        let v = json(&out);
        assert_eq!((code, v["segments"].as_i64(), v["findings"].as_array().unwrap().len()), (0, Some(segments), 0), "{text}: {out}");
        assert_eq!(v["without_time"].as_array().unwrap().len(), 0, "{text}: {out}");
    }
    let (_, _, tmp) = with(&[("t.srt", "1\n00:00:00,000 --> 00:00:04,000\nXin chào\n\nta bắt đầu\n")], &["@t.srt", "--out", "@o.txt"]);
    assert!(std::fs::read_to_string(tmp.path("o.txt")).unwrap().contains("[00:00] Xin chào ta bắt đầu"));
    // a heading above the first time: a hint, and it stays in the file
    let (code, out, tmp) = with(&[("t.txt", "Họp kho tuần 50\n\n[00:01] Lan: Xin chào\n[00:05] Lan: Cảm ơn\n")], &["@t.txt", "--out", "@o.txt"]);
    assert!(code == 0 && out.contains("CHECK TC07 1 text(s) before the first time"), "{out}");
    assert!(std::fs::read_to_string(tmp.path("o.txt")).unwrap().contains("\n# Họp kho tuần 50\n[00:01] Lan: Xin chào"));
    assert_eq!(common::run(&["transcript-check", &tmp.path("o.txt")]).2, 0);
}

#[test]
fn test_out_does_not_lose_corrections() {
    let text = "0.500 -- 3.400: Chúng ta họp về kho.\n4.200 -- 7.200: 本日は在庫を確認します。\n";
    let (code, _, tmp) = with(&[("t.txt", text)], &["@t.txt", "--out", "@o.txt", "--full", "@f.txt"]);
    assert_eq!(code, 0);
    let (t, o, f) = (tmp.path("t.txt"), tmp.path("o.txt"), tmp.path("f.txt"));
    let go = |more: &[&str]| common::run(&[&["transcript-check", t.as_str(), "--out", &o, "--full", &f], more].concat());
    assert_eq!(go(&[]).2, 0);
    let made = std::fs::read_to_string(&o).unwrap();
    // the line ends of a Windows editor are no correction
    std::fs::write(&o, made.replace('\n', "\r\n")).unwrap();
    assert_eq!(go(&[]).2, 0);
    for fixed in [made.replace("kho", "kho Bình Dương"), made.replace("t.txt", "bản đã sửa"), format!("{made}\n"), made.lines().skip(1).collect()] {
        std::fs::write(&o, &fixed).unwrap();
        let before = std::fs::read_to_string(&f).unwrap();
        let (_, err, code) = go(&[]);
        assert!(code == 2 && err.contains("--force"), "{err}");
        assert_eq!((std::fs::read_to_string(&o).unwrap(), std::fs::read_to_string(&f).unwrap()), (fixed, before));
    }
    assert_eq!(go(&["--force"]).2, 0);
    assert_eq!(std::fs::read_to_string(&o).unwrap(), made);
    // one file for two outputs, also when it is not there yet and written in two ways
    let folder = tmp.path("");
    let other = format!("{folder}/./new.txt");
    let (_, err, code) = common::run(&["transcript-check", &t, "--out", &tmp.path("new.txt"), "--full", &other]);
    assert!(code == 2 && err.contains("same file") && !std::path::Path::new(&other).exists(), "{err}");
    // never a recording, whatever it is called with
    let media = tmp.write("rec.M4A", "sound");
    assert_eq!(common::run(&["transcript-check", &t, "--out", &media, "--force"]).2, 2);
    assert_eq!(std::fs::read_to_string(&media).unwrap(), "sound");
}

#[test]
fn test_damaged_wav_header_is_an_error() {
    let tmp = Tmp::new();
    let text = tmp.write("t.txt", good());
    for (channels, rate) in [(65_535u16, u32::MAX), (1, u32::MAX), (1, 60), (0, 8000), (65_535, 8000)] {
        let mut b = wav(1.0, &[]);
        b[22..24].copy_from_slice(&channels.to_le_bytes());
        b[24..28].copy_from_slice(&rate.to_le_bytes());
        let audio = tmp.write("a.wav", b);
        let (out, err, code) = common::run(&["transcript-check", &text, "--audio", &audio]);
        assert!(code == 2 && err.contains("damaged WAV header"), "{channels} {rate}: {out}{err}");
    }
}

#[test]
fn test_batch_never_writes_over_a_recording_or_a_text() {
    let tmp = Tmp::new();
    let (media, texts) = (tmp.path("ghi âm"), tmp.path("chép lời"));
    for d in [&media, &texts] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(format!("{media}/a.mp3"), "sound").unwrap();
    std::fs::write(format!("{media}/b.xyz"), "sound").unwrap();
    std::fs::write(format!("{texts}/a.txt"), "[00:01] Lan: Xin chào mọi người\n").unwrap();
    std::fs::write(format!("{media}/c.mp3"), "sound").unwrap();
    for target in [format!("{media}/a.mp3"), format!("{media}/../ghi âm/a.mp3"), format!("{texts}/a.txt")] {
        let (_, err, code) = common::run(&["transcript-check", "batch", &media, &texts, "--todo", &target, "--force"]);
        assert_eq!(code, 2, "{target}: {err}");
    }
    assert_eq!(std::fs::read_to_string(format!("{media}/a.mp3")).unwrap(), "sound");
    assert!(std::fs::read_to_string(format!("{texts}/a.txt")).unwrap().contains("Xin chào"));
    // its own list may lie beside the texts, and is written again
    let list = format!("{texts}/todo.txt");
    for _ in 0..2 {
        let (out, err, code) = common::run(&["transcript-check", "batch", &media, &texts, "--todo", &list, "--force"]);
        assert_eq!(code, 1, "{out}{err}");
        assert!(std::fs::read_to_string(&list).unwrap().ends_with("/c.mp3\n"));
    }
}

#[test]
fn test_batch_says_what_it_left_out() {
    let tmp = Tmp::new();
    let (media, texts) = (tmp.path("m"), tmp.path("t"));
    std::fs::create_dir_all(&media).unwrap();
    std::fs::create_dir_all(&texts).unwrap();
    let put = |p: String| std::fs::write(p, "[00:01] Lan: Xin chào mọi người\n").unwrap();
    for f in ["ok.mp3", "ok.ogg", "lesson.mpg", "book.m4b", "voice.oga", "plan.pdf", "sheet.pdf", "README"] {
        put(format!("{media}/{f}"));
    }
    put(format!("{texts}/ok.mp3.txt"));
    put(format!("{texts}/lesson.mpg.vi.txt"));
    put(format!("{texts}/book.txt"));
    let (out, _, code) = common::run(&["transcript-check", "batch", &media, &texts]);
    assert!(code == 1 && out.contains("5 recordings, 3 with a usable transcript; 2 missing"), "{out}");
    // the text of ok.mp3 is not the one of ok.ogg
    assert!(out.contains("/ok.ogg: no transcript") && out.contains("/voice.oga: no transcript"), "{out}");
    assert!(out.contains("NOTE left out: files that are no recording by their name: 2 .pdf, 1 no extension\n"), "{out}");
    // one text cannot be both
    put(format!("{texts}/ok.txt"));
    std::fs::remove_file(format!("{texts}/ok.mp3.txt")).unwrap();
    let (out, _, _) = common::run(&["transcript-check", "batch", &media, &texts]);
    assert!(out.contains("TODO duplicate") && out.contains("same file as"), "{out}");
    #[cfg(unix)]
    {
        std::fs::create_dir_all(tmp.path("outside")).unwrap();
        std::os::unix::fs::symlink(tmp.path("outside"), format!("{media}/linked")).unwrap();
        let (out, _, _) = common::run(&["transcript-check", "batch", &media, &texts]);
        assert!(out.contains("1 linked folder(s): ") && out.contains("/m/linked"), "{out}");
    }
    // nothing but unknown kinds: say which
    let (_, err, code) = common::run(&["transcript-check", "batch", &tmp.path("t"), &texts]);
    assert!(code == 2 && err.contains("left out") && err.contains(".txt"), "{err}");
}

const TALK: &str = "[00:03] Lan: Chào mọi người, cuộc họp hôm nay có ba việc cần chốt.
[00:12] Bình: Chi phí thuê kho là 1.500 đô một tháng, tăng 5% so với năm ngoái.
[00:25] Lan: Vậy hai mươi lăm triệu đồng là quá cao cho quý này.
[00:40] Sato: 十五件のエラーのうち、十件は修正済みです。
[00:55] Sato: 契約の更新は1月31日までに決めなければなりません。
[01:10] Emma: You can't ship the export module before the 15th, that's my view.
[01:25] Emma: We need 1,200 units and 0.5 percent spare.
[02:40] Bình: Hạn chót là 31/12, không lùi thêm lần nào nữa.
[14:05] Lan: Tôi sẽ gửi biên bản cho mọi người trước năm giờ chiều.
";

#[test]
fn test_quotes_keep_whole_numbers_and_words() {
    for (text, want) in [
        ("“Chi phí thuê kho là 15.00 đô một tháng” (00:12)", "FAIL TQ01"),
        ("“Chi phí thuê kho là 1.5 đô một tháng” (00:12)", "FAIL TQ01"),
        ("“thuê kho là 500 đô một tháng” (00:12)", "FAIL TQ01"),
        ("“Chi phí thuê kho là 1,500 đô một tháng” (00:12)", "CHECK TQ01 line 1: same words at 00:12, a number written another way (1,500 here, 1.500 there)"),
        ("“Chi phí thuê kho là 1500 đô một tháng” (00:12)", "CHECK TQ01"),
        ("“tăng 5 so với năm ngoái” (00:12)", "CHECK TQ01"),
        ("“lăm triệu đồng là quá cao” (00:25)", "CHECK TQ01 line 1: starts or ends inside a number"),
        ("「五件のエラーのうち、十件は修正済みです」(00:40)", "CHECK TQ01 line 1: starts or ends inside a number"),
        ("「契約の更新は1月3日までに決めなければなりません」(00:55)", "FAIL TQ01"),
        ("「契約の更新は1月3」、「契約の更新は11月31日までに決め」(00:55)", "FAIL TQ01"),
        ("“You can ship the export module” [01:10]", "FAIL TQ01"),
        ("“ship the export module before the 5th” [01:10]", "FAIL TQ01"),
        ("“hip the export module before” [01:10]", "FAIL TQ01"),
        ("“We need 200 units and” [01:25]", "FAIL TQ01"),
        ("“and 5 percent spare” [01:25], “units and 5 percent spare” [01:25]", "FAIL TQ01"),
        ("“Hạn chót là 3/12, không lùi” [02:40]", "FAIL TQ01"),
        ("“Hạn chót là 3112, không lùi” [02:40]", "FAIL TQ01"),
        ("“Hạn chót là 31.12, không lùi” [02:40]", "CHECK TQ01"),
    ] {
        let (code, out) = quotes(text, TALK, &[]);
        assert_eq!((code, out.contains(want)), (i32::from(want.starts_with("FAIL")), true), "{text}: {out}");
    }
    for text in [
        "“thuê kho là 1.500 đô một tháng – tăng 5 % so với năm ngoái” (00:12)",
        "“Vậy hai mươi lăm triệu đồng” (00:25)",
        "「契約の更新は、１月３１日までに決め」(00:55)",
        "“you can’t ship the export module before the 15th” [01:10]",
        "“HẠN CHÓT LÀ 31-12: KHÔNG LÙI THÊM” [02:40]",
    ] {
        let (code, out) = quotes(text, TALK, &[]);
        assert_eq!((code, rules(&out).len()), (0, 0), "{text}: {out}");
    }
}

#[test]
fn test_quotes_in_every_form() {
    // wrapped, block quotes with a name before or behind, single and Japanese marks, a cell of a table
    for text in [
        "- Bình: \"Chi phí thuê kho là 1.500 đô\n  một tháng\" (00:12)",
        "> Vậy hai mươi lăm triệu đồng là quá cao\n> cho quý này.\n> — Lan, 00:25",
        "> **Bình** (02:40): Hạn chót là 31/12, không lùi thêm lần nào nữa.",
        "> [00:12] Bình: Chi phí thuê kho là 1.500 đô một tháng\n> [00:25] Lan: Vậy hai mươi lăm triệu đồng là quá cao",
        "Emma said ‘you can't ship the export module before the 15th’ [01:10].",
        "Emma: 'We need 1,200 units and 0.5 percent spare' [01:25]",
        "the team's view (\"we need 1,200 units and 0.5 percent spare\", 01:25) is the users' view",
        "佐藤さん：『契約の更新は1月31日までに決めなければなりません』（00:55）",
        "| 14:05 | Lan | “Tôi sẽ gửi biên bản cho mọi người” |",
    ] {
        let (code, out) = quotes(text, TALK, &[]);
        assert_eq!((code, rules(&out).len(), out.contains(" 0 without a time")), (0, 0, true), "{text}: {out}");
        // the same with other words
        let words = text.replace("kho", "xe").replace("triệu", "tỷ").replace("không", "sẽ").replace("ship", "sell").replace("units", "boxes").replace("契約", "予約").replace("biên bản", "báo cáo");
        assert_eq!(quotes(&words, TALK, &[]).0, 1, "{words}");
    }
    // notes in a block quote are nobody's words
    let (code, out) = quotes("> Lưu ý: bản này chưa được mọi người duyệt.\n\n> [!NOTE]\n> Bản này chưa được mọi người duyệt.\n", TALK, &[]);
    assert_eq!(code, 2, "{out}");
    // the line where the quote starts
    let (_, out) = quotes("Họp kho.\n\n- Bình: “Chi phí thuê xe là\n  1.500 đô” (00:12)", TALK, &[]);
    assert!(out.contains("FAIL TQ01 line 3"), "{out}");
}

#[test]
fn test_tq02_only_for_the_time_of_the_quote() {
    let said = "“Chào mọi người, cuộc họp hôm nay có ba việc cần chốt”";
    for (text, timed) in [
        (format!("Họp 14:00 ngày 3/1, chị Lan nói {said}"), false),
        (format!("Cuộc họp (14:00) có chị Lan nói {said}"), false),
        (format!("Họp lúc 9:30, chị Lan mở đầu: {said}."), false),
        (format!("会議（14:00開始）で{said}"), false),
        (format!("The meeting started at 14:00 and Lan said {said}"), false),
        (format!("16:30 Lan nói {said}"), false),
        (format!("Gửi lại lúc 3:30 chiều: {said}"), false),
        (format!("{said} (00:03)"), true),
        (format!("[00:01 – 00:09] {said}"), true),
        (format!("Lan, 00:03: {said}"), true),
    ] {
        let (code, out) = quotes(&text, TALK, &[]);
        assert_eq!((code, rules(&out).len(), out.contains(" 0 without a time")), (0, 0, timed), "{text}: {out}");
    }
    for text in [format!("{said} (14:05)"), format!("[14:05] Lan: {said}"), format!("{said} – 14:05"), format!("Lan (05:03) nói {said}"), format!("{said} [05:00-05:30]")] {
        let (code, out) = quotes(&text, TALK, &[]);
        assert!(code == 1 && out.contains("FAIL TQ02 line 1: stands at 00:03"), "{text}: {out}");
    }
    // parts that are minutes apart are two quotes, and a time between them belongs to neither
    let (code, out) = quotes("“Chào mọi người […] Tôi sẽ gửi biên bản” (07:00)", TALK, &[]);
    assert!(code == 1 && out.contains("CHECK TQ01 line 1: joined from places far apart, 00:03 and 14:05") && out.contains("FAIL TQ02"), "{out}");
    let (code, out) = quotes("“Chào mọi người […] là quá cao cho quý này” (00:25)", TALK, &[]);
    assert_eq!((code, rules(&out).len()), (0, 0), "{out}");
}

#[test]
fn test_tc11_capitals_before_a_mark() {
    for t in ["Khẩu hiệu ghi “ĐOÀN KẾT LÀ ĐÃ”.", "ĐÃ… thôi nhé.", "ĐÃ…thôi nhé", "‘KHÔNG THỂ NGÃ’", "“ĐÃ” và “NGÃ” – BÃ–", "«ĐÃ», «cá», «má»…"] {
        let all = sherpa(&[(0.0, 9.0, t), (10.0, 19.0, t), (20.0, 29.0, t)]);
        assert!(!run(&all, &[]).1.contains("TC11"), "{t}");
    }
    for t in ["Ã”ng Tuáº¥n Ä‘Ã£ nÃ³i", "TÃ”I ÄÃƒ NÃ“I", "tá»« chá»‘i", "Ã“c Ã’a"] {
        assert!(run(&sherpa(&[(0.0, 9.0, t)]), &[]).1.contains("CHECK TC11"), "{t}");
    }
}

#[test]
fn test_options_that_make_no_sense() {
    let vi = sherpa(&[(0.0, 4.0, VI)]);
    for (langs, want) in [("vn", ""), ("VIE", ""), ("vi-VN", ""), ("jp", "TC08"), ("eng", "TC08")] {
        assert_eq!(codes(&vi, &["--lang", langs]), want, "{langs}");
    }
    for args in [["--lang", "vx"], ["--lang", "vi,qq"], ["--speakers", "-3"], ["--speakers", "0"]] {
        assert_eq!(run(&vi, &args).0, 2, "{args:?}");
    }
    assert_eq!(quotes("“Chào mọi người, cuộc họp”", TALK, &["--tolerance", "-5"]).0, 2);
}

#[test]
fn test_tc04_holes_with_start_times_only() {
    let hole = "[00:01] Lan: chào\n[00:20] Lan: rồi\n[59:00] Lan: hết\n";
    let (_, out) = run(hole, &[]);
    assert!(out.contains("CHECK TC04 [00:21] no text for 3519 s, 00:21 to 59:00"), "{out}");
    // a long turn that is read slowly is no hole
    let words = "từ ".repeat(80);
    assert_eq!(codes(&format!("[00:01] Lan: {words}xong\n[01:15] Lan: hết\n").replace("từ từ", "một câu"), &["--json"]), "");
    let turn: Vec<String> = (0..60).map(|i| format!("câu{i}")).collect();
    assert_eq!(codes(&format!("[00:01] Lan: {}\n[01:15] Lan: hết\n", turn.join(" ")), &[]), "");
}

#[test]
fn test_laughter_and_borrowed_phrases() {
    for t in ["ha ".repeat(13), "vâng ".repeat(12), "ハ".repeat(30), "はい、".repeat(14), "no, ".repeat(14)] {
        let (code, out) = run(&sherpa(&[(0.0, 20.0, &t)]), &[]);
        assert!(code == 0 && out.contains("CHECK TC01"), "{t}: {out}");
    }
    for t in ["sử dụng ".repeat(12), "the export ".repeat(12), "在庫の".repeat(12)] {
        assert_eq!(run(&sherpa(&[(0.0, 20.0, &t)]), &[]).0, 1, "{t}");
    }
    for t in ["Team đã chốt phần end of the month report", "Anh gửi giúp em bản summary of the call from Emma nhé", "月末に end of the month report を確認します"] {
        assert_eq!(codes(&sherpa(&[(0.0, 9.0, t)]), &[]), "", "{t}");
    }
}
