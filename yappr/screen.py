"""Spell names and email addresses the way the window you're dictating into spells them.

Off unless the user turns on "screen context". When a dictation starts, Yappr reads the text of the
foreground window (UI Automation, password fields skipped) in the background while the user talks, and
keeps only the names, email addresses and unusual words in it, in memory, for that one dictation.

After transcription, a word that sounds like one of those ("Brian" said, "Bryan" on screen) takes the
on-screen spelling, and a spoken email address ("bryan dot kim at example dot com") becomes the exact
address on screen. Nothing is added that wasn't said, and near-but-different names ("Brianna") don't
match. Only the few on-screen terms that are close to something in the dictation go to the cleanup AI.
"""
from __future__ import annotations

import logging
import re
import threading
from concurrent.futures import Future

from .learn import COMMON, NAME_WORDS

log = logging.getLogger(__name__)

EMAIL = re.compile(r"[A-Za-z0-9][A-Za-z0-9._%+-]*@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)*\.[A-Za-z]{2,}")
_WORD = re.compile(r"[A-Za-z][A-Za-z'’-]*[A-Za-z]")
MAX_TERMS = 400  # kept per dictation, in memory only
MAX_HINTS = 12  # sent to the AI, and only those close to something said


def _is_term(w: str) -> bool:
    if len(w) < 3 or w.lower() in COMMON:
        return False
    return w[0].isupper() or bool(re.search(r"[a-z][A-Z]", w))  # a name or brand ("Bryan", "iPhone")


def extract_terms(text: str) -> dict:
    """{"emails": [...], "words": [...]} from a window's text: what's worth spelling like the screen."""
    emails, words, seen = [], [], set()
    for m in EMAIL.findall(text or ""):
        if m.lower() not in seen:
            seen.add(m.lower())
            emails.append(m)
    no_mail = EMAIL.sub(" ", text or "")
    for w in _WORD.findall(no_mail):
        w = w.replace("’", "'")
        if w.endswith("'s"):
            w = w[:-2]
        if _is_term(w) and w not in seen:
            seen.add(w)
            words.append(w)
        if len(words) >= MAX_TERMS:
            break
    return {"emails": emails[:50], "words": words}


# ---- same name, different spelling --------------------------------------------------------------
def spelling_key(w: str) -> str:
    """Spellings of one name that sound the same map to one key: y/i ("Bryan"/"Brian"), c/k/ck ("Eric"/"Erik",
    "Marc"/"Mark"), ph/f, a silent h ("Jon"/"John", "Sara"/"Sarah"), -ie/-ey endings, doubled letters ("Mat"/"Matt",
    "More"/"Moore"), Mac/Mc. Different vowels stay different, so "Tom"/"Tim", "Dan"/"Dean" and "Ann"/"Anna" never meet."""
    w = w.lower()
    w = "mc" + w[3:] if w.startswith("mac") and len(w) > 5 else w  # "Mackenzie"/"McKenzie"
    w = w.replace("ph", "f").replace("ck", "k").replace("c", "k").replace("y", "i")
    w = re.sub(r"(?<=[^kstpgw])h", "", w)
    w = re.sub(r"(?:ie|ei)$", "i", w)
    return re.sub(r"(.)\1+", r"\1", w)


def sounds_alike(said: str, term: str) -> bool:
    a, b = said.lower(), term.lower()
    return a != b and len(a) >= 3 and spelling_key(a) == spelling_key(b)


def _match_word(tok: str, words: list[str], at_start: bool) -> str | None:
    """The on-screen spelling of a name the speech engine wrote `tok`, or None."""
    if not tok[:1].isupper():
        return None  # only names change: the speech engine capitalises those ("right" stays "right")
    low = tok.lower()
    if any(w.lower() == low for w in words):
        return None  # already spelled like something on screen
    if low in COMMON or (at_start and low in NAME_WORDS):
        return None  # an everyday word, or one that only has a capital because it starts the sentence
    hits = {w for w in words if sounds_alike(tok, w)}
    return hits.pop() if len(hits) == 1 else None  # two different spellings on screen: don't guess


# ---- spoken email addresses -----------------------------------------------------------------------
_SEP_WORDS = {"dot", "period", "point", "underscore", "dash", "hyphen", "minus"}
# letters said by name: "c dot moore" is often heard as "see.more"
_LETTER = {"ay": "a", "bee": "b", "be": "b", "see": "c", "sea": "c", "dee": "d", "gee": "g", "jay": "j", "kay": "k",
           "el": "l", "em": "m", "en": "n", "oh": "o", "pee": "p", "cue": "q", "queue": "q", "are": "r", "ess": "s",
           "es": "s", "tee": "t", "tea": "t", "vee": "v", "ex": "x", "why": "y", "zee": "z", "zed": "z"}


