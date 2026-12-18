//! Port of tests/test_speech_text.py, plus a fixture comparing against Python on a large corpus.

use yappr_tts::speech_text::{chunks, clean_for_speech, file_name, site_name, spoken_len};

fn c(s: &str) -> String {
    clean_for_speech(s)
}

#[test]
fn windows_paths_become_file_names() {
    assert_eq!(
        c(r"I wrote the brief to D:\home\alex\Documents\Projects\Voice-to-text\INTENT-read-aloud.md today."),
        "I wrote the brief to INTENT-read-aloud.md today."
    );
    assert_eq!(c(r"See D:/home/me/repo/yappr/app.py:42 for details"), "See app.py for details.");
    assert_eq!(c(r"Log is in \\server\share\logs\yappr.log"), "Log is in yappr.log.");
}

#[test]
fn quoted_paths_with_spaces() {
    assert_eq!(
        c(r"I found your old tool at `D:\home\alex\Text to speech tool`."),
        "I found your old tool at Text to speech tool."
    );
    assert_eq!(c("Open \"C:\\Program Files\\Yappr\\yappr.exe\" now"), "Open yappr.exe now.");
}

#[test]
fn unix_and_relative_paths() {
    assert_eq!(c("Edit /home/me/project/src/main.ts and ~/notes/todo.md"), "Edit main.ts and todo.md.");
    assert_eq!(c("Changed yappr/app.py:136 and tests/test_hotkeys.py."), "Changed app.py and test hotkeys.py.");
    assert_eq!(c("It lives in ./tools/run_timed.ps1"), "It lives in run timed.ps1.");
}

#[test]
fn markdown_links_to_files_read_link_text() {
    assert_eq!(c("See [Bar.tsx:42](app/components/Bar.tsx:42) and [INTENT.md](INTENT.md)."), "See Bar.tsx and INTENT.md.");
}

#[test]
fn words_with_slashes_are_left_alone() {
    assert_eq!(c("Use and/or either way, 1/2 cup, on 11/23/2026."), "Use and/or either way, 1/2 cup, on 11/23/2026.");
}

#[test]
fn urls_become_site_names() {
    assert_eq!(c("Docs at https://www.github.com/rhasspy/piper/blob/main/README.md."), "Docs at github.com.");
    assert_eq!(c("Read <https://huggingface.co/onnx-community/Kokoro-82M-v1.0-ONNX>"), "Read huggingface.co.");
    assert_eq!(site_name("http://localhost:8080/x"), "localhost");
}

#[test]
fn markdown_symbols_not_read() {
    let text = "## What changed\n\n\
        - **Hotkeys**: `Ctrl+Alt+X` reads the highlight\n\
        - *Speed* is saved\n\
        1. First step\n\
        > quoted note\n\
        ---\n\
        | Keys | What it does |\n| --- | --- |\n| Ctrl+Alt+P | Pause |\n";
    let out = c(text);
    for junk in ["**", "#", "`", "|", "---", "> "] {
        assert!(!out.contains(junk), "{junk} in {out}");
    }
    assert_eq!(
        out.split('\n').collect::<Vec<_>>(),
        vec![
            "What changed.",
            "Hotkeys: Ctrl+Alt+X reads the highlight.",
            "Speed is saved.",
            "1. First step.",
            "quoted note.",
            "Keys, What it does.",
            "Ctrl+Alt+P, Pause.",
        ]
    );
}

#[test]
fn code_blocks_skipped_inside_prose_but_read_when_alone() {
    let prose = "Run this:\n```powershell\n.venv\\Scripts\\python.exe -m pytest -q\n```\nThen restart.";
    assert_eq!(c(prose).split('\n').collect::<Vec<_>>(), vec!["Run this:", "Code block.", "Then restart."]);
    assert_eq!(c("```\nprint('hi')\n```"), "print('hi').");
}

#[test]
fn arrows_emoji_and_snake_case() {
    assert_eq!(c("stop -> paste in 0.2 s ✅ 🎉"), "stop to paste in 0.2 s.");
    assert_eq!(c("set read_speed to ~1.3"), "set read speed to about 1.3.");
}

#[test]
fn file_name_helper() {
    assert_eq!(file_name("D:\\home\\me\\"), "me");
    assert_eq!(file_name("yappr/app.py:12:5"), "app.py");
    assert_eq!(file_name("C:\\"), "C drive");
}

