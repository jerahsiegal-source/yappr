"""Learning spellings from the user's own fixes (made-up edits, not real dictations)."""
import pytest

from yappr.learn import Learner, add_to_dictionary, respellings
from yappr.cleanup import apply_dictionary

P = "Thanks Brian, I'll send the deck to Kaitlyn before Friday."
Q = "I'll send the meeting notes to Brian tomorrow."

# (text in the box before the edit, after the edit, what should be learned)
LEARN = [
    (P, P.replace("Brian", "Bryan"), [("Brian", "Bryan")]),
    (P, P.replace("Kaitlyn", "Caitlin"), [("Kaitlyn", "Caitlin")]),
    ("Hi all,\n" + P + "\nBest", ("Hi all,\n" + P + "\nBest").replace("Brian", "Bryan"), [("Brian", "Bryan")]),
    ("We moved the cluster to cooper netties last week.", "We moved the cluster to Kubernetes last week.",
     [("cooper netties", "Kubernetes")]),
    ("My new iphone is great.", "My new iPhone is great.", [("iphone", "iPhone")]),
    ("Ask Mackenzie about it.", "Ask McKenzie about it.", [("Mackenzie", "McKenzie")]),
    (P, P.replace("Brian", "Bryan").replace("Kaitlyn", "Caitlin"), [("Brian", "Bryan"), ("Kaitlyn", "Caitlin")]),
    ("Meet with Shawn at Acme.", "Meet with Sean at Acme.", [("Shawn", "Sean")]),
    ("Brian said hi.", "Bryan said hi.", [("Brian", "Bryan")]),  # a name that starts the sentence
    ("Brian, can you send the deck?", "Bryan, can you send the deck?", [("Brian", "Bryan")]),
    ("We use nasa data.", "We use NASA data.", [("nasa", "NASA")]),
]

NO_LEARN = [
    # rewriting a sentence
    (P, "Thanks, I'll get the slides over to the whole team on Monday.", "rewrite"),
    (P, P.replace("send the deck to Kaitlyn", "share the slides with everyone"), "partial rewrite"),
    # deleting text
    (P, P.replace(" before Friday", ""), "deletion"),
    (P, "", "cleared the box"),
    # adding words
    (P, P.replace("Friday", "Friday morning"), "added word"),
    (P, P + " Let me know if anything changes.", "added sentence"),
    # grammar / wording swaps between everyday words
    ("I think their going to love it.", "I think they're going to love it.", "grammar"),
    ("It's better then last time.", "It's better than last time.", "then/than"),
    ("Send it to the team.", "Send it to the group.", "synonym"),
    ("Thanks Brian.", "Thanks Brian!", "punctuation"),
    ("brian said hi.", "Brian said hi.", "capitalising a sentence start"),
    ("We need 3 copies.", "We need 4 copies.", "a number"),
    ("Send the deck to Kaitlyn.", "Send the deck to Steve.", "a different person"),
    # endings, tenses, possessives, contractions (the review's cases)
    (Q, Q.replace("meeting notes", "meetings notes"), "plural"),
    (Q, Q.replace("notes", "note"), "singular"),
    (Q, Q.replace("send", "sent"), "tense"),
    (Q, Q.replace("Brian", "Brian's"), "possessive"),
    ("I walked to work.", "I walking to work.", "-ing"),
    ("Please schedule it.", "Please scheduled it.", "-ed"),
    ("I will call you.", "I'll call you.", "contraction"),
    # synonyms, regional spellings and the user's own typos
    ("That was a great talk.", "That was a grand talk.", "synonym"),
    ("I like the color.", "I like the colour.", "regional spelling"),
    ("We should analyze it.", "We should analyse it.", "regional spelling"),
    ("The organization grew.", "The organisation grew.", "regional spelling"),
    (Q, Q.replace("tomorrow", "tomorow"), "a typo the user made"),
    ("Write to bryan.kim@example.com today.", "Write to bryan.kim@example.com.au today.", "editing an email address"),
    ("Great, see you there.", "Grand, see you there.", "first word of a sentence, capitalised anyway"),
    ("Please do not merge it yet.", "Please do NOT merge it yet.", "capitals for emphasis"),
    ("That is very good.", "That is VERY good.", "capitals for emphasis"),
    (P, P.replace("Kaitlyn", "Katie"), "a different person with a similar name"),
    (P, P.replace("Brian", "Bruno"), "a different person"),
]


