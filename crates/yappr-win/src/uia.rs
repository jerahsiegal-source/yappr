//! Read text from other apps through Windows UI Automation (port of yappr/uia.py).
//!
//! Used for two things only: noticing when the user respells a word in text Yappr just pasted, and
//! (if the user turned it on) finding names and email addresses in the window they are dictating
//! into. Password fields are never read. Nothing here stores text or sends it anywhere.
//!
//! COM objects belong to the thread that made them, so each `Uia` owns one worker thread (COM MTA)
//! that holds the `IUIAutomation` object and runs every request. `Uia` is cheap to clone and
//! `Send + Sync`; an `Element` can be moved between threads and is released on its worker. Make
//! separate `Uia`s for independent users (learning, screen reading) so a slow `window_text` never
//! delays a `focused()` call, just as the Python app used one UIA object per thread.
use std::collections::HashSet;
use std::mem::ManuallyDrop;

use crossbeam_channel::{bounded, unbounded, Sender};
use windows::core::{Interface, BSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::System::Variant::{
    VARIANT, VARIANT_0, VARIANT_0_0, VARIANT_0_0_0, VT_BSTR, VT_I4,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationCacheRequest, IUIAutomationCondition,
    IUIAutomationElement, IUIAutomationTextPattern, IUIAutomationValuePattern,
    TreeScope_Descendants, UIA_ControlTypePropertyId, UIA_IsPasswordPropertyId, UIA_NamePropertyId,
    UIA_TextPatternId, UIA_ValuePatternId, UIA_ValueValuePropertyId,
};

pub const DOCUMENT: i32 = 50030;
/// Window furniture, not content: Tab, TabItem, ToolBar, MenuBar, MenuItem, Menu, TitleBar.
pub const CHROME_TYPES: [i32; 7] = [50018, 50019, 50021, 50010, 50011, 50009, 50037];
pub const MAX_TEXT: i32 = 200_000;
pub const WINDOW_BUDGET_S: f64 = 1.5;
pub const WINDOW_LIMIT: usize = 300_000;

type Job = Box<dyn FnOnce(&IUIAutomation) + Send>;

struct Com<T>(T);
// SAFETY: the wrapped interface is only ever used (and released) on the worker thread that created it.
unsafe impl<T> Send for Com<T> {}

/// A UI Automation element (e.g. the focused text box). Released on its worker thread when dropped.
pub struct Element {
    el: Option<Com<IUIAutomationElement>>,
    tx: Sender<Job>,
}

impl Element {
    fn com(&self) -> Com<IUIAutomationElement> {
        Com(self.el.as_ref().unwrap().0.clone())
    }
}

impl Drop for Element {
    fn drop(&mut self) {
        if let Some(el) = self.el.take() {
            let _ = self.tx.send(Box::new(move |_| drop(el)));
        }
    }
}

/// One UI Automation client (a worker thread owning an `IUIAutomation`).
#[derive(Clone)]
pub struct Uia {
    tx: Sender<Job>,
}

impl Uia {
    pub fn new() -> anyhow::Result<Self> {
        let (tx, rx) = unbounded::<Job>();
        let (ready_tx, ready_rx) = bounded::<Result<(), String>>(1);
        std::thread::Builder::new()
            .name("uia".into())
            .spawn(move || unsafe {
                let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
                let api: windows::core::Result<IUIAutomation> =
                    CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER);
                match api {
                    Ok(api) => {
                        let _ = ready_tx.send(Ok(()));
                        while let Ok(job) = rx.recv() {
                            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job(&api)))
                                .is_err()
                            {
                                log::error!("UI Automation request panicked");
                            }
                        }
                        drop(api);
                    }
                    Err(e) => {
                        let _ = ready_tx.send(Err(e.to_string()));
                    }
                }
                if hr.is_ok() {
                    CoUninitialize();
                }
            })?;
        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Self { tx }),
            Ok(Err(e)) => anyhow::bail!("UI Automation unavailable: {e}"),
            Err(_) => anyhow::bail!("UI Automation unavailable"),
        }
    }

    /// True if UI Automation can be used on this machine.
    pub fn available() -> bool {
        match Self::new() {
            Ok(_) => true,
            Err(e) => {
                log::info!("{e}");
                false
            }
        }
    }

    fn run<R: Send + 'static>(
        &self,
        f: impl FnOnce(&IUIAutomation) -> R + Send + 'static,
    ) -> Option<R> {
        let (tx, rx) = bounded(1);
        self.tx
            .send(Box::new(move |api| {
                let _ = tx.send(f(api));
            }))
            .ok()?;
        rx.recv().ok()
    }

    fn wrap(&self, el: IUIAutomationElement) -> Element {
        Element {
            el: Some(Com(el)),
            tx: self.tx.clone(),
        }
    }

    /// The element that has keyboard focus, or None.
    pub fn focused(&self) -> Option<Element> {
        let el = self.run(|api| unsafe { api.GetFocusedElement() }.ok().map(Com))??;
        Some(self.wrap(el.0))
    }

    /// True if both are the same UI element.
    pub fn same(&self, a: &Element, b: &Element) -> bool {
        let (a, b) = (a.com(), b.com());
        self.run(move |api| {
            let (a, b) = (a, b); // capture the Send wrappers, not their fields
            unsafe { api.CompareElements(&a.0, &b.0) }
                .map(|r| r.as_bool())
                .unwrap_or(false)
        })
        .unwrap_or(false)
    }

    /// All text in an editable element (a text box, an email body, a document), or None.
    /// Never reads a password field.
    pub fn element_text(&self, el: &Element) -> Option<String> {
        self.element_text_limit(el, MAX_TEXT)
    }

    pub fn element_text_limit(&self, el: &Element, limit: i32) -> Option<String> {
        let el = el.com();
        self.run(move |_| {
            let el = el;
            element_text_of(&el.0, limit)
        })?
    }

    /// The visible text of one top-level window (the foreground one when `hwnd` is None).
    ///
    /// When the window shows documents (a web page, an email, a Word document), only their text is
    /// read, so a browser's other tabs, bookmarks and address bar are left out. Otherwise everything
    /// except tabs, toolbars and menus. Password fields are always skipped. Stops collecting once
    /// `budget_s` is used up, so a huge page can't hold anything up.
    pub fn window_text(&self, hwnd: Option<isize>, budget_s: f64, limit: usize) -> String {
        let hwnd = hwnd
            .filter(|h| *h != 0)
            .unwrap_or_else(crate::input::foreground_window);
        if hwnd == 0 {
            return String::new();
        }
        self.run(move |api| match RealTree::new(api) {
            Some(t) => window_text_in(&t, hwnd, budget_s, limit),
            None => String::new(),
        })
        .unwrap_or_default()
    }
}

