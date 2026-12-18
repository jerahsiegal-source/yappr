# Read-aloud samples: baseline (Python app) vs candidate (Rust yappr-tts default)

- Voice af_heart. Baseline: Python app pipeline (kokoro-onnx 0.6.1, espeak-ng en-us G2P, Python chunking).
- Candidate: Rust `yappr-tts` as shipped: misaki G2P (lexicons + rules, espeak fallback), natural opener, same model (onnx/model_quantized.onnx).
- Rendered offline: chunks synthesized back to back with the reader's pauses (pause / speed).
- Loudness-matched: every file scaled to the same voiced RMS (-20 dBFS), 16-bit PCM, 24 kHz mono.
- WER: Parakeet TDT 0.6B v2 (int8, onnx_asr, as yappr/stt.py) vs the cleaned text, lowercase, punctuation dropped.

| text | speed | baseline | dur s | WER | candidate | dur s | WER |
|---|---|---|---|---|---|---|---|
| names | 1.0 | baseline_names_1.0.wav | 13.31 | 25.8% | candidate_names_1.0.wav | 12.24 | 19.4% |
| names | 1.3 | baseline_names_1.3.wav | 10.73 | 29.0% | candidate_names_1.3.wav | 9.96 | 19.4% |
| numbers | 1.0 | baseline_numbers_1.0.wav | 26.91 | 5.9% | candidate_numbers_1.0.wav | 25.41 | 7.8% |
| numbers | 1.3 | baseline_numbers_1.3.wav | 22.24 | 7.8% | candidate_numbers_1.3.wav | 20.71 | 5.9% |
| passage | 1.0 | baseline_passage_1.0.wav | 100.24 | 3.5% | candidate_passage_1.0.wav | 98.85 | 3.2% |
| passage | 1.3 | baseline_passage_1.3.wav | 82.27 | 3.2% | candidate_passage_1.3.wav | 80.71 | 4.4% |
| prose | 1.0 | baseline_prose_1.0.wav | 14.7 | 2.2% | candidate_prose_1.0.wav | 13.87 | 2.2% |
| prose | 1.3 | baseline_prose_1.3.wav | 11.92 | 2.2% | candidate_prose_1.3.wav | 11.39 | 2.2% |
| questions | 1.0 | baseline_questions_1.0.wav | 12.54 | 0.0% | candidate_questions_1.0.wav | 12.19 | 0.0% |
| questions | 1.3 | baseline_questions_1.3.wav | 10.28 | 0.0% | candidate_questions_1.3.wav | 10.02 | 0.0% |
| technical | 1.0 | baseline_technical_1.0.wav | 33.26 | 6.9% | candidate_technical_1.0.wav | 32.07 | 3.5% |
| technical | 1.3 | baseline_technical_1.3.wav | 27.48 | 8.1% | candidate_technical_1.3.wav | 26.21 | 6.9% |

Total WER: baseline 60/1142 = 5.25%, candidate 54/1142 = 4.73%

ASR transcripts per file: wer.json.

Notes:
- candidate_passage_1.3: 4 of its 14 errors are "Consider a typical morning." missing from the VAD-segmented transcript. The audio has it: transcribing 12 s windows around it without VAD (14 s, 18 s, 22 s) hears the sentence every time. So it is a segmentation artefact, not a synthesis error.
- Long files (over 20 s) go through Silero VAD segments, as the app's meeting path does. Short files are transcribed whole.
- numbers: the baseline reads "$4.2 million" as "$1.4.2 million" and "$1,299.00" as "$1.1,299.00" (espeak says "one dollar" first). The candidate reads both as written.

## Texts (as written; both pipelines clean them the same way first)

### names

```
Siobhan Nguyen met Joaquin Phoenix and Hermione Okafor in Worcester. Later, Dr. Patel flew from Reykjavik to Guangzhou with Mr. Szymanski, while Ms. Fitzgerald stayed in Leicester to meet Saoirse Ronan.
```

### numbers

```
Our Q3 revenue grew 23% year-over-year to $4.2 million. The meeting is at 3:30 PM on Tuesday, March 4th, 2025. The invoice total was $1,299.00, due within 30 days, and the population grew from 6,042,118 in 1999 to 7.8 billion people worldwide.
```

### passage

```
When people first imagine a voice assistant that reads text aloud, they usually think about the voice itself: whether it sounds warm, whether it sounds human, whether it mispronounces their name. Those things matter, but in daily use the details that decide whether you keep using it are quieter ones. How long do you wait before the first word? Does it pause in sensible places, or does it run sentences together and then stop in the middle of a thought? Does it read a price as a price and a date as a date?

Consider a typical morning. You ask your assistant to summarise a long email thread, and it answers with four paragraphs. You could read them, but you are making coffee, so you press a key and listen instead. The first sentence starts almost immediately. The voice slows a little at the end of each sentence and takes a breath between paragraphs, the way a person would. When it reaches a list of figures, it says forty two thousand dollars rather than four two zero zero zero. When it meets a file name or a web address, it reads only the part you care about.

None of this is glamorous, and most of it goes unnoticed when it works. But each small mistake pulls your attention away from the meaning and toward the machine. A reader that pauses mid-clause makes you wonder whether it has crashed. A reader that stumbles over a name makes you doubt everything else it says. Good speech is mostly the absence of these interruptions.

That is why the work on a reader like this one is less about a single breakthrough and more about patience: listening to hundreds of sentences, noticing which ones sound wrong, and fixing the rules one at a time, without making the voice slower to start or heavier on the computer it runs on.
```

### prose

```
The rain had stopped by the time we reached the harbour. Fishing boats rocked gently against the pier, and somewhere a radio was playing an old song. We walked along the water without saying much, happy just to be outside after a long week indoors.
```

### questions

```
Did you remember to send the invoice? If not, could you do it before noon? Also, what time does the train leave tomorrow, and would you rather take the early one or the late one? Wait, are you serious? That's incredible!
```

### technical

```
Here's a quick summary of the changes I made:

1. **Fixed the paste bug** in `yappr/paste.py` — the clipboard was restored before the target app read it.
2. Updated `config.toml` so the server starts on port 8080 instead of 3000.
3. Added a retry with exponential backoff (up to 5 attempts) around the HTTP call.

To test it, run `cargo test -p yappr-tts --release` and then open https://github.com/example/yappr/pull/42 to review the diff. If the build still fails, delete the `target/` folder and try again.
```