@pytest.mark.parametrize("before,after,want", LEARN)
def test_respellings_are_learned(before, after, want):
    assert respellings(P if P in before else before, before, after) == want


@pytest.mark.parametrize("before,after,why", NO_LEARN)
def test_other_edits_teach_nothing(before, after, why):
    assert respellings(before, before, after) == [], why


def test_fixing_my_own_typo_outside_the_paste_teaches_nothing():
    mine = "Hey Jon, quick qeustion about the invoice."
    before = mine + " " + P
    after = before.replace("qeustion", "question").replace("Jon", "John")
    assert respellings(P, before, after) == []


def test_paste_not_in_box_teaches_nothing():
    assert respellings(P, "Something else entirely.", "Something else entirely!") == []


def test_learned_spelling_is_used_next_time():
    entries, _ = add_to_dictionary([], "Brian", "Bryan")
    assert entries == [{"word": "Bryan", "sounds_like": ["brian"]}]
    assert apply_dictionary("Ask Brian and brian.", entries) == "Ask Bryan and Bryan."


@pytest.mark.parametrize("said,typed,text", [
    ("Mark", "Marc", "please mark the date and add a question mark"),
    ("Sky", "Skye", "the sky is blue"),
    ("Max", "Maxx", "set it to max volume"),
])
def test_a_name_that_is_an_everyday_word_never_rewrites_that_word(said, typed, text):
    entries, _ = add_to_dictionary([], said, typed)
    assert entries == [{"word": typed, "sounds_like": []}]  # kept as a spelling, not as a "sounds like"
    assert apply_dictionary(text, entries) == text


def test_undo_removes_the_entry_completely():
    old = [{"word": "Acme", "sounds_like": ["akmi"]}]
    entries, undo = add_to_dictionary(old, "Brian", "Bryan")
    assert undo(entries) == old
    # an existing entry only loses the alias that was added
    old2 = [{"word": "Bryan", "sounds_like": ["bry an"]}]
    entries, undo = add_to_dictionary(old2, "Brian", "Bryan")
    assert entries == [{"word": "Bryan", "sounds_like": ["bry an", "brian"]}]
    assert undo(entries) == old2


def test_undo_puts_back_what_it_took_from_a_hand_added_entry():
    old = [{"word": "Brian", "sounds_like": ["bryan"]}]
    entries, undo = add_to_dictionary(old, "Brian", "Bryan")
    assert undo(entries) == old


def test_old_spelling_entry_cannot_undo_the_new_one():
    old = [{"word": "Brian", "sounds_like": ["bryan"]}]
    entries, _ = add_to_dictionary(old, "Brian", "Bryan")
    assert apply_dictionary("Thanks Brian.", entries) == "Thanks Bryan."


class FakeUIA:
    """A text box whose content follows a script of (seconds, text)."""

    def __init__(self, script, leave_at=None):
        import time
        self.t0 = time.monotonic()
        self.script = script
        self.leave_at = leave_at
        self.box = object()
        self.other = object()

    def _t(self):
        import time
        return time.monotonic() - self.t0

    def focused(self):
        return self.other if self.leave_at is not None and self._t() >= self.leave_at else self.box

    def same(self, a, b):
        return a is b

    def element_text(self, el):
        text = None
        for at, t in self.script:
            if self._t() >= at:
                text = t
        return text


class Store:
    def __init__(self):
        self.dictionary = []
        self.settings = type("S", (), {"learn_from_edits": True})()

    def save_dictionary(self, e):
        self.dictionary = e

    def update_dictionary(self, fn):
        self.dictionary, result = fn(self.dictionary)
        return result


def _run(script, leave_at=None, settings_on=True):
    import time
    store = Store()
    store.settings.learn_from_edits = settings_on
    toasts = []
    ln = Learner(store, lambda msg, undo: toasts.append((msg, undo)), uia=FakeUIA(script, leave_at))
    ln.POLL_S, ln.SETTLE_S, ln.WATCH_S = 0.05, 0.3, 2.0
    ln.watch(P)
    time.sleep(2.6)
    ln.stop()
    return store, toasts


