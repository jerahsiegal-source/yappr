//! The floating bar, the meeting prompt and the tray icon (port of ui.py and the pystray tray in app.py).
//!
//! Bar states: idle -> listening / handsfree -> processing -> idle; meeting (recording a call). Skip's ears perk
//! up while he's listening. Nothing animates while idle, so it costs ~0% CPU in the background (a 30 s timer only
//! re-checks the next-meeting countdown). Colours and shapes follow DESIGN.md.
//!
//! Everything runs on one UI thread with a plain Win32 message loop. Other threads hand work to it with
//! `Ui::post`. The bar and the prompt are layered windows drawn with tiny-skia (shapes, Skip) and GDI (text on
//! a known solid background), so the pill has smooth edges and never takes focus.

use crate::assets;
use parking_lot::Mutex;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tiny_skia::{FillRule, LineCap, Paint, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_USER, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NIM_SETVERSION, NOTIFYICONDATAW, NOTIFYICON_VERSION_4,
};
use windows::Win32::UI::WindowsAndMessaging::*;

// DESIGN.md brand colours
const INK: u32 = 0x2a1810;
const EDGE: u32 = 0x4a3426;
const CREAM: u32 = 0xfbf8f3;
const MUTED: u32 = 0xc9b4a2;
const BUTTER: u32 = 0xffe9a8;
const ROSE: u32 = 0xef8a9a;
const ROSE_DIM: u32 = 0x7a3a44;
pub const HOTKEY: &str = "Ctrl+Win";

// shellapi.h: NIN_SELECT = WM_USER, NIN_KEYSELECT = WM_USER + 1
const NIN_SELECT: u32 = WM_USER;
const NIN_KEYSELECT: u32 = WM_USER + 1;
const WM_APP_POST: u32 = WM_APP + 1;
const WM_APP_TRAY: u32 = WM_APP + 2;
const TIMER_ANIM: usize = 1;
const TIMER_MINUTE: usize = 2;
const TIMER_TOAST: usize = 3;
const TIMER_PROMPT_CLOSE: usize = 4;

type Job = Box<dyn FnOnce() + Send>;
pub type Action = Arc<dyn Fn() + Send + Sync>;