// ---------------------------------------------------------------- element text

/// What `element_text` needs from an element (so tests can use fakes).
pub(crate) trait TextElement {
    fn is_password(&self) -> windows::core::Result<bool>;
    /// TextPattern.DocumentRange.GetText(limit); Err if there is no text pattern.
    fn document_text(&self, limit: i32) -> windows::core::Result<String>;
    /// ValuePattern.CurrentValue; Err if there is no value pattern.
    fn value(&self) -> windows::core::Result<String>;
}

impl TextElement for IUIAutomationElement {
    fn is_password(&self) -> windows::core::Result<bool> {
        unsafe { self.CurrentIsPassword() }.map(|b| b.as_bool())
    }
    fn document_text(&self, limit: i32) -> windows::core::Result<String> {
        unsafe {
            let p: IUIAutomationTextPattern = self.GetCurrentPatternAs(UIA_TextPatternId)?;
            Ok(p.DocumentRange()?.GetText(limit)?.to_string())
        }
    }
    fn value(&self) -> windows::core::Result<String> {
        unsafe {
            let p: IUIAutomationValuePattern = self.GetCurrentPatternAs(UIA_ValuePatternId)?;
            Ok(p.CurrentValue()?.to_string())
        }
    }
}

pub(crate) fn element_text_of<E: TextElement + ?Sized>(el: &E, limit: i32) -> Option<String> {
    // can't tell: treat it as private
    if el.is_password().unwrap_or(true) {
        return None;
    }
    if let Ok(t) = el.document_text(limit) {
        return Some(t);
    }
    el.value().ok()
}

// ---------------------------------------------------------------- window text

/// The parts of UI Automation `window_text` uses (so tests can use a fake tree).
pub(crate) trait Tree {
    type E;
    fn root(&self, hwnd: isize) -> Option<Self::E>;
    /// Cached descendants of `scope` (`documents_only`: Document control type only), as far as `deadline` allows.
    fn find(&self, scope: &Self::E, documents_only: bool, deadline: f64) -> Vec<Self::E>;
    fn is_chromium(&self, hwnd: isize) -> bool;
    fn sleep(&self, s: f64) {
        crate::sleep_s(s)
    }
    fn is_password(&self, e: &Self::E) -> Option<bool>;
    fn control_type(&self, e: &Self::E) -> Option<i32>;
    fn name(&self, e: &Self::E) -> Option<String>;
    fn value(&self, e: &Self::E) -> Option<String>;
}

