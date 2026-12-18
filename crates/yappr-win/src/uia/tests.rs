//! Port of tests/test_uia.py: the privacy rules on fake UI Automation elements (no real windows are
//! read), plus a smoke test against the real desktop that never prints what it reads.
use super::*;
use std::cell::Cell;

const DOC: i32 = DOCUMENT;
const TAB: i32 = 50019;
const EDIT: i32 = 50004;

#[derive(Clone)]
struct El {
    name: String,
    ctype: i32,
    password: bool,
    kids: Vec<El>,
}

fn el(name: &str, ctype: i32, password: bool, kids: Vec<El>) -> El {
    El {
        name: name.into(),
        ctype,
        password,
        kids,
    }
}
fn edit(name: &str) -> El {
    el(name, EDIT, false, vec![])
}

impl El {
    fn all(&self, out: &mut Vec<El>) {
        for k in &self.kids {
            out.push(k.clone());
            k.all(out);
        }
    }
}

struct Fake {
    root: El,
    chromium: bool,
    slept: Cell<f64>,
}

impl Tree for Fake {
    type E = El;
    fn root(&self, _: isize) -> Option<El> {
        Some(self.root.clone())
    }
    fn find(&self, scope: &El, documents_only: bool, _: f64) -> Vec<El> {
        let mut all = Vec::new();
        scope.all(&mut all);
        all.into_iter()
            .filter(|e| !documents_only || e.ctype == DOC)
            .collect()
    }
    fn is_chromium(&self, _: isize) -> bool {
        self.chromium
    }
    fn sleep(&self, s: f64) {
        self.slept.set(self.slept.get() + s);
    }
    fn is_password(&self, e: &El) -> Option<bool> {
        Some(e.password)
    }
    fn control_type(&self, e: &El) -> Option<i32> {
        Some(e.ctype)
    }
    fn name(&self, e: &El) -> Option<String> {
        Some(e.name.clone())
    }
    fn value(&self, _: &El) -> Option<String> {
        None
    }
}

fn read(root: El, chromium: bool) -> String {
    window_text_in(
        &Fake {
            root,
            chromium,
            slept: Cell::new(0.0),
        },
        1,
        WINDOW_BUDGET_S,
        WINDOW_LIMIT,
    )
}

struct TextEl {
    password: windows::core::Result<bool>,
    text: Option<String>,
    value: Option<String>,
}
impl TextElement for TextEl {
    fn is_password(&self) -> windows::core::Result<bool> {
        self.password.clone()
    }
    fn document_text(&self, _: i32) -> windows::core::Result<String> {
        self.text.clone().ok_or_else(windows::core::Error::empty)
    }
    fn value(&self) -> windows::core::Result<String> {
        self.value.clone().ok_or_else(windows::core::Error::empty)
    }
}

#[test]
fn a_password_box_is_never_read() {
    let pw = TextEl {
        password: Ok(true),
        text: Some("hunter2".into()),
        value: Some("hunter2".into()),
    };
    assert_eq!(element_text_of(&pw, MAX_TEXT), None);
    // can't tell: treated as private
    let unknown = TextEl {
        password: Err(windows::core::Error::empty()),
        text: Some("x".into()),
        value: None,
    };
    assert_eq!(element_text_of(&unknown, MAX_TEXT), None);
}

#[test]
fn text_pattern_first_then_value() {
    let both = TextEl {
        password: Ok(false),
        text: Some("doc".into()),
        value: Some("val".into()),
    };
    assert_eq!(element_text_of(&both, MAX_TEXT).as_deref(), Some("doc"));
    let value = TextEl {
        password: Ok(false),
        text: None,
        value: Some("val".into()),
    };
    assert_eq!(element_text_of(&value, MAX_TEXT).as_deref(), Some("val"));
    let none = TextEl {
        password: Ok(false),
        text: None,
        value: None,
    };
    assert_eq!(element_text_of(&none, MAX_TEXT), None);
}

#[test]
fn only_the_page_is_read_not_tabs_address_bar_or_passwords() {
    let page = el(
        "",
        DOC,
        false,
        vec![
            edit("Bryan Kim"),
            el("Zebrafish-SECRET", EDIT, true, vec![]),
        ],
    );
    let root = el(
        "",
        EDIT,
        false,
        vec![
            el("Other tab title", TAB, false, vec![]),
            edit("file:///C:/Users/<you>/secret-url"),
            page,
        ],
    );
    let text = read(root, false);
    assert!(text.contains("Bryan Kim"));
    for leaked in ["Zebrafish", "Other tab", "secret-url"] {
        assert!(!text.contains(leaked), "{leaked}");
    }
}

#[test]
fn a_browser_without_its_page_tree_yet_gives_nothing_not_the_frame() {
    let root = el(
        "",
        EDIT,
        false,
        vec![
            edit("file:///C:/Users/<you>/secret-url"),
            el("Other tab title", TAB, false, vec![]),
        ],
    );
    let f = Fake {
        root: root.clone(),
        chromium: true,
        slept: Cell::new(0.0),
    };
    assert_eq!(window_text_in(&f, 1, WINDOW_BUDGET_S, WINDOW_LIMIT), "");
    assert!((f.slept.get() - 0.3).abs() < 1e-9); // waited once for the page tree
                                                 // other apps (Notepad) have no Document: their text is read, still without tabs
    let text = read(root, false);
    assert!(text.contains("secret-url") && !text.contains("Other tab"));
}

#[test]
fn duplicates_and_limit() {
    let root = el("", DOC, false, vec![]);
    let page = el(
        "",
        DOC,
        false,
        vec![edit("same"), edit("same"), edit("other")],
    );
    let r = el("", EDIT, false, vec![page.clone()]);
    assert_eq!(read(r, false), "same\nother");
    let _ = root;
    // over the limit: stops collecting (checked before each element, as in Python)
    let r = el(
        "",
        EDIT,
        false,
        vec![el(
            "",
            DOC,
            false,
            vec![edit("aaaa"), edit("bbbb"), edit("cccc")],
        )],
    );
    assert_eq!(
        window_text_in(
            &Fake {
                root: r,
                chromium: false,
                slept: Cell::new(0.0)
            },
            1,
            10.0,
            3
        ),
        "aaaa"
    );
}

/// Real UI Automation on this desktop (read-only; nothing read is printed or kept).
#[test]
fn live_uia_smoke() {
    let u = Uia::new().expect("UI Automation");
    let u2 = u.clone();
    // Element and Uia move across threads
    let f = std::thread::spawn(move || u2.focused()).join().unwrap();
    if let Some(f) = f {
        assert!(u.same(&f, &f));
        let g = u.focused();
        let _ = g.map(|g| u.same(&f, &g));
        let _ = u.element_text(&f).map(|s| s.len());
    }
    let t0 = std::time::Instant::now();
    let text = u.window_text(None, 0.5, WINDOW_LIMIT);
    let dt = t0.elapsed().as_secs_f64();
    eprintln!("window_text: {} chars in {:.2} s", text.chars().count(), dt);
    assert!(dt < 5.0);
}