def test_watcher_learns_after_typing_settles_and_undo_works():
    # typing "Bryan" letter by letter: the half-typed "Bry" must not be learned
    script = [(0, P), (0.6, P.replace("Brian", "B")), (0.7, P.replace("Brian", "Bry")), (0.8, P.replace("Brian", "Bryan"))]
    store, toasts = _run(script)
    assert store.dictionary == [{"word": "Bryan", "sounds_like": ["brian"]}]
    assert [m for m, _ in toasts] == ["Added Bryan to dictionary"]
    toasts[0][1]()
    assert store.dictionary == []


def test_half_typed_word_left_to_sit_is_replaced_by_the_finished_one():
    # "Bry" sits still long enough to count, then gets finished: only Bryan stays learned
    script = [(0, P), (0.4, P.replace("Brian", "Bry")), (1.2, P.replace("Brian", "Bryan"))]
    store, toasts = _run(script)
    assert store.dictionary == [{"word": "Bryan", "sounds_like": ["brian"]}]


def test_a_slip_then_a_fix_never_learns_from_its_own_result():
    # Brian -> Brain (slip, lowercase, not learned) ... and Brian -> Brain -> Bryan with capitals
    script = [(0, P), (0.4, P.replace("Brian", "Brain")), (1.2, P.replace("Brian", "Bryan"))]
    store, _ = _run(script)
    assert store.dictionary == [{"word": "Bryan", "sounds_like": ["brian"]}]
    assert apply_dictionary("My brain hurts, ask Brian.", store.dictionary) == "My brain hurts, ask Bryan."


def test_a_learned_spelling_survives_the_sentence_being_deleted():
    script = [(0, P), (0.4, P.replace("Brian", "Bryan")), (1.2, "See you Friday.")]
    store, _ = _run(script)
    assert store.dictionary == [{"word": "Bryan", "sounds_like": ["brian"]}]


def test_undo_then_hand_added_entry_is_never_removed_by_a_later_edit():
    script = [(0, P), (0.4, P.replace("Brian", "Bryan")), (1.6, P.replace("Brian", "Bryn"))]
    import time
    store = Store()
    toasts = []
    ln = Learner(store, lambda msg, undo: toasts.append((msg, undo)), uia=FakeUIA(script))
    ln.POLL_S, ln.SETTLE_S, ln.WATCH_S = 0.05, 0.3, 2.4
    ln.watch(P)
    time.sleep(1.1)
    toasts[0][1]()  # the user clicks Undo
    store.update_dictionary(lambda e: (e + [{"word": "Bryan", "sounds_like": []}], None))  # and adds it by hand
    time.sleep(2.0)
    ln.stop()
    assert {"word": "Bryan", "sounds_like": []} in store.dictionary


def test_a_grammar_fix_first_doesnt_stop_a_name_fix_after_it():
    p2 = "Thanks Brian, I'll sent the deck."
    for first in (p2.replace("sent", "send"), p2.replace("deck", "slides")):
        script = [(0, p2), (0.4, first), (1.2, first.replace("Brian", "Bryan"))]
        import time
        store = Store()
        ln = Learner(store, lambda m, u: None, uia=FakeUIA(script))
        ln.POLL_S, ln.SETTLE_S, ln.WATCH_S = 0.05, 0.3, 2.0
        ln.watch(p2)
        time.sleep(2.4)
        ln.stop()
        assert store.dictionary == [{"word": "Bryan", "sounds_like": ["brian"]}], first


def test_two_fixes_at_once_learn_only_the_name():
    p2 = "Thanks Brian, I'll sent the deck."
    assert respellings(p2, p2, "Thanks Bryan, I'll send the deck.") == [("Brian", "Bryan")]


def test_watcher_off_switch():
    store, toasts = _run([(0, P), (0.6, P.replace("Brian", "Bryan"))], settings_on=False)
    assert store.dictionary == [] and toasts == []


def test_leaving_the_box_stops_watching_it():
    # the user clicks away before fixing anything: a later change in that box teaches nothing
    script = [(0, P), (0.4, P), (1.2, P.replace("Brian", "Bryan"))]
    store, toasts = _run(script, leave_at=0.8)
    assert store.dictionary == [] and toasts == []
