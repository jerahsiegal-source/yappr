//! PortAudio v19 blocking output. Serialize initialization and termination so
//! every read gets a fresh default endpoint, including newly paired headsets.
use anyhow::{ensure, Context, Result};
use libloading::Library;
use std::{
    ffi::{c_char, c_void},
    path::Path,
    ptr::{null, null_mut},
    sync::Mutex,
};
static DEVICE: Mutex<()> = Mutex::new(());
#[repr(C)]
struct Host {
    version: i32,
    kind: i32,
    name: *const c_char,
    count: i32,
    input: i32,
    output: i32,
}
#[repr(C)]
struct Params {
    device: i32,
    channels: i32,
    format: u32,
    latency: f64,
    extra: *const Wasapi,
}
#[repr(C)]
struct Wasapi {
    size: u32,
    host: i32,
    version: u32,
    flags: u32,
    mask: u32,
    out: *const c_void,
    input: *const c_void,
    priority: i32,
    category: i32,
    option: i32,
}
const WASAPI: i32 = 13;
const MME: i32 = 2;
pub(crate) fn fallback<T>(mut open: impl FnMut(i32) -> Result<T>) -> Result<T> {
    open(WASAPI).or_else(|_| open(MME))
}
type Stream = *mut c_void;
type Control = unsafe extern "C" fn(Stream) -> i32;
pub fn play(
    path: &Path,
    ready: impl FnOnce(&'static str),
    mut fill: impl FnMut(&mut [f32], bool) -> bool,
    live: impl Fn() -> bool,
    paused: impl Fn() -> bool,
    wake: &crate::wasapi::Wake,
) -> Result<()> {
    let _guard = DEVICE.lock().unwrap();
    if !live() {
        return Ok(());
    }
    ensure!(path.is_absolute(), "PortAudio requires an absolute path");
    let force_mme = std::env::var_os("YAPPR_TEST_VAULT").is_some()
        && std::env::var_os("YAPPR_TEST_FAIL_WASAPI").is_some();
    if !force_mme {
        if let Ok(speakers) = crate::wasapi::Speakers::open() {
            ready("WASAPI");
            return speakers.play(fill, live, paused, wake);
        }
    }
    // SAFETY: Windows PortAudio ABI (32-bit unsigned long). No callbacks escape
    // this thread. Keep library, parameters and buffer alive until stream closes.
    unsafe {
        let lib = Library::new(path)?;
        let init = lib.get::<unsafe extern "C" fn() -> i32>(b"Pa_Initialize")?;
        let term = lib.get::<unsafe extern "C" fn() -> i32>(b"Pa_Terminate")?;
        let index =
            lib.get::<unsafe extern "C" fn(i32) -> i32>(b"Pa_HostApiTypeIdToHostApiIndex")?;
        let info = lib.get::<unsafe extern "C" fn(i32) -> *const Host>(b"Pa_GetHostApiInfo")?;
        let open = lib.get::<unsafe extern "C" fn(
            *mut Stream,
            *const Params,
            *const Params,
            f64,
            u32,
            u32,
            *const c_void,
            *const c_void,
        ) -> i32>(b"Pa_OpenStream")?;
        let start = lib.get::<Control>(b"Pa_StartStream")?;
        let close = lib.get::<Control>(b"Pa_CloseStream")?;
        let stop = lib.get::<Control>(b"Pa_StopStream")?;
        let abort = lib.get::<Control>(b"Pa_AbortStream")?;
        let write =
            lib.get::<unsafe extern "C" fn(Stream, *const f32, u32) -> i32>(b"Pa_WriteStream")?;
        ensure!(init() == 0, "Audio initialization failed");
        let extra = Wasapi {
            size: std::mem::size_of::<Wasapi>() as u32,
            host: WASAPI,
            version: 1,
            flags: 64,
            mask: 0,
            out: null(),
            input: null(),
            priority: 0,
            category: 0,
            option: 0,
        };
        let result = (|| {
            let (stream, kind) = fallback(|kind| {
                ensure!(!force_mme || kind != WASAPI, "forced WASAPI failure");
                let host = info(index(kind)).as_ref().context("No output host")?;
                ensure!(host.output >= 0, "No default speakers");
                let params = Params {
                    device: host.output,
                    channels: 1,
                    format: 1,
                    latency: if kind == WASAPI { 0.02 } else { 0.08 },
                    extra: if kind == WASAPI { &extra } else { null() },
                };
                let mut stream = null_mut();
                let rc = open(&mut stream, null(), &params, 24000., 240, 0, null(), null());
                ensure!(rc == 0, "Opening speakers failed ({rc})");
                let rc = start(stream);
                if rc != 0 {
                    close(stream);
                    anyhow::bail!("Starting speakers failed ({rc})")
                }
                Ok((stream, kind))
            })?;
            ready(if kind == WASAPI {
                "PortAudio WASAPI"
            } else {
                "MME"
            });
            let mut buf = [0.; 240];
            let mut underflow = false;
            let mut rc = 0;
            while live() {
                let more = fill(&mut buf, underflow);
                rc = write(stream, buf.as_ptr(), 240);
                underflow = rc == -9980;
                if !more || rc != 0 && !underflow {
                    break;
                }
            }
            if live() && rc == 0 {
                stop(stream);
            } else {
                abort(stream);
            }
            close(stream);
            ensure!(rc == 0 || underflow, "Speaker write failed ({rc})");
            Ok(())
        })();
        term();
        result
    }
}
