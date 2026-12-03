"""Learn spellings from the user's own fixes.

After Yappr pastes a dictation, it keeps an eye on the text box it pasted into (through UI Automation,
for up to a couple of minutes, only while that box keeps focus). When the user respells a word Yappr
typed ("Brian" -> "Bryan") and stops typing, the new spelling goes into the dictionary with what Yappr
heard as its "sounds like", and the bar offers Undo.

Only true respellings count: a word replaced by a similar-looking word, inside the pasted text, in a
small edit. Rewrites, deletions, added words, grammar swaps between common words ("their" -> "there")
and edits to text the user typed themselves teach nothing. Nothing is stored except the dictionary entry.
"""
from __future__ import annotations

import difflib
import logging
import re
import threading
import time
from typing import Callable

log = logging.getLogger(__name__)

_TOKEN = re.compile(r"[\w][\w'’.@+-]*[\w]|[\w]")

# Everyday words. A swap between two of these is grammar or wording, not a spelling to learn.
COMMON = set("""
a about above after again against all almost alone along already also although always am among an and
another any anyone anything are around as ask at away back be became because become been before began
behind being below best better between big both bring but buy by call came can cannot car case change
city come could country course cut day did different do does doing done don't down during each early
easy eight end enough even ever every eye face fact family far feel few find fine first five for form
four free friend from full gave get give go going gone good got great group had hand hard has have he
head hear heard help her here hers herself high him himself his hold home hour house how however i if
important in into is it its it's itself just keep kind knew know known large last late later least
leave left less let life light like line little live long look lot made make man many may maybe me
mean men might mind more morning most move much must my myself name near need never new next nice night
nine no none nor not nothing now number of off often old on once one only open or other our ours out
over own part people place plan play point put quite rather read real really right road room run said
same saw say see seem seen send set seven several she should show side since six small so some
someone something sometimes soon sound start still stop such sure take talk tell ten than thank thanks
that that's the their theirs them themselves then there there's these they they're thing things think
third this those though thought three through time to today together told too took toward town tried
true try turn two under until up upon us use used very want was way we we're well went were what
when where whether which while who whole whom whose why will with within without word words work
world would write wrong year yes yet you you're your yours yourself
accept except affect effect allowed aloud ate eight bare bear brake break buy by bye cell sell cite
sight site complement compliment dear deer die dye fair fare flour flower for four fore hear here hole
whole hour our its knew new know no knot not lead led loose lose made maid mail male meat meet one won
pair pear passed past peace piece plain plane principal principle rain reign rein right write rite
road rode role roll sale sail scene seen sea see sew so sow some sum son sun stair stare stationary
stationery steal steel tail tale than then their there they're threw through to too two wait weight
waste waist weak week wear where weather whether which witch whose who's wood would your you're
""".split())

# names that are also everyday words: at the start of a sentence they're probably the word ("Mark the date"),
# and they're never learned as a "sounds like" (an alias "mark" for Marc would turn every "mark" into Marc)
NAME_WORDS = set("""mark rob bill ray pat sue jack grant chase drew frank will may june april august rose art gene
dawn faith hope joy sky summer guy max nick don dean wade page cliff glen heath hunter carol rich sandy penny ruby
amber ivy lily jean bob sage reed lane cole ward bud buck dale rusty skip victor earl norm harry jerry""".split())


def tokens(text: str) -> list[str]:
    return _TOKEN.findall(text or "")


def _letters(s: str) -> str:
    return re.sub(r"[^\w]", "", s).lower()


def _locate(pasted: list[str], field: list[str]) -> tuple[int, int] | None:
    """Where the pasted words sit in the field's words, as a [start, end) range (None if not found)."""
    if not pasted:
        return None
    sm = difflib.SequenceMatcher(None, [w.lower() for w in field], [w.lower() for w in pasted], autojunk=False)
    blocks = [b for b in sm.get_matching_blocks() if b.size]
    if not blocks:
        return None
    # the densest run of matches: start at the first block, keep blocks that follow closely
    best = None
    for i, first in enumerate(blocks):
        matched, last = first.size, first
        for b in blocks[i + 1:]:
            if b.a - (last.a + last.size) > 3:
                break
            matched, last = matched + b.size, b
        if best is None or matched > best[0]:
            best = (matched, first, last)
    matched, first, last = best
    if matched < max(1, 0.6 * len(pasted)):
        return None  # the paste isn't really in this box
    start = max(0, first.a - first.b)
    end = min(len(field), last.a + last.size + (len(pasted) - last.b - last.size))
    return start, end