fn rgb(c: u32) -> (u8, u8, u8) {
    ((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

fn color(c: u32) -> tiny_skia::Color {
    let (r, g, b) = rgb(c);
    tiny_skia::Color::from_rgba8(r, g, b, 255)
}

fn paint(c: u32) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(color(c));
    p.anti_alias = true;
    p
}

fn colorref(c: u32) -> COLORREF {
    let (r, g, b) = rgb(c);
    COLORREF(r as u32 | (g as u32) << 8 | (b as u32) << 16)
}

/// Work area of the primary monitor (left, top, right, bottom), excluding the taskbar.
pub fn work_area() -> (i32, i32, i32, i32) {
    let mut r = RECT::default();
    unsafe {
        let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut r as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    }
    (r.left, r.top, r.right, r.bottom)
}

/// Top-left corner for a w x h bar: bottom centre by default, else where it was dragged (kept on screen).
pub fn bar_origin(area: (i32, i32, i32, i32), w: i32, h: i32, position: Option<(f64, f64)>, margin: i32) -> (i32, i32) {
    let (left, top, right, bottom) = area;
    match position {
        None => (left + (right - left - w) / 2, bottom - h - margin),
        Some((cx, by)) => {
            let x = (left as f64 + cx * (right - left) as f64 - w as f64 / 2.0) as i32;
            let y = (top as f64 + by * (bottom - top) as f64 - h as f64) as i32;
            (x.max(left).min(right - w), y.max(top).min(bottom - h))
        }
    }
}

pub fn format_countdown(title: &str, minutes: i64) -> String {
    let chars: Vec<char> = title.chars().collect();
    let title: String = if chars.len() <= 22 { title.to_string() } else { chars[..21].iter().collect::<String>() + "…" };
    if minutes <= 0 {
        format!("{title} now")
    } else {
        format!("{title} in {minutes} min")
    }
}

// ------------------------------------------------------------------ fonts + text
struct Fonts {
    regular: HFONT,
    bold: HFONT,
    title: HFONT,
    dc: HDC,
    widths: RefCell<HashMap<(String, u8), (i32, i32)>>,
}

impl Fonts {
    fn new(scale: f64) -> Fonts {
        unsafe {
            let dc = CreateCompatibleDC(None);
            let family = if font_exists(dc, "Segoe UI Variable Text") { "Segoe UI Variable Text" } else { "Segoe UI" };
            let mk = |pt: f64, weight: i32| {
                let h = -((pt * 96.0 * scale / 72.0).round() as i32);
                CreateFontW(h, 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, OUT_TT_PRECIS, CLIP_DEFAULT_PRECIS,
                    CLEARTYPE_QUALITY, (DEFAULT_PITCH.0 | FF_SWISS.0) as u32, &HSTRING::from(family))
            };
            Fonts { regular: mk(10.0, 400), bold: mk(10.0, 600), title: mk(12.0, 600), dc, widths: RefCell::new(HashMap::new()) }
        }
    }

    fn font(&self, kind: u8) -> HFONT {
        match kind {
            1 => self.bold,
            2 => self.title,
            _ => self.regular,
        }
    }

    /// Text size in px, cached: the bar redraws often while listening and must stay cheap.
    fn measure(&self, text: &str, kind: u8) -> (i32, i32) {
        let key = (text.to_string(), kind);
        if let Some(v) = self.widths.borrow().get(&key) {
            return *v;
        }
        let w: Vec<u16> = text.encode_utf16().collect();
        let mut sz = SIZE::default();
        unsafe {
            let old = SelectObject(self.dc, self.font(kind).into());
            let _ = GetTextExtentPoint32W(self.dc, &w, &mut sz);
            SelectObject(self.dc, old);
        }
        let mut cache = self.widths.borrow_mut();
        if cache.len() > 200 {
            cache.clear();
        }
        cache.insert(key, (sz.cx, sz.cy));
        (sz.cx, sz.cy)
    }

    /// Draw `text` with its left edge at x, vertically centred on cy (or centred on cx when `centre`),
    /// onto a solid `bg` (GDI renders ClearType text into an opaque DIB, which is then copied in).
    fn draw(&self, pm: &mut Pixmap, x: i32, cy: i32, text: &str, kind: u8, fg: u32, bg: u32, centre: bool) {
        let (w, h) = self.measure(text, kind);
        if w <= 0 || h <= 0 {
            return;
        }
        let x0 = if centre { x - w / 2 } else { x };
        let y0 = cy - h / 2;
        unsafe {
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            let Ok(dib) = CreateDIBSection(Some(self.dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) else { return };
            let old_bmp = SelectObject(self.dc, dib.into());
            let old_font = SelectObject(self.dc, self.font(kind).into());
            SetBkColor(self.dc, colorref(bg));
            SetTextColor(self.dc, colorref(fg));
            let wtext: Vec<u16> = text.encode_utf16().collect();
            let rc = RECT { left: 0, top: 0, right: w, bottom: h };
            let _ = ExtTextOutW(self.dc, 0, 0, ETO_OPAQUE, Some(&rc), PCWSTR(wtext.as_ptr()), wtext.len() as u32, None);
            let _ = GdiFlush();
            let src = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize);
            let (pw, ph) = (pm.width() as i32, pm.height() as i32);
            let data = pm.data_mut();
            for yy in 0..h {
                let ty = y0 + yy;
                if ty < 0 || ty >= ph {
                    continue;
                }
                for xx in 0..w {
                    let tx = x0 + xx;
                    if tx < 0 || tx >= pw {
                        continue;
                    }
                    let s = ((yy * w + xx) * 4) as usize;
                    let d = ((ty * pw + tx) * 4) as usize;
                    data[d] = src[s + 2];
                    data[d + 1] = src[s + 1];
                    data[d + 2] = src[s];
                    data[d + 3] = 255;
                }
            }
            SelectObject(self.dc, old_font);
            SelectObject(self.dc, old_bmp);
            let _ = DeleteObject(dib.into());
        }
    }
}

unsafe extern "system" fn font_cb(_: *const LOGFONTW, _: *const TEXTMETRICW, _: u32, found: LPARAM) -> i32 {
    *(found.0 as *mut bool) = true;
    0
}

fn font_exists(dc: HDC, family: &str) -> bool {
    let mut lf = LOGFONTW { lfCharSet: DEFAULT_CHARSET, ..Default::default() };
    for (i, c) in family.encode_utf16().take(31).enumerate() {
        lf.lfFaceName[i] = c;
    }
    let mut found = false;
    unsafe {
        EnumFontFamiliesExW(dc, &lf, Some(font_cb), LPARAM(&mut found as *mut bool as isize), 0);
    }
    found
}

// ------------------------------------------------------------------ drawing helpers
fn rounded_rect(x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> Option<tiny_skia::Path> {
    let r = r.min((x1 - x0) / 2.0).min((y1 - y0) / 2.0);
    let mut pb = PathBuilder::new();
    pb.move_to(x0 + r, y0);
    pb.line_to(x1 - r, y0);
    pb.quad_to(x1, y0, x1, y0 + r);
    pb.line_to(x1, y1 - r);
    pb.quad_to(x1, y1, x1 - r, y1);
    pb.line_to(x0 + r, y1);
    pb.quad_to(x0, y1, x0, y1 - r);
    pb.line_to(x0, y0 + r);
    pb.quad_to(x0, y0, x0 + r, y0);
    pb.close();
    pb.finish()
}

fn pill(pm: &mut Pixmap, x0: f32, y0: f32, x1: f32, y1: f32, r: f32, fill: u32, outline: Option<u32>) {
    if let Some(path) = rounded_rect(x0, y0, x1, y1, r) {
        pm.fill_path(&path, &paint(fill), FillRule::Winding, Transform::identity(), None);
        if let Some(o) = outline {
            let st = Stroke { width: 1.0, ..Default::default() };
            pm.stroke_path(&path, &paint(o), &st, Transform::identity(), None);
        }
    }
}

fn circle(pm: &mut Pixmap, cx: f32, cy: f32, r: f32, c: u32) {
    if let Some(p) = PathBuilder::from_circle(cx, cy, r) {
        pm.fill_path(&p, &paint(c), FillRule::Winding, Transform::identity(), None);
    }
}

fn load_skip(size: u32) -> HashMap<&'static str, Pixmap> {
    let mut out = HashMap::new();
    for (pose, bytes) in [("rest", assets::SKIP_BAR_PNG), ("listen", assets::SKIP_BAR_LISTEN_PNG)] {
        let Ok(img) = image::load_from_memory_with_format(bytes, image::ImageFormat::Png) else { continue };
        let img = img.resize_exact(size, size, image::imageops::FilterType::Lanczos3).to_rgba8();
        let mut pm = Pixmap::new(size, size).unwrap();
        for (i, px) in img.pixels().enumerate() {
            let a = px[3] as u32;
            let d = &mut pm.data_mut()[i * 4..i * 4 + 4];
            d[0] = (px[0] as u32 * a / 255) as u8;
            d[1] = (px[1] as u32 * a / 255) as u8;
            d[2] = (px[2] as u32 * a / 255) as u8;
            d[3] = a as u8;
        }
        out.insert(pose, pm);
    }
    out
}

/// Show a premultiplied RGBA pixmap as the layered window's content at (x, y).
fn present(hwnd: HWND, pm: &Pixmap, x: i32, y: i32) {
    let (w, h) = (pm.width() as i32, pm.height() as i32);
    unsafe {
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        if let Ok(dib) = CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
            let dst = std::slice::from_raw_parts_mut(bits as *mut u8, (w * h * 4) as usize);
            for (s, d) in pm.data().chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
                d[0] = s[2];
                d[1] = s[1];
                d[2] = s[0];
                d[3] = s[3];
            }
            let old = SelectObject(dc, dib.into());
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            let pos = POINT { x, y };
            let size = SIZE { cx: w, cy: h };
            let src = POINT { x: 0, y: 0 };
            let _ = UpdateLayeredWindow(hwnd, Some(screen), Some(&pos), Some(&size), Some(dc), Some(&src), COLORREF(0), Some(&blend), ULW_ALPHA);
            SelectObject(dc, old);
            let _ = DeleteObject(dib.into());
        }
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
    }
}

