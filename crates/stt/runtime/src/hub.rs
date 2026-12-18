use anyhow::{ensure, Context, Result};
use std::{env, fs, path::PathBuf};
pub fn cache((repo, rev): (&str, &str)) -> Result<PathBuf> {
    let home = env::var_os("HF_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::home_dir().map(|p| p.join(".cache/huggingface")));
    let hub = env::var_os("HF_HUB_CACHE")
        .or_else(|| env::var_os("HUGGINGFACE_HUB_CACHE"))
        .map(PathBuf::from)
        .or_else(|| home.map(|p| p.join("hub")))
        .context("No Hugging Face cache directory")?;
    let repo = repo.replace("/", "--");
    Ok(hub.join(format!("models--{repo}/snapshots/{rev}")))
}
pub fn file(model: (&str, &str), name: &str) -> Result<PathBuf> {
    let dir = cache(model)?;
    let path = dir.join(name);
    if !path.is_file() {
        ensure!(
            env::var_os("HF_HUB_OFFLINE").is_none(),
            "Missing offline model {}",
            path.display()
        );
        fs::create_dir_all(path.parent().unwrap())?;
        let mut tmp = tempfile::NamedTempFile::new_in(&dir)?;
        let url = format!(
            "https://huggingface.co/{}/resolve/{}/{name}",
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
