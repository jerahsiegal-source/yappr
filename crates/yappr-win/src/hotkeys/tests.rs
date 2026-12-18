//! Port of tests/test_hotkeys.py.
use super::*;

const D: u16 = 0x44; // 'D'
type Res = Vec<(bool, Vec<&'static str>)>;

fn m() -> HotkeyMachine {
    HotkeyMachine::new("ctrl+win").unwrap()
}

fn feed(m: &mut HotkeyMachine, seq: &[(u16, i32, f64)]) -> Res {
    seq.iter()
        .map(|&(vk, down, t)| m.key(vk, down != 0, t))
        .collect()
}

fn events(r: &Res) -> Vec<&'static str> {
    r.iter().flat_map(|(_, ev)| ev.iter().copied()).collect()
}

fn ok(sup: bool, ev: &[&'static str]) -> (bool, Vec<&'static str>) {
    (sup, ev.to_vec())
}

#[test]
fn hold_to_talk_ctrl_then_win() {
    let mut m = m();
    let r = feed(
        &mut m,
        &[
            (VK_LCONTROL, 1, 0.0),
            (VK_LWIN, 1, 0.1),
            (VK_LWIN, 1, 0.5),
            (VK_LWIN, 0, 2.0),
            (VK_LCONTROL, 0, 2.1),
        ],
    );
    assert_eq!(events(&r), ["mask", "start", "stop"]);
    assert_eq!(m.mode, Mode::Idle);
}

#[test]
fn hold_win_then_ctrl_release_ctrl_first() {
    let mut m = m();
    let r = feed(
        &mut m,
        &[
            (VK_LWIN, 1, 0.0),
            (VK_LCONTROL, 1, 0.1),
            (VK_LCONTROL, 0, 1.5),
            (VK_LWIN, 0, 1.6),
        ],
    );
    assert_eq!(events(&r), ["mask", "start", "stop"]);
}

#[test]
fn win_repeat_cannot_unmask_start() {
    for win in [VK_LWIN, VK_RWIN] {
        for ctrl_first in [true, false] {
            for release_ctrl_first in [true, false] {
                let mut m = m();
                let (first, second) = if ctrl_first {
                    (VK_LCONTROL, win)
                } else {
                    (win, VK_LCONTROL)
                };
                assert_eq!(m.key(first, true, 0.0), ok(false, &[]));
                assert_eq!(m.key(second, true, 0.1), ok(false, &["mask", "start"]));
                assert_eq!(m.key(win, true, 1.0), ok(true, &[]));
                if release_ctrl_first {
                    assert_eq!(m.key(VK_LCONTROL, false, 2.0), ok(false, &["stop"]));
                    assert_eq!(m.key(win, true, 2.1), ok(true, &[]));
                    assert_eq!(m.key(win, false, 2.2), ok(false, &[]));
                } else {
                    assert_eq!(m.key(win, false, 2.0), ok(false, &["stop"]));
                    assert_eq!(m.key(VK_LCONTROL, false, 2.1), ok(false, &[]));
                }
                // A new Win press, including its repeats, still belongs to Windows.
                assert_eq!(m.key(win, true, 3.0), ok(false, &[]));
                assert_eq!(m.key(win, true, 4.0), ok(false, &[]));
                assert_eq!(m.key(win, false, 5.0), ok(false, &[]));
            }
        }
    }
}

#[test]
fn handsfree_masks_repeats_until_win_up_even_after_reset() {
    let mut m = m();
    feed(
        &mut m,
        &[
            (VK_LCONTROL, 1, 0.0),
            (VK_LWIN, 1, 0.1),
            (VK_SPACE, 1, 0.3),
            (VK_SPACE, 0, 0.4),
            (VK_LCONTROL, 0, 0.5),
        ],
    );
    assert_eq!(m.key(VK_LWIN, true, 0.6), ok(true, &[]));
    assert_eq!(m.key(VK_LWIN, false, 0.7), ok(false, &[]));
    m.key(VK_LCONTROL, true, 2.0);
    assert_eq!(m.key(VK_LWIN, true, 2.1), ok(false, &["mask", "stop"]));
    m.reset();
    assert_eq!(m.key(VK_LWIN, true, 3.0), ok(true, &[]));
    assert_eq!(m.key(VK_LWIN, false, 3.1), ok(false, &[]));
}

#[test]
fn short_tap_cancels() {
    let mut m = m();
    let r = feed(
        &mut m,
        &[
            (VK_LCONTROL, 1, 0.0),
            (VK_LWIN, 1, 0.05),
            (VK_LWIN, 0, 0.15),
            (VK_LCONTROL, 0, 0.2),
        ],
    );
    assert_eq!(events(&r), ["mask", "start", "cancel"]);
}

#[test]
fn handsfree_then_stop_with_chord() {
    let mut m = m();
    let r = feed(
        &mut m,
        &[(VK_LCONTROL, 1, 0.0), (VK_LWIN, 1, 0.1), (VK_SPACE, 1, 0.3)],
    );
    assert_eq!(r.last().unwrap(), &ok(true, &["handsfree"])); // space suppressed
    let r = feed(
        &mut m,
        &[(VK_SPACE, 0, 0.4), (VK_LWIN, 0, 0.5), (VK_LCONTROL, 0, 0.6)],
    );
    assert!(r[0].0); // space key-up suppressed too
    assert!(events(&r).is_empty());
    assert_eq!(m.mode, Mode::Handsfree);
    let r = feed(
        &mut m,
        &[
            (VK_LCONTROL, 1, 10.0),
            (VK_LWIN, 1, 10.1),
            (VK_LWIN, 0, 10.2),
            (VK_LCONTROL, 0, 10.3),
        ],
    );
    assert_eq!(events(&r), ["mask", "stop"]);
    assert_eq!(m.mode, Mode::Idle);
    // the next chord starts a fresh dictation
    let r = feed(&mut m, &[(VK_LCONTROL, 1, 20.0), (VK_LWIN, 1, 20.1)]);
    assert_eq!(events(&r), ["mask", "start"]);
}

#[test]
fn windows_shortcut_cancels_and_passes_through() {
    let mut m = m();
    let r = feed(
        &mut m,
        &[(VK_LCONTROL, 1, 0.0), (VK_LWIN, 1, 0.1), (D, 1, 0.2)],
    );
    assert_eq!(r.last().unwrap(), &ok(false, &["cancel"]));
    let r = feed(
        &mut m,
        &[(D, 0, 0.3), (VK_LWIN, 0, 0.4), (VK_LCONTROL, 0, 0.5)],
    );
    assert!(events(&r).is_empty());
}

#[test]
fn space_without_chord_is_untouched() {
    let mut m = m();
    assert_eq!(
        feed(&mut m, &[(VK_SPACE, 1, 0.0), (VK_SPACE, 0, 0.1)]),
        vec![ok(false, &[]), ok(false, &[])]
    );
}

#[test]
fn alt_shift_z_pastes_last_and_is_suppressed() {
    let mut m = m();
    let r = feed(
        &mut m,
        &[
            (VK_LMENU, 1, 0.0),
            (VK_LSHIFT, 1, 0.1),
            (VK_Z, 1, 0.2),
            (VK_Z, 0, 0.3),
            (VK_LSHIFT, 0, 0.4),
            (VK_LMENU, 0, 0.5),
        ],
    );
    assert_eq!(r[2], ok(true, &["mask", "paste_last"])); // mask stops Alt+Shift switching keyboard layout
    assert!(r[3].0);
}

#[test]
fn plain_z_untouched() {
    let mut m = m();
    assert_eq!(feed(&mut m, &[(VK_Z, 1, 0.0)]), vec![ok(false, &[])]);
}

#[test]
fn ctrl_alt_win_does_not_start() {
    let mut m = m();
    let r = feed(
        &mut m,
        &[(VK_LMENU, 1, 0.0), (VK_LCONTROL, 1, 0.1), (VK_LWIN, 1, 0.2)],
    );
    assert!(events(&r).is_empty());
}

#[test]
fn test_chord_ctrl_alt_and_product_chord_ignored() {
    let mut m = HotkeyMachine::new("ctrl+alt").unwrap();
    let r = feed(
        &mut m,
        &[
            (VK_LCONTROL, 1, 0.0),
            (VK_LMENU, 1, 0.1),
            (VK_LMENU, 0, 1.0),
            (VK_LCONTROL, 0, 1.1),
        ],
    );
    assert_eq!(events(&r), ["mask", "start", "stop"]);
    // Ctrl+Win does nothing under the test chord (so it can't collide with other apps' hotkeys)
    let r = feed(
        &mut m,
        &[
            (VK_LCONTROL, 1, 2.0),
            (VK_LWIN, 1, 2.1),
            (VK_LWIN, 0, 3.0),
            (VK_LCONTROL, 0, 3.1),
        ],
    );
    assert!(events(&r).is_empty());
}

#[test]
fn bad_chord_rejected() {
    assert!(HotkeyMachine::new("ctrl+q").is_err());
    assert!(HotkeyMachine::new("ctrl").is_err());
    assert!(HotkeyMachine::new("Ctrl+Shift").is_ok());
}

// ---- read aloud: Ctrl+Alt+X / P / ] / [

#[test]
fn ctrl_alt_x_reads_and_key_is_swallowed() {
    let mut m = m();
    let r = feed(
        &mut m,
        &[
            (VK_LCONTROL, 1, 0.0),
            (VK_LMENU, 1, 0.05),
            (VK_X, 1, 0.1),
            (VK_X, 1, 0.15),
            (VK_X, 0, 0.2),
            (VK_LMENU, 0, 0.3),
            (VK_LCONTROL, 0, 0.3),
        ],
    );
    assert_eq!(events(&r), ["read"]); // auto-repeat of X does not toggle again; no mask
    assert!(r[2].0 && r[3].0 && r[4].0); // X down, repeat and up all suppressed
    assert_eq!(m.mode, Mode::Idle);
}

#[test]
fn pause_and_speed_keys() {
    let mut m = m();
    let r = feed(
        &mut m,
        &[
            (VK_LCONTROL, 1, 0.0),
            (VK_LMENU, 1, 0.0),
            (VK_P, 1, 0.1),
            (VK_P, 0, 0.2),
            (VK_OEM_6, 1, 0.3),
            (VK_OEM_6, 1, 0.35),
            (VK_OEM_6, 0, 0.4),
            (VK_OEM_4, 1, 0.5),
            (VK_OEM_4, 0, 0.6),
        ],
    );
    let ev = events(&r);
    assert_eq!(
        ev.iter()
            .filter(|e| **e != "mask")
            .copied()
            .collect::<Vec<_>>(),
        ["read_pause", "read_faster", "read_faster", "read_slower"]
    );
    assert_eq!(ev.iter().filter(|e| **e == "mask").count(), 4); // each swallowed key is masked
}

#[test]
fn read_keys_need_exactly_ctrl_alt() {
    let cases: [&[u16]; 4] = [
        &[VK_LCONTROL],
        &[VK_LMENU],
        &[VK_LCONTROL, VK_LMENU, VK_LSHIFT],
        &[VK_LCONTROL, VK_LMENU, VK_LWIN],
    ];
    for mods in cases {
        let mut m = m();
        let mut seq: Vec<(u16, i32, f64)> = mods.iter().map(|&k| (k, 1, 0.0)).collect();
        seq.extend([(VK_X, 1, 0.1), (VK_X, 0, 0.2)]);
        let r = feed(&mut m, &seq);
        assert!(!events(&r).contains(&"read"), "{mods:?}");
        assert!(!r[mods.len()].0); // X passes through to the app
    }
}

#[test]
fn plain_x_typing_untouched() {
    let mut m = m();
    assert_eq!(
        feed(&mut m, &[(VK_X, 1, 0.0), (VK_X, 0, 0.1)]),
        vec![ok(false, &[]), ok(false, &[])]
    );
}

#[test]
fn altgr_characters_are_not_swallowed() {
    // AltGr = LCtrl + RAlt; on German/Polish layouts AltGr+[ / AltGr+X type characters
    for vk in [VK_X, VK_P, VK_OEM_4, VK_OEM_6] {
        let mut m = m();
        let r = feed(
            &mut m,
            &[
                (VK_LCONTROL, 1, 0.0),
                (VK_RMENU, 1, 0.0),
                (vk, 1, 0.1),
                (vk, 0, 0.2),
            ],
        );
        assert!(events(&r).is_empty() && !r[2].0, "{vk:#x}");
    }
}

#[test]
fn right_ctrl_right_alt_still_reads() {
    let mut m = m();
    let r = feed(
        &mut m,
        &[
            (VK_RCONTROL, 1, 0.0),
            (VK_RMENU, 1, 0.0),
            (VK_X, 1, 0.1),
            (VK_X, 0, 0.2),
        ],
    );
    assert_eq!(events(&r), ["read"]);
}

// ---- copy while Ctrl+Alt are held: Alt must be pressed back down (else the next X is Ctrl+X = cut)

type Sent = Arc<Mutex<Vec<Vec<(u16, bool)>>>>;

fn hook_with(held: &[u16], key_state: fn(i32) -> i16) -> (KeyboardHook, Sent) {
    let sent: Sent = Arc::new(Mutex::new(Vec::new()));
    let s2 = sent.clone();
    let h = KeyboardHook::build(
        "ctrl+win",
        Box::new(|_| {}),
        Arc::new(move |seq: &[(u16, bool)]| s2.lock().push(seq.to_vec())),
        key_state,
    )
    .unwrap();
    *h.inner.sleep.lock() = Arc::new(|_| {});
    for &vk in held {
        h.inner.feed(vk, true);
    }
    (h, sent)
}

fn no_keys(_: i32) -> i16 {
    0
}

#[test]
fn copy_releases_alt_for_the_app_then_presses_it_back() {
    let (h, sent) = hook_with(&[VK_LCONTROL, VK_LMENU], no_keys);
    h.copy(0x2D);
    let sent = sent.lock().clone();
    assert_eq!(sent.len(), 2);
    let (first, second) = (&sent[0], &sent[1]);
    let pos = |s: &Vec<(u16, bool)>, k: (u16, bool)| s.iter().position(|x| *x == k);
    assert!(pos(first, (VK_LMENU, true)).is_some()); // app sees plain Ctrl+Insert
    assert!(pos(first, (VK_LMENU, true)) < pos(first, (0x2D, false)));
    assert_eq!(first[0], (VK_LCONTROL, false)); // Ctrl first: no menu, and terminals keep the selection
    assert!(pos(first, (VK_MASK, false)).is_none() && pos(first, (VK_LCONTROL, true)).is_none()); // Ctrl stays held
    assert_eq!(second[0], (VK_LMENU, false));
    assert_eq!(
        second[second.len() - 2..],
        [(VK_MASK, false), (VK_MASK, true)]
    );
    // the next X tap is still Ctrl+Alt+X for the hook, so it stops reading instead of cutting text
    let (sup, ev) = h.inner.state.lock().machine.key_now(VK_X, true);
    assert!(sup && ev == ["read"]);
}

#[test]
fn copy_does_not_press_back_a_key_the_user_let_go() {
    let (h, sent) = hook_with(&[VK_LCONTROL, VK_LMENU], no_keys);
    let inner = h.inner.clone();
    // the user releases Alt during the copy
    *h.inner.sleep.lock() = Arc::new(move |_| {
        inner.feed(VK_LMENU, false);
    });
    h.copy(0x2D);
    assert_eq!(sent.lock().len(), 1);
    *h.inner.sleep.lock() = Arc::new(|_| {}); // break the reference cycle
}

#[test]
fn heal_releases_a_modifier_left_logically_down() {
    fn alt_down(vk: i32) -> i16 {
        if vk == VK_LMENU as i32 {
            -32768
        } else {
            0
        }
    }
    let (h, sent) = hook_with(&[VK_LCONTROL], alt_down);
    h.inner.state.lock().repressed.insert(VK_LMENU, 0.0); // we pressed Alt back down, but the user had let go
    h.inner.heal_repressed(1.0);
    assert_eq!(
        *sent.lock(),
        vec![vec![(VK_MASK, false), (VK_MASK, true), (VK_LMENU, true)]]
    );
    assert!(h.inner.state.lock().repressed.is_empty());
}

#[test]
fn copy_without_ctrl_held_presses_and_releases_ctrl() {
    let (h, sent) = hook_with(&[VK_LMENU], no_keys);
    h.copy(0x2D);
    let first = sent.lock()[0].clone();
    assert_eq!(first[0], (VK_LCONTROL, false));
    assert_eq!(*first.last().unwrap(), (VK_LCONTROL, true));
}

#[test]
fn copy_while_holding_right_ctrl_never_leaves_left_ctrl_down() {
    let (h, sent) = hook_with(&[VK_RCONTROL, VK_LMENU], no_keys);
    h.copy(0x2D);
    let first = sent.lock()[0].clone();
    assert_eq!(first[0], (VK_LCONTROL, false));
    assert_eq!(*first.last().unwrap(), (VK_LCONTROL, true));
}

#[test]
fn hook_events_are_dispatched_off_the_hook_thread_and_resync_heals_missed_ups() {
    // No real keyboard: feed the hook's state directly, as the hook procedure would.
    let got: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let g2 = got.clone();
    let h = KeyboardHook::build(
        "ctrl+shift",
        Box::new(move |e| g2.lock().push(e.to_string())),
        Arc::new(|_: &[(u16, bool)]| {}),
        no_keys,
    )
    .unwrap();
    let inner = h.inner.clone();
    std::thread::spawn(move || inner.dispatch_loop());
    let inner = h.inner.clone();
    std::thread::spawn(move || inner.resync_loop());
    h.inner.feed(VK_LCONTROL, true);
    h.inner.feed(VK_LSHIFT, true);
    // the key-ups are "missed": the resync thread sees both keys up (no_keys) and releases them
    let t0 = std::time::Instant::now();
    while got.lock().len() < 2 && t0.elapsed().as_secs() < 3 {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(*got.lock(), ["start", "stop"]);
    assert!(h.inner.state.lock().machine.down.is_empty());
    h.stop();
}

#[test]
fn a_mask_is_sent_at_once_while_a_handler_is_busy() {
    let sent: Sent = Arc::new(Mutex::new(Vec::new()));
    let s2 = sent.clone();
    let (busy_tx, busy_rx) = std::sync::mpsc::channel::<()>();
    let busy_rx = Mutex::new(busy_rx);
    let h = KeyboardHook::build(
        "ctrl+win",
        Box::new(move |e| {
            if e == "start" {
                let _ = busy_rx.lock().recv(); // a microphone that takes its time to open
            }
        }),
        Arc::new(move |seq: &[(u16, bool)]| s2.lock().push(seq.to_vec())),
        no_keys,
    )
    .unwrap();
    let inner = h.inner.clone();
    std::thread::spawn(move || inner.dispatch_loop());
    let masks = || sent.lock().iter().filter(|s| s[0] == (VK_MASK, false)).count();
    let wait_for = |n: usize| {
        let t0 = std::time::Instant::now();
        while masks() < n && t0.elapsed().as_secs() < 3 {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        masks() >= n
    };
    for round in 1..=2 {
        h.inner.feed(VK_LCONTROL, true);
        h.inner.feed(VK_LWIN, true); // the second time, the first start is still being handled
        assert!(wait_for(round), "no mask for press {round}: the Start menu would open");
        h.inner.feed(VK_LWIN, false);
        h.inner.feed(VK_LCONTROL, false);
    }
    drop(busy_tx);
    h.stop();
}

/// Real desktop: installs the hook and injects an (untagged) Ctrl+Shift hold with SendInput.
/// Uses the ctrl+shift test chord, never Ctrl+Win (the owner's live dictation apps use it).
#[test]
fn live_hook_sees_test_chord_and_ignores_tagged_events() {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
        VIRTUAL_KEY,
    };
    let _g = crate::testlock::DESKTOP.lock();
    let raw = |seq: &[(u16, bool)], tag: usize| {
        let v: Vec<INPUT> = seq
            .iter()
            .map(|&(vk, up)| INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VIRTUAL_KEY(vk),
                        wScan: 0,
                        dwFlags: if up {
                            KEYEVENTF_KEYUP
                        } else {
                            KEYBD_EVENT_FLAGS(0)
                        },
                        time: 0,
                        dwExtraInfo: tag,
                    },
                },
            })
            .collect();
        unsafe { SendInput(&v, std::mem::size_of::<INPUT>() as i32) };
    };
    let got: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let g2 = got.clone();
    let h = KeyboardHook::with_chord("ctrl+shift", move |e| g2.lock().push(e.to_string())).unwrap();
    h.start().unwrap();
    // tagged events are ours: ignored
    raw(&[(VK_LCONTROL, false), (VK_LSHIFT, false)], YAPPR_TAG);
    std::thread::sleep(std::time::Duration::from_millis(100));
    raw(&[(VK_LSHIFT, true), (VK_LCONTROL, true)], YAPPR_TAG);
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert!(got.lock().is_empty());
    // untagged: a 0.5 s hold is a dictation
    raw(&[(VK_LCONTROL, false), (VK_LSHIFT, false)], 0);
    std::thread::sleep(std::time::Duration::from_millis(500));
    raw(&[(VK_LSHIFT, true), (VK_LCONTROL, true)], 0);
    let t0 = std::time::Instant::now();
    while got.lock().len() < 2 && t0.elapsed().as_secs() < 3 {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    h.stop();
    assert_eq!(*got.lock(), ["start", "stop"]);
}