#[test]
fn real_ai_reply() {
    let reply = "I found your old tool at `D:\\home\\alex\\Text to speech tool`. It's an AutoHotkey script that uses \
        Piper voices. I wrote the brief to [INTENT-read-aloud.md](INTENT-read-aloud.md). Your existing \
        [INTENT.md](INTENT.md) is the Yappr brief.\n\n\
        - **What you get:** highlight text, press Ctrl+Alt+X, and it starts reading within about 1 second.\n\
        - **Old tool:** see D:\\home\\alex\\AppData\\Roaming\\Microsoft\\Windows\\Start Menu\\Programs\\Startup\\Read Aloud.lnk";
    let out = c(reply);
    assert!(!out.contains("alex") && !out.contains('\\') && !out.contains("**") && !out.contains("]("));
    assert!(out.contains("Text to speech tool") && out.contains("INTENT-read-aloud.md"));
}

#[test]
fn chunks_short_first_then_sentences() {
    let text = c("Here's the short version of everything that changed in this branch today, with details. \
                  The second sentence is normal. Third.");
    let cs = chunks(&text);
    assert!(cs[0].text.chars().count() <= 30);
    assert_eq!(cs.iter().map(|x| x.text.as_str()).collect::<Vec<_>>().join(" ").replace("  ", " "), text);
    assert!(cs.iter().all(|x| x.text.chars().count() <= 150));
}

#[test]
fn chunks_cover_long_text_without_loss() {
    let para = "Yappr reads highlighted text aloud using a local voice, so nothing leaves your computer. ".repeat(40);
    let para = para.trim();
    let cs = chunks(para);
    assert_eq!(cs.iter().map(|x| x.text.as_str()).collect::<Vec<_>>().join(" "), para);
    assert!(cs.iter().all(|x| x.text.chars().count() <= 150));
}

#[test]
fn chunks_skip_symbol_only_pieces() {
    assert_eq!(chunks("...\n—\nHello there.")[0].text, "Hello there.");
}

#[test]
fn short_opening_sentence_is_joined_with_the_next_words() {
    let cs = chunks("Done. I fixed the paste bug in paste.py and reran the tests: all 74 pass. See progress.md for the log.");
    assert!(cs[0].text.starts_with("Done. I fixed"));
    let n = cs[0].text.chars().count();
    assert!((20..=30).contains(&n));
}

#[test]
fn chunks_grow_gradually_so_playback_never_waits() {
    let para = (0..60)
        .map(|i| format!("Sentence number {i} is a fairly ordinary sentence of normal length for a reply."))
        .collect::<Vec<_>>()
        .join(" ");
    let cs = chunks(&para);
    let mut total = spoken_len(&cs[0].text);
    for ch in &cs[1..] {
        assert!(spoken_len(&ch.text) <= 60usize.max((total as f64 * 1.2) as usize) + 1);
        total += spoken_len(&ch.text);
    }
    assert!(cs.iter().map(|c| c.text.chars().count()).max().unwrap() <= 150);
    assert!(cs[2..].iter().all(|c| c.text.ends_with("reply.")));
    assert_eq!(cs.iter().map(|x| x.text.as_str()).collect::<Vec<_>>().join(" "), para);
}

#[test]
fn relative_windows_paths_and_dotfiles() {
    assert_eq!(
        c(r"Activate it with `.venv\Scripts\Activate.ps1` or run src\app\main.py."),
        "Activate it with Activate.ps1 or run main.py."
    );
    assert_eq!(c("Run `py -3.12 -m venv .venv` first."), "Run py -3.12 -m venv .venv first.");
}

#[test]
fn comparisons_and_spaced_slashes() {
    assert_eq!(c("Pin `numpy<2` and keep python>3"), "Pin numpy below 2 and keep python above 3.");
    assert_eq!(c("about $15 / 1M chars, cost / latency"), "about $15 per 1M chars, cost or latency.");
}

#[test]
fn slash_lists_in_prose_are_kept() {
    for s in [
        "client/server/database setups",
        "pros/cons/risks",
        "Q1/Q2/Q3",
        "Mon/Wed/Fri",
        "read/write/execute",
        "black/white/grey",
        "co-op/joint-venture/partnership",
        "TCP/IP",
    ] {
        assert_eq!(c(s), format!("{s}."), "{s}");
    }
    assert_eq!(c("see src/app/main.py and src/components/"), "see main.py and components.");
}