_SUFFIXES = ("s", "es", "'s", "’s", "ed", "d", "ing", "er", "ers", "ly", "ies", "ied", "n't")


def _inflection(a: str, b: str) -> bool:
    """One word is the other plus an ending ("meeting"/"meetings", "Brian"/"Brian's", "send"/"sending")."""
    short, long_ = sorted((a, b), key=len)
    return any(long_ == short + suf or (short.endswith("e") and long_ == short[:-1] + suf) or
               (short.endswith("y") and long_ == short[:-1] + suf) for suf in _SUFFIXES)


def is_respelling(said: str, typed: str, sentence_start: bool = False) -> bool:
    """True if `typed` is the user's spelling of a name or term Yappr wrote as `said` (both 1-3 words).

    Only names and terms are learned: the new spelling must have a capital letter (not just the one every
    sentence starts with), a digit or inner capitals. Plurals, tenses, possessives, contractions, regional
    spellings, email addresses and everyday words are edits, not spellings."""
    a, b = _letters(said), _letters(typed)
    if not a or not b or len(b) < 2 or said == typed:
        return False
    if "@" in said or "@" in typed or not re.search(r"[A-Za-z]", typed):
        return False  # addresses, numbers and symbols aren't spellings
    if re.search(r"[a-z][A-Z]|[A-Z]{2}|\d", typed):
        name_like = True  # "iPhone", "McKenzie", "GPT4"
    else:
        caps = [w for w in typed.split() if w[:1].isupper()]
        # a sentence's first word has a capital anyway: there it only counts when it isn't an everyday word
        name_like = bool(caps) and not (sentence_start and len(typed.split()) == 1 and typed.lower() in COMMON)
    if not name_like:
        return False
    if a == b:  # only capitals changed: "iphone" -> "iPhone", but not "not" -> "NOT" for emphasis
        return said.lower() not in COMMON and bool(re.search(r"[a-z][A-Z]|[A-Z]{2}", typed))
    if ("'" in typed or "’" in typed) != ("'" in said or "’" in said) and not re.fullmatch(r"[A-Z]['’][A-Z]\w+", typed):
        return False  # "I will" -> "I'll"; but "Obrien" -> "O'Brien" is a name
    said_w, typed_w = said.lower().split(), typed.lower().split()
    if all(w in COMMON for w in said_w) and all(w in COMMON for w in typed_w):
        return False  # "their" -> "there", "then" -> "than": wording, not a name
    if _inflection(a, b):
        return False
    ratio = difflib.SequenceMatcher(None, a, b).ratio()
    if said[:1].isupper() and len(said.split()) == 1:
        return ratio >= 0.65  # name to name: "Brian" -> "Bryan" yes, "Brian" -> "Bruno" (another person) no
    return ratio >= 0.6 or (a[0] == b[0] and ratio >= 0.5)


