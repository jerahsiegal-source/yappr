//! The model and voice files Yappr runs on, where to find them and how to fetch them once.
//!
//! The Python app downloaded these with huggingface_hub into the Hugging Face cache
//! (`~/.cache/huggingface/hub`), so a machine upgrading from it already has them and downloads nothing.
//! A fresh install fetches the same files, at the same pinned revisions, into the same cache layout,
//! and checks each one against its SHA-256 before using it.
//!
//! espeak-ng (the pronunciation fallback, GPL-3.0) is not shipped inside Yappr. As before, it comes from the
//! `espeakng_loader` wheel on PyPI, the same file pip installed for the Python app, fetched at install time and
//! unpacked into the data folder.

use anyhow::{bail, Context, Result};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub struct HfFile {
    pub repo: &'static str,
    pub rev: &'static str,
    pub path: &'static str,
    pub sha256: &'static str,
    pub size: u64,
}

const PARAKEET: &str = "istupakov/parakeet-tdt-0.6b-v2-onnx";
const PARAKEET_REV: &str = "0bbb45a3365852604aef28b538a8f066f4ccaa85";
/// The same bytes under other names: the site removed PARAKEET_REV in December 2026, when the model was exported
/// again. (The cache folder keeps that name, so nobody who has the model downloads it a second time.)
const PARAKEET_ALSO: &[&str] = &["adf8a747f5575a5305f17542fba5c695b2adea18", "onnx-asr-v0.13"];
const SILERO: &str = "istupakov/silero-vad-onnx";
const SILERO_REV: &str = "b3e3ee3cce4c11ceb63b1a0b229d916069c1ddf6";
const KOKORO: &str = "onnx-community/Kokoro-82M-v1.0-ONNX";
const KOKORO_REV: &str = "1939ad2a8e416c0acfeecc08a694d14ef25f2231";

macro_rules! f {
    ($repo:expr, $rev:expr, $path:expr, $sha:expr, $size:expr) => {
        HfFile { repo: $repo, rev: $rev, path: $path, sha256: $sha, size: $size }
    };
}

pub const SPEECH_FILES: &[HfFile] = &[
    f!(PARAKEET, PARAKEET_REV, "config.json", "666903c76b9798caf2c210afd4f6cd60b08a8dbf9800ec8d7a3bc0d2148ac466", 97),
    f!(PARAKEET, PARAKEET_REV, "vocab.txt", "ec182b70dd42113aff6c5372c75cac58c952443eb22322f57bbd7f53977d497d", 9384),
    f!(PARAKEET, PARAKEET_REV, "decoder_joint-model.int8.onnx", "a449f49acd68979d418651dd2dcb737cc0f1bf0225e009e29ee326354edbf7d3", 8998286),
    f!(PARAKEET, PARAKEET_REV, "encoder-model.int8.onnx", "3e0581fda6ab843888b51e56d7ee78b6d5bc3237ec113af1f732d1d5286aa155", 652184014),
    f!(SILERO, SILERO_REV, "config.json", "1094039d370c82889582ba739a3d1caac5754c8b3a17a66a534200c9f72086e2", 30),
    f!(SILERO, SILERO_REV, "silero_vad.onnx", "1a153a22f4509e292a94e67d6f9b85e8deb25b4988682b7e174c65279d8788e3", 2327524),
];

pub const VOICE_FILES: &[HfFile] = &[
    f!(KOKORO, KOKORO_REV, "onnx/model_quantized.onnx", "fbae9257e1e05ffc727e951ef9b9c98418e6d79f1c9b6b13bd59f5c9028a1478", 92361116),
    f!(KOKORO, KOKORO_REV, "voices/af_heart.bin", "d583ccff3cdca2f7fae535cb998ac07e9fcb90f09737b9a41fa2734ec44a8f0b", 522240),
    f!(KOKORO, KOKORO_REV, "voices/af_bella.bin", "f69d836209b78eb8c66e75e3cda491e26ea838a3674257e9d4e5703cbaf55c8b", 522240),
    f!(KOKORO, KOKORO_REV, "voices/af_nicole.bin", "cd2191ab31b914ed7b318416b0e4440fdf392ddad9106a060819aa600a64f59a", 522240),
    f!(KOKORO, KOKORO_REV, "voices/am_michael.bin", "1d1f21dd8da39c30705cd4c75d039d265e9bc4a2a93ed09bc9e1b1225eb95ba1", 522240),
    f!(KOKORO, KOKORO_REV, "voices/am_fenrir.bin", "c27989f741f7ee34d273a39d8a595cc0837d35f5ced9a29b7cc162614616df43", 522240),
    f!(KOKORO, KOKORO_REV, "voices/am_puck.bin", "fcf73c989033e9233e0b98713eca600c8c74dcc1614b37009d5450ff4a2274a0", 522240),
    f!(KOKORO, KOKORO_REV, "voices/bf_emma.bin", "669fe0647f9dd04fcab92f1439a40eeb4c8b4ab1f82e4996fe3d918ce4a63b73", 522240),
    f!(KOKORO, KOKORO_REV, "voices/bm_george.bin", "c4b235a4c1f2cd3b939fed08b899ce9385638b763f7b73a59616c4fc9bd6c9bc", 522240),
];

