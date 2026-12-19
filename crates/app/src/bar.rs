//! Native nonactivating toolbar. All HWND and GDI resources belong to the UI thread.
use std::{
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicU32, Ordering},
        mpsc, Arc,
    },
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::*,
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};
const TRAY: u32 = WM_APP + 10;
const UPDATE: u32 = WM_APP + 11;
const INK: u32 = 0x10182a;
const EDGE: u32 = 0x26344a;
const BUTTER: u32 = 0xa8e9ff;
const ROSE: u32 = 0x9a8aef;
const CREAM: u32 = 0xf3f8fb;
const MUTED: u32 = 0xa2b4c9;
const KEY: u32 = 0x030201;
type Position = Option<(f64, f64)>;
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum State {
    #[default]
    Idle,
    Listening,
    Handsfree,
    Processing,
    Meeting(Instant),
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    Open,
    Meeting,
    PasteLast(usize),
    Visible(bool),
    StopReading,
    Notes,
    Settings,
    Update,
    Quit,
    StopDictation,
    Moved(Position),
    Toast,
}
pub enum Command {
    State(State),
    Visible(bool),
    Position(Position),
    Reading(bool),
    Recording(bool),
    Next(Option<(String, std::time::SystemTime)>),
    Toast(String, Duration, Option<String>),
    Balloon(String, String),
    RemoveTray,
    Close,
}
pub struct Bar {
    hwnd: usize,
    tx: mpsc::Sender<Command>,
    level: Arc<AtomicU32>,
}
impl Bar {
    #[cfg(test)]
    pub(crate) fn detached() -> (Self, mpsc::Receiver<Command>) {
        let (tx, rx) = mpsc::channel();
        (
            Self {
                hwnd: 0,
                tx,
                level: Default::default(),
            },
            rx,
        )
    }
    pub fn start(
        position: Position,
        visible: bool,
    ) -> anyhow::Result<(Self, mpsc::Receiver<Action>)> {
        let (tx, rx) = mpsc::channel();
        let (actions, events) = mpsc::channel();
        let (ready, id) = mpsc::channel();
        let level = Arc::new(AtomicU32::new(0));
        let meter = level.clone();
        thread::spawn(move || unsafe { run(position, visible, rx, actions, ready, meter) });
        let hwnd = id.recv_timeout(Duration::from_secs(8))??;
        Ok((Self { hwnd, tx, level }, events))
    }
    pub fn send(&self, cmd: Command) {
        if self.tx.send(cmd).is_ok() && self.hwnd != 0 {
            unsafe {
                PostMessageW(self.hwnd as _, UPDATE, 0, 0);
            }
        }
    }
    #[cfg(test)]
    pub(crate) fn meter(&self) -> f32 {
        f32::from_bits(self.level.load(Ordering::Relaxed))
    }
    pub fn level(&self, v: f32) {
        self.level.store(v.to_bits(), Ordering::Relaxed)
    }
}
impl Drop for Bar {
    fn drop(&mut self) {
        self.send(Command::Close)
    }
}
pub fn countdown(title: &str, min: i64) -> String {
    let name = if title.is_empty() { "Meeting" } else { title };
    let name = if name.chars().count() > 22 {
        format!("{}…", name.chars().take(21).collect::<String>())
    } else {
        name.into()
    };
    if min <= 0 {
        format!("{name} now")
    } else {
        format!("{name} in {min} min")
    }
}
fn origin(r: RECT, w: i32, h: i32, pos: Position, margin: i32) -> (i32, i32) {
    let Some((cx, by)) = pos else {
        return (r.left + (r.right - r.left - w) / 2, r.bottom - h - margin);
    };
    let x = (r.left as f64 + cx * (r.right - r.left) as f64 - w as f64 / 2.) as i32;
    let y = (r.top as f64 + by * (r.bottom - r.top) as f64 - h as f64) as i32;
    (
        x.max(r.left).min(r.right - w),
        y.max(r.top).min(r.bottom - h),
    )
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
unsafe fn area() -> RECT {
    let mut r = RECT::default();
    SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut r as *mut RECT).cast(), 0);
    r
}
unsafe fn icon(png: &[u8], size: i32) -> HICON {
    let image = if png.is_empty() {
        null_mut()
    } else {
        CreateIconFromResourceEx(png.as_ptr(), png.len() as _, 1, 0x30000, size, size, 0)
    };
    if !image.is_null() {
        return image;
    }
    let mask = vec![0u8; ((size as usize).div_ceil(16) * 2) * size as usize];
    let color = [0xa8, 0xe9, 0xff, 0xff].repeat((size * size) as usize);
    CreateIcon(null_mut(), size, size, 1, 32, mask.as_ptr(), color.as_ptr())
}
unsafe fn pill(dc: HDC, x: i32, y: i32, w: i32, h: i32, color: u32) {
    let brush = CreateSolidBrush(color);
    let old = SelectObject(dc, brush);
    let corner = if h >= 20 && w > h { h / 2 } else { h.min(w) };
    RoundRect(dc, x, y, x + w + 1, y + h + 1, corner, corner);
    SelectObject(dc, old);
    DeleteObject(brush);
}
fn family(variable: bool, bold: bool) -> &'static str {
    match (variable, bold) {
        (true, true) => "Segoe UI Variable Text Semibold",
        (true, false) => "Segoe UI Variable Text",
        (false, true) => "Segoe UI Semibold",
        (false, false) => "Segoe UI",
    }
}
unsafe fn font(height: i32, bold: bool) -> HFONT {
    static VARIABLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let variable = *VARIABLE.get_or_init(|| {
        unsafe extern "system" fn found(
            _: *const LOGFONTW,
            _: *const TEXTMETRICW,
            _: u32,
            out: LPARAM,
        ) -> i32 {
            *(out as *mut bool) = true;
            0
        }
        let dc = GetDC(null_mut());
        let mut available = false;
        EnumFontFamiliesW(
            dc,
            wide(family(true, false)).as_ptr(),
            Some(found),
            (&mut available as *mut bool) as LPARAM,
        );
        ReleaseDC(null_mut(), dc);
        available
    });
    CreateFontW(
        -height,
        0,
        0,
        0,
        400,
        0,
        0,
        0,
        1,
        0,
        0,
        5,
        0,
        wide(family(variable, bold)).as_ptr(),
    )
}
unsafe fn label(dc: HDC, font: HFONT, s: &str, x: i32, cy: i32, color: u32, paint: bool) -> i32 {
    let old = SelectObject(dc, font);
    let text = wide(s);
    let len = (text.len() - 1) as i32;
    let mut size = SIZE::default();
    GetTextExtentPoint32W(dc, text.as_ptr(), len, &mut size);
    if paint {
        SetTextColor(dc, color);
        TextOutW(dc, x, cy - size.cy / 2, text.as_ptr(), len);
    }
    SelectObject(dc, old);
    size.cx
}
enum Part {
    Skip(bool),
    Text(String, bool, u32),
    Wave(i32, u32),
    Dots,
    Dot,
    Button(String, Action),
}
struct Model {
    state: State,
    visible: bool,
    reading: bool,
    recording: bool,
    pos: Position,
    levels: [f32; 12],
    next: Option<(String, std::time::SystemTime)>,
    toast: Option<(String, Instant, Option<String>)>,
    button: Option<(i32, Action)>,
    drag: Option<(POINT, RECT, bool)>,
    start: Instant,
    icons: [Badge; 2],
}
impl Model {
    fn new(visible: bool, pos: Position) -> Self {
        Self {
            state: State::Idle,
            visible,
            reading: false,
            recording: false,
            pos,
            levels: [0.; 12],
            next: None,
            toast: None,
            button: None,
            drag: None,
            start: Instant::now(),
            icons: [
                Badge::new(include_bytes!("../../../yappr/assets/skip-bar.png")),
                Badge::new(include_bytes!("../../../yappr/assets/skip-bar-listen.png")),
            ],
        }
    }

