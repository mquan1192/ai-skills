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