def _spoken(s: str) -> str:
    """'see.more' / 'c dot moore' -> 'cmore' / 'cmoore': letters and digits as they'd be typed."""
    return "".join(_LETTER.get(t, t) for t in re.findall(r"[a-z0-9]+", s.lower()) if t not in _SEP_WORDS)


def _email_match(local: str, domain: str, emails: list[str]) -> str | None:
    """The one on-screen address that `local` at `domain` (as heard) is, letter for letter once spelling
    variants are allowed ("brian.kim" for "bryan.kim", "see.more" for "c.moore"). Never a near miss:
    "dan@example.com" doesn't become "dana@example.com"."""
    lo, do = spelling_key(_spoken(local)), _spoken(domain)
    if not lo or len(do) < 4:
        return None
    # the domain must be exactly the one said: a lookalike on screen ("example.comm" for "example.com") never wins
    hits = {e for e in emails if spelling_key(_spoken(e.split("@", 1)[0])) == lo
            and _spoken(e.split("@", 1)[1]) == do}
    return hits.pop() if len(hits) == 1 else None


def _fix_emails(text: str, emails: list[str], chosen: list[str]) -> str:
    if not emails:
        return text

    def written(m: re.Match) -> str:
        hit = _email_match(*m.group(0).split("@", 1), emails)
        if hit and hit != m.group(0):
            chosen.append(hit)
        return hit or m.group(0)

    text = EMAIL.sub(written, text)
    # spoken: "<up to 5 words> at <domain words> dot <tld>" or "<words> at example.com"
    toks = list(re.finditer(r"\S+", text))
    i = 0
    while i < len(toks):
        if toks[i].group(0).lower().strip(",.") != "at" or i == 0:
            i += 1
            continue
        j, end = i + 1, None
        if i + 1 < len(toks) and re.fullmatch(r"[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)*\.[A-Za-z]{2,}[,.!?;:]*",
                                              toks[i + 1].group(0)):
            end, j = i + 1, len(toks)
        while j + 1 < len(toks) and j <= i + 8:
            if toks[j].group(0).lower() == "dot":
                end = j + 1
                j += 2
                continue
            if end is not None:
                break
            j += 1
        if end is None:
            i += 1
            continue
        domain = " ".join(t.group(0) for t in toks[i + 1:end + 1])
        hits = {}  # address -> the longest stretch of words before "at" that spells it
        for k in range(max(0, i - 5), i):
            h = _email_match(" ".join(t.group(0) for t in toks[k:i]), domain, emails)
            if h and h not in hits:
                hits[h] = k
        # two addresses fit ("Bryan Kim at acme..." with kim@ and bryan.kim@ on screen): don't guess
        hit, k_hit = next(iter(hits.items())) if len(hits) == 1 else (None, None)
        if hit:
            last = toks[end].group(0)
            trail = re.search(r"[,.!?;:]+$", last)
            start, stop = toks[k_hit].start(), toks[end].end() - (len(trail.group(0)) if trail else 0)
            text = text[:start] + hit + text[stop:]
            chosen.append(hit)
            toks = list(re.finditer(r"\S+", text))
            i = 0
            continue
        i += 1
    return text


def screen_fix(text: str, terms: dict | None) -> tuple[str, list[str]]:
    """(text respelled to match the screen, the on-screen spellings it used). Changes only names the speech
    engine capitalised and addresses spoken out loud, and only to a spelling of the same thing."""
    chosen: list[str] = []
    if not terms or not text:
        return text, chosen
    text = _fix_emails(text, terms.get("emails", []), chosen)
    words = terms.get("words", [])
    if words:
        skip = [m.span() for m in EMAIL.finditer(text)]
        skip += [m.span() for m in re.finditer(r"\S+\.[A-Za-z]{2,}\S*", text)]  # web addresses, domains
        out, last = [], 0
        for m in _WORD.finditer(text):
            if any(a <= m.start() < b for a, b in skip):
                continue
            at_start = m.start() == 0 or bool(re.search(r"[.!?:\n]\s*$", text[:m.start()]))
            rep = _match_word(m.group(0), words, at_start)
            if rep:
                out += [text[last:m.start()], rep]
                last = m.end()
                chosen.append(rep)
        out.append(text[last:])
        text = "".join(out)
    return text, list(dict.fromkeys(chosen))[:MAX_HINTS]


def apply_screen(text: str, terms: dict | None) -> str:
    return screen_fix(text, terms)[0]


class ScreenReader:
    """Reads the foreground window once per dictation, in the background."""

    def __init__(self, uia=None, budget_s: float = 1.5):
        self.uia = uia
        self.budget_s = budget_s

    def start(self) -> Future:
        fut: Future = Future()

        def run():
            try:
                if self.uia is None:
                    from . import uia

                    self.uia = uia
                fut.set_result(extract_terms(self.uia.window_text(budget_s=self.budget_s)))
            except Exception as e:
                log.info("screen context unavailable: %s", e)
                fut.set_result(None)

        threading.Thread(target=run, name="screen-read", daemon=True).start()
        return fut