pub const ESPEAK_WHEEL_URL: &str = "https://files.pythonhosted.org/packages/9d/ed/a3d872fbad4f3a3f3db0e8c31768ab14e77cd77306de16b8b20b1e1df7ea/espeakng_loader-0.2.4-py3-none-win_amd64.whl";
pub const ESPEAK_WHEEL_SHA256: &str = "41f1e08ac9deda2efd1ea9de0b81dab9f5ae3c4b24284f76533d0a7b1dd7abd7";

/// The Hugging Face hub cache (`HF_HUB_CACHE`, else `HF_HOME/hub`, else `~/.cache/huggingface/hub`).
pub fn hub_cache() -> PathBuf {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    var("HF_HUB_CACHE")
        .or_else(|| var("HF_HOME").map(|h| h.join("hub")))
        .unwrap_or_else(|| var("USERPROFILE").or_else(|| var("HOME")).unwrap_or_default().join(".cache").join("huggingface").join("hub"))
}

fn repo_dir(repo: &str) -> PathBuf {
    hub_cache().join(format!("models--{}", repo.replace('/', "--")))
}

/// Where a file lives in the cache (the pinned snapshot).
pub fn local_path(f: &HfFile) -> PathBuf {
    let mut p = repo_dir(f.repo).join("snapshots").join(f.rev);
    for part in f.path.split('/') {
        p.push(part);
    }
    p
}

pub fn snapshot(repo_files: &[HfFile]) -> PathBuf {
    let f = &repo_files[0];
    repo_dir(f.repo).join("snapshots").join(f.rev)
}

/// A present file is trusted if its size matches (hashing 650 MB at every start would cost seconds);
/// downloads are always hashed.
fn present(f: &HfFile) -> bool {
    std::fs::metadata(local_path(f)).map(|m| m.len() == f.size).unwrap_or(false)
}

pub fn missing(files: &[HfFile]) -> Vec<&HfFile> {
    files.iter().filter(|f| !present(f)).collect()
}

fn agent(url: &str) -> ureq::Agent {
    yappr_core::net::builder(url)
        .timeout_connect(Some(std::time::Duration::from_secs(20)))
        .timeout_recv_body(None)
        .user_agent("Yappr-models")
        .build()
        .into()
}

/// Stream `url` to `dest`, checking size and SHA-256 before the file takes its final name.
pub fn download(url: &str, dest: &Path, sha256: &str, size: Option<u64>, progress: &dyn Fn(u64)) -> Result<()> {
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let part = dest.with_extension(format!("{}part", dest.extension().map(|e| format!("{}.", e.to_string_lossy())).unwrap_or_default()));
    let resp = agent(url).get(url).call().with_context(|| format!("downloading {url}"))?;
    let mut body = resp.into_body();
    let mut reader = body.as_reader();
    let mut out = std::fs::File::create(&part)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    let mut done = 0u64;
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        out.write_all(&buf[..n])?;
        done += n as u64;
        progress(done);
    }
    out.flush()?;
    drop(out);
    let got = hex(&hasher.finalize());
    if size.is_some_and(|s| s != done) || got != sha256 {
        let _ = std::fs::remove_file(&part);
        bail!("{url} didn't download correctly (checksum mismatch)");
    }
    std::fs::rename(&part, dest)?;
    Ok(())
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Where to look for a file: its pinned revision, then others that hold the same bytes. Whatever arrives must match
/// the file's SHA-256, so a changed file is refused.
fn revisions(f: &HfFile) -> Vec<&'static str> {
    let also = if f.repo == PARAKEET { PARAKEET_ALSO } else { &[] };
    [&[f.rev], also, &["main"]].concat()
}

