//! Shared-mode default render endpoint, queried anew on each audio worker.
//! Let the engine convert mono float at 24 kHz to the current mix format.
use anyhow::{ensure, Result};
use windows::Win32::{
    Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0},
    Media::Audio::*,
    System::{
        Com::*,
        Threading::{CreateEventW, WaitForSingleObject},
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
    ) -> Result<()> {
        let mut draining = false;
        let mut primed = false;
        let mut buffer = vec![0f32; self.capacity as usize];
        // SAFETY: capacity and padding are in mono frames. Only write the requested
        // frames and release each native buffer before waiting for the next event.
        unsafe {
            while live() {
                ensure!(
                    WaitForSingleObject(self.event.0, 1000) == WAIT_OBJECT_0,
                    "Speaker event timeout"
                );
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
