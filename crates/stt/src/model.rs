use crate::{features::features, fix_spacing};
use anyhow::{ensure, Context, Result};
use ort::{session::Session, value::TensorRef};
use std::{env, fs, path::PathBuf};

pub const MODEL: &str = "nemo-parakeet-tdt-0.6b-v2";
pub const ASR: (&str, &str) = (
    "parakeet-tdt-0.6b-v2-onnx",
    "0bbb45a3365852604aef28b538a8f066f4ccaa85",
);
pub const VAD: (&str, &str) = (
    "silero-vad-onnx",
    "b3e3ee3cce4c11ceb63b1a0b229d916069c1ddf6",
);

pub fn cache((repo, rev): (&str, &str)) -> Result<PathBuf> {
    let home = env::var_os("HF_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::home_dir().map(|p| p.join(".cache/huggingface")));
    let hub = env::var_os("HF_HUB_CACHE")
        .or_else(|| env::var_os("HUGGINGFACE_HUB_CACHE"))
        .map(PathBuf::from)
        .or_else(|| home.map(|p| p.join("hub")))
        .context("No Hugging Face cache directory")?;
    Ok(hub.join(format!("models--istupakov--{repo}/snapshots/{rev}")))
}
fn file(model: (&str, &str), name: &str) -> Result<PathBuf> {
    let dir = cache(model)?;
    let path = dir.join(name);
    if !path.is_file() {
        ensure!(
            env::var_os("HF_HUB_OFFLINE").is_none(),
            "Missing offline model {}",
            path.display()
        );
        fs::create_dir_all(&dir)?;
        let mut tmp = tempfile::NamedTempFile::new_in(&dir)?;
        let url = format!(
            "https://huggingface.co/istupakov/{}/resolve/{}/{name}",
            model.0, model.1
        );
        let mut response = ureq::get(url).call()?;
        let size = std::io::copy(&mut response.body_mut().as_reader(), &mut tmp)?;
        ensure!(size > 0, "Empty download: {name}");
        if let Err(e) = tmp.persist_noclobber(&path) {
            if !path.is_file() {
                return Err(e.into());
            }
        }
    }
    Ok(path)
}
pub fn dll() -> Result<PathBuf> {
    Ok(match env::var_os("ORT_DYLIB_PATH") {
        Some(p) => PathBuf::from(p),
        None => env::current_exe()?.with_file_name("onnxruntime.dll"),
    })
}
fn session(
    env: &ort::environment::Environment,
    model: (&str, &str),
    name: &str,
    threads: usize,
) -> Result<Session> {
    let path = file(model, name)?;
    let mut builder = Session::builder(env)?
        .with_intra_threads(threads)
        .map_err(ort::Error::<()>::from)?
        .with_execution_providers([ort::ep::CPU::default().with_arena_allocator(false).build()])
        .map_err(ort::Error::<()>::from)?
        .with_config_entry("session.intra_op.allow_spinning", "0")
        .map_err(ort::Error::<()>::from)?
        .with_log_level(ort::logging::LogLevel::Error)
        .map_err(ort::Error::<()>::from)?;
    Ok(builder.commit_from_file(path)?)
}

pub struct Model {
    env: ort::environment::Environment,
    encoder: Session,
    decoder: Session,
    vocab: Vec<String>,
    pub vad: Option<Session>,
}
fn argmax(x: &[f32]) -> usize {
    (1..x.len()).fold(0, |a, b| if x[b] > x[a] { b } else { a })
}
impl Model {
    pub fn load(name: &str, q: &str, threads: usize) -> Result<Self> {
        ensure!(
            name == MODEL || name == "istupakov/parakeet-tdt-0.6b-v2-onnx",
            "Unsupported STT model: {name}"
        );
        let suffix = match q {
            "int8" => ".int8",
            "" => "",
            _ => anyhow::bail!("Unsupported quantization: {q}"),
        };
        let env = ort::init_from(dll()?)?.with_telemetry(false).build()?;
        let mut vocab = Vec::new();
        for line in fs::read_to_string(file(ASR, "vocab.txt")?)?.lines() {
            let (token, id) = line.rsplit_once(' ').context("Invalid vocabulary")?;
            ensure!(
                id.parse::<usize>()? == vocab.len(),
                "Unexpected token index"
            );
            vocab.push(token.replace('▁', " "));
        }
        ensure!(
            vocab.len() == 1025 && vocab[1024] == "<blk>",
            "Invalid Parakeet vocabulary"
        );
        let mut model = Self {
            encoder: session(&env, ASR, &format!("encoder-model{suffix}.onnx"), threads)?,
            decoder: session(
                &env,
                ASR,
                &format!("decoder_joint-model{suffix}.onnx"),
                threads,
            )?,
            vocab,
            vad: None,
            env,
        };
        model.run(&[0.; 8000])?;
        Ok(model)
    }
    pub fn boundaries(&mut self, x: &[f32]) -> Result<Vec<(usize, usize)>> {
        if self.vad.is_none() {
            self.vad = Some(session(&self.env, VAD, "silero_vad.onnx", 1)?)
        }
        crate::vad::boundaries(self.vad.as_mut().unwrap(), x)
    }
    pub fn run(&mut self, x: &[f32]) -> Result<String> {
        let n = x.len() / 160;
        let f = features(x);
        let encoded = self.encoder.run(ort::inputs![
            "audio_signal"=>TensorRef::from_array_view(([1,128,n+1],f.as_slice()))?,
            "length"=>TensorRef::from_array_view(([1],&[n as i64][..]))?
        ])?;
        let (shape, data) = encoded["outputs"].try_extract_tensor::<f32>()?;
        let len = encoded["encoded_lengths"].try_extract_tensor::<i64>()?.1[0] as usize;
        let stride = shape[2] as usize;
        ensure!(
            len <= stride && data.len() == 1024 * stride,
            "Unexpected encoder shape"
        );
        let mut frame = [0f32; 1024];
        let mut h = [0f32; 1280];
        let mut c = h;
        let (mut t, mut emitted, mut prev) = (0, 0, 1024i32);
        let mut text = String::new();
        while t < len {
            for (i, v) in frame.iter_mut().enumerate() {
                *v = data[i * stride + t];
            }
            let output = self.decoder.run(ort::inputs![
                "encoder_outputs"=>TensorRef::from_array_view(([1,1024,1],&frame[..]))?,
                "targets"=>TensorRef::from_array_view(([1,1],&[prev][..]))?,
                "target_length"=>TensorRef::from_array_view(([1],&[1i32][..]))?,
                "input_states_1"=>TensorRef::from_array_view(([2,1,640],&h[..]))?,
                "input_states_2"=>TensorRef::from_array_view(([2,1,640],&c[..]))?
            ])?;
            let logits = output["outputs"].try_extract_tensor::<f32>()?.1;
            let token = argmax(&logits[..1025]);
            let step = argmax(&logits[1025..]);
            if token != 1024 {
                prev = token as i32;
                text.push_str(&self.vocab[token]);
                h.copy_from_slice(output["output_states_1"].try_extract_tensor::<f32>()?.1);
                c.copy_from_slice(output["output_states_2"].try_extract_tensor::<f32>()?.1);
                emitted += 1;
            }
            if step > 0 || token == 1024 || emitted == 10 {
                t += step.max(1);
                emitted = 0;
            }
        }
        Ok(fix_spacing(&text))
    }
}