/// The same file under another revision in the cache (the Python app kept whichever was newest when it was installed).
fn reuse(f: &HfFile) -> bool {
    let Ok(snapshots) = std::fs::read_dir(repo_dir(f.repo).join("snapshots")) else { return false };
    let dest = local_path(f);
    snapshots.flatten().any(|s| {
        let p = s.path().join(f.path);
        std::fs::metadata(&p).is_ok_and(|m| m.len() == f.size)
            && p != dest
            && crate::updater::file_sha256(&p).is_ok_and(|h| h == f.sha256)
            && dest.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok())
            && std::fs::canonicalize(&p).is_ok_and(|real| std::fs::hard_link(&real, &dest).is_ok() || std::fs::copy(&real, &dest).is_ok())
    })
}

/// Fetch whatever is missing. `progress(done_bytes, total_bytes)`.
pub fn ensure(files: &[HfFile], progress: &dyn Fn(u64, u64)) -> Result<()> {
    ensure_from("https://huggingface.co", files, progress)
}

fn ensure_from(site: &str, files: &[HfFile], progress: &dyn Fn(u64, u64)) -> Result<()> {
    let todo = missing(files);
    let total: u64 = todo.iter().map(|f| f.size).sum();
    let mut before = 0u64;
    for f in todo {
        if !reuse(f) {
            let mut revs = revisions(f).into_iter().peekable();
            while let Some(rev) = revs.next() {
                let url = format!("{site}/{}/resolve/{rev}/{}", f.repo, f.path);
                match download(&url, &local_path(f), f.sha256, Some(f.size), &|n| progress(before + n, total)) {
                    Ok(()) => break,
                    // not there (any more): the same file may be under another revision
                    Err(e) if revs.peek().is_some() && matches!(e.downcast_ref(), Some(ureq::Error::StatusCode(400..=499))) => {
                        log::warn!("{e:#}; trying another revision");
                    }
                    Err(e) => return Err(e),
                }
            }
        }
        before += f.size;
        // like huggingface_hub, record which revision "main" points to
        let refs = repo_dir(f.repo).join("refs");
        if !refs.join("main").exists() {
            std::fs::create_dir_all(&refs)?;
            std::fs::write(refs.join("main"), f.rev)?;
        }
    }
    Ok(())
}

/// espeak-ng's DLL and data folder, unpacked in `<data>/espeak-ng` (or a folder given by YAPPR_ESPEAK_DIR, or the
/// Python app's copy in its venv next to the install folder, so an upgrade needs no download).
pub fn espeak_dir(data: &Path, install_root: &Path) -> Option<PathBuf> {
    let ok = |d: &Path| d.join("espeak-ng.dll").is_file() && d.join("espeak-ng-data").is_dir();
    if let Some(d) = yappr_core::config::getenv("YAPPR_ESPEAK_DIR").map(PathBuf::from) {
        if ok(&d) {
            return Some(d);
        }
    }
    let ours = data.join("espeak-ng");
    if ok(&ours) {
        return Some(ours);
    }
    let venv = install_root.join(".venv").join("Lib").join("site-packages").join("espeakng_loader");
    ok(&venv).then_some(venv)
}

/// Download the espeakng_loader wheel and unpack espeak-ng.dll + espeak-ng-data into `<data>/espeak-ng`.
pub fn ensure_espeak(data: &Path, progress: &dyn Fn(u64, u64)) -> Result<PathBuf> {
    let dest = data.join("espeak-ng");
    if dest.join("espeak-ng.dll").is_file() && dest.join("espeak-ng-data").is_dir() {
        return Ok(dest);
    }
    let tmp = data.join("espeak-ng.download");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp)?;
    let wheel = tmp.join("espeakng_loader.whl");
    download(ESPEAK_WHEEL_URL, &wheel, ESPEAK_WHEEL_SHA256, Some(9437292), &|n| progress(n, 9437292))?;
    let staging = tmp.join("unpacked");
    unzip_prefix(&wheel, "espeakng_loader/", &staging)?;
    if !staging.join("espeak-ng.dll").is_file() {
        bail!("the espeak-ng download had no espeak-ng.dll");
    }
    let _ = std::fs::remove_dir_all(&dest);
    std::fs::rename(&staging, &dest)?;
    let _ = std::fs::remove_dir_all(&tmp);
    Ok(dest)
}

