# Read-aloud evidence

Started from clean rust/t3-loop at 8c4e0b2. The Python modules, tests and
read_bench.py had no changes versus f8eef60. This is component evidence on the
shared Windows host. The owner listening decision and integrated hotkey,
clipboard, profile, idle, device-switch and clean-install checks are open.

## Performance

The pre-change run of python tools/read_bench.py --long-listen 10 --speed 1.3
is in pre.txt. The Python tool always prints “full listen” for the long input.
Only ten seconds were observed. The three short starts were 0.453, 0.484 and
0.563 seconds. The long start was 0.672 seconds. No gaps were recorded.

The five interleaved runs in bench.jsonl used tools/tts_compare.py and the
release read_bench example. Each process loaded and warmed once, then read
both inputs at both speeds. Long input was limited to 12 seconds per read.
The 10 ms sink excludes OS device latency. CPU before each process was
74.1–100%. Other workloads were active. Precision probes also overlapped
offline rendering. The host did not provide isolated acceptance conditions.
Treat these numbers as diagnostic. In particular the no-gap gate failed.

| Input | Python first audio / synth s | Rust first audio / synth s | Python / Rust total gaps |
|---|---|---|---|
| Short 1.3× | 1.953 / 1.922 | 0.972 / 0.895 | 3 / 3 |
| Long 1.3× | 1.750 / 1.719 | 0.993 / 0.984 | 6 / 3 |
| Short 2× | 1.000 / 0.984 | 0.905 / 0.891 | 2 / 2 |
| Long 2× | 0.984 / 0.953 | 0.821 / 0.814 | 4 / 10 |

Median load was 4.859 s Python and 2.822 s Rust. Voice-ready median working set
and private committed MiB were 231.0 / 226.2 Python and 183.7 / 190.6 Rust.
Python iteration zero captured just the venv launcher and is excluded from
memory. Iterations 1–4 include both launcher and interpreter. The updated
script sums the process tree directly. summary.jsonl includes nearest-rank
p95, counts and total gap duration, computed by tools/tts_summary.py.

precision.jsonl measured ready working set / private MiB of 183.6 / 190.5
for int8, 401.5 / 412.9 for fp16 and 391.8 / 405.3 for fp32. Both higher
precision exports exceeded baseline memory. Keep int8 and Heart. The
alternative exports were screened for memory before listening tests.

## Listening

Run tools/tts_samples.py python rust match in the baseline environment after
building the release example. WAVs remain in target/tts-samples. index.json
has scripts, filenames, durations and matched RMS. The largest pair delta
was 0.000031 dB. RMS is an amplitude proxy for loudness. Listen at both
1.0 and 1.3 using the corresponding speed in each filename.

| Listen for | Before | After |
|---|---|---|
| Clause and conjunction boundaries, short continuation pauses | prose-1.3-python.wav | prose-1.3-rust.wav |
| Preserved question punctuation and transition into the next sentence | questions-1.3-python.wav | questions-1.3-rust.wav |
| Spoken title and name boundaries | names-1.3-python.wav | names-1.3-rust.wav |
| Money, US dates, time and units | numbers-1.3-python.wav | numbers-1.3-rust.wav |
| API letters, filename and site after cleanup | technical-1.3-python.wav | technical-1.3-rust.wav |
| Paragraph breaks and endpoint fades across repeated transitions | sustained-1.0-python.wav | sustained-1.0-rust.wav |

The candidate preserves 12 ms before and 32 ms after threshold crossings and
applies 3 ms fades. Clause pauses are 90 ms and forced continuations 15 ms at
normal speed. Sentence and line pauses remain 220 and 320 ms. Line boundaries
end chunks after the minimum opener. This favors audible paragraph separation.

tools/tts_wer.py used local int8 Parakeet with the same text canonicalization
on each side. wer.jsonl contains all transcripts. Python had 21/1448 errors
(1.45%) and Rust 8/1448 (0.55%). All candidate errors were on numeric text.
Formatting differences including “9.05” versus “9 oh 5” count as edits.
The candidate date transcribed as “November 23rd, 2026” at both speeds,
where the baseline produced “11 slash 23 slash 2026”. Three baseline
“Across” words transcribed as “Cross” in sustained speech at 1.3×.
The sustained script repeats a framework with a different day and event per
paragraph. These scores do not establish subjective preference.

## Native checks

The release voices example used stand-alone DLL copies outside the venv with
PATH restricted to Windows and System32. native.txt records eight nonempty
finite clips and termination of a running inference. A subsequent read also
succeeded. The test identified the eSpeak voice name “en” for Great Britain.
The comparison audio uses af_heart only. Bench and sample capture preceded
the UK identifier fix, output backend reporting, cleanup of matched emphasis,
and a producer wakeup optimization. Repeat acceptance on the integrated build.

## Output device

speakers.txt records the first real-device run. PortAudio enumeration took
too long. The final backend opens WASAPI directly with event-driven rendering
and retains PortAudio WASAPI/MME fallback. direct.txt records the repeat with
the same three-chunk text, using the native DLL staging described above.

    "When the rain finally stopped, we walked down to the river. Did you find what you were looking for?" | target/release/examples/read_bench.exe play 1.3
    "When the rain finally stopped, we walked down to the river. Did you find what you were looking for?" | target/release/examples/read_bench.exe play 2

At 1.3? first delivery moved from 3.460 to 0.699 s with 0.681 s synthesis.
At 2? it moved from 5.786 to 1.545 s with 1.425 s synthesis. Both direct
reads reported zero queue underruns and zero device underflows. This checks
delivery to a real endpoint, without acoustic or loopback confirmation.
These single trials under changing host load cannot establish a latency
distribution. threads.jsonl records a diagnostic sweep with TTS_THREADS
set to 3, 6, 2 and 4, using the same short input and ten seconds of each
long read. All settings had gaps under contention, so retain six threads.