    fn parts(&self) -> Vec<Part> {
        use Part::*;
        if let Some((text, _, button)) = &self.toast {
            let mut parts = vec![Skip(false), Text(text.clone(), false, CREAM)];
            if let Some(s) = button {
                parts.push(Button(s.clone(), Action::Toast))
            }
            return parts;
        }
        match self.state {
            State::Idle => {
                let next = self.next.as_ref().and_then(|(s, t)| {
                    let n = t
                        .duration_since(std::time::SystemTime::now())
                        .unwrap_or_default()
                        .as_secs()
                        / 60;
                    (n <= 15).then(|| countdown(s, n as i64))
                });
                let soon = next.is_some();
                vec![
                    Skip(false),
                    Text(
                        next.unwrap_or_else(|| "Hold Ctrl+Win to talk".into()),
                        soon,
                        if soon { CREAM } else { MUTED },
                    ),
                    Button(
                        if soon { "Take notes" } else { "Notes" }.into(),
                        Action::Meeting,
                    ),
                ]
            }
            State::Listening => vec![
                Skip(true),
                Wave(64, BUTTER),
                Text("Listening… let go to paste".into(), false, CREAM),
            ],
            State::Handsfree => vec![
                Skip(true),
                Wave(64, BUTTER),
                Text("Hands-free · Ctrl+Win to stop".into(), false, CREAM),
                Button("■ Stop".into(), Action::StopDictation),
            ],
            State::Processing => vec![
                Skip(false),
                Dots,
                Text("Typing it out…".into(), false, MUTED),
            ],
            State::Meeting(start) => {
                let n = start.elapsed().as_secs();
                vec![
                    Skip(true),
                    Dot,
                    Text(
                        format!("Taking notes {}:{:02}:{:02}", n / 3600, n / 60 % 60, n % 60),
                        true,
                        CREAM,
                    ),
                    Wave(48, ROSE),
                    Button("■ Stop".into(), Action::Meeting),
                ]
            }
        }
    }
    unsafe fn draw(&mut self, hwnd: HWND) {
        if !self.visible {
            ShowWindow(hwnd, SW_HIDE);
            return;
        }
        let dpi = GetDpiForWindow(hwnd) as i32;
        let px = |v: i32| v * dpi / 96;
        let h = px(40);
        let top = px(4);
        let cy = top + h / 2;
        let gap = px(9);
        let pad = px(5);
        let screen = GetDC(hwnd);
        let dc = CreateCompatibleDC(screen);
        let fonts = [
            font((dpi * 10 + 36) / 72, false),
            font((dpi * 10 + 36) / 72, true),
        ];
        let parts = self.parts();
        use Part::*;
        let widths: Vec<_> = parts
            .iter()
            .map(|p| match p {
                Skip(_) => px(30),
                Wave(w, _) => px(*w),
                Dot => px(9),
                Dots => px(26),
                Text(t, b, _) => label(dc, fonts[*b as usize], t, 0, 0, 0, false),
                Button(t, _) => label(dc, fonts[1], t, 0, 0, 0, false) + px(24),
            })
            .collect();
        let w = pad
            + widths.iter().sum::<i32>()
            + gap * (parts.len() as i32 - 1)
            + if matches!(parts.last(), Some(Button(..))) {
                pad
            } else {
                px(16)
            };
        let bmp = CreateCompatibleBitmap(screen, w, h + top);
        let prior = SelectObject(dc, bmp);
        let pen = SelectObject(dc, GetStockObject(NULL_PEN));
        SetBkMode(dc, TRANSPARENT as _);
        let bg = CreateSolidBrush(KEY);
        FillRect(
            dc,
            &RECT {
                left: 0,
                top: 0,
                right: w,
                bottom: h + top,
            },
            bg,
        );
        DeleteObject(bg);
        pill(dc, 1, top, w - 2, h - 1, EDGE);
        pill(dc, 2, top + 1, w - 4, h - 3, INK);
        let mut x = pad;
        self.button = None;
        for (part, width) in parts.into_iter().zip(widths) {
            match part {
                Skip(up) => {
                    self.icons[up as usize].paint(dc, x, cy - width / 2, width);
                }
                Text(t, b, color) => {
                    label(dc, fonts[b as usize], &t, x, cy, color, true);
                }
                Button(t, act) => {
                    let bh = px(28);
                    pill(dc, x, cy - bh / 2, width, bh, BUTTER);
                    label(dc, fonts[1], &t, x + px(12), cy, INK, true);
                    self.button = Some((x - px(4), act))
                }
                Wave(_, color) => {
                    for (i, l) in self.levels.iter().enumerate() {
                        let height = px(3).max((*l * px(20) as f32) as i32);
                        let a = x + (2 * i as i32 + 1) * width / 24;
                        let b = px(3);
                        pill(dc, a - b / 2, cy - (height + b) / 2, b, height + b, color)
                    }
                }
                Dot => pill(
                    dc,
                    x,
                    cy - width / 2,
                    width,
                    width,
                    if self.start.elapsed().as_millis() % 1000 < 500 {
                        ROSE
                    } else {
                        0x443a7a
                    },
                ),
                Dots => {
                    for i in 0..3 {
                        pill(
                            dc,
                            x + px(1 + i * 9),
                            cy - px(3),
                            px(6),
                            px(6),
                            if (self.start.elapsed().as_millis() / 250 % 3) as i32 == i {
                                BUTTER
                            } else {
                                EDGE
                            },
                        )
                    }
                }
            }
            x += width + gap
        }
        let (x, y) = origin(area(), w, h + top, self.pos, px(10));
        let moving = self.drag.is_some_and(|d| d.2);
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            x,
            y,
            w,
            h + top,
            SWP_NOACTIVATE | SWP_SHOWWINDOW | if moving { SWP_NOMOVE } else { 0 },
        );
        BitBlt(screen, 0, 0, w, h + top, dc, 0, 0, SRCCOPY);
        ValidateRect(hwnd, null());
        SelectObject(dc, prior);
        SelectObject(dc, pen);
        DeleteObject(bmp);
        for f in fonts {
            DeleteObject(f);
        }
        DeleteDC(dc);
        ReleaseDC(hwnd, screen);
    }
    fn items(&self, tray: bool, mut item: impl FnMut(&str, Action), mut separator: impl FnMut()) {
        item("Open Yappr", Action::Open);
        if tray {
            item(
                if self.recording || matches!(self.state, State::Meeting(_)) {
                    "Stop meeting notes"
                } else {
                    "Take meeting notes"
                },
                Action::Meeting,
            );
            item("Paste last dictation", Action::PasteLast(0));
        }
        item(
            if self.visible {
                "Hide the bar"
            } else {
                "Show the bar"
            },
            Action::Visible(!self.visible),
        );
        if tray {
            if self.reading {
                item("Stop reading aloud", Action::StopReading)
            }
            separator();
            item("Meeting notes", Action::Notes);
            item("Settings", Action::Settings);
            item("Check for updates now", Action::Update);
            separator();
            item("Quit Yappr", Action::Quit);
        } else {
            if self.pos.is_some() {
                item("Move it back to the middle", Action::Moved(None))
            }
            separator();
        }
    }
    unsafe fn menu(&self, h: HWND, tray: bool) -> Option<Action> {
        let menu = CreatePopupMenu();
        let mut actions = vec![];
        let mut item = |s: &str, a: Action| {
            actions.push(a);
            AppendMenuW(menu, MF_STRING, actions.len(), wide(s).as_ptr());
        };
        self.items(tray, &mut item, || {
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
        });
        if !tray {
            AppendMenuW(
                menu,
                MF_DISABLED,
                0,
                wide("Drag the bar to move it").as_ptr(),
            );
        }
        let mut p = POINT::default();
        GetCursorPos(&mut p);
        let previous = GetForegroundWindow();
        SetForegroundWindow(h);
        let selected = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            p.x,
            p.y,
            0,
            h,
            null(),
        );
        DestroyMenu(menu);
        PostMessageW(h, WM_NULL, 0, 0);
        let action = actions.get((selected as usize).wrapping_sub(1)).copied()?;
        if let Action::PasteLast(_) = action {
            // TrackPopupMenu requires a foreground owner. Restore only when
            // the bar still owns focus and recheck the target at delivery.
            if previous.is_null() || previous == h || IsWindow(previous) == 0 {
                return None;
            }
            if GetForegroundWindow() == h {
                SetForegroundWindow(previous);
            }
            return Some(Action::PasteLast(previous as usize));
        }
        Some(action)
    }
}
fn put<const N: usize>(buf: &mut [u16; N], s: &str) {
    buf.fill(0);
    for (a, b) in buf.iter_mut().take(N - 1).zip(s.encode_utf16()) {
        *a = b
    }
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as _,
        TRAY | WM_DPICHANGED | WM_DISPLAYCHANGE => {
            PostMessageW(h, if m == TRAY { TRAY } else { UPDATE }, w, l);
            0
        }
        WM_CLOSE => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}
