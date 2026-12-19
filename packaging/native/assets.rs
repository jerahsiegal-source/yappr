use anyhow::{ensure, Context, Result};
use sha2::{Digest, Sha256};
use std::{
    env,
    fs::{self, File},
    io::{self, Read},
    path::Path,
    time::Duration,
};
fn download(raw: &str, meta: bool) -> Result<Box<dyn Read>> {
    let url = url::Url::parse(raw)?;
    if (env::var_os("YAPPR_UPDATE_RELEASES_URL").is_some()
        || env::var_os("MURMUR_UPDATE_RELEASES_URL").is_some())
        && url.scheme() == "file"
    {
        return Ok(Box::new(File::open(
            url.to_file_path().ok().context("invalid fixture URL")?,
        )?));
    }
    ensure!(url.scheme() == "https", "HTTPS required");
    fetch(raw, meta, true)
}
fn fetch(raw: &str, meta: bool, https_only: bool) -> Result<Box<dyn Read>> {
    let agent = ureq::AgentBuilder::new()
        .https_only(https_only)
        .timeout(Duration::from_secs(if meta { 15 } else { 900 }))
        .user_agent("Yappr-updater")
        .build();
    match agent.get(raw).call() {
        Ok(r) => Ok(r.into_reader()),
        Err(ureq::Error::Status(404, _)) if meta => Ok(Box::new(&b"null"[..])),
        Err(e) => Err(e.into()),
    }
}
fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    if let [url] = args.as_slice() {
        io::copy(&mut download(url, true)?.take(4 << 20), &mut io::stdout())?;
        return Ok(());
    }
    ensure!(matches!(args.len(), 2 | 4), "missing paths");
    let work = Path::new(&args[0]);
    let dir = Path::new(&args[1]);
    let name = "yappr-windows-x64.zip";
    for (url, file) in args[2..].iter().zip([name, "yappr-windows-x64.zip.sha256"]) {
        io::copy(
            &mut download(url, false)?,
            &mut File::create_new(work.join(file))?,
        )?;
    }
    let mut file = File::open(work.join(name))?;
    let mut hash = Sha256::new();
    io::copy(&mut file, &mut hash)?;
    let side = fs::read_to_string(work.join(format!("{name}.sha256")))?;
    ensure!(
        side.split_whitespace()
            .next()
            .is_some_and(|s| s.eq_ignore_ascii_case(&format!("{:x}", hash.finalize()))),
        "SHA-256 mismatch"
    );
    let mut archive = zip::ZipArchive::new(file)?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let path = dir.join(entry.enclosed_name().context("unsafe zip entry")?);
        ensure!(
            !entry.is_symlink() && !entry.name().contains(':'),
            "unsafe zip entry"
        );
        if entry.is_dir() {
            fs::create_dir_all(path)?
        } else {
            fs::create_dir_all(path.parent().context("missing parent")?)?;
            io::copy(&mut entry, &mut File::create_new(path)?)?;
        }
    }
    for file in ["launcher.exe", "yappr.exe"] {
        ensure!(dir.join(file).is_file(), "missing {file}")
    }
    Ok(())
}

#[test]
fn fixes2_release_404() -> Result<()> {
    use std::io::{BufRead, BufReader, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    let url = format!("http://{}/latest", listener.local_addr()?);
    assert!(download(&url, true).is_err());
    let thread = std::thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        let headers = BufReader::new(&s)
            .lines()
            .map_while(Result::ok)
            .take_while(|l| !l.is_empty())
            .collect::<Vec<_>>();
        s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .unwrap();
        assert!(headers
            .iter()
            .any(|h| h.eq_ignore_ascii_case("User-Agent: Yappr-updater")));
    });
    let mut body = String::new();
    fetch(&url, true, false)?.read_to_string(&mut body)?;
    thread.join().unwrap();
    assert_eq!(body, "null");
    Ok(())
}
