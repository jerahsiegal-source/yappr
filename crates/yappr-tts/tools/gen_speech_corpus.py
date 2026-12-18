"""Generate tests/fixtures/speech_text_corpus.json: Python's clean_for_speech + chunks outputs on a
large corpus of tricky inputs, so the Rust port can be checked for identical results.

    PYTHONPATH=<worktree> python crates/yappr-tts/tools/gen_speech_corpus.py
"""
import json
import random
from pathlib import Path

from yappr.speech_text import chunks, clean_for_speech, spoken_len

FRAGS = [
    "Hello there.", "Done.", "I fixed it", "See D:\\home\\me\\repo\\yappr\\app.py:42 for details",
    "Open \"C:\\Program Files\\Yappr\\yappr.exe\" now", "`D:\\home\\alex\\Text to speech tool`",
    "Edit /home/me/project/src/main.ts", "~/notes/todo.md", "./tools/run_timed.ps1", "../a/b.c",
    "yappr/app.py:136", "tests/test_hotkeys.py.", "src/components/", "and/or", "1/2 cup", "11/23/2026",
    "pros/cons/risks", "TCP/IP", "Q1/Q2/Q3", "https://www.github.com/rhasspy/piper/blob/main/README.md.",
    "<https://huggingface.co/onnx-community/Kokoro-82M-v1.0-ONNX>", "http://localhost:8080/x", "www.example.org/path?q=1#x",
    "ftp://files.example.com:21/pub", "https://user@host.io/a)", "(see https://a.b/c).",
    "## Heading", "# H1", "###### H6", "- bullet item", "* star item", "+ plus item", "• dot item", "▪ sq", "◦ ring",
    "1. First step", "> quoted note", ">> nested quote", "---", "***", "___", "- - -", "| a | b |", "| --- | :---: |",
    "|x|y|z|", "a | b | c", "- [ ] todo", "- [x] done", "**bold** text", "__bold__ too", "*italic* word", "_under_ word",
    "snake_case_name", "a * b", "2*3", "3 × 4", "1920×1080", "`code span`", "``double `tick` span``",
    "![alt text](img.png)", "[link](http://x.y)", "[Bar.tsx:42](app/components/Bar.tsx:42)", "[file.py:3:4](x)",
    "<b>html</b>", "<div class=\"x\">", "</span>", "->", "→", "=>", "⇒", "⟶", "<-", "←", "a & b", "C#", "F#", "G#",
    "~1.3", "~ $5", "≈ 10", ">= 3", "≥4", "<= 9", "≤2", "numpy<2", "python>3", "$15 / 1M chars", "cost / latency",
    "✅", "🎉", "👍🏽", "🇺🇸", "❤️", "1️⃣", "e.g. this", "i.e. that", "etc. and", "vs. them", "Mr. Smith", "Mrs. Jones",
    "Dr. Who", "St. Louis", "approx. 5", "No. 7", "Version 10.0.26300.10075", "4,512,331", "9,000,000", "$1,299.99",
    "3.14159", "50%", "2026-12-17", "10:45 am", "v1.2.3", "( )", "()", "(  )", "word .", "a .venv folder", "end ...",
    "Wait!!", "What?!", "Really...", "Ok..", "\"Quoted sentence.\" Next", "'Single.' Then", "(Paren.) After",
    "[Bracket.] More", "x\u00a0y", "tab\there", "line\r\nbreak", "cr\rreturn", "\u2003em space", "\u200bzero width",
    "naïve café", "Zoë's résumé", "Ünïcödé", "日本語のテキスト。", "Привет, мир.", "مرحبا", "x²", "H₂O", "①②", "½ cup",
    "٣ items", "C:\\", "D:/", "\\\\server\\share\\logs\\yappr.log", ".venv\\Scripts\\Activate.ps1", "src\\app\\main.py",
    "py -3.12 -m venv .venv", "foo.bar.baz", "a/b/c.tar.gz", "user@example.com", "@mention", "#hashtag", "100 / 2",
    "x / y / z", "A - B", "A — B", "A – B", "semi; colon: comma,", "Sentence one. Sentence two? Sentence three!",
    "lower. lower again", "UPPER. Next", "3. Numbered", "\"quote\"", "“curly”", "‘single’", "«guillemets»",
    "~~strike~~", "^caret^", "{braces}", "back\\slash", "pipe|char", "under_score_", "_lead", "trail_",
]

LONG = ("Yappr reads highlighted text aloud using a local voice, so nothing leaves your computer. " * 30).strip()

FIXED = [
    r"I wrote the brief to D:\home\alex\Documents\Projects\Voice-to-text\INTENT-read-aloud.md today.",
    "## What changed\n\n- **Hotkeys**: `Ctrl+Alt+X` reads the highlight\n- *Speed* is saved\n1. First step\n> quoted note\n---\n| Keys | What it does |\n| --- | --- |\n| Ctrl+Alt+P | Pause |\n",
    "Run this:\n```powershell\n.venv\\Scripts\\python.exe -m pytest -q\n```\nThen restart.",
    "```\nprint('hi')\n```", "~~~\ncode\n~~~\nafter", "```py\nunterminated fence\nmore", "  ```\nindented\n  ```",
    "Done. I fixed the paste bug in paste.py and reran the tests: all 74 pass. See progress.md for the log.",
    " ".join(f"Sentence number {i} is a fairly ordinary sentence of normal length for a reply." for i in range(60)),
    "Microsoft Windows. Version 10.0.26300.10075, build 2026.11.23, patch 4,512,331 of 9,000,000. Done.",
    LONG, "x" * 2500, ("word " * 900).strip(), ("Short. " * 600).strip(), "a" * 2001 + " b",
    "...\n—\nHello there.", "", "   ", "\n\n\n", "!!!", "—",
    "Here's the short version of everything that changed in this branch today, with details. The second sentence is normal. Third.",
]


def main() -> None:
    rnd = random.Random(1234)
    inputs = list(FIXED) + list(FRAGS)
    seps = [" ", " ", " ", "\n", "\n\n", ", ", ". ", "; ", " - ", "\t", ""]
    for _ in range(1400):
        n = rnd.randint(1, 9)
        s = ""
        for i in range(n):
            s += rnd.choice(FRAGS)
            if i < n - 1:
                s += rnd.choice(seps)
        if rnd.random() < 0.1:
            s = "```\n" + s + "\n```\n" + rnd.choice(FRAGS)
        if rnd.random() < 0.05:
            s = s * rnd.randint(5, 40)
        inputs.append(s)
    out = []
    for s in inputs:
        cleaned = clean_for_speech(s)
        out.append({"input": s, "clean": cleaned, "spoken_len": spoken_len(s),
                    "chunks": [[c.text, c.pause] for c in chunks(cleaned)]})
    p = Path(__file__).resolve().parents[1] / "tests" / "fixtures" / "speech_text_corpus.json"
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(json.dumps(out, ensure_ascii=False, indent=0), encoding="utf-8")
    print(len(out), "cases ->", p)


if __name__ == "__main__":
    main()
