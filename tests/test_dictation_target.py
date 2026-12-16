"""Automatic pastes stay in the window where dictation started. No real keystrokes or clipboard."""
import threading
from unittest.mock import Mock

import pytest

from yappr import app, paste


@pytest.fixture
def desktop(monkeypatch):
    ui = Mock()
    ui.wait_modifiers_released.return_value = True
    ui.snapshot_clipboard.return_value = [(13, b"original")]
    ui.set_clipboard_text.return_value = True
    ui.get_clipboard_text.return_value = "words"
    for name in ("wait_modifiers_released", "snapshot_clipboard", "set_clipboard_text",
                 "get_clipboard_text", "restore_clipboard", "send_keys", "foreground_window"):
        monkeypatch.setattr(paste, name, getattr(ui, name))
    monkeypatch.setattr(paste, "_pending", {"token": 0, "snapshot": None})
    monkeypatch.setattr(paste, "threading", Mock())  # no clipboard restore after the mocks are gone
    return ui


@pytest.mark.parametrize("original,current", [(0, 0), (12, 0), (12, 34)])
def test_no_paste_if_target_missing_or_changed(desktop, original, current):
    desktop.foreground_window.return_value = current
    assert not paste.paste_text("words", target=original)
    desktop.set_clipboard_text.assert_not_called()
    desktop.send_keys.assert_not_called()


def test_unavailable_clipboard_is_left_alone(desktop):
    desktop.foreground_window.return_value = 12
    desktop.snapshot_clipboard.return_value = None
    assert not paste.paste_text("words", target=12)
    desktop.set_clipboard_text.assert_not_called()
    desktop.send_keys.assert_not_called()


@pytest.mark.parametrize("clipboard", ["words", "new copy"])
def test_focus_changes_during_clipboard_setup(desktop, clipboard):
    desktop.foreground_window.side_effect = [12, 34]
    desktop.get_clipboard_text.return_value = clipboard
    assert not paste.paste_text("words", target=12)
    desktop.send_keys.assert_not_called()
    if clipboard == "words":
        desktop.restore_clipboard.assert_called_once_with(desktop.snapshot_clipboard.return_value)
    else:
        desktop.restore_clipboard.assert_not_called()
    assert paste._pending["snapshot"] is None


def test_original_window_and_explicit_paste_last(desktop):
    desktop.foreground_window.return_value = 12
    assert paste.paste_text("words", restore_after=0, target=12)
    desktop.foreground_window.return_value = 34
    assert paste.paste_text("words", restore_after=0)
    assert desktop.send_keys.call_count == 2


@pytest.mark.parametrize("current", [12, 34])
def test_queued_dictation_keeps_its_own_window_and_text(monkeypatch, desktop, current):
    a = object.__new__(app.App)
    a.lock = threading.Lock()
    a.recording = a.closing = False
    a.pending = 0
    a.store, a.learner, a.screen = Mock(), Mock(), Mock()
    a.store.settings.screen_context = True
    first_screen = Mock()
    first_screen.result.return_value = ["example"]
    a.screen.start.side_effect = [first_screen, Mock()]
    a.reader, a.bar, a.transcriber, a.rec = Mock(active=False), Mock(), Mock(), Mock()
    a.rec.duration.return_value = 2
    a.stt_exec, a.finish_exec, a.cleaner = Mock(), Mock(), Mock()
    a.stt_exec.submit.return_value.result.return_value = "words"
    a.cleaner.clean.return_value = ("words", "rules")
    a.data = a.meeting = None
    history = Mock()
    monkeypatch.setattr(app.storage, "append_history", history)
    monkeypatch.setattr(app, "foreground_window", Mock(side_effect=[12, 34]))
    a._start_dictation()
    a._stop_dictation()
    a._start_dictation()
    desktop.foreground_window.return_value = current
    finish, *args = a.finish_exec.submit.call_args.args
    finish(*args)
    a.cleaner.clean.assert_called_once_with("words", ["example"])
    assert a.last_text == "words"
    assert history.call_args.args[1]["pasted"] is (current == 12)
    if current == 12:
        desktop.send_keys.assert_called_once()
        a.learner.watch.assert_called_once_with("words")
    else:
        desktop.send_keys.assert_not_called()
        a.learner.watch.assert_not_called()
        assert "Alt+Shift+Z" in a.bar.toast.call_args.args[0]