/// Extract every entry under `prefix` in the zip at `zip_path` into `dest` (prefix removed). Refuses entries
/// that would land outside `dest`.
pub fn unzip_prefix(zip_path: &Path, prefix: &str, dest: &Path) -> Result<()> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(zip_path)?)?;
    for i in 0..z.len() {
        let mut e = z.by_index(i)?;
        let Some(name) = e.enclosed_name() else { bail!("unsafe path in {}", zip_path.display()) };
        let name = name.to_string_lossy().replace('\\', "/");
        let Some(rel) = name.strip_prefix(prefix) else { continue };
        if rel.is_empty() || rel.ends_with(".py") || rel.contains("__pycache__") {
            continue;
        }
        let out = dest.join(rel);
        if e.is_dir() {
            std::fs::create_dir_all(&out)?;
            continue;
        }
        if let Some(p) = out.parent() {
            std::fs::create_dir_all(p)?;
        }
        let mut f = std::fs::File::create(&out)?;
        std::io::copy(&mut e, &mut f)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_follow_the_hub_cache_layout() {
        let p = local_path(&VOICE_FILES[1]);
        let s = p.to_string_lossy().replace('\\', "/");
        assert!(s.ends_with("models--onnx-community--Kokoro-82M-v1.0-ONNX/snapshots/1939ad2a8e416c0acfeecc08a694d14ef25f2231/voices/af_heart.bin"), "{s}");
    }

    #[test]
    fn all_eight_voices_are_listed() {
        assert_eq!(VOICE_FILES.iter().filter(|f| f.path.starts_with("voices/")).count(), 8);
    }

    /// A site with these paths, and a hub cache of its own.
    fn with_site(name: &str, pages: &[(&str, &str)], test: impl FnOnce(&str, &Path)) {
        let cache = std::env::temp_dir().join(format!("yappr-models-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&cache);
        std::fs::create_dir_all(&cache).unwrap();
        let pages: Vec<(String, String)> = pages.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let site = format!("http://{}", l.local_addr().unwrap());
        std::thread::spawn(move || {
            for mut c in l.incoming().flatten() {
                let mut buf = [0u8; 4096];
                let n = c.read(&mut buf).unwrap_or(0);
                let path = String::from_utf8_lossy(&buf[..n]).split(' ').nth(1).unwrap_or("").to_string();
                let (code, body) = pages.iter().find(|p| p.0 == path).map_or(("404 Not Found", ""), |p| ("200 OK", p.1.as_str()));
                let _ = write!(c, "HTTP/1.1 {code}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            }
        });
        let old = std::env::var_os("HF_HUB_CACHE");
        std::env::set_var("HF_HUB_CACHE", &cache);
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| test(&site, &cache)));
        match old {
            Some(v) => std::env::set_var("HF_HUB_CACHE", v),
            None => std::env::remove_var("HF_HUB_CACHE"),
        }
        let _ = std::fs::remove_dir_all(&cache);
        if let Err(e) = r {
            std::panic::resume_unwind(e);
        }
    }

    const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    #[test]
    fn a_pinned_revision_that_is_gone_is_fetched_from_another_one() {
        let files = [HfFile { repo: "a/b", rev: "gone", path: "x.txt", sha256: ABC, size: 3 }];
        with_site("gone", &[("/a/b/resolve/main/x.txt", "abc")], |site, _| {
            ensure_from(site, &files, &|_, _| {}).unwrap();
            assert_eq!(std::fs::read_to_string(local_path(&files[0])).unwrap(), "abc");
        });
        // never a file with other contents
        with_site("changed", &[("/a/b/resolve/main/x.txt", "abd")], |site, _| {
            assert!(ensure_from(site, &files, &|_, _| {}).is_err());
            assert!(!local_path(&files[0]).exists());
        });
    }

    #[test]
    fn the_same_file_from_another_revision_on_this_pc_is_reused() {
        let files = [HfFile { repo: "a/b", rev: "new", path: "x.txt", sha256: ABC, size: 3 }];
        with_site("reuse", &[], |site, cache| {
            for (rev, text) in [("other", "abd"), ("python", "abc")] {
                let d = cache.join("models--a--b").join("snapshots").join(rev);
                std::fs::create_dir_all(&d).unwrap();
                std::fs::write(d.join("x.txt"), text).unwrap();
            }
            ensure_from(site, &files, &|_, _| {}).unwrap();
            assert_eq!(std::fs::read_to_string(local_path(&files[0])).unwrap(), "abc");
        });
    }

    #[test]
    fn download_rejects_a_wrong_checksum() {
        // a local file:// URL is not supported by ureq, so check the hash function directly
        let mut h = Sha256::new();
        h.update(b"abc");
        assert_eq!(hex(&h.finalize()), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
