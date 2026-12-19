use super::{clean_for_speech as c, *};
#[test]
fn test_windows_paths_become_file_names() {
    assert_eq!(c("I wrote the brief to D:\\home\\alex\\Documents\\Projects\\Voice-to-text\\INTENT-read-aloud.md today."),"I wrote the brief to INTENT-read-aloud.md today.");
    assert_eq!(
        c("See D:/home/me/repo/yappr/app.py:42 for details"),
        "See app.py for details."
    );
    assert_eq!(
        c("Log is in \\\\server\\share\\logs\\yappr.log"),
        "Log is in yappr.log."
    );
}
#[test]
fn test_quoted_paths_with_spaces() {
    assert_eq!(
        c("I found your old tool at `D:\\home\\alex\\Text to speech tool`."),
        "I found your old tool at Text to speech tool."
    );
    assert_eq!(
        c("Open \"C:\\Program Files\\Yappr\\yappr.exe\" now"),
        "Open yappr.exe now."
    );
}
#[test]
fn test_unix_and_relative_paths() {
    assert_eq!(
        c("Edit /home/me/project/src/main.ts and ~/notes/todo.md"),
        "Edit main.ts and todo.md."
    );
    assert_eq!(
        c("Changed yappr/app.py:136 and tests/test_hotkeys.py."),
        "Changed app.py and test hotkeys.py."
    );
    assert_eq!(
        c("It lives in ./tools/run_timed.ps1"),
        "It lives in run timed.ps1."
    );
}
#[test]
fn test_markdown_links_to_files_read_link_text() {
    assert_eq!(
        c("See [Bar.tsx:42](app/components/Bar.tsx:42) and [INTENT.md](INTENT.md)."),
        "See Bar.tsx and INTENT.md."
    );
}
#[test]
fn test_words_with_slashes_are_left_alone() {
    assert_eq!(
        c("Use and/or either way, 1/2 cup, on 11/23/2026."),
        "Use and/or either way, 1/2 cup, on 11/23/2026."
    );
}
#[test]
fn test_urls_become_site_names() {
    assert_eq!(
        c("Docs at https://www.github.com/rhasspy/piper/blob/main/README.md."),
        "Docs at github.com."
    );
    assert_eq!(
        c("Read <https://huggingface.co/onnx-community/Kokoro-82M-v1.0-ONNX>"),
        "Read huggingface.co."
    );
    assert_eq!(site_name("http://localhost:8080/x"), "localhost");
}
#[test]
fn test_markdown_symbols_not_read() {
    let s=c("## What changed\n\n- **Hotkeys**: `Ctrl+Alt+X` reads the highlight\n- *Speed* is saved\n1. First step\n> quoted note\n---\n| Keys | What it does |\n| --- | --- |\n| Ctrl+Alt+P | Pause |\n");
    assert_eq!(s,"What changed.\nHotkeys: Ctrl+Alt+X reads the highlight.\nSpeed is saved.\n1. First step.\nquoted note.\nKeys, What it does.\nCtrl+Alt+P, Pause.");
}
#[test]
fn test_code_blocks_skipped_inside_prose_but_read_when_alone() {
    assert_eq!(c("```\nprint('hi')\n```"), "print('hi').");
    assert_eq!(
        c("Run this:\n```powershell\n.venv\\Scripts\\python.exe -m pytest -q\n```\nThen restart."),
        "Run this:\nCode block.\nThen restart."
    );
}
#[test]
fn test_arrows_emoji_and_snake_case() {
    assert_eq!(c("stop -> paste in 0.2 s ✅ 🎉"), "stop to paste in 0.2 s.");
    assert_eq!(c("set read_speed to ~1.3"), "set read speed to about 1.3.");
}
#[test]
fn test_file_name_helper() {
    assert_eq!(file_name("D:\\home\\me\\"), "me");
    assert_eq!(file_name("yappr/app.py:12:5"), "app.py");
    assert_eq!(file_name("C:\\"), "C drive");
}
#[test]
fn test_real_ai_reply() {
    let s=c("I found your old tool at `D:\\home\\alex\\Text to speech tool`. It's an AutoHotkey script that uses Piper voices. I wrote the brief to [INTENT-read-aloud.md](INTENT-read-aloud.md). Your existing [INTENT.md](INTENT.md) is the Yappr brief.\n\n- **What you get:** highlight text, press Ctrl+Alt+X, and it starts reading within about 1 second.\n- **Old tool:** see D:\\home\\alex\\AppData\\Roaming\\Microsoft\\Windows\\Start Menu\\Programs\\Startup\\Read Aloud.lnk");
    for x in ["alex", "\\", "**", "]("] {
        assert!(!s.contains(x))
    }
    assert!(s.contains("Text to speech tool") && s.contains("INTENT-read-aloud.md"));
}
#[test]
fn test_relative_windows_paths_and_dotfiles() {
    assert_eq!(
        c("Activate it with `.venv\\Scripts\\Activate.ps1` or run src\\app\\main.py."),
        "Activate it with Activate.ps1 or run main.py."
    );
    assert_eq!(
        c("Run `py -3.12 -m venv .venv` first."),
        "Run py -3.12 -m venv .venv first."
    );
}
#[test]
fn test_comparisons_and_spaced_slashes() {
    assert_eq!(
        c("Pin `numpy<2` and keep python>3"),
        "Pin numpy below 2 and keep python above 3."
    );
    assert_eq!(
        c("about $15 / 1M chars, cost / latency"),
        "about $15 per 1M chars, cost or latency."
    );
}
#[test]
fn test_slash_lists_in_prose_are_kept() {
    assert_eq!(
        c("see src/app/main.py and src/components/"),
        "see main.py and components."
    );
    assert_eq!(
        c("client/server/database setups"),
        "client/server/database setups."
    );
    assert_eq!(c("pros/cons/risks"), "pros/cons/risks.");
    assert_eq!(c("Q1/Q2/Q3"), "Q1/Q2/Q3.");
    assert_eq!(c("Mon/Wed/Fri"), "Mon/Wed/Fri.");
    assert_eq!(c("read/write/execute"), "read/write/execute.");
    assert_eq!(c("black/white/grey"), "black/white/grey.");
    assert_eq!(
        c("co-op/joint-venture/partnership"),
        "co-op/joint-venture/partnership."
    );
    assert_eq!(c("TCP/IP"), "TCP/IP.");
}
#[test]
fn test_programming_symbols_read_sensibly() {
    assert_eq!(
        c("Written in C# and F#."),
        "Written in C sharp and F sharp."
    );
    assert_eq!(
        c("a 3 * 4 grid, 1920×1080"),
        "a 3 times 4 grid, 1920 times 1080."
    );
}
#[test]
fn short_first() {
    let s=c("Here's the short version of everything that changed in this branch today, with details. The second sentence is normal. Third.");
    check(&s);
}
fn check(s: &str) {
    let cs = chunks(s);
    assert!(spoken_len(&cs[0].text) <= 30);
    assert_eq!(
        cs.iter()
            .map(|c| c.text.as_str())
            .collect::<Vec<_>>()
            .join(" "),
        s
    );
    let mut n = 0;
    for x in cs {
        let k = spoken_len(&x.text);
        assert!(k <= 150 && k <= (n * 6 / 5).max(60) + 1);
        n += k
    }
}
#[test]
fn long() {
    check(
        "Yappr reads highlighted text aloud using a local voice, so nothing leaves your computer. "
            .repeat(40)
            .trim(),
    )
}
#[test]
fn symbols() {
    assert_eq!(chunks("...\n—\nHello there.")[0].text, "Hello there.")
}
#[test]
fn joined() {
    let cs=chunks("Done. I fixed the paste bug in paste.py and reran the tests: all 74 pass. See progress.md for the log.");
    assert!(cs[0].text.starts_with("Done. I fixed") && (20..=30).contains(&cs[0].text.len()))
}
#[test]
fn growth() {
    let p = (0..60)
        .map(|i| {
            format!(
                "Sentence number {i} is a fairly ordinary sentence of normal length for a reply."
            )
        })
        .collect::<Vec<_>>()
        .join(" ");
    check(&p);
    assert!(chunks(&p)[2..].iter().all(|x| x.text.ends_with("reply.")))
}
#[test]
fn digits() {
    check(&c("Microsoft Windows. Version 10.0.26300.10075, build 2026.11.23, patch 4,512,331 of 9,000,000. Done."))
}
#[test]
fn huge() {
    for s in ["*a ".repeat(30000), "a. ".repeat(50000), "x".repeat(300000)] {
        let t = std::time::Instant::now();
        c(&s);
        assert!(t.elapsed().as_secs_f32() < 1.5)
    }
}

#[test]
fn fixes2_markup() {
    assert_eq!(
        c("ftp://www.example.org:80/docs and www.example.org/docs"),
        "example.org and example.org."
    );
    assert_eq!(
        c("- [x] <b>Done</b>\n- [ ] ![Plan](diagram.png)"),
        "Done.\nPlan."
    );
    assert_eq!(
        c("A & B \u{2248} 2, C \u{2265} 1, D \u{2264} 5"),
        "A and B about 2, C at least 1, D at most 5."
    );
}
