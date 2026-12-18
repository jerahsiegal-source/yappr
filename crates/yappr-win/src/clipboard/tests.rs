//! Ports of tests/test_clipboard.py (real Windows clipboard; the user's clipboard is put back)
//! and tests/test_dictation_target.py (fake desktop: no real keystrokes or clipboard).
use super::*;
use std::collections::HashMap;

/// Snapshot the user's clipboard (generously) and put it back when the test ends.
struct KeepUserClipboard {
    snap: Option<ClipSnapshot>,
    _g: parking_lot::MutexGuard<'static, ()>,
}
impl KeepUserClipboard {
    fn new() -> Self {
        let g = crate::testlock::DESKTOP.lock();
        Self {
            snap: snapshot_clipboard_with(5.0, 256 * 1024 * 1024),
            _g: g,
        }
    }
}
impl Drop for KeepUserClipboard {
    fn drop(&mut self) {
        if let Some(s) = &self.snap {
            restore_clipboard(s);
        }
    }
}

fn put_formats(formats: &[(u32, Vec<u8>)]) {
    assert!(open_clipboard());
    empty_clipboard();
    for (fmt, data) in formats {
        put(*fmt, alloc_bytes(data).unwrap());
    }
    close_clipboard();
}

fn utf16z(s: &str) -> Vec<u8> {
    text_bytes(s)
}

#[test]
fn snapshot_restores_non_text_formats() {
    let _keep = KeepUserClipboard::new();
    let fmt = register_format("Yappr Test Binary");
    let data: Vec<u8> = (0..10).flat_map(|_| 0u8..=255).collect();
    put_formats(&[(fmt, data.clone())]);
    let snap = snapshot_clipboard().unwrap();
    set_clipboard_text("dictated words", true);
    assert_eq!(get_clipboard_text().as_deref(), Some("dictated words"));
    assert!(restore_clipboard(&snap));
    let after: HashMap<u32, Vec<u8>> = snapshot_clipboard().unwrap().into_iter().collect();
    assert_eq!(&after[&fmt][..data.len()], &data[..]);
    assert_eq!(get_clipboard_text(), None);
}

#[test]
fn password_manager_privacy_marker_survives() {
    let _keep = KeepUserClipboard::new();
    // a password manager's copy: text + "don't keep in clipboard history"
    put_formats(&[
        (CF_UNICODETEXT, utf16z("hunter2")),
        (exclude_format(), vec![0, 0, 0, 0]),
    ]);
    let snap = snapshot_clipboard().unwrap();
    set_clipboard_text("dictated words", true);
    restore_clipboard(&snap);
    let after: HashMap<u32, Vec<u8>> = snapshot_clipboard().unwrap().into_iter().collect();
    assert!(after.contains_key(&exclude_format()));
    assert_eq!(get_clipboard_text().as_deref(), Some("hunter2"));
}

#[test]
fn snapshot_over_budget_still_keeps_text() {
    let _keep = KeepUserClipboard::new();
    let big = register_format("Yappr Test Big");
    put_formats(&[
        (CF_UNICODETEXT, utf16z("keep me")),
        (big, vec![b'x'; 2_000_000]),
    ]);
    let snap = snapshot_clipboard_with(SNAPSHOT_BUDGET_S, 1_000_000).unwrap();
    assert!(!snap.iter().any(|(f, _)| *f == big));
    set_clipboard_text("dictated", true);
    restore_clipboard(&snap);
    assert_eq!(get_clipboard_text().as_deref(), Some("keep me"));
}

#[test]
fn private_text_is_marked_for_no_history() {
    let _keep = KeepUserClipboard::new();
    set_clipboard_text("secret dictation", true);
    let after: HashMap<u32, Vec<u8>> = snapshot_clipboard().unwrap().into_iter().collect();
    assert_eq!(
        after.get(&exclude_format()).map(|v| &v[..4]),
        Some(&[0u8, 0, 0, 0][..])
    );
    set_clipboard_text("public", false);
    let after: HashMap<u32, Vec<u8>> = snapshot_clipboard().unwrap().into_iter().collect();
    assert!(!after.contains_key(&exclude_format()));
    assert_eq!(get_clipboard_text().as_deref(), Some("public"));
}

// ---- test_dictation_target.py: automatic pastes stay in the window where dictation started.

#[derive(Default)]
struct Fake {
    snapshot: Mutex<Option<ClipSnapshot>>,
    clipboard_text: Mutex<Option<String>>,
    fg: Mutex<Vec<isize>>, // side effects; the last value repeats
    set_calls: Mutex<usize>,
    restore_calls: Mutex<Vec<ClipSnapshot>>,
    send_calls: Mutex<usize>,
    set_fails: Mutex<bool>,
}
struct FakeDesktop(Arc<Fake>);
impl Desktop for FakeDesktop {
    fn wait_modifiers_released(&self, _: f64) -> bool {
        true
    }
    fn snapshot_clipboard(&self) -> Option<ClipSnapshot> {
        self.0.snapshot.lock().clone()
    }
    fn set_clipboard_text(&self, _: &str) -> bool {
        *self.0.set_calls.lock() += 1;
        !*self.0.set_fails.lock()
    }
    fn get_clipboard_text(&self) -> Option<String> {
        self.0.clipboard_text.lock().clone()
    }
    fn restore_clipboard(&self, s: &ClipSnapshot) -> bool {
        self.0.restore_calls.lock().push(s.clone());
        true
    }
    fn send_keys(&self, _: &[(u16, bool)]) {
        *self.0.send_calls.lock() += 1;
    }
    fn foreground_window(&self) -> isize {
        let mut v = self.0.fg.lock();
        if v.len() > 1 {
            v.remove(0)
        } else {
            v[0]
        }
    }
    fn sleep(&self, _: f64) {}
    fn spawn(&self, _: Box<dyn FnOnce() + Send>) {} // no clipboard restore after the mocks are gone
}