def respellings(pasted: str, before: str, after: str, heard: dict | None = None) -> list[tuple[str, str]]:
    """The (said, typed) respellings the user made to `pasted` between two readings of the text box.

    Empty when the edit was anything other than one or two small respellings inside the pasted text."""
    p, f0, f1 = tokens(pasted), tokens(before), tokens(after)
    span = _locate(p, f0)
    if span is None:
        return []
    s0, e0 = span
    ops = [op for op in difflib.SequenceMatcher(None, f0, f1, autojunk=False).get_opcodes() if op[0] != "equal"]
    inside = [op for op in ops if op[1] < e0 and op[2] > s0 or (op[0] == "insert" and s0 < op[1] < e0)]
    if not inside or len(inside) > 2:
        return []  # nothing changed in the pasted words, or a bigger rewrite
    out = []
    for tag, i1, i2, j1, j2 in inside:
        if tag != "replace" or i1 < s0 or i2 > e0:
            return []  # added or deleted words, or an edit that spills outside what Yappr typed
        if i2 - i1 > 3 or j2 - j1 > 2:
            return []
        said, typed = " ".join(f0[i1:i2]), " ".join(f1[j1:j2])
        start = i1 == 0 or bool(re.search(r"[.!?]$", f0[i1 - 1])) or i1 == s0
        # a word Yappr learned a moment ago is judged as the word it heard ("Brain" was "Brian")
        if is_respelling((heard or {}).get(said, said), typed, sentence_start=start):
            out.append((said, typed))
        # a small word swap that isn't a spelling ("sent" -> "send") teaches nothing but doesn't block the other
    return out


def add_to_dictionary(entries: list[dict], said: str, typed: str) -> tuple[list[dict], Callable[[list[dict]], list[dict]]]:
    """New entries with `typed` spelled the user's way when `said` is heard, plus a function that takes that
    change back out of a later version of the entries (for Undo)."""
    alias = said.lower()
    out = [dict(e, sounds_like=list(e.get("sounds_like", []))) for e in entries]
    # the old spelling must stop being a word of its own (an entry "Brian" would turn "Bryan" back)
    removed = []  # (word, alias) taken off the old spelling's entry, put back by Undo
    for e in out:
        if e["word"].lower() == alias and e["word"] != typed:
            gone = [x for x in e["sounds_like"] if x.lower() == typed.lower()]
            removed += [(e["word"], x) for x in gone]
            e["sounds_like"] = [x for x in e["sounds_like"] if x.lower() != typed.lower()]
    hit = next((e for e in out if e["word"] == typed), None)
    created = hit is None
    if created:
        hit = {"word": typed, "sounds_like": []}
        out.append(hit)
    # an everyday word ("mark", "sky") never becomes a "sounds like": the new spelling is kept as a word only
    added_alias = (alias != typed.lower() and alias not in [x.lower() for x in hit["sounds_like"]]
                   and alias not in COMMON and alias not in NAME_WORDS)
    if added_alias:
        hit["sounds_like"].append(alias)

    def undo(current: list[dict]) -> list[dict]:
        res = []
        for e in current:
            if e["word"] == typed:
                if created:
                    continue
                if added_alias:
                    e = dict(e, sounds_like=[x for x in e.get("sounds_like", []) if x.lower() != alias])
            back = [x for w, x in removed if w == e["word"] and x not in e.get("sounds_like", [])]
            if back:
                e = dict(e, sounds_like=list(e.get("sounds_like", [])) + back)
            res.append(e)
        return res

    return out, undo


