# misaki lexicons

Pronunciation dictionaries for the read-aloud voice, converted from misaki's `us_gold`, `us_silver`, `gb_gold`
and `gb_silver` JSON files (github.com/hexgrad/misaki, Apache-2.0) by `crates/yappr-tts/tools/build_lexicon.py`.
Kokoro was trained on misaki phonemes. The release ships these as `lexicons/` next to `yappr.exe`
(`tools/package.ps1`); without them read-aloud falls back to espeak-ng pronunciation.