unsafe fn run(
    pos: Position,
    visible: bool,
    rx: mpsc::Receiver<Command>,
    actions: mpsc::Sender<Action>,
    ready: mpsc::Sender<std::io::Result<usize>>,
    meter: Arc<AtomicU32>,
) {
    SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let name = wide("YapprBar");
    let module = GetModuleHandleW(null());
    let class = WNDCLASSW {
        lpfnWndProc: Some(proc),
        hInstance: module,
        lpszClassName: name.as_ptr(),
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        ..Default::default()
    };
    RegisterClassW(&class);
    let h = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
        name.as_ptr(),
        name.as_ptr(),
        WS_POPUP,
        0,
        0,
        1,
        1,
        null_mut(),
        null_mut(),
        module,
        null(),
    );
    if h.is_null() {
        let _ = ready.send(Err(std::io::Error::last_os_error()));
        return;
    }
    SetLayeredWindowAttributes(h, KEY, 255, LWA_COLORKEY);
    let mut tray = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as _,
        hWnd: h,
        uID: 1,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: TRAY,
        hIcon: icon(include_bytes!("../../../yappr/assets/yappr-64.png"), 32),
        ..Default::default()
    };
    put(&mut tray.szTip, "Yappr: hold Ctrl+Win to talk");
    let simulate_missing_tray = yappr_core::config::getenv("YAPPR_TEST_VAULT").is_some()
        && yappr_core::config::getenv("YAPPR_TEST_NO_TRAY").is_some();
    let mut tray_ready = !simulate_missing_tray && Shell_NotifyIconW(NIM_ADD, &tray) != 0;
    let trace_tray = |operation: &str, ok: bool| {
        if let Some(dir) = yappr_core::config::getenv("YAPPR_WINDOW_TEST_DIR") {
            let _ = std::fs::write(
                std::path::PathBuf::from(dir).join(format!("tray-{operation}.txt")),
                format!("Shell_NotifyIconW {operation} success={ok}"),
            );
        }
    };
    trace_tray("add", tray_ready);
    let mut model = Model::new(visible, pos);
    let _ = ready.send(Ok(h as usize));
    let mut msg = MSG::default();
    model.draw(h);
    SetTimer(h, 1, 30000, None);
    'pump: while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        let mut p = POINT::default();
        GetCursorPos(&mut p);
        let mut action = None;
        match msg.message {
            UPDATE => {
                while let Ok(cmd) = rx.try_recv() {
                    match cmd {
                        Command::Close => break 'pump,
                        Command::RemoveTray => {
                            if tray_ready {
                                trace_tray("delete", Shell_NotifyIconW(NIM_DELETE, &tray) != 0);
                                tray_ready = false;
                            }
                        }
                        Command::State(s) => model.state = s,
                        Command::Reading(b) => model.reading = b,
                        Command::Recording(b) => model.recording = b,
                        Command::Visible(b) => model.visible = b,
                        Command::Position(p) => model.pos = p,
                        Command::Next(t) => model.next = t,
                        Command::Toast(t, d, b) => {
                            model.toast = Some((t, Instant::now() + d, b));
                            SetTimer(h, 2, d.as_millis() as u32, None);
                        }
                        Command::Balloon(title, body) => {
                            let mut n = tray;
                            n.uFlags = NIF_INFO;
                            put(&mut n.szInfoTitle, &title);
                            put(&mut n.szInfo, &body);
                            let sent = tray_ready && Shell_NotifyIconW(NIM_MODIFY, &n) != 0;
                            trace_tray("balloon", sent);
                            if !sent {
                                model.toast =
                                    Some((title, Instant::now() + Duration::from_secs(4), None));
                                SetTimer(h, 2, 4000, None);
                            }
                        }
                    }
                }
                SetTimer(
                    h,
                    1,
                    match model.state {
                        State::Idle => 30000,
                        State::Listening | State::Handsfree => 60,
                        _ => 250,
                    },
                    None,
                );
            }
            WM_TIMER => {
                if msg.wParam == 2 {
                    KillTimer(h, 2);
                    model.toast = None
                } else if model.state != State::Idle {
                    model.levels.rotate_left(1);
                    model.levels[11] = (12. * f32::from_bits(meter.load(Ordering::Relaxed)))
                        .powf(0.6)
                        .min(1.)
                }
            }
            WM_PAINT | WM_DISPLAYCHANGE => {}
            WM_LBUTTONDOWN => {
                let mut r = RECT::default();
                GetWindowRect(h, &mut r);
                model.drag = Some((p, r, false));
                SetCapture(h);
                continue;
            }
            WM_MOUSEMOVE => {
                if let Some((base, r, moving)) = &mut model.drag {
                    let (dx, dy) = (p.x - base.x, p.y - base.y);
                    if *moving || dx.abs() + dy.abs() >= GetDpiForWindow(h) as i32 / 16 {
                        *moving = true;
                        SetWindowPos(
                            h,
                            HWND_TOPMOST,
                            r.left + dx,
                            r.top + dy,
                            0,
                            0,
                            SWP_NOACTIVATE | SWP_NOSIZE,
                        );
                    }
                }
                continue;
            }
            WM_LBUTTONUP => {
                ReleaseCapture();
                if let Some((_, _, moving)) = model.drag.take() {
                    if moving {
                        let a = area();
                        let mut r = RECT::default();
                        GetWindowRect(h, &mut r);
                        let cx = ((r.left + r.right) as f64 / 2. - a.left as f64)
                            / (a.right - a.left).max(1) as f64;
                        let by = (r.bottom - a.top) as f64 / (a.bottom - a.top).max(1) as f64;
                        action = Some(Action::Moved(Some((cx.clamp(0., 1.), by.clamp(0., 1.)))));
                    } else {
                        ScreenToClient(h, &mut p);
                        action = Some(
                            model
                                .button
                                .filter(|(x, _)| p.x >= *x && p.y >= 4)
                                .map_or(Action::Open, |(_, a)| a),
                        )
                    }
                }
            }
            WM_RBUTTONUP => action = model.menu(h, false),
            TRAY => match msg.lParam as u32 {
                WM_LBUTTONUP => action = Some(Action::Open),
                WM_RBUTTONUP => action = model.menu(h, true),
                _ => continue,
            },
            _ => {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
                continue;
            }
        }
        if let Some(a) = action {
            match a {
                Action::Visible(b) => model.visible = b,
                Action::Moved(p) => model.pos = p,
                Action::Toast => {
                    model.toast = None;
                    KillTimer(h, 2);
                }
                _ => {}
            }
            let _ = actions.send(a);
        }
        model.draw(h)
    }
    if tray_ready {
        Shell_NotifyIconW(NIM_DELETE, &tray);
    }
    DestroyIcon(tray.hIcon);
    DestroyWindow(h);
}
#[test]
fn positions() {
    let r = RECT {
        left: 0,
        top: 0,
        right: 1000,
        bottom: 800,
    };
    assert_eq!(origin(r, 200, 40, None, 10), (400, 750));
    assert_eq!(origin(r, 200, 40, Some((0.25, 0.5)), 10), (150, 360));
    assert_eq!(origin(r, 200, 40, Some((0.99, 0.01)), 10), (800, 0));
    assert_eq!(
        origin(
            RECT {
                left: 100,
                right: 1100,
                ..r
            },
            200,
            40,
            Some((0., 1.)),
            10
        ),
        (100, 760)
    );
    assert_eq!(countdown("Design sync", 18), "Design sync in 18 min");
    assert_eq!(countdown("Design sync", 0), "Design sync now");
    assert_eq!(
        countdown("A very long meeting title indeed", 5),
        "A very long meeting t… in 5 min"
    )
}