fn desktop() -> (Paster<FakeDesktop>, Arc<Fake>) {
    let f = Arc::new(Fake::default());
    *f.snapshot.lock() = Some(vec![(13, b"original".to_vec())]);
    *f.clipboard_text.lock() = Some("words".into());
    *f.fg.lock() = vec![0];
    (Paster::new(FakeDesktop(f.clone())), f)
}

#[test]
fn no_paste_if_target_missing_or_changed() {
    for (original, current) in [(0, 0), (12, 0), (12, 34)] {
        let (p, f) = desktop();
        *f.fg.lock() = vec![current];
        assert!(!p.paste_text("words", 1.0, 30.0, Some(original)));
        assert_eq!(*f.set_calls.lock(), 0);
        assert_eq!(*f.send_calls.lock(), 0);
    }
}

#[test]
fn unavailable_clipboard_is_left_alone() {
    let (p, f) = desktop();
    *f.fg.lock() = vec![12];
    *f.snapshot.lock() = None;
    assert!(!p.paste_text("words", 1.0, 30.0, Some(12)));
    assert_eq!(*f.set_calls.lock(), 0);
    assert_eq!(*f.send_calls.lock(), 0);
}

#[test]
fn text_that_cannot_be_put_on_the_clipboard_gives_the_old_clipboard_back() {
    let (p, f) = desktop();
    *f.fg.lock() = vec![12];
    *f.set_fails.lock() = true;
    assert!(!p.paste_text("words", 1.0, 30.0, Some(12)));
    assert_eq!(*f.send_calls.lock(), 0);
    assert_eq!(*f.restore_calls.lock(), vec![f.snapshot.lock().clone().unwrap()]);
    assert!(p.lock.lock().snapshot.is_none());
}

#[test]
fn focus_changes_during_clipboard_setup() {
    for clipboard in ["words", "new copy"] {
        let (p, f) = desktop();
        *f.fg.lock() = vec![12, 34];
        *f.clipboard_text.lock() = Some(clipboard.into());
        assert!(!p.paste_text("words", 1.0, 30.0, Some(12)));
        assert_eq!(*f.send_calls.lock(), 0);
        if clipboard == "words" {
            assert_eq!(
                *f.restore_calls.lock(),
                vec![f.snapshot.lock().clone().unwrap()]
            );
        } else {
            assert!(f.restore_calls.lock().is_empty());
        }
        assert!(p.lock.lock().snapshot.is_none());
    }
}

#[test]
fn original_window_and_explicit_paste_last() {
    let (p, f) = desktop();
    *f.fg.lock() = vec![12];
    assert!(p.paste_text("words", 0.0, 30.0, Some(12)));
    *f.fg.lock() = vec![34];
    assert!(p.paste_text("words", 0.0, 30.0, None));
    assert_eq!(*f.send_calls.lock(), 2);
}

#[test]
fn back_to_back_pastes_keep_the_users_original_clipboard() {
    let (p, f) = desktop();
    *f.fg.lock() = vec![12];
    assert!(p.paste_text("one", 1.0, 30.0, Some(12)));
    *f.snapshot.lock() = Some(vec![(13, b"our dictation".to_vec())]);
    assert!(p.paste_text("two", 1.0, 30.0, Some(12)));
    let pend = p.lock.lock();
    assert_eq!(pend.snapshot.as_ref().unwrap()[0].1, b"original");
    assert_eq!(pend.token, 2);
}

#[test]
fn delayed_restore_only_if_clipboard_still_ours_and_newest() {
    // real thread, fake clipboard: the restore runs, and is skipped when a newer paste took over
    struct Threaded(Arc<Fake>);
    impl Desktop for Threaded {
        fn wait_modifiers_released(&self, _: f64) -> bool {
            true
        }
        fn snapshot_clipboard(&self) -> Option<ClipSnapshot> {
            self.0.snapshot.lock().clone()
        }
        fn set_clipboard_text(&self, _: &str) -> bool {
            true
        }
        fn get_clipboard_text(&self) -> Option<String> {
            self.0.clipboard_text.lock().clone()
        }
        fn restore_clipboard(&self, s: &ClipSnapshot) -> bool {
            self.0.restore_calls.lock().push(s.clone());
            true
        }
        fn send_keys(&self, _: &[(u16, bool)]) {}
        fn foreground_window(&self) -> isize {
            12
        }
    }
    let f = Arc::new(Fake::default());
    *f.snapshot.lock() = Some(vec![(13, b"original".to_vec())]);
    *f.clipboard_text.lock() = Some("words".into());
    let p = Paster::new(Threaded(f.clone()));
    assert!(p.paste_text("words", 0.2, 1.0, Some(12)));
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert_eq!(f.restore_calls.lock().len(), 1);
    assert!(p.lock.lock().snapshot.is_none());
}
