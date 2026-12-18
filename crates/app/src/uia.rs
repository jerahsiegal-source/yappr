//! Construct and use Automation on the same thread. No interface crosses a channel.
use crate::paste;
use std::{
    collections::HashSet,
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc, Arc,
    },
    thread,
    time::{Duration, Instant},
};
use windows::{
    core::{Result, BSTR},
    Win32::{
        Foundation::HWND,
        System::{Com::*, Variant::VARIANT},
        UI::Accessibility::*,
    },
};
pub struct Automation {
    api: Option<IUIAutomation>,
    initialized: bool,
}
impl Drop for Automation {
    fn drop(&mut self) {
        self.api.take();
        if self.initialized {
            unsafe { CoUninitialize() }
        }
    }
}
fn append_text(out: &mut String, total: &mut usize, s: &str, limit: usize) {
    let separator = usize::from(!out.is_empty());
    let available = limit.saturating_sub(*total + separator);
    if available == 0 {
        return;
    }
    if separator != 0 {
        out.push('\n');
        *total += 1;
    }
    for c in s.chars().take(available) {
        out.push(c);
        *total += 1;
    }
}
#[test]
fn fixes2_document_limit() {
    let mut out = String::new();
    let mut total = 0;
    append_text(&mut out, &mut total, "one", 6);
    append_text(&mut out, &mut total, "\u{1f332}abc", 6);
    append_text(&mut out, &mut total, "more", 6);
    assert_eq!(out, "one\n\u{1f332}a");
    assert_eq!(total, 6);
}
fn public(password: Option<bool>, kind: i32) -> bool {
    password == Some(false)
        && !matches!(kind, 50018 | 50019 | 50021 | 50010 | 50011 | 50009 | 50037)
}
fn retry_document(chromium: bool, docs: i32) -> Option<Duration> {
    (chromium && docs == 0).then_some(Duration::from_millis(300))
}
fn use_frame(chromium: bool, docs: i32) -> bool {
    !chromium && docs == 0
}
impl Automation {
    pub fn new() -> Result<Self> {
        unsafe {
            let mut a = Self {
                initialized: CoInitializeEx(None, COINIT_MULTITHREADED).is_ok(),
                api: None,
            };
            a.api = Some(CoCreateInstance(
                &CUIAutomation,
                None,
                CLSCTX_INPROC_SERVER,
            )?);
            Ok(a)
        }
    }
    fn api(&self) -> &IUIAutomation {
        self.api.as_ref().unwrap()
    }
    pub fn focused(&self) -> Option<IUIAutomationElement> {
        unsafe { self.api().GetFocusedElement().ok() }
    }
    pub fn same(&self, a: &IUIAutomationElement, b: &IUIAutomationElement) -> bool {
        unsafe { self.api().CompareElements(a, b).is_ok_and(|b| b.as_bool()) }
    }
    pub fn is_password(&self, e: &IUIAutomationElement) -> bool {
        unsafe { !public(e.CurrentIsPassword().ok().map(|p| p.as_bool()), 0) }
    }
    pub fn element_text(&self, e: &IUIAutomationElement) -> Option<String> {
        unsafe {
            if self.is_password(e) {
                return None;
            }
            e.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)
                .and_then(|p| p.DocumentRange()?.GetText(200000))
                .or_else(|_| {
                    e.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)?
                        .CurrentValue()
                })
                .ok()
                .map(|v| v.to_string())
        }
    }
    pub fn window_text(&self, hwnd: usize, budget: Duration, limit: usize) -> Result<String> {
        unsafe {
            if hwnd == 0 {
                return Ok(String::new());
            }
            let start = Instant::now();
            let a = self.api();
            let root = a.ElementFromHandle(HWND(hwnd as _))?;
            let cache = a.CreateCacheRequest()?;
            for id in [
                UIA_NamePropertyId,
                UIA_ValueValuePropertyId,
                UIA_IsPasswordPropertyId,
                UIA_ControlTypePropertyId,
            ] {
                cache.AddProperty(id)?
            }
            let doc =
                a.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(50030i32))?;
            let find = || root.FindAllBuildCache(TreeScope_Descendants, &doc, &cache);
            let mut docs = find()?;
            let browser = paste::class(hwnd).starts_with("Chrome_WidgetWin");
            if let Some(wait) = retry_document(browser, docs.Length()?) {
                thread::sleep(wait);
                docs = find()?;
            }
            let n = docs.Length()?;
            let all = a.CreateTrueCondition()?;
            let mut seen = HashSet::new();
            let mut out = String::new();
            let mut total = 0;
            for i in 0..if use_frame(browser, n) { 1 } else { n } {
                if start.elapsed() > budget {
                    break;
                }
                let scope = if n == 0 {
                    root.clone()
                } else {
                    docs.GetElement(i)?
                };
                let children = scope.FindAllBuildCache(TreeScope_Descendants, &all, &cache)?;
                for j in 0..children.Length()? {
                    if start.elapsed() > budget || total >= limit {
                        return Ok(out);
                    }
                    let Ok(el) = children.GetElement(j) else {
                        continue;
                    };
                    let Ok(kind) = el.CachedControlType() else {
                        continue;
                    };
                    if !public(el.CachedIsPassword().ok().map(|p| p.as_bool()), kind.0) {
                        continue;
                    }
                    for v in [
                        el.CachedName().ok(),
                        el.GetCachedPropertyValue(UIA_ValueValuePropertyId)
                            .ok()
                            .and_then(|v| {
                                (v.Anonymous.Anonymous.vt
                                    == windows::Win32::System::Variant::VT_BSTR)
                                    .then(|| BSTR::clone(&v.Anonymous.Anonymous.Anonymous.bstrVal))
                            }),
                    ]
                    .into_iter()
                    .flatten()
                    {
                        let s = v.to_string();
                        if !s.is_empty() && seen.insert(s.clone()) {
                            append_text(&mut out, &mut total, &s, limit)
                        }
                    }
                }
            }
            Ok(out)
        }
    }
}
pub fn screen_read<T: Send + 'static>(
    hwnd: usize,
    extract: impl FnOnce(String) -> T + Send + 'static,
) -> mpsc::Receiver<T> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        if let Ok(text) =
            Automation::new().and_then(|a| a.window_text(hwnd, Duration::from_millis(1500), 300000))
        {
            let _ = tx.send(extract(text));
        }
    });
    rx
}
#[derive(Default)]
pub struct Watcher(Arc<AtomicUsize>);
impl Drop for Watcher {
    fn drop(&mut self) {
        self.cancel()
    }
}
impl Watcher {
    #[cfg(test)]
    pub(crate) fn generation(&self) -> usize {
        self.0.load(Ordering::SeqCst)
    }
    pub fn cancel(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
    /// The initial callback validates the pasted span. Subsequent calls report each settled edit once.
    pub fn watch(&self, hwnd: usize, mut observe: impl FnMut(&str) -> bool + Send + 'static) {
        self.cancel();
        let token = self.0.clone();
        let id = token.load(Ordering::SeqCst);
        let alive = move || token.load(Ordering::SeqCst) == id;
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(350));
            if !alive() || paste::foreground() != hwnd {
                return;
            }
            let Some((a, el, mut last)) = Automation::new().ok().and_then(|a| {
                let el = a.focused()?;
                let text = a.element_text(&el)?;
                Some((a, el, text))
            }) else {
                observe("");
                return;
            };
            if !alive() || !observe(&last) || last.is_empty() {
                return;
            }
            let start = Instant::now();
            let mut edits = Settling::new(std::mem::take(&mut last), start);
            while alive() && start.elapsed().as_secs() < 120 {
                thread::sleep(Duration::from_millis(if start.elapsed().as_secs() < 20 {
                    600
                } else {
                    1500
                }));
                let left = !a.focused().is_some_and(|e| a.same(&e, &el));
                let text = if left { None } else { a.element_text(&el) };
                if !alive() || !edits.poll(text, Instant::now(), &mut observe) {
                    return;
                }
            }
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn privacy() {
        assert!(!public(None, 50004));
        assert!(!public(Some(true), 50004));
        assert!(!public(Some(false), 50019));
        assert!(public(Some(false), 50004))
    }
    #[test]
    fn document_scope() {
        assert_eq!(retry_document(true, 0), Some(Duration::from_millis(300)));
        assert_eq!(retry_document(true, 1), None);
        assert_eq!(retry_document(false, 0), None);
        assert!(!use_frame(true, 0));
        assert!(!use_frame(false, 1));
        assert!(!use_frame(true, 1));
        assert!(use_frame(false, 0))
    }
}

struct Settling {
    last: String,
    judged: String,
    changed: Instant,
    ended: bool,
}
impl Settling {
    fn new(last: String, changed: Instant) -> Self {
        Self {
            judged: last.clone(),
            last,
            changed,
            ended: false,
        }
    }
    fn poll(
        &mut self,
        text: Option<String>,
        now: Instant,
        observe: &mut impl FnMut(&str) -> bool,
    ) -> bool {
        if self.ended {
            return false;
        }
        match text {
            Some(text) if text != self.last => {
                self.last = text;
                self.changed = now;
                return true;
            }
            None => self.ended = true,
            _ => {}
        }
        if self.last != self.judged && now.duration_since(self.changed) >= Duration::from_secs(3) {
            if !observe(&self.last) {
                self.ended = true
            }
            self.judged.clone_from(&self.last)
        }
        !self.ended
    }
}
#[test]
fn settling_and_focus_loss() {
    for ms in [2999, 3000] {
        let start = Instant::now();
        let mut s = Settling::new("Brian".into(), start);
        assert!(s.poll(Some("Bryan".into()), start, &mut |_| panic!()));
        let mut seen = vec![];
        assert!(!s.poll(None, start + Duration::from_millis(ms), &mut |v| {
            seen.push(v.to_owned());
            true
        }));
        assert_eq!(seen.len(), usize::from(ms == 3000));
        assert!(!s.poll(
            Some("other".into()),
            start + Duration::from_secs(5),
            &mut |_| panic!()
        ));
    }
    for left in [true, false] {
        let start = Instant::now();
        let mut s = Settling::new("Brian".into(), start);
        let mut results = vec![];
        for (ms, text) in [
            (600, Some("B")),
            (700, Some("Bry")),
            (800, if left { None } else { Some("Bryan") }),
            (3799, Some("Bryan")),
            (3800, Some("Bryan")),
            (6000, Some("Bryan")),
        ] {
            s.poll(
                text.map(String::from),
                start + Duration::from_millis(ms),
                &mut |v| {
                    results.push(v.to_owned());
                    true
                },
            );
            if ms < 3800 {
                assert!(results.is_empty())
            }
        }
        if left {
            assert!(results.is_empty())
        } else {
            assert_eq!(results, ["Bryan"])
        }
    }
}