class Learner:
    """Watches the text box Yappr just pasted into and learns the user's respellings."""

    POLL_S = 0.6
    SLOW_POLL_S = 1.5  # after the first FAST_S seconds: fixes come soon after a paste, and big documents are costly to read
    FAST_S = 20.0
    SETTLE_S = 3.0  # the text must sit still this long before an edit counts (so "Bry" mid-typing isn't learned)
    WATCH_S = 120.0

    def __init__(self, store, on_learned: Callable[[str, Callable[[], None]], None], uia=None):
        self.store = store
        self.on_learned = on_learned  # (message, undo) -> shows the toast
        self.uia = uia
        self._gen = 0
        self._lock = threading.Lock()

    def stop(self) -> None:
        with self._lock:
            self._gen += 1

    def watch(self, pasted: str) -> None:
        """Start watching after a paste (stops any earlier watch)."""
        if not getattr(self.store.settings, "learn_from_edits", True) or not pasted.strip():
            return
        with self._lock:
            self._gen += 1
            gen = self._gen
        threading.Thread(target=self._run, args=(pasted, gen), name="learn-watch", daemon=True).start()

    def _alive(self, gen: int) -> bool:
        return gen == self._gen

    def _run(self, pasted: str, gen: int) -> None:
        try:
            if self.uia is None:
                from . import uia

                self.uia = uia
            self._watch(pasted, gen)
        except Exception:
            log.exception("learn watcher failed")

    def _watch(self, pasted: str, gen: int) -> None:
        u = self.uia
        time.sleep(0.35)  # let the paste land
        el = u.focused()
        before = u.element_text(el) if el is not None else None
        if not before or _locate(tokens(pasted), tokens(before)) is None:
            log.info("learn: can't see the pasted text in this app; not watching")
            return
        self._learned: dict[str, tuple[str, Callable[[], None]]] = {}  # spelling -> (word as heard, undo)
        start = time.monotonic()
        last, last_change, judged = before, start, before
        end = start + self.WATCH_S
        while self._alive(gen) and time.monotonic() < end:
            time.sleep(self.POLL_S if time.monotonic() - start < self.FAST_S else self.SLOW_POLL_S)
            left = not u.same(u.focused(), el)
            text = None if left else u.element_text(el)
            if text is not None and text != last:
                last, last_change = text, time.monotonic()
                continue
            # leaving the box only counts what had already sat still (a half-typed word doesn't)
            if time.monotonic() - last_change >= self.SETTLE_S and last != judged:
                pasted, before = self._learn(pasted, before, last)
                judged = last  # each settled state is judged once
            if left:
                return

    def _learn(self, pasted: str, before: str, after: str) -> tuple[str, str]:
        """Learn from the edit between `before` and `after`; returns the (pasted words, box text) to compare
        the next edit against."""
        with self._lock:
            heard_as = {k: v[0] for k, v in self._learned.items()}
        found = respellings(pasted, before, after, heard_as)
        for said, typed in found:
            heard = said
            with self._lock:
                prior = self._learned.pop(said, None)
            if prior is not None:
                # the user changed a spelling learned moments ago ("Bry" -> "Bryan", "Brain" -> "Bryan"):
                # take the earlier one back and learn the new spelling for the word as it was heard
                heard, undo_prior = prior
                undo_prior()
            entries_fn = lambda e, heard=heard, typed=typed: add_to_dictionary(e, heard, typed)  # noqa: E731
            undo_entries = self.store.update_dictionary(entries_fn)
            done = []

            def do_undo(undo_entries=undo_entries, typed=typed, done=done):
                if done:
                    return  # Undo on the toast and a later re-edit must not take it back twice
                done.append(1)
                with self._lock:
                    self._learned.pop(typed, None)
                self.store.update_dictionary(lambda e: (undo_entries(e), None))

            with self._lock:
                self._learned[typed] = (heard, do_undo)
            log.info("learned a spelling from an edit")
            self.on_learned(f"Added {typed} to dictionary", do_undo)
            pasted = re.sub(rf"(?<!\w){re.escape(said)}(?!\w)", typed, pasted)
        if found:
            return pasted, after
        if _one_word_swap(pasted, before, after):
            return pasted, before  # maybe a word still being typed ("Bry"): judge it against the original later
        return _rebase(pasted, after), after


def _one_word_swap(pasted: str, before: str, after: str) -> bool:
    span = _locate(tokens(pasted), tokens(before))
    if span is None:
        return False
    ops = [op for op in difflib.SequenceMatcher(None, tokens(before), tokens(after), autojunk=False).get_opcodes()
           if op[0] != "equal"]
    if not (len(ops) == 1 and ops[0][0] == "replace" and span[0] <= ops[0][1] and ops[0][2] <= span[1]):
        return False
    _, i1, i2, j1, j2 = ops[0]
    if i2 - i1 != 1 or j2 - j1 != 1:
        return False
    old, new = tokens(before)[i1], tokens(after)[j1]
    return len(new) < len(old) and new[:1].lower() == old[:1].lower()  # looks half-typed ("Bry" for "Brian")


def _rebase(pasted: str, after: str) -> str:
    """After an edit that taught nothing, keep watching the pasted words as they now read."""
    p, f = tokens(pasted), tokens(after)
    span = _locate(p, f)
    return " ".join(f[span[0]:span[1]]) if span else pasted