// ------------------------------------------------------------------ the UI thread
thread_local! {
    static UI: RefCell<Option<Box<UiState>>> = const { RefCell::new(None) };
    /// The posted-job queue, reachable even while the UI state is borrowed.
    static JOBS: RefCell<Option<Arc<Mutex<Vec<Job>>>>> = const { RefCell::new(None) };
}

/// Handle to the UI thread. Cheap to clone; every method is safe from any thread.
#[derive(Clone)]
pub struct Ui {
    hwnd_owner: isize,
    jobs: Arc<Mutex<Vec<Job>>>,
    pub level: Arc<Mutex<f64>>,
}

pub struct BarCallbacks {
    pub on_notes: Action,
    pub on_stop_dictation: Action,
    pub on_open: Action,
    pub on_moved: Arc<dyn Fn(Option<(f64, f64)>) + Send + Sync>,
    pub on_hide: Action,
    /// (title, minutes until it starts) of the next meeting, if any.
    pub next_meeting: Arc<dyn Fn() -> Option<(String, i64)> + Send + Sync>,
}

pub struct TrayItem {
    pub label: String,
    pub action: Option<Action>,
    pub default: bool,
}

pub struct TrayCallbacks {
    /// Called each time the menu opens; None = separator.
    pub menu: Arc<dyn Fn() -> Vec<Option<TrayItem>> + Send + Sync>,
    pub on_default: Action,
}

#[derive(Clone)]
enum Part {
    Skip(&'static str),
    Text(String, bool, u32),
    Wave(i32, u32),
    Dots,
    Dot,
    Button(String, Action),
}

struct BarState {
    hwnd: HWND,
    cb: BarCallbacks,
    position: Option<(f64, f64)>,
    state: String,
    levels: Vec<f64>,
    meeting_started: Instant,
    toast_text: String,
    toast_until: Option<Instant>,
    toast_action: Option<(String, Action)>,
    buttons: Vec<((i32, i32, i32, i32), Action)>,
    drag: Option<(i32, i32, i32, i32, bool)>,
    anim: bool,
    visible: bool,
    origin: (i32, i32),
    size: (i32, i32),
}

struct PromptState {
    hwnd: HWND,
    buttons: Vec<((i32, i32, i32, i32), Action)>,
}

struct UiState {
    scale: f64,
    fonts: Fonts,
    skip30: HashMap<&'static str, Pixmap>,
    skip40: HashMap<&'static str, Pixmap>,
    owner: HWND,
    bar: Option<BarState>,
    prompts: Vec<PromptState>,
    tray: Option<TrayCallbacks>,
    tray_added: bool,
    taskbar_created: u32,
    level: Arc<Mutex<f64>>,
    jobs: Arc<Mutex<Vec<Job>>>,
    quit: bool,
}

fn with_ui<R>(f: impl FnOnce(&mut UiState) -> R) -> Option<R> {
    UI.with(|u| u.borrow_mut().as_mut().map(|s| f(s)))
}

/// For the window procedure: Windows calls it re-entrantly (CreateWindowExW, SetWindowPos, DestroyWindow...)
/// while code above already holds the state. Those nested messages get default handling.
fn try_with_ui<R>(f: impl FnOnce(&mut UiState) -> R) -> Option<R> {
    UI.with(|u| u.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(|s| f(s))))
}

impl Ui {
    /// Create the UI on the calling thread (which must then call `run`).
    pub fn create() -> Ui {
        let jobs: Arc<Mutex<Vec<Job>>> = Arc::new(Mutex::new(Vec::new()));
        let level = Arc::new(Mutex::new(0.0));
        unsafe {
            let hinst = GetModuleHandleW(None).unwrap_or_default();
            let cls = WNDCLASSW {
                lpfnWndProc: Some(wndproc),
                hInstance: hinst.into(),
                lpszClassName: w!("YapprUi"),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                hIcon: LoadIconW(Some(hinst.into()), PCWSTR(1 as _)).unwrap_or_default(),
                ..Default::default()
            };
            RegisterClassW(&cls);
            // a hidden top-level window: owns the tray icon and the menus, receives posted work
            let owner = CreateWindowExW(WINDOW_EX_STYLE(0), w!("YapprUi"), w!("Yappr"), WS_POPUP, 0, 0, 0, 0, None, None, Some(hinst.into()), None).unwrap();
            let scale = GetDpiForSystem() as f64 / 96.0;
            let state = UiState {
                scale,
                fonts: Fonts::new(scale),
                skip30: load_skip((30.0 * scale) as u32),
                skip40: load_skip((40.0 * scale) as u32),
                owner,
                bar: None,
                prompts: Vec::new(),
                tray: None,
                tray_added: false,
                taskbar_created: RegisterWindowMessageW(w!("TaskbarCreated")),
                level: level.clone(),
                jobs: jobs.clone(),
                quit: false,
            };
            UI.with(|u| *u.borrow_mut() = Some(Box::new(state)));
            JOBS.with(|j| *j.borrow_mut() = Some(jobs.clone()));
            Ui { hwnd_owner: owner.0 as isize, jobs, level }
        }
    }

