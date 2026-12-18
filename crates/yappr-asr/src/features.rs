//! Port of onnx-asr 0.12 `NemoPreprocessorNumpy` ("nemo128"), the preprocessor onnx-asr runs on CPU.
//!
//! Precision follows NumPy: pre-emphasis in f32, window + FFT in f64 (`np.hanning` is float64), magnitude cast
//! to f32 and squared in f32, mel matmul / log / normalisation in f32 with NumPy's summation order.

use std::sync::Arc;

use rustfft::{num_complex::Complex, Fft, FftPlanner};

pub const N_FFT: usize = 512;
pub const WIN: usize = 400;
pub const HOP: usize = 160;
pub const N_MELS: usize = 128;
const N_BINS: usize = N_FFT / 2 + 1;
const PREEMPH: f32 = 0.97;
const LOG_GUARD: f32 = 5.960_464_5e-8; // 2**-24

static FBANK: &[u8] = include_bytes!("../assets/nemo128_fbank.bin");

/// One mel band as a run of non-zero filter weights starting at FFT bin `k0`.
struct Band {
    k0: usize,
    w: Vec<f32>,
}

pub struct Preprocessor {
    fft: Arc<dyn Fft<f64>>,
    window: Vec<f64>, // 512, Hann(400) centred
    bands: Vec<Band>,
}

impl Preprocessor {
    pub fn new() -> Self {
        assert_eq!(FBANK.len(), N_BINS * N_MELS * 4);
        let fb: Vec<f32> = FBANK.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        let bands = (0..N_MELS)
            .map(|j| {
                let col: Vec<f32> = (0..N_BINS).map(|k| fb[k * N_MELS + j]).collect();
                let k0 = col.iter().position(|&v| v != 0.0).unwrap_or(0);
                let k1 = col.iter().rposition(|&v| v != 0.0).map_or(0, |k| k + 1);
                Band { k0, w: col[k0..k1.max(k0)].to_vec() }
            })
            .collect();
        // np.hanning(M): 0.5 + 0.5*cos(pi*n/(M-1)), n = 1-M, 3-M, ..., M-1; zero-padded to n_fft, centred
        let mut window = vec![0.0f64; N_FFT];
        let off = (N_FFT - WIN) / 2;
        for i in 0..WIN {
            let n = (2 * i) as f64 - (WIN - 1) as f64;
            window[off + i] = 0.5 + 0.5 * (std::f64::consts::PI * n / (WIN - 1) as f64).cos();
        }
        Self { fft: FftPlanner::new().plan_fft_forward(N_FFT), window, bands }
    }

    /// Features for one waveform: `([N_MELS * frames] row-major [mel][frame], frames, valid_len)`.
    pub fn compute(&self, wav: &[f32]) -> (Vec<f32>, usize, usize) {
        let len = wav.len();
        let frames = len / HOP + 1;
        let valid = len / HOP;
        // pre-emphasis (f32), then centre padding n_fft/2 on both sides
        let pad = N_FFT / 2;
        let mut x = vec![0.0f32; len + 2 * pad];
        for i in 0..len {
            let prev = if i > 0 { wav[i - 1] } else { 0.0 };
            x[pad + i] = wav[i] - PREEMPH * prev;
        }

        let mut logmel = vec![0.0f32; N_MELS * frames];
        let mut buf = vec![Complex::new(0.0f64, 0.0); N_FFT];
        let mut scratch = vec![Complex::new(0.0f64, 0.0); self.fft.get_inplace_scratch_len()];
        let mut power = [0.0f32; N_BINS];
        for t in 0..frames {
            let seg = &x[t * HOP..t * HOP + N_FFT];
            for ((b, &s), &w) in buf.iter_mut().zip(seg).zip(&self.window) {
                *b = Complex::new(s as f64 * w, 0.0);
            }
            self.fft.process_with_scratch(&mut buf, &mut scratch);
            for (p, c) in power.iter_mut().zip(&buf[..N_BINS]) {
                let m = c.re.hypot(c.im) as f32;
                *p = m * m;
            }
            for (j, band) in self.bands.iter().enumerate() {
                let mut acc = 0.0f32;
                for (w, p) in band.w.iter().zip(&power[band.k0..]) {
                    acc += p * w;
                }
                logmel[j * frames + t] = (acc + LOG_GUARD).ln();
            }
        }

        // per-feature normalisation over the valid frames: (x - mean) / (std(ddof=1) + 1e-5), masked to 0
        let n = valid as f32;
        for j in 0..N_MELS {
            let row = &mut logmel[j * frames..(j + 1) * frames];
            let mut sum = 0.0f32;
            for &v in &row[..valid] {
                sum += v;
            }
            let mean = sum / n;
            let mut sq = 0.0f32;
            for &v in &row[..valid] {
                let d = v - mean;
                sq += d * d;
            }
            let var = sq / (n - 1.0);
            let denom = var.sqrt() + 1e-5;
            for v in row[..valid].iter_mut() {
                *v = (*v - mean) / denom;
            }
            for v in row[valid..].iter_mut() {
                *v = 0.0;
            }
        }
        (logmel, frames, valid)
    }
}