pub(crate) fn window_text_in<T: Tree>(t: &T, hwnd: isize, budget_s: f64, limit: usize) -> String {
    let t0 = crate::monotonic();
    let Some(root) = t.root(hwnd) else {
        return String::new();
    };
    let mut docs = t.find(&root, true, f64::INFINITY);
    if docs.is_empty() && t.is_chromium(hwnd) {
        // Chrome, Edge and Electron apps (Slack, Teams) only build their page tree once something asks, so
        // the first read sees just the window frame: the address bar and title. Give it a moment, and never
        // fall back to the frame for them.
        t.sleep(0.3);
        docs = t.find(&root, true, f64::INFINITY);
        if docs.is_empty() {
            return String::new();
        }
    }
    let scopes = if docs.is_empty() { vec![root] } else { docs };
    let (mut out, mut total, mut seen) = (Vec::<String>::new(), 0usize, HashSet::<String>::new());
    for scope in &scopes {
        let els = t.find(scope, false, t0 + budget_s);
        for e in &els {
            if crate::monotonic() - t0 > budget_s || total > limit {
                return out.join("\n");
            }
            let (Some(pw), Some(ct)) = (t.is_password(e), t.control_type(e)) else {
                continue;
            };
            if pw || CHROME_TYPES.contains(&ct) {
                continue;
            }
            for s in [t.name(e), t.value(e)].into_iter().flatten() {
                if !s.is_empty() && !seen.contains(&s) {
                    total += s.chars().count();
                    seen.insert(s.clone());
                    out.push(s);
                }
            }
        }
    }
    out.join("\n")
}

fn variant_i4(v: i32) -> VARIANT {
    VARIANT {
        Anonymous: VARIANT_0 {
            Anonymous: ManuallyDrop::new(VARIANT_0_0 {
                vt: VT_I4,
                wReserved1: 0,
                wReserved2: 0,
                wReserved3: 0,
                Anonymous: VARIANT_0_0_0 { lVal: v },
            }),
        },
    }
}

struct RealTree<'a> {
    api: &'a IUIAutomation,
    cache: IUIAutomationCacheRequest,
    is_doc: IUIAutomationCondition,
    all: IUIAutomationCondition,
}

impl<'a> RealTree<'a> {
    fn new(api: &'a IUIAutomation) -> Option<Self> {
        unsafe {
            let cache = api.CreateCacheRequest().ok()?;
            for pid in [
                UIA_NamePropertyId,
                UIA_ValueValuePropertyId,
                UIA_IsPasswordPropertyId,
                UIA_ControlTypePropertyId,
            ] {
                cache.AddProperty(pid).ok()?;
            }
            let is_doc = api
                .CreatePropertyCondition(UIA_ControlTypePropertyId, &variant_i4(DOCUMENT))
                .ok()?;
            let all = api.CreateTrueCondition().ok()?;
            Some(Self {
                api,
                cache,
                is_doc,
                all,
            })
        }
    }
}

impl Tree for RealTree<'_> {
    type E = IUIAutomationElement;
    fn root(&self, hwnd: isize) -> Option<Self::E> {
        unsafe { self.api.ElementFromHandle(HWND(hwnd as *mut _)) }.ok()
    }
    fn find(&self, scope: &Self::E, documents_only: bool, deadline: f64) -> Vec<Self::E> {
        let cond = if documents_only {
            &self.is_doc
        } else {
            &self.all
        };
        let Ok(arr) =
            (unsafe { scope.FindAllBuildCache(TreeScope_Descendants, cond, &self.cache) })
        else {
            return Vec::new();
        };
        let n = unsafe { arr.Length() }.unwrap_or(0);
        let mut out = Vec::with_capacity(n.max(0) as usize);
        for i in 0..n {
            if crate::monotonic() > deadline {
                break;
            }
            if let Ok(e) = unsafe { arr.GetElement(i) } {
                out.push(e);
            }
        }
        out
    }
    fn is_chromium(&self, hwnd: isize) -> bool {
        crate::input::window_class(hwnd, 64).starts_with("Chrome_WidgetWin")
    }
    fn is_password(&self, e: &Self::E) -> Option<bool> {
        unsafe { e.CachedIsPassword() }.ok().map(|b| b.as_bool())
    }
    fn control_type(&self, e: &Self::E) -> Option<i32> {
        unsafe { e.CachedControlType() }.ok().map(|c| c.0)
    }
    fn name(&self, e: &Self::E) -> Option<String> {
        unsafe { e.CachedName() }.ok().map(|b: BSTR| b.to_string())
    }
    fn value(&self, e: &Self::E) -> Option<String> {
        let v = unsafe { e.GetCachedPropertyValue(UIA_ValueValuePropertyId) }.ok()?;
        if unsafe { v.Anonymous.Anonymous.vt } != VT_BSTR {
            return None;
        }
        BSTR::try_from(&v).ok().map(|b| b.to_string())
    }
}

#[allow(dead_code)]
fn _assert_send_sync() {
    fn is<T: Send + Sync>() {}
    is::<Uia>();
    fn send<T: Send>() {}
    send::<Element>();
    let _ = IUIAutomationElement::IID;
}

#[cfg(test)]
mod tests;