    /// Run the message loop until `quit`.
    pub fn run(&self) {
        unsafe {
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        with_ui(|s| {
            if s.tray_added {
                tray_delete(s);
            }
        });
    }

    pub fn post(&self, f: impl FnOnce() + Send + 'static) {
        self.jobs.lock().push(Box::new(f));
        unsafe {
            let _ = PostMessageW(Some(HWND(self.hwnd_owner as _)), WM_APP_POST, WPARAM(0), LPARAM(0));
        }
    }

    pub fn quit(&self) {
        self.post(|| {
            with_ui(|s| s.quit = true);
            unsafe { PostQuitMessage(0) };
        });
    }

    /// Quit after `ms` (so a last message can be read).
    pub fn quit_after(&self, ms: u64) {
        let me = self.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(ms));
            me.quit();
        });
    }

    // ---- bar
    pub fn create_bar(&self, cb: BarCallbacks, position: Option<(f64, f64)>, visible: bool) {
        self.post(move || {
            with_ui(|s| unsafe {
                let hinst = GetModuleHandleW(None).unwrap_or_default();
                let ex = WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
                let hwnd = CreateWindowExW(ex, w!("YapprUi"), w!("Yappr bar"), WS_POPUP, 0, 0, 10, 10, None, None, Some(hinst.into()), None).unwrap();
                s.bar = Some(BarState {
                    hwnd,
                    cb,
                    position,
                    state: "idle".into(),
                    levels: vec![0.0; 12],
                    meeting_started: Instant::now(),
                    toast_text: String::new(),
                    toast_until: None,
                    toast_action: None,
                    buttons: Vec::new(),
                    drag: None,
                    anim: false,
                    visible,
                    origin: (0, 0),
                    size: (0, 0),
                });
                render_bar(s);
                if visible {
                    let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                }
                SetTimer(Some(s.owner), TIMER_MINUTE, 30_000, None);
            });
        });
    }

    pub fn set_state(&self, state: &str) {
        let state = state.to_string();
        self.post(move || {
            with_ui(|s| {
                if let Some(b) = s.bar.as_mut() {
                    b.state = state.clone();
                }
                render_bar(s);
                let animating = matches!(state.as_str(), "listening" | "handsfree" | "processing" | "meeting");
                if animating {
                    schedule_anim(s);
                }
            });
        });
    }

    pub fn set_meeting_started(&self) {
        self.post(|| {
            with_ui(|s| {
                if let Some(b) = s.bar.as_mut() {
                    b.meeting_started = Instant::now();
                }
            });
        });
    }

    /// Read by the animation loop; called from audio threads.
    pub fn set_level(&self, level: f64) {
        *self.level.lock() = level;
    }

    /// Show a short message; `action` = (label, fn) adds a button (e.g. Undo) that closes the message.
    pub fn toast(&self, text: &str, secs: f64, action: Option<(String, Action)>) {
        if yappr_core::config::getenv("YAPPR_DEBUG").is_some() {
            log::info!("toast: {text}"); // so end-to-end tests can see it; off otherwise (it can hold a learned word)
        }
        let text = text.to_string();
        self.post(move || {
            with_ui(|s| {
                if let Some(b) = s.bar.as_mut() {
                    b.toast_text = text;
                    b.toast_until = Some(Instant::now() + Duration::from_secs_f64(secs));
                    b.toast_action = action;
                }
                render_bar(s);
                unsafe {
                    SetTimer(Some(s.owner), TIMER_TOAST, (secs * 1000.0) as u32 + 50, None);
                }
            });
        });
    }

    pub fn set_bar_visible(&self, on: bool) {
        self.post(move || {
            with_ui(|s| {
                if let Some(b) = s.bar.as_mut() {
                    b.visible = on;
                    unsafe {
                        let _ = ShowWindow(b.hwnd, if on { SW_SHOWNOACTIVATE } else { SW_HIDE });
                    }
                }
                if on {
                    render_bar(s);
                }
            });
        });
    }

    pub fn reset_bar_position(&self) {
        self.post(|| {
            let cb = with_ui(|s| {
                let b = s.bar.as_mut()?;
                b.position = None;
                let cb = b.cb.on_moved.clone();
                render_bar(s);
                Some(cb)
            })
            .flatten();
            if let Some(cb) = cb {
                cb(None);
            }
        });
    }

    /// Bar layout for the current state (for tests and the e2e checks).
    pub fn bar_text(&self) -> Option<String> {
        None
    }

    // ---- meeting prompt
    pub fn show_prompt(&self, title: &str, on_start: Action) {
        let title = title.to_string();
        self.post(move || {
            with_ui(|s| create_prompt(s, &title, on_start));
        });
    }

    pub fn close_prompts(&self) {
        self.post(|| {
            with_ui(|s| {
                for p in s.prompts.drain(..) {
                    unsafe {
                        let _ = DestroyWindow(p.hwnd);
                    }
                }
            });
        });
    }

    // ---- tray
    pub fn create_tray(&self, cb: TrayCallbacks) {
        self.post(move || {
            with_ui(|s| {
                s.tray = Some(cb);
                tray_add(s);
            });
        });
    }

    /// A Windows notification from the tray icon, or on the bar if there is no tray icon (or it can't show one).
    pub fn notify(&self, title: &str, text: &str) {
        let (title, text) = (title.to_string(), text.to_string());
        let me = self.clone();
        self.post(move || {
            let mut shown = false;
            with_ui(|s| {
                if !s.tray_added {
                    return;
                }
                let mut nid = tray_nid(s);
                nid.uFlags = NIF_INFO;
                copy_w(&mut nid.szInfoTitle, &title);
                copy_w(&mut nid.szInfo, if text.is_empty() { &title } else { &text });
                nid.dwInfoFlags = NIIF_USER;
                unsafe {
                    shown = Shell_NotifyIconW(NIM_MODIFY, &nid).as_bool();
                }
            });
            if !shown {
                me.toast(&title, 4.0, None);
            }
        });
    }

    pub fn has_tray(&self) -> bool {
        true
    }
}