struct Badge {
    data: Vec<u8>,
    side: i32,
}

fn prompt_title(title: &str) -> String {
    if title.is_empty() {
        "Untitled meeting".into()
    } else {
        title.chars().take(48).collect()
    }
}
#[test]
fn prompt_titles() {
    assert_eq!(prompt_title(""), "Untitled meeting");
    assert_eq!(prompt_title("Review"), "Review");
    assert_eq!(prompt_title(&"\u{e9}".repeat(60)), "\u{e9}".repeat(48));
}

/// Independently dismissible, non-activating calendar card, including when the bar is hidden.
pub fn meeting_prompt(title: &str, dismiss: impl Fn() -> bool) -> bool {
    let title = prompt_title(title);
    // The bar has registered this class before the calendar worker starts. Each
    // prompt owns its own message queue so close cannot stop the tray loop.
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let name = wide("YapprBar");
        let h = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
            name.as_ptr(),
            name.as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        if h.is_null() {
            return false;
        }
        let prompt_icon = icon(include_bytes!("../../../yappr/assets/yappr-64.png"), 32);
        SendMessageW(h, WM_SETICON, ICON_BIG as usize, prompt_icon as isize);
        SendMessageW(h, WM_SETICON, ICON_SMALL as usize, prompt_icon as isize);
        let scale = |n: i32| n * GetDpiForWindow(h) as i32 / 96;
        let normal = font(scale(14), false);
        let bold = font(scale(16), true);
        let dc = GetDC(h);
        let width = scale(300).max(scale(92) + label(dc, bold, &title, 0, 0, CREAM, false));
        ReleaseDC(h, dc);
        let height = scale(112);
        let r = area();
        SetLayeredWindowAttributes(h, KEY, 255, LWA_COLORKEY);
        SetWindowPos(
            h,
            HWND_TOPMOST,
            (r.left + r.right - width) / 2,
            r.bottom - height - scale(88),
            width,
            height,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        let badge = Badge::new(include_bytes!("../../../yappr/assets/skip-bar-listen.png"));
        let mut msg = MSG::default();
        let start = Instant::now();
        SetTimer(h, 1, 500, None);
        let mut take = false;
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            match msg.message {
                WM_TIMER if dismiss() || start.elapsed() >= Duration::from_secs(300) => break,
                WM_PAINT => {
                    let mut ps = PAINTSTRUCT::default();
                    let dc = BeginPaint(h, &mut ps);
                    let bg = CreateSolidBrush(KEY);
                    FillRect(dc, &ps.rcPaint, bg);
                    DeleteObject(bg);
                    SetBkMode(dc, TRANSPARENT as _);
                    let old = SelectObject(dc, GetStockObject(NULL_PEN));
                    pill(dc, 0, 0, width - 1, height - 1, EDGE);
                    pill(dc, 1, 1, width - 3, height - 3, INK);
                    badge.paint(dc, scale(14), scale(14), scale(40));
                    label(
                        dc,
                        normal,
                        "Meeting starting",
                        scale(64),
                        scale(20),
                        MUTED,
                        true,
                    );
                    label(dc, bold, &title, scale(64), scale(42), CREAM, true);
                    for (x, w, t, bg, fg) in [
                        (64, 104, "Take notes", BUTTER, INK),
                        (178, 92, "Not now", EDGE, CREAM),
                    ] {
                        pill(dc, scale(x), scale(69), scale(w), scale(30), bg);
                        label(dc, normal, t, scale(x + 15), scale(84), fg, true);
                    }
                    SelectObject(dc, old);
                    EndPaint(h, &ps);
                }
                WM_LBUTTONUP => {
                    let x = msg.lParam as i16 as i32;
                    let y = (msg.lParam >> 16) as i16 as i32;
                    if (scale(69)..=scale(99)).contains(&y) {
                        take = (scale(64)..=scale(168)).contains(&x);
                        if take || (scale(178)..=scale(270)).contains(&x) {
                            break;
                        }
                    }
                }
                _ => {
                    DispatchMessageW(&msg);
                }
            }
        }
        DestroyWindow(h);
        DestroyIcon(prompt_icon);
        DeleteObject(normal);
        DeleteObject(bold);
        take
    }
}
impl Badge {
    fn new(png: &[u8]) -> Self {
        Self::decode(png).unwrap_or(Self {
            data: vec![],
            side: 0,
        })
    }
    fn decode(png: &[u8]) -> Option<Self> {
        let mut decoder = png::Decoder::new(png).read_info().ok()?;
        let mut data = vec![0; decoder.output_buffer_size()];
        let info = decoder.next_frame(&mut data).ok()?;
        if info.color_type != png::ColorType::Rgba
            || info.bit_depth != png::BitDepth::Eight
            || info.width != info.height
        {
            return None;
        }
        for pixel in data.chunks_exact_mut(4) {
            let a = u32::from(pixel[3]);
            for (v, bg) in pixel.iter_mut().zip([42u32, 24, 16]) {
                *v = ((u32::from(*v) * a + bg * (255 - a) + 127) / 255) as u8;
            }
            pixel.swap(0, 2);
        }
        Some(Self {
            data,
            side: info.width as i32,
        })
    }
    unsafe fn paint(&self, dc: HDC, x: i32, y: i32, width: i32) {
        if self.side == 0 {
            pill(dc, x, y, width, width, BUTTER);
            return;
        }
        let bitmap = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as _,
                biWidth: self.side,
                biHeight: -self.side,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        SetStretchBltMode(dc, HALFTONE);
        SetBrushOrgEx(dc, 0, 0, null_mut());
        // Only paint inside the badge circle so the bar's transparent corners stay clear.
        let region = CreateEllipticRgn(x, y, x + width + 1, y + width + 1);
        SelectClipRgn(dc, region);
        StretchDIBits(
            dc,
            x,
            y,
            width,
            width,
            0,
            0,
            self.side,
            self.side,
            self.data.as_ptr().cast(),
            &bitmap,
            DIB_RGB_COLORS,
            SRCCOPY,
        );
        SelectClipRgn(dc, null_mut());
        DeleteObject(region);
    }
}

