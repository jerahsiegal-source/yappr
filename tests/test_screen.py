"""Screen context: spell names and emails like the window being dictated into (made-up screens)."""
import pytest

from yappr.cleanup import Cleaner
from yappr.screen import apply_screen, extract_terms, screen_fix

SCREEN = """Inbox  Starred  Sent  Drafts
Bryan Kim <bryan.kim@example.com>  Re: Q3 deck
Hi Jerah, thanks for the iPhone notes. Caitlin and Brianna Lopez are on copy. McKenzie too.
Shawn Ortega <s.ortega@example.com>  Erik Lund  Reply  Forward  Forums  Battle plan"""
T = extract_terms(SCREEN)

USES_SCREEN = [
    ("Reply to Brian and say thanks.", "Reply to Bryan and say thanks."),
    ("Thanks Brian Kim.", "Thanks Bryan Kim."),
    ("Send it to bryan dot kim at example dot com please.", "Send it to bryan.kim@example.com please."),
    ("His email is Brian Kim at example.com.", "His email is bryan.kim@example.com."),
    ("Email brian.kim@example.com today.", "Email bryan.kim@example.com today."),
    ("Loop in Eric.", "Loop in Erik."),
    ("Ask Mackenzie.", "Ask McKenzie."),
    ("Copy s dot ortega at example dot com.", "Copy s.ortega@example.com."),
    ("Copy ess.ortega at example.com and Bryan.", "Copy s.ortega@example.com and Bryan."),  # a letter heard as a word
]

STAYS = [
    ("Ask Brian about it.", "Brianna on screen, Brian said: different names", {"emails": [], "words": ["Brianna"]}),
    ("Ask Brianna about it.", "", T),
    ("That is right.", "everyday words never change", {"emails": [], "words": ["Wright"]}),
    ("Ping Mark tomorrow.", "nobody close on screen", T),
    ("Meet Kim at noon.", "'at' without an address", T),
    ("Go to example.com and sign up.", "a web address isn't an email", T),
    ("Email ana at example dot com.", "an address that isn't on screen stays as said", T),
    ("Talk to Jon.", "John and Jonn both fit: don't guess", {"emails": [], "words": ["John", "Jonn"]}),
    ("Loop in Sean.", "Shawn is a different spelling family: leave it", T),
    ("Send it to dan@example.com.", "near-miss address", {"emails": ["dana@example.com"], "words": []}),
    ("Send it to dan at example dot com.", "near-miss spoken address", {"emails": ["dana@example.com"], "words": []}),
    ("Look at the docs at example dot com.", "not the address on screen", T),
    ("Send the contract to bob at example dot com.", "lookalike domain on screen", {"emails": ["bob@example.comm"], "words": []}),
    ("Send the contract to bob@example.com.", "lookalike domain on screen", {"emails": ["bob@example.comm"], "words": []}),
    ("Send the contract to bob@example.com.", "lookalike domain on screen", {"emails": ["bob@example.community"], "words": []}),
    ("Send the contract to bob@example.com.", "lookalike domain on screen", {"emails": ["bob@example.company"], "words": []}),
    ("Send to Brian at work.", "'at' without a domain", {"emails": T["emails"], "words": []}),
    ("The bottle is in the forms folder.", "everyday words, even near on-screen ones", T),
] + [(f"Ask {a} about the {b}.", f"{a} is not {b2}", {"emails": [], "words": [b2]}) for a, b, b2 in [
    ("Tom", "plan", "Tim"), ("Jan", "plan", "Jen"), ("Dan", "plan", "Dean"), ("Ann", "plan", "Anna"),
    ("Sam", "plan", "Sami"), ("Joe", "plan", "Joey"), ("Carl", "plan", "Carol"), ("Lena", "plan", "Lane"),
    ("Matt", "plan", "Mitt"), ("Emma", "plan", "Emmy"), ("Marco", "plan", "Marc"), ("Gerry", "plan", "Gary"),
    ("Mark", "plan", "Marcus")]] + [
    ("Tim and Tom.", "two different people", {"emails": [], "words": ["Tim"]}),
    ("Mark the date.", "a verb that is also a name", {"emails": [], "words": ["Marc"]}),
    ("Ray of light.", "a word that is also a name", {"emails": [], "words": ["Rai"]}),
    ("Send to Bryan Kim at example dot com.", "two addresses fit", {"emails": ["kim@example.com", "bryan.kim@example.com"], "words": []}),
    ("We need a new model.", "lowercase words never change", {"emails": [], "words": ["Modal", "Leader", "Becker"]}),
]


@pytest.mark.parametrize("said,want", USES_SCREEN)
def test_uses_screen_spelling(said, want):
    assert apply_screen(said, T) == want


@pytest.mark.parametrize("said,why,terms", STAYS)
def test_never_forces_a_wrong_match(said, why, terms):
    assert apply_screen(said, terms) == said, why


def test_terms_are_names_emails_and_brands_not_everyday_words():
    assert "bryan.kim@example.com" in T["emails"] and "s.ortega@example.com" in T["emails"]
    for w in ("Bryan", "Kim", "iPhone", "Caitlin", "Shawn"):
        assert w in T["words"]
    for w in ("Hi", "Re", "thanks", "and"):
        assert w not in T["words"]


def test_only_the_spellings_used_go_to_the_ai():
    assert screen_fix("Reply to Brian and say thanks.", T)[1] == ["Bryan"]
    assert screen_fix("Ping Mark tomorrow about the budget.", T)[1] == []
    assert screen_fix("Send to Brian at work.", T)[1] == ["Bryan"]  # no address said: no address sent
    assert screen_fix("send it to bryan dot kim at example dot com", T)[1] == ["bryan.kim@example.com"]
    # Mark and Marc both on screen: nothing changes locally, and nothing is sent to invite the AI to
    assert screen_fix("I'll meet Mark in Berlin.", {"emails": [], "words": ["Marc", "Mark"]}) == ("I'll meet Mark in Berlin.", [])
    assert screen_fix("I'll meet Mark in Berlin.", {"emails": [], "words": ["Marc", "Marco"]})[1] == ["Marc"]


class FakeLLM:
    available = True

    def __init__(self):
        self.calls = []

    def chat(self, system, user, **kw):
        self.calls.append(system)
        return user.replace("<transcript>", "").replace("</transcript>", "")


class Store:
    dictionary = []
    settings = type("S", (), {"use_llm_cleanup": True, "llm_timeout_s": 4.0})()


def test_unrelated_screen_changes_nothing_not_even_the_ai_prompt():
    said = "So um can you ping Mark tomorrow about the budget, you know, before the review."
    a, b = FakeLLM(), FakeLLM()
    out_a = Cleaner(a, Store()).clean(said)
    out_b = Cleaner(b, Store()).clean(said, T)
    assert out_a == out_b and a.calls == b.calls


def test_cleanup_uses_screen_spelling_with_and_without_ai():
    said = "Um reply to Brian and copy bryan dot kim at example dot com on it, you know."
    for llm in (FakeLLM(), None):
        text, _ = Cleaner(llm, Store()).clean(said, T)
        assert "Bryan" in text and "bryan.kim@example.com" in text and "Brian" not in text