fn copy_w<const N: usize>(dst: &mut [u16; N], s: &str) {
    let v: Vec<u16> = s.encode_utf16().take(N - 1).collect();
    dst[..v.len()].copy_from_slice(&v);
    dst[v.len()] = 0;
}

fn tray_nid(s: &UiState) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW { cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32, hWnd: s.owner, uID: 1, ..Default::default() }
}

fn tray_icon() -> HICON {
    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let cx = GetSystemMetrics(SM_CXSMICON);
        LoadImageW(Some(hinst.into()), PCWSTR(1 as _), IMAGE_ICON, cx, cx, LR_DEFAULTCOLOR)
            .map(|h| HICON(h.0))
            .unwrap_or_else(|_| LoadIconW(None, IDI_APPLICATION).unwrap_or_default())
    }
}

fn tray_add(s: &mut UiState) {
    let mut nid = tray_nid(s);
    nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
    nid.uCallbackMessage = WM_APP_TRAY;
    nid.hIcon = tray_icon();
    copy_w(&mut nid.szTip, "Yappr: hold Ctrl+Win to talk");
    unsafe {
        s.tray_added = Shell_NotifyIconW(NIM_ADD, &nid).as_bool();
        nid.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        let _ = Shell_NotifyIconW(NIM_SETVERSION, &nid);
    }
}

fn tray_delete(s: &mut UiState) {
    let nid = tray_nid(s);
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    }
    s.tray_added = false;
}

/// Pop a menu at the cursor; returns the chosen action.
fn popup(owner: HWND, items: Vec<Option<TrayItem>>) -> Option<Action> {
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        let mut actions: Vec<Option<Action>> = vec![None];
        for it in items {
            match it {
                None => {
                    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
                }
                Some(it) => {
                    let id = actions.len();
                    let flags = if it.action.is_some() { MF_STRING } else { MF_STRING | MF_GRAYED };
                    let _ = AppendMenuW(menu, flags, id, &HSTRING::from(it.label.as_str()));
                    if it.default {
                        let _ = SetMenuDefaultItem(menu, id as u32, 0);
                    }
                    actions.push(it.action);
                }
            }
        }
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(owner);
        let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY, pt.x, pt.y, None, owner, None);
        let _ = PostMessageW(Some(owner), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        let idx = cmd.0 as usize;
        if idx > 0 && idx < actions.len() {
            actions[idx].clone()
        } else {
            None
        }
    }
}

fn schedule_anim(s: &mut UiState) {
    let Some(b) = s.bar.as_mut() else { return };
    let ms = match b.state.as_str() {
        "listening" | "handsfree" => 60,
        "processing" | "meeting" => 250,
        _ => return,
    };
    b.anim = true;
    unsafe {
        SetTimer(Some(s.owner), TIMER_ANIM, ms, None);
    }
}

fn tick(s: &mut UiState) {
    let level = *s.level.lock();
    let Some(b) = s.bar.as_mut() else { return };
    if !matches!(b.state.as_str(), "listening" | "handsfree" | "processing" | "meeting") {
        b.anim = false;
        unsafe {
            let _ = KillTimer(Some(s.owner), TIMER_ANIM);
        }
        render_bar(s);
        return;
    }
    let lv = (level * 12.0).powf(0.6).min(1.0);
    b.levels.remove(0);
    b.levels.push(lv);
    render_bar(s);
    schedule_anim(s);
}

fn bar_layout(b: &BarState) -> Vec<Part> {
    let now = Instant::now();
    if b.toast_until.is_some_and(|t| now < t) && !b.toast_text.is_empty() {
        let mut parts = vec![Part::Skip("rest"), Part::Text(b.toast_text.clone(), false, CREAM)];
        if let Some((label, f)) = &b.toast_action {
            let f = f.clone();
            let toast_click: Action = Arc::new(move || {
                with_ui(|s| {
                    if let Some(b) = s.bar.as_mut() {
                        b.toast_until = None;
                        b.toast_action = None;
                    }
                    render_bar(s);
                });
                f();
            });
            parts.push(Part::Button(label.clone(), toast_click));
        }
        return parts;
    }
    match b.state.as_str() {
        "listening" | "handsfree" => {
            let mut parts = vec![Part::Skip("listen"), Part::Wave(64, BUTTER)];
            if b.state == "handsfree" {
                parts.push(Part::Text(format!("Hands-free · {HOTKEY} to stop"), false, CREAM));
                parts.push(Part::Button("■ Stop".into(), b.cb.on_stop_dictation.clone()));
            } else {
                parts.push(Part::Text("Listening… let go to paste".into(), false, CREAM));
            }
            parts
        }
        "processing" => vec![Part::Skip("rest"), Part::Dots, Part::Text("Typing it out…".into(), false, MUTED)],
        "meeting" => {
            let el = b.meeting_started.elapsed().as_secs();
            vec![
                Part::Skip("listen"),
                Part::Dot,
                Part::Text(format!("Taking notes {}:{:02}:{:02}", el / 3600, el / 60 % 60, el % 60), true, CREAM),
                Part::Wave(48, ROSE),
                Part::Button("■ Stop".into(), b.cb.on_notes.clone()),
            ]
        }
        _ => {
            let soon = (b.cb.next_meeting)().filter(|(_, m)| *m <= 15).map(|(t, m)| format_countdown(if t.is_empty() { "Meeting" } else { &t }, m));
            match soon {
                Some(text) => vec![Part::Skip("rest"), Part::Text(text, true, CREAM), Part::Button("Take notes".into(), b.cb.on_notes.clone())],
                None => vec![Part::Skip("rest"), Part::Text(format!("Hold {HOTKEY} to talk"), false, MUTED), Part::Button("Notes".into(), b.cb.on_notes.clone())],
            }
        }
    }
}

