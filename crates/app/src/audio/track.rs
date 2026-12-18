use super::SR;
use anyhow::Result;
use flacenc::{
    bitsink::ByteSink,
    component::{BitRepr, Stream},
    config::Encoder,
    error::Verify,
    source::{Fill, FrameBuf},
};
use std::{
    fs::File,
    io::{Seek, Write},
    path::{Path, PathBuf},
};
const FRAME: usize = 3200;
pub(crate) struct Track {
    folder: PathBuf,
    name: &'static str,
    len: usize,
    pub pos: usize,
    pub finished: usize,
    pub peak: f32,
    file: Option<File>,
    buf: Vec<i32>,
    index: usize,
}
fn header(file: &mut File, total: usize) -> Result<()> {
    let mut stream = Stream::new(SR, 1, 16)?;
    let info = stream.stream_info_mut();
    info.set_block_sizes(FRAME, FRAME)?;
    info.set_frame_sizes(0, 0)?;
    info.set_total_samples(total);
    let mut bytes = ByteSink::new();
    stream.write(&mut bytes)?;
    file.rewind()?;
    file.write_all(bytes.as_slice())?;
    Ok(())
}
impl Track {
    pub fn new(folder: &Path, name: &'static str, seconds: usize) -> Self {
        Self {
            folder: folder.into(),
            name,
            len: seconds * SR,
            pos: 0,
            finished: 0,
            peak: 0.,
            file: None,
            buf: Vec::with_capacity(FRAME),
            index: 0,
        }
    }
    fn flush(&mut self) -> Result<()> {
        if self.buf.is_empty() {
            return Ok(());
        }
        let mut fb = FrameBuf::with_size(1, FRAME)?;
        fb.fill_interleaved(&self.buf)
            .map_err(|e| anyhow::anyhow!(e.to_string()))?;
        let config = Encoder::default()
            .into_verified()
            .map_err(|_| anyhow::anyhow!("invalid FLAC config"))?;
        let frame = flacenc::encode_fixed_size_frame(
            &config,
            &fb,
            self.index,
            Stream::new(SR, 1, 16)?.stream_info(),
        )
        .map_err(|e| anyhow::anyhow!(e.to_string()))?;
        let mut bytes = ByteSink::new();
        frame.write(&mut bytes)?;
        // Retry a short write from the start of the frame.
        let file = self.file.as_mut().unwrap();
        let offset = file.stream_position()?;
        if let Err(e) = file.write_all(bytes.as_slice()) {
            file.seek(std::io::SeekFrom::Start(offset))?;
            return Err(e.into());
        }
        self.index += 1;
        self.buf.clear();
        Ok(())
    }
    pub fn write(&mut self, mut x: &[f32]) -> Result<()> {
        if !x.is_empty() {
            self.peak = x.iter().fold(self.peak * 0.8, |p, v| p.max(v.abs()))
        }
        // A failed final frame/header must be retried before accepting the next chunk.
        if self.file.is_some() && self.pos == (self.finished + 1) * self.len {
            self.close()?;
        }
        while !x.is_empty() {
            if self.file.is_none() {
                let mut f = File::create(
                    self.folder
                        .join(format!("{}_{:04}.flac", self.name, self.finished)),
                )?;
                header(&mut f, 0)?;
                self.file = Some(f);
                self.index = 0;
            }
            let n = x.len().min(FRAME - self.buf.len());
            self.buf
                .extend(x[..n].iter().map(|v| (v * 32768.).round() as i16 as i32));
            self.pos += n;
            x = &x[n..];
            if self.buf.len() == FRAME {
                self.flush()?
            }
            if self.pos % self.len == 0 {
                self.close()?
            }
        }
        Ok(())
    }
    pub fn pad(&mut self, to: usize) -> Result<()> {
        while self.pos < to {
            self.write(&[0.; FRAME][..FRAME.min(to - self.pos)])?
        }
        Ok(())
    }
    pub fn close(&mut self) -> Result<()> {
        self.flush()?;
        if let Some(f) = self.file.as_mut() {
            header(f, self.pos - self.finished * self.len)?;
            self.file = None;
            self.finished += 1
        }
        Ok(())
    }
}
#[test]
fn rotation() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut t = Track::new(d.path(), "mic", 1);
    let count = |i| -> Result<usize> {
        let mut r = claxon::FlacReader::open(d.path().join(format!("mic_{i:04}.flac")))?;
        assert_eq!(r.streaminfo().sample_rate, 16000);
        Ok(r.samples().collect::<Result<Vec<_>, _>>()?.len())
    };
    t.write(&vec![0.1; SR])?;
    assert_eq!(t.finished, 1);
    assert_eq!(count(0)?, SR);
    t.write(&vec![0.1; SR / 2])?;
    assert_eq!(t.finished, 1);
    t.pad(35200)?;
    t.close()?;
    assert_eq!(count(1)?, SR);
    assert_eq!(count(2)?, 3200);
    Ok(())
}

#[test]
fn fixes2_partial_frame() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut t = Track::new(d.path(), "mic", 1);
    t.write(&vec![0.25; SR * 2 + 123])?;
    t.close()?;
    for (i, n) in [SR, SR, 123].into_iter().enumerate() {
        let mut r = claxon::FlacReader::open(d.path().join(format!("mic_{i:04}.flac")))?;
        assert_eq!(r.samples().collect::<Result<Vec<_>, _>>()?, vec![8192; n]);
    }
    Ok(())
}