#[test]
fn bar_states_and_tray() {
    use Part::*;
    let mut m = Model::new(true, None);
    assert!(
        matches!(m.parts().as_slice(),[Skip(false),Text(s,false,MUTED),Button(b,Action::Meeting)] if s=="Hold Ctrl+Win to talk" && b=="Notes")
    );
    m.next = Some((
        "Design".into(),
        std::time::SystemTime::now() + Duration::from_secs(630),
    ));
    assert!(
        matches!(m.parts().as_slice(),[_,Text(s,true,_),Button(b,Action::Meeting)] if s=="Design in 10 min" && b=="Take notes")
    );
    m.state = State::Listening;
    assert!(matches!(
        m.parts().as_slice(),
        [Skip(true), Wave(64, BUTTER), Text(_, _, _)]
    ));
    m.state = State::Handsfree;
    assert!(
        matches!(m.parts().as_slice(),[Skip(true),Wave(64,BUTTER),Text(s,_,_),Button(_,Action::StopDictation)] if s.contains("Hands-free"))
    );
    m.state = State::Processing;
    assert!(
        matches!(m.parts().as_slice(),[Skip(false),Dots,Text(s,_,MUTED)] if s.contains("Typing"))
    );
    m.state = State::Meeting(Instant::now());
    assert!(
        matches!(m.parts().as_slice(),[Skip(true),Dot,Text(s,_,_),Wave(48,ROSE),Button(_,Action::Meeting)] if s.contains("Taking notes"))
    );
    m.toast = Some(("Learned".into(), Instant::now(), Some("Undo".into())));
    assert!(
        matches!(m.parts().as_slice(),[_,Text(s,_,_),Button(b,Action::Toast)] if s=="Learned"&&b=="Undo")
    );
    let collect = |m: &Model, tray| {
        let mut v = vec![];
        m.items(
            tray,
            |name, action| v.push((name.to_owned(), action)),
            || (),
        );
        v
    };
    let items = collect(&m, true);
    assert_eq!(items[1].0, "Stop meeting notes");
    assert_eq!(
        items.iter().map(|v| v.1).collect::<Vec<_>>(),
        [
            Action::Open,
            Action::Meeting,
            Action::PasteLast(0),
            Action::Visible(false),
            Action::Notes,
            Action::Settings,
            Action::Update,
            Action::Quit
        ]
    );
    m.state = State::Idle;
    m.reading = true;
    m.visible = false;
    let items = collect(&m, true);
    assert_eq!(items[1].0, "Take meeting notes");
    assert_eq!(items[3], ("Show the bar".into(), Action::Visible(true)));
    assert_eq!(items[4], ("Stop reading aloud".into(), Action::StopReading));
    m.pos = Some((0.3, 0.5));
    m.visible = true;
    assert_eq!(
        collect(&m, false).iter().map(|v| v.1).collect::<Vec<_>>(),
        [Action::Open, Action::Visible(false), Action::Moved(None)]
    );
}

#[test]
fn bar_fallbacks() {
    assert_eq!(family(false, false), "Segoe UI");
    assert_eq!(family(true, false), "Segoe UI Variable Text");
    assert_eq!(family(false, true), "Segoe UI Semibold");
    let missing = Badge::new(&[]);
    assert_eq!(missing.side, 0);
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        let screen = GetDC(null_mut());
        let bmp = CreateCompatibleBitmap(screen, 32, 32);
        ReleaseDC(null_mut(), screen);
        let old = SelectObject(dc, bmp);
        let pen = SelectObject(dc, GetStockObject(NULL_PEN));
        missing.paint(dc, 0, 0, 30);
        let center = GetPixel(dc, 15, 15);
        let corner = GetPixel(dc, 0, 0);
        SelectObject(dc, pen);
        SelectObject(dc, old);
        DeleteObject(bmp);
        DeleteDC(dc);
        assert_eq!(center, BUTTER);
        assert_ne!(corner, BUTTER);
        let fallback = icon(&[], 32);
        assert!(!fallback.is_null());
        DestroyIcon(fallback);
    }
}
