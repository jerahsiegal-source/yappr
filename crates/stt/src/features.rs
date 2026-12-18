//! Batch-one port of onnx-asr 0.12 NemoPreprocessorNumpy (see LICENSE-onnx-asr).
use rustfft::{num_complex::Complex64, FftPlanner};
pub fn features(x: &[f32]) -> Vec<f32> {
    let n = x.len() / 160;
    let mut result = vec![0.; 128 * (n + 1)]; // final masked frame stays zero
    let mut input = vec![0.; x.len() + 512];
    for (i, &v) in x.iter().enumerate() {
        input[i + 256] = v - if i == 0 { 0. } else { 0.97 * x[i - 1] };
    }
    let window: Vec<_> = (0..400)
        .map(|i| 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / 399.).cos())
        .collect();
    let fft = FftPlanner::<f64>::new().plan_fft_forward(512);
    let mut scratch = vec![Complex64::default(); fft.get_inplace_scratch_len()];
    let mut frame = [Complex64::default(); 512];
    let mut power = [0f32; 257];
    // Sparse (frequency, mel channel, weight) triples from fbanks.npz.
    let filters: Vec<_> = include_bytes!("mel.bin")
        .chunks_exact(12)
        .map(|row| {
            let f = |i| f32::from_le_bytes(row[i..i + 4].try_into().unwrap());
            (f(0) as usize, f(4) as usize, f(8))
        })
        .collect();
    for t in 0..n {
        frame.fill(Complex64::default());
        for (i, &w) in window.iter().enumerate() {
            frame[i + 56].re = input[t * 160 + i + 56] as f64 * w;
        }
        fft.process_with_scratch(&mut frame, &mut scratch);
        for (p, z) in power.iter_mut().zip(frame.iter()) {
            *p = (z.norm_sqr().sqrt() as f32).powi(2);
        }
        let mut mel = [0f32; 128];
        for &(i, j, w) in &filters {
            mel[j] = power[i].mul_add(w, mel[j]);
        }
        for (j, v) in mel.iter().enumerate() {
            result[j * (n + 1) + t] = (v + 2f32.powi(-24)).ln();
        }
    }
    for channel in result.chunks_exact_mut(n + 1) {
        let a = &mut channel[..n];
        let mean = a.iter().sum::<f32>() / n as f32;
        let var = a.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / (n - 1) as f32;
        let scale = var.sqrt() + 1e-5;
        for v in a {
            *v = (*v - mean) / scale;
        }
    }
    result
}