fn render_bar(s: &mut UiState) {
    let scale = s.scale;
    let sc = |v: f64| (v * scale) as i32;
    let Some(b) = s.bar.as_ref() else { return };
    let parts = bar_layout(b);
    let (h, top, pad, gap) = (sc(40.0), sc(4.0), sc(5.0), sc(9.0));
    let widths: Vec<i32> = parts
        .iter()
        .map(|p| match p {
            Part::Skip(_) => sc(30.0),
            Part::Text(t, bold, _) => s.fonts.measure(t, *bold as u8).0,
            Part::Wave(w, _) => sc(*w as f64),
            Part::Dots => sc(26.0),
            Part::Dot => sc(9.0),
            Part::Button(l, _) => s.fonts.measure(l, 1).0 + sc(24.0),
        })
        .collect();
    let last_btn = matches!(parts.last(), Some(Part::Button(..)));
    let w = pad + widths.iter().sum::<i32>() + gap * (parts.len() as i32 - 1) + if last_btn { pad } else { sc(16.0) };
    let total_h = h + top;
    let Some(mut pm) = Pixmap::new(w.max(1) as u32, total_h.max(1) as u32) else { return };
    pill(&mut pm, 1.0, top as f32, (w - 1) as f32, (total_h - 1) as f32, (h / 2) as f32, INK, Some(EDGE));
    let cy = top + h / 2;
    let mut x = pad;
    let mut buttons = Vec::new();
    let now_s = Instant::now();
    for (p, pw) in parts.iter().zip(&widths) {
        match p {
            Part::Skip(pose) => {
                if let Some(img) = s.skip30.get(pose) {
                    pm.draw_pixmap(x, cy - img.height() as i32 / 2, img.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
                } else {
                    circle(&mut pm, (x + pw / 2) as f32, cy as f32, (*pw / 2) as f32, BUTTER);
                }
            }
            Part::Text(t, bold, c) => s.fonts.draw(&mut pm, x, cy, t, *bold as u8, *c, INK, false),
            Part::Wave(_, c) => {
                let n = b.levels.len() as f32;
                let step = *pw as f32 / n;
                let mut stroke = Stroke { width: (3.0 * scale as f32).max(2.0), line_cap: LineCap::Round, ..Default::default() };
                stroke.width = stroke.width.round();
                for (i, lv) in b.levels.iter().enumerate() {
                    let hh = (3.0 * scale).max(lv * 20.0 * scale) as f32;
                    let lx = x as f32 + i as f32 * step + step / 2.0;
                    let mut pb = PathBuilder::new();
                    pb.move_to(lx, cy as f32 - hh / 2.0);
                    pb.line_to(lx, cy as f32 + hh / 2.0);
                    if let Some(path) = pb.finish() {
                        pm.stroke_path(&path, &paint(*c), &stroke, Transform::identity(), None);
                    }
                }
            }
            Part::Dots => {
                let phase = (now_s.elapsed().as_secs_f64() + epoch_secs() * 4.0) as i64 % 3;
                for i in 0..3 {
                    let dx = x + sc(4.0) + i * sc(9.0);
                    circle(&mut pm, dx as f32, cy as f32, (3.0 * scale) as f32, if i as i64 == phase { BUTTER } else { EDGE });
                }
            }
            Part::Dot => {
                let on = (epoch_secs() * 2.0) as i64 % 2 == 0;
                circle(&mut pm, (x as f64 + 4.5 * scale) as f32, cy as f32, (4.5 * scale) as f32, if on { ROSE } else { ROSE_DIM });
            }
            Part::Button(label, f) => {
                let bh = sc(28.0);
                pill(&mut pm, x as f32, (cy - bh / 2) as f32, (x + pw) as f32, (cy + bh / 2) as f32, (bh / 2) as f32, BUTTER, None);
                s.fonts.draw(&mut pm, x + pw / 2, cy, label, 1, INK, BUTTER, true);
                buttons.push(((x - sc(4.0), top, x + pw + pad, top + h), f.clone()));
            }
        }
        x += pw + gap;
    }
    let area = work_area();
    let b = s.bar.as_mut().unwrap();
    b.buttons = buttons;
    let origin = if b.drag.is_some_and(|d| d.4) {
        b.origin
    } else {
        bar_origin(area, w, total_h, b.position, sc(10.0))
    };
    b.origin = origin;
    b.size = (w, total_h);
    present(b.hwnd, &pm, origin.0, origin.1);
}

fn epoch_secs() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

fn create_prompt(s: &mut UiState, title: &str, on_start: Action) {
    let scale = s.scale;
    let sc = |v: f64| (v * scale) as i32;
    let title: String = {
        let t = if title.is_empty() { "Untitled meeting" } else { title };
        t.chars().take(48).collect()
    };
    let w = sc(300.0).max(sc(72.0) + s.fonts.measure(&title, 2).0 + sc(20.0));
    let h = sc(112.0);
    let Some(mut pm) = Pixmap::new(w as u32, h as u32) else { return };
    pill(&mut pm, 1.0, 1.0, (w - 1) as f32, (h - 1) as f32, sc(16.0) as f32, INK, Some(EDGE));
    if let Some(img) = s.skip40.get("listen") {
        pm.draw_pixmap(sc(14.0), sc(14.0), img.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    }
    s.fonts.draw(&mut pm, sc(64.0), sc(20.0), "Meeting starting", 0, MUTED, INK, false);
    s.fonts.draw(&mut pm, sc(64.0), sc(42.0), &title, 2, CREAM, INK, false);
    let hinst = unsafe { GetModuleHandleW(None).unwrap_or_default() };
    let ex = WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
    let Ok(hwnd) = (unsafe { CreateWindowExW(ex, w!("YapprUi"), w!("Yappr meeting"), WS_POPUP, 0, 0, w, h, None, None, Some(hinst.into()), None) }) else { return };
    let hwnd_v = hwnd.0 as isize;
    let close: Action = Arc::new(move || {
        let target = hwnd_v;
        with_ui(|s| {
            s.prompts.retain(|p| p.hwnd.0 as isize != target);
        });
        unsafe {
            let _ = DestroyWindow(HWND(target as _));
        }
    });
    let start: Action = {
        let close = close.clone();
        Arc::new(move || {
            close();
            on_start();
        })
    };
    let (mut x, cy, bh) = (sc(64.0), sc(84.0), sc(30.0));
    let mut buttons = Vec::new();
    for (label, f, primary) in [("Take notes", start, true), ("Not now", close.clone(), false)] {
        let bw = s.fonts.measure(label, 1).0 + sc(28.0);
        let (fill, outline) = if primary { (BUTTER, None) } else { (INK, Some(MUTED)) };
        pill(&mut pm, x as f32, (cy - bh / 2) as f32, (x + bw) as f32, (cy + bh / 2) as f32, (bh / 2) as f32, fill, outline);
        s.fonts.draw(&mut pm, x + bw / 2, cy, label, 1, if primary { INK } else { CREAM }, fill, true);
        buttons.push(((x, cy - bh / 2, x + bw, cy + bh / 2), f));
        x += bw + sc(10.0);
    }
    let (left, _top, right, bottom) = work_area();
    let px = left + (right - left - w) / 2;
    let py = bottom - h - sc(62.0);
    present(hwnd, &pm, px, py);
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetTimer(Some(hwnd), TIMER_PROMPT_CLOSE, 300_000, None);
    }
    s.prompts.push(PromptState { hwnd, buttons });
}

fn lparam_xy(l: LPARAM) -> (i32, i32) {
    ((l.0 & 0xffff) as i16 as i32, ((l.0 >> 16) & 0xffff) as i16 as i32)
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // Work collected here runs after the UI state is released, so callbacks may post or toast freely.
    let mut later: Vec<Action> = Vec::new();
    let handled = try_with_ui(|s| -> Option<LRESULT> {
        if msg == WM_APP_POST && hwnd == s.owner {
            return Some(LRESULT(0));
        }
        if msg == s.taskbar_created && s.taskbar_created != 0 && s.tray.is_some() {
            tray_add(s); // Explorer restarted: put the icon back
            return Some(LRESULT(0));
        }
        if msg == WM_TIMER && hwnd == s.owner {
            match wp.0 {
                TIMER_ANIM => tick(s),
                TIMER_MINUTE => {
                    if s.bar.as_ref().is_some_and(|b| b.state == "idle") {
                        render_bar(s);
                    }
                }
                TIMER_TOAST => {
                    let _ = KillTimer(Some(s.owner), TIMER_TOAST);
                    render_bar(s);
                }
                _ => {}
            }
            return Some(LRESULT(0));
        }
        if msg == WM_APP_TRAY && hwnd == s.owner {
            let ev = (lp.0 & 0xffff) as u32;
            if ev == WM_CONTEXTMENU || ev == WM_RBUTTONUP {
                let items = s.tray.as_ref().map(|t| (t.menu)()).unwrap_or_default();
                let owner = s.owner.0 as isize;
                // the menu runs its own loop: release the state first
                later.push(Arc::new(move || {
                    if let Some(a) = popup(HWND(owner as _), items_take(&items)) {
                        a();
                    }
                }));
            } else if ev == NIN_SELECT || ev == WM_LBUTTONUP || ev == NIN_KEYSELECT {
                if let Some(t) = s.tray.as_ref() {
                    later.push(t.on_default.clone());
                }
            }
            return Some(LRESULT(0));
        }
        // prompt windows
        if let Some(p) = s.prompts.iter().find(|p| p.hwnd == hwnd) {
            match msg {
                WM_LBUTTONUP => {
                    let (x, y) = lparam_xy(lp);
                    if let Some((_, f)) = p.buttons.iter().find(|((x0, y0, x1, y1), _)| *x0 <= x && x <= *x1 && *y0 <= y && y <= *y1) {
                        later.push(f.clone());
                    }
                    return Some(LRESULT(0));
                }
                WM_TIMER if wp.0 == TIMER_PROMPT_CLOSE => {
                    s.prompts.retain(|p| p.hwnd != hwnd);
                    let _ = DestroyWindow(hwnd);
                    return Some(LRESULT(0));
                }
                WM_SETCURSOR => {
                    SetCursor(LoadCursorW(None, IDC_HAND).ok());
                    return Some(LRESULT(1));
                }
                WM_MOUSEACTIVATE => return Some(LRESULT(MA_NOACTIVATE as isize)),
                _ => return None,
            }
        }
        // the bar
        let scale = s.scale;
        let b = s.bar.as_mut()?;
        if b.hwnd != hwnd {
            return None;
        }
        match msg {
            WM_MOUSEACTIVATE => Some(LRESULT(MA_NOACTIVATE as isize)),
            WM_LBUTTONDOWN => {
                let mut pt = POINT::default();
                let _ = GetCursorPos(&mut pt);
                b.drag = Some((pt.x, pt.y, b.origin.0, b.origin.1, false));
                SetCapture(hwnd);
                Some(LRESULT(0))
            }
            WM_MOUSEMOVE => {
                if let Some((x0, y0, wx, wy, moving)) = b.drag {
                    let mut pt = POINT::default();
                    let _ = GetCursorPos(&mut pt);
                    if !moving && ((pt.x - x0).abs() + (pt.y - y0).abs()) as f64 >= 6.0 * scale {
                        b.drag = Some((x0, y0, wx, wy, true));
                    }
                    if b.drag.is_some_and(|d| d.4) {
                        b.origin = (wx + pt.x - x0, wy + pt.y - y0);
                        let _ = SetWindowPos(hwnd, None, b.origin.0, b.origin.1, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                    }
                }
                Some(LRESULT(0))
            }
            WM_LBUTTONUP => {
                let _ = ReleaseCapture();
                let drag = b.drag.take();
                match drag {
                    Some(d) if d.4 => {
                        let (left, top, right, bottom) = work_area();
                        let (w, h) = b.size;
                        let cx = (b.origin.0 as f64 + w as f64 / 2.0 - left as f64) / ((right - left).max(1)) as f64;
                        let by = (b.origin.1 as f64 + h as f64 - top as f64) / ((bottom - top).max(1)) as f64;
                        let pos = (cx.clamp(0.0, 1.0), by.clamp(0.0, 1.0));
                        b.position = Some(pos);
                        let cb = b.cb.on_moved.clone();
                        render_bar(s); // snaps inside the screen
                        later.push(Arc::new(move || cb(Some(pos))));
                    }
                    _ => {
                        let (x, y) = lparam_xy(lp);
                        let hit = b.buttons.iter().find(|((x0, y0, x1, y1), _)| *x0 <= x && x <= *x1 && *y0 <= y && y <= *y1);
                        later.push(match hit {
                            Some((_, f)) => f.clone(),
                            None => b.cb.on_open.clone(), // anywhere else on the bar opens Yappr
                        });
                    }
                }
                Some(LRESULT(0))
            }
            WM_RBUTTONUP => {
                let mut items = vec![
                    Some(TrayItem { label: "Open Yappr".into(), action: Some(b.cb.on_open.clone()), default: false }),
                    Some(TrayItem { label: "Hide the bar".into(), action: Some(b.cb.on_hide.clone()), default: false }),
                ];
                if b.position.is_some() {
                    let reset: Action = Arc::new(|| {
                        let cb = with_ui(|s| {
                            let b = s.bar.as_mut()?;
                            b.position = None;
                            let cb = b.cb.on_moved.clone();
                            render_bar(s);
                            Some(cb)
                        })
                        .flatten();
                        if let Some(cb) = cb {
                            cb(None);
                        }
                    });
                    items.push(Some(TrayItem { label: "Move it back to the middle".into(), action: Some(reset), default: false }));
                }
                items.push(None);
                items.push(Some(TrayItem { label: "Drag the bar to move it".into(), action: None, default: false }));
                let owner = s.owner.0 as isize;
                later.push(Arc::new(move || {
                    if let Some(a) = popup(HWND(owner as _), items_take(&items)) {
                        a();
                    }
                }));
                Some(LRESULT(0))
            }
            WM_SETCURSOR => {
                SetCursor(LoadCursorW(None, IDC_HAND).ok());
                Some(LRESULT(1))
            }
            _ => None,
        }
    })
    .flatten();
    // posted jobs run outside the state borrow too
    if msg == WM_APP_POST {
        let jobs: Vec<Job> = JOBS.with(|j| j.borrow().as_ref().map(|q| std::mem::take(&mut *q.lock()))).unwrap_or_default();
        for j in jobs {
            j();
        }
    }
    for f in later {
        f();
    }
    match handled {
        Some(r) => r,
        None => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn items_take(items: &[Option<TrayItem>]) -> Vec<Option<TrayItem>> {
    items
        .iter()
        .map(|i| i.as_ref().map(|t| TrayItem { label: t.label.clone(), action: t.action.clone(), default: t.default }))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creating_windows_from_a_posted_job_does_not_reenter_the_state() {
        // CreateWindowExW calls the window procedure (WM_NCCREATE...) while the job still holds the UI
        // state; that must fall back to default handling instead of panicking. The first release did panic.
        let t = std::thread::spawn(|| {
            let ui = Ui::create();
            let noop: Action = Arc::new(|| {});
            let cb = BarCallbacks {
                on_notes: noop.clone(),
                on_stop_dictation: noop.clone(),
                on_open: noop.clone(),
                on_moved: Arc::new(|_| {}),
                on_hide: noop.clone(),
                next_meeting: Arc::new(|| None),
            };
            ui.create_bar(cb, None, true);
            ui.toast("hello", 1.0, None);
            ui.show_prompt("Standup", noop);
            ui.quit_after(700);
            ui.run();
        });
        assert!(t.join().is_ok(), "UI thread panicked");
    }

    #[test]
    fn origin_default_and_dragged() {
        let area = (0, 0, 1920, 1040);
        assert_eq!(bar_origin(area, 200, 44, None, 10), (860, 986));
        assert_eq!(bar_origin(area, 200, 44, Some((0.5, 0.5)), 10), (860, 476));
        // kept on screen
        assert_eq!(bar_origin(area, 200, 44, Some((1.0, 0.0)), 10), (1720, 0));
    }

    #[test]
    fn countdown_text() {
        assert_eq!(format_countdown("Design sync", 0), "Design sync now");
        assert_eq!(format_countdown("Design sync", 5), "Design sync in 5 min");
        assert_eq!(format_countdown("A very long meeting title here", 3), "A very long meeting t… in 3 min");
    }
}