#[test]
fn programming_symbols_read_sensibly() {
    assert_eq!(c("Written in C# and F#."), "Written in C sharp and F sharp.");
    assert_eq!(c("a 3 * 4 grid, 1920×1080"), "a 3 times 4 grid, 1920 times 1080.");
}

#[test]
fn huge_selections_clean_quickly() {
    // Python's bound is 1.5 s; debug builds of the regex engines are much slower than release, so the
    // bound is checked strictly only in release (`cargo test --release`).
    let limit = if cfg!(debug_assertions) { 20.0 } else { 1.5 };
    for text in ["*a ".repeat(30_000), "a. ".repeat(50_000), "x".repeat(300_000)] {
        let t = std::time::Instant::now();
        c(&text);
        let el = t.elapsed().as_secs_f64();
        assert!(el < limit, "{el}");
    }
}

#[test]
fn digit_heavy_text_grows_slowly() {
    let text = c("Microsoft Windows. Version 10.0.26300.10075, build 2026.11.23, patch 4,512,331 of 9,000,000. Done.");
    let cs = chunks(&text);
    let mut total = spoken_len(&cs[0].text);
    assert!(total <= 30);
    for ch in &cs[1..] {
        assert!(spoken_len(&ch.text) <= 60usize.max((total as f64 * 1.2) as usize) + 1);
        total += spoken_len(&ch.text);
    }
}

/// Every input of the Python-generated corpus cleans and chunks exactly as Python does.
#[test]
fn matches_python_on_corpus() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/speech_text_corpus.json");
    let data: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).expect("fixture")).unwrap();
    let cases = data.as_array().unwrap();
    assert!(cases.len() >= 500, "corpus too small: {}", cases.len());
    let mut bad = Vec::new();
    for case in cases {
        let input = case["input"].as_str().unwrap();
        let want = case["clean"].as_str().unwrap();
        let got = clean_for_speech(input);
        if got != want {
            bad.push(format!("CLEAN {input:?}\n  py: {want:?}\n  rs: {got:?}"));
            continue;
        }
        let want_chunks: Vec<(String, f64)> = case["chunks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| (c[0].as_str().unwrap().to_string(), c[1].as_f64().unwrap()))
            .collect();
        let got_chunks: Vec<(String, f64)> = chunks(&got).into_iter().map(|c| (c.text, c.pause)).collect();
        if got_chunks != want_chunks {
            bad.push(format!("CHUNKS {got:?}\n  py: {want_chunks:?}\n  rs: {got_chunks:?}"));
        }
        if let Some(sl) = case["spoken_len"].as_u64() {
            assert_eq!(spoken_len(input) as u64, sl, "{input:?}");
        }
    }
    assert!(bad.is_empty(), "{} of {} differ:\n{}", bad.len(), cases.len(), bad.iter().take(15).cloned().collect::<Vec<_>>().join("\n"));
}

// ---------------------------------------------------------------- natural opener (Rust addition)

#[test]
fn natural_opener_keeps_a_short_first_sentence_whole() {
    use yappr_tts::speech_text::{chunks_natural, OPENER_STRETCH};
    let t = "Here's a quick summary of the changes I made. First, I updated the config file so the server starts on port 8080.";
    let plain = chunks(t);
    assert_ne!(plain[0].text, "Here's a quick summary of the changes I made.", "plain opener cuts mid-sentence");
    let nat = chunks_natural(t);
    assert_eq!(nat[0].text, "Here's a quick summary of the changes I made.");
    assert!(spoken_len(&nat[0].text) <= OPENER_STRETCH);
    // nothing is lost or reordered
    let join = |v: &[yappr_tts::Chunk]| v.iter().map(|c| c.text.clone()).collect::<Vec<_>>().join(" ");
    assert_eq!(join(&nat), join(&plain));
}

#[test]
fn natural_opener_cuts_a_long_sentence_at_its_clause() {
    use yappr_tts::speech_text::chunks_natural;
    let t = "Although the build passed on my machine, the tests failed in CI because the cache was stale.";
    let nat = chunks_natural(t);
    assert_eq!(nat[0].text, "Although the build passed on my machine,");
    // no clause mark within reach: same opener as plain chunks
    let t2 = "Photosynthesis converts light energy into chemical energy that plants store for later use.";
    assert_eq!(chunks_natural(t2)[0].text, chunks(t2)[0].text);
    // short first sentence: identical to plain
    let t3 = "Done. The file is saved and the app restarted.";
    assert_eq!(chunks_natural(t3)[0].text, chunks(t3)[0].text);
}
