//! Shared-mode default render endpoint, queried anew on each audio worker.
//! Let the engine convert mono float at 24 kHz to the current mix format.
use anyhow::{ensure, Result};
use windows::Win32::{
    Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0},
    Media::Audio::*,
    System::{
        Com::*,
        Threading::{
            CreateEventW, SetEvent, WaitForMultipleObjects, WaitForSingleObject, INFINITE,
        },
    },
};
struct Event(HANDLE);
impl Drop for Event {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
// SAFETY: an event handle may be used from any thread until it is closed.
unsafe impl Send for Event {}
unsafe impl Sync for Event {}
/// Wakes one read's playback thread at once when it is paused, resumed or stopped.
pub struct Wake(Event);
impl Wake {
    pub fn new() -> Result<Self> {
        // SAFETY: an unnamed auto-reset event, closed on drop.
        unsafe { Ok(Self(Event(CreateEventW(None, false, false, None)?))) }
    }
    pub fn signal(&self) {
        // SAFETY: the handle stays open for the life of self.
        unsafe {
            let _ = SetEvent(self.0 .0);
        }
    }
}
struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}
pub struct Speakers {
    render: IAudioRenderClient,
    client: IAudioClient,
    capacity: u32,
    event: Event,
    _com: Apartment,
}
impl Speakers {
    pub fn open() -> Result<Self> {
        // SAFETY: open, use and drop on the same fresh worker. Interface references
        // are released before the event and the thread's COM apartment are closed.
        unsafe {
            // This worker sleeps on the render event. Keep its short buffer
            // writes ahead of CPU-bound inference under contention.
            // The multimedia scheduler keeps the short buffer fed on a busy PC.
            // Windows drops the registration when this worker thread ends.
            use windows::Win32::System::Threading::{
                AvSetMmThreadCharacteristicsW, GetCurrentThread, SetThreadPriority,
                THREAD_PRIORITY_ABOVE_NORMAL,
            };
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL);
            let _ = AvSetMmThreadCharacteristicsW(windows::core::w!("Audio"), &mut 0);
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let com = Apartment;
            let event = Event(CreateEventW(None, false, false, None)?);
            let devices: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
            let format = WAVEFORMATEX {
                wFormatTag: 3,
                nChannels: 1,
                nSamplesPerSec: 24000,
                nAvgBytesPerSec: 96000,
                nBlockAlign: 4,
                wBitsPerSample: 32,
                cbSize: 0,
            };
            client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
                    | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY
                    | AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
                // 20 ms: whatever is queued still sounds after pause or stop.
                200000,
                0,
                &format,
                None,
            )?;
            client.SetEventHandle(event.0)?;
            let render = client.GetService()?;
            let capacity = client.GetBufferSize()?;
            client.Start()?;
            Ok(Self {
                render,
                client,
                capacity,
                event,
                _com: com,
            })
        }
    }
    pub fn play(
        &self,
        mut fill: impl FnMut(&mut [f32], bool) -> bool,
        live: impl Fn() -> bool,
        paused: impl Fn() -> bool,
        wake: &Wake,
    ) -> Result<()> {
        let mut draining = false;
        let mut primed = false;
        let mut buffer = vec![0f32; self.capacity as usize];
        // SAFETY: capacity and padding are in mono frames. Only write the requested
        // frames and release each native buffer before waiting for the next event.
        unsafe {
            while live() {
                if paused() {
                    // Stop keeps what is already queued, so resuming loses no speech.
                    self.client.Stop()?;
                    while live() && paused() {
                        WaitForSingleObject(wake.0 .0, INFINITE);
                    }
                    if live() {
                        self.client.Start()?;
                    }
                    continue;
                }
                let signal = WaitForMultipleObjects(&[self.event.0, wake.0 .0], false, 1000);
                if signal.0 == WAIT_OBJECT_0.0 + 1 {
                    continue;
                }
                ensure!(signal == WAIT_OBJECT_0, "Speaker event timeout");
                let padding = self.client.GetCurrentPadding()?;
                if draining {
                    if padding == 0 {
                        break;
                    }
                    continue;
                }
                let frames = self.capacity.saturating_sub(padding);
                if frames == 0 {
                    continue;
                }
                let samples = &mut buffer[..frames as usize];
                draining = !fill(samples, primed && padding == 0);
                let dst = self.render.GetBuffer(frames)?;
                std::ptr::copy_nonoverlapping(
                    samples.as_ptr().cast::<u8>(),
                    dst,
                    samples.len() * 4,
                );
                self.render.ReleaseBuffer(frames, 0)?;
                primed = true;
            }
            self.client.Stop()?;
        }
        Ok(())
    }
}
impl Drop for Speakers {
    fn drop(&mut self) {
        unsafe {
            let _ = self.client.Stop();
        }
    }
}

#[test]
fn pause_resume_and_stop_wake_the_speakers() {
    use std::{
        sync::{atomic::*, Arc},
        thread,
        time::{Duration, Instant},
    };
    if Speakers::open().is_err() {
        eprintln!("Skipping playback control test: no speakers");
        return;
    }
    let state = Arc::new((
        AtomicBool::new(true),
        AtomicBool::new(false),
        AtomicUsize::new(0),
        Wake::new().unwrap(),
    ));
    let s = state.clone();
    let player = thread::spawn(move || {
        Speakers::open().unwrap().play(
            |out, _| {
                out.fill(0.);
                s.2.fetch_add(1, Ordering::SeqCst);
                true
            },
            || s.0.load(Ordering::SeqCst),
            || s.1.load(Ordering::SeqCst),
            &s.3,
        )
    });
    let count = || state.2.load(Ordering::SeqCst);
    let advances = |from: usize| {
        let end = Instant::now() + Duration::from_secs(5);
        while count() <= from {
            assert!(Instant::now() < end, "playback did not advance");
            thread::sleep(Duration::from_millis(2));
        }
    };
    advances(3);
    state.1.store(true, Ordering::SeqCst);
    state.3.signal();
    thread::sleep(Duration::from_millis(50));
    let held = count();
    thread::sleep(Duration::from_millis(100));
    assert_eq!(count(), held, "audio was still requested while paused");
    state.1.store(false, Ordering::SeqCst);
    state.3.signal();
    advances(held + 3);
    // Stopping a paused read must not leave its thread waiting.
    state.1.store(true, Ordering::SeqCst);
    state.3.signal();
    thread::sleep(Duration::from_millis(50));
    state.0.store(false, Ordering::SeqCst);
    state.3.signal();
    let end = Instant::now() + Duration::from_secs(2);
    while !player.is_finished() {
        assert!(Instant::now() < end, "stop did not wake a paused read");
        thread::sleep(Duration::from_millis(2));
    }
    player.join().unwrap().unwrap();
}
