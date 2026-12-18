use super::*;
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};
use windows_sys::Win32::{
    Foundation::{CloseHandle, WAIT_OBJECT_0},
    System::Threading::{
        OpenMutexW, OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE,
        SYNCHRONIZATION_SYNCHRONIZE,
    },
};

fn version_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
}
fn reparse(path: &Path) -> io::Result<bool> {
    use std::os::windows::fs::MetadataExt;
    Ok(fs::symlink_metadata(path)?.file_attributes() & 0x400 != 0)
}
fn unused_tree(path: &Path) -> io::Result<bool> {
    use std::os::windows::fs::OpenOptionsExt;
    if reparse(path)? {
        return Ok(false);
    }
    for entry in fs::read_dir(path)? {
        let p = entry?.path();
        if reparse(&p)? {
            return Ok(false);
        }
        if p.is_dir() {
            if !unused_tree(&p)? {
                return Ok(false);
            }
        } else {
            fs::OpenOptions::new().write(true).share_mode(0).open(&p)?;
        }
    }
    Ok(true)
}
fn read(path: impl AsRef<Path>) -> String {
    fs::read_to_string(path)
        .unwrap_or_default()
        .trim()
        .to_owned()
}
pub(super) fn atomic(path: &Path, data: &str) -> Result<()> {
    let temp = path.with_extension(format!("{:032x}.tmp", rand::random::<u128>()));
    fs::write(&temp, data)?;
    fs::rename(temp, path)?;
    Ok(())
}
fn command(name: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut cmd = Command::new(name);
    cmd.creation_flags(0x08000000)
        .stdin(Stdio::null())
        .env("GIT_TERMINAL_PROMPT", "0");
    cmd
}
fn output(cmd: &mut Command) -> Result<String> {
    let out = cmd.output()?;
    ensure!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}
fn git(dir: &str, args: &[&str]) -> Result<String> {
    output(command("git.exe").args(["-C", dir]).args(args))
}
fn field<'a>(p: &'a Value, key: &str) -> &'a str {
    p[key].as_str().unwrap_or_default()
}
pub(super) fn version(v: &str) -> Vec<u64> {
    v.trim_start_matches(['v', 'V'])
        .split('.')
        .map(|n| {
            n.chars()
                .take_while(char::is_ascii_digit)
                .collect::<String>()
                .parse()
                .unwrap_or_default()
        })
        .collect()
}
pub(super) fn notes(body: &str) -> String {
    let s = body
        .lines()
        .map(|s| s.trim().trim_start_matches(['-', '*', '•', ' ']).trim())
        .filter(|s| !s.is_empty() && !s.starts_with('#'))
        .collect::<Vec<_>>()
        .join("; ");
    if s.chars().count() > 160 {
        format!(
            "{}…",
            s.chars()
                .take(159)
                .collect::<String>()
                .trim_end_matches([';', ',', ' '])
        )
    } else {
        s
    }
}
fn unchanged(p: &Value) -> Result<()> {
    let src = field(p, "clone");
    let head = field(p, "head");
    let branch = field(p, "branch");
    if !head.is_empty() {
        ensure!(
            git(src, &["rev-parse", "HEAD"])? == head,
            "folder changed since check"
        );
        ensure!(
            git(src, &["branch", "--show-current"])? == branch,
            "branch changed since check"
        );
        ensure!(
            git(src, &["status", "--porcelain", "--untracked-files=no"])?.is_empty(),
            "this copy has local edits"
        );
        ensure!(
            branch.is_empty() || branch == "main",
            "this copy is on the branch {branch}"
        );
        ensure!(
            git(
                src,
                &["merge-base", "--is-ancestor", head, field(p, "commit")]
            )
            .is_ok(),
            "this copy has changes of its own"
        );
    }
    Ok(())
}
fn assets() -> Result<Command> {
    #[cfg(test)]
    if let Some(tool) = env::var_os("YAPPR_TEST_ASSETS") {
        return Ok(command(tool));
    }
    Ok(command(
        env::current_exe()?.with_file_name("update-assets.exe"),
    ))
}
impl Worker {
    fn validate(&self, p: &Value) -> Result<()> {
        ensure!(
            read(self.root.join("current.txt")) == field(p, "old"),
            "install changed since check"
        );
        ensure!(
            read(self.root.join(".yappr-update")) == field(p, "channel"),
            "channel changed since check"
        );
        unchanged(p)
    }
    pub(super) fn bad(&self) -> Vec<String> {
        serde_json::from_str(&read(self.state().join("bad-versions.json"))).unwrap_or_default()
    }
    pub(super) fn check(&self) -> Result<String> {
        let channel = read(self.root.join(".yappr-update"));
        if channel == "off" {
            return Ok("off".into());
        }
        let rel = if channel == "main" {
            Value::Null
        } else {
            let url =
                yappr_core::config::getenv("YAPPR_UPDATE_RELEASES_URL").unwrap_or_else(|| {
                    "https://api.github.com/repos/jerahsiegal-source/yappr/releases/latest".into()
                });
            serde_json::from_str(&output(assets()?.arg(url))?)?
        };
        self.find(
            &channel,
            rel,
            &yappr_core::config::getenv("YAPPR_UPDATE_URL")
                .unwrap_or_else(|| "https://github.com/jerahsiegal-source/yappr.git".into()),
        )
    }
    pub(super) fn find(&self, channel: &str, rel: Value, url: &str) -> Result<String> {
        let old = read(self.root.join("current.txt"));
        let src = read(self.root.join("source.txt"));
        let main = channel == "main";
        let link = rel["html_url"]
            .as_str()
            .unwrap_or("https://github.com/jerahsiegal-source/yappr/releases");
        let mut target = field(&rel, "tag_name").to_owned();
        let mut label = target.chars().skip(1).collect::<String>();
        let mut summary = notes(field(&rel, "body"));
        if !main {
            let cur = read(self.root.join("versions").join(&old).join("tag"));
            if !target.starts_with('v')
                || !target.as_bytes().get(1).is_some_and(u8::is_ascii_digit)
                || !target
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b".+-".contains(&b))
                || version(&target)
                    <= version(if cur.is_empty() {
                        env!("CARGO_PKG_VERSION")
                    } else {
                        &cur
                    })
            {
                return Ok("current".into());
            }
        }
        let mut p =
            json!({"old":old,"channel":channel,"clone":src,"wait_pid":process::id(),"release":rel});
        if !src.is_empty()
            && Path::new(&src).join(".git").exists()
            && command("git.exe").arg("--version").output().is_ok()
        {
            let head = git(&src, &["rev-parse", "HEAD"])?;
            let branch = git(&src, &["branch", "--show-current"])?;
            let reference = if main {
                "refs/heads/main".into()
            } else {
                format!("refs/tags/{target}")
            };
            git(
                &src,
                &[
                    "fetch",
                    "--quiet",
                    "--no-tags",
                    "--",
                    url,
                    &format!("+{reference}:refs/yappr-update/candidate"),
                ],
            )?;
            let commit = git(&src, &["rev-parse", "refs/yappr-update/candidate^{commit}"])?;
            if (main || commit != head)
                && git(&src, &["merge-base", "--is-ancestor", &commit, &head]).is_ok()
            {
                return Ok("current".into());
            }
            if main {
                target = commit.clone();
                label = format!("main {}", &commit[..7]);
                summary = notes(&git(
                    &src,
                    &[
                        "log",
                        "--no-merges",
                        "--format=%s",
                        "-n",
                        "3",
                        &format!("{head}..{commit}"),
                    ],
                )?);
            }
            p["commit"] = json!(commit);
            p["branch"] = json!(branch);
            p["head"] = json!(head);
        } else if main {
            return Ok(format!(
                "notify|main|this copy was downloaded without git|{link}"
            ));
        }
        if self.bad().contains(&target) {
            return Ok(format!(
                "current|{label} didn't work here before; waiting for the next one"
            ));
        }
        let problem = if old.is_empty() && p["head"].is_null() {
            Some("this copy was downloaded without git".into())
        } else if old.is_empty() || !matches!(channel, "main" | "releases") {
            Some("this copy isn't set up for automatic updates (run install.ps1 once)".into())
        } else if main && command("cargo.exe").arg("--version").output().is_err() {
            Some("this copy cannot build updates because Cargo is unavailable".into())
        } else {
            self.validate(&p).err().map(|e| e.to_string())
        };
        if let Some(why) = problem {
            return Ok(format!("notify|{label}|{why}|{link}"));
        }
        p["target"] = json!(target);
        p["label"] = json!(label);
        p["notes"] = json!(summary);
        atomic(&self.plan, &p.to_string())?;
        Ok(format!("ready|{label}"))
    }
    pub(super) fn plan(&self) -> Result<Value> {
        Ok(serde_json::from_slice(&fs::read(&self.plan)?)?)
    }
    pub(super) fn stage(&self) -> Result<()> {
        let mut p = self.plan()?;
        self.validate(&p)?;
        let id = format!("{:032x}", rand::random::<u128>());
        let work = self.root.join("staging").join(&id);
        let dir = self.root.join("versions").join(&id);
        fs::create_dir_all(&work)?;
        let result = (|| -> Result<()> {
            let mut tool = assets()?;
            tool.arg(&work).arg(&dir);
            if p["channel"] == "main" {
                let src = work.join("src");
                output(
                    command("git.exe")
                        .args([
                            "clone",
                            "--quiet",
                            "--no-checkout",
                            "--local",
                            "--",
                            field(&p, "clone"),
                        ])
                        .arg(&src),
                )?;
                git(
                    src.to_str().context("non-Unicode checkout")?,
                    &["checkout", "--quiet", "--detach", field(&p, "commit")],
                )?;
                // PowerShell is confined to the source distribution's build tooling.
                output(
                    command("powershell.exe")
                        .args([
                            "-NoProfile",
                            "-NonInteractive",
                            "-ExecutionPolicy",
                            "Bypass",
                            "-File",
                        ])
                        .arg(src.join("packaging/build.ps1"))
                        .arg("-Output")
                        .arg(&work)
                        .env("CARGO_TARGET_DIR", self.root.join("cargo-target")),
                )?;
            } else {
                for name in ["yappr-windows-x64.zip", "yappr-windows-x64.zip.sha256"] {
                    let mut matches = p["release"]["assets"]
                        .as_array()
                        .context("missing assets")?
                        .iter()
                        .filter(|a| a["name"] == name);
                    let url = matches.next().context("missing asset")?["browser_download_url"]
                        .as_str()
                        .context("missing URL")?;
                    ensure!(matches.next().is_none(), "duplicate asset");
                    tool.arg(url);
                }
            }
            output(&mut tool)?;
            atomic(&dir.join("tag"), field(&p["release"], "tag_name"))?;
            p["new"] = json!(id);
            atomic(&self.plan, &p.to_string())
        })();
        let _ = fs::remove_dir_all(work);
        if result.is_err() {
            let _ = fs::remove_dir_all(dir);
        }
        result
    }

    pub(super) fn running(&self) -> bool {
        if self.mutex.is_empty() {
            return false;
        }
        let name: Vec<_> = self.mutex.encode_utf16().chain([0]).collect();
        unsafe {
            let h = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, name.as_ptr());
            if h.is_null() {
                return io::Error::last_os_error().raw_os_error() != Some(2);
            }
            CloseHandle(h);
            true
        }
    }
    pub(super) fn wait(&self, p: &Value) -> Result<()> {
        let pid = p["wait_pid"].as_u64().context("missing parent")? as u32;
        if pid != 0 {
            unsafe {
                let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
                if h.is_null() {
                    ensure!(
                        io::Error::last_os_error().raw_os_error() == Some(87),
                        "cannot open parent"
                    )
                } else {
                    let status = WaitForSingleObject(h, 180000);
                    CloseHandle(h);
                    ensure!(status == WAIT_OBJECT_0, "Yappr did not exit")
                }
            }
        }
        Ok(())
    }
    pub(super) fn switch(&self, p: &Value) -> Result<()> {
        self.validate(p)?;
        let id = field(p, "new");
        ensure!(version_id(id), "invalid version");
        if p["channel"] == "main" {
            let rev = field(p, "commit");
            git(
                field(p, "clone"),
                &if field(p, "branch").is_empty() {
                    ["checkout", "--quiet", "--detach", rev]
                } else {
                    ["merge", "--quiet", "--ff-only", rev]
                },
            )?;
        }
        if let Err(e) = atomic(&self.root.join("current.txt"), id) {
            self.restore_git(p)?;
            return Err(e);
        }
        Ok(())
    }
    fn restore_git(&self, p: &Value) -> Result<()> {
        if p["channel"] == "main" {
            let mut after = p.clone();
            after["head"] = p["commit"].clone();
            if unchanged(&after).is_ok() {
                let rev = field(p, "head");
                git(
                    field(p, "clone"),
                    &if field(p, "branch").is_empty() {
                        ["checkout", "--quiet", "--detach", rev]
                    } else {
                        ["reset", "--quiet", "--keep", rev]
                    },
                )?;
            }
        }
        Ok(())
    }
    pub(super) fn rollback(&self, p: &Value, why: &str) -> Result<()> {
        let pointer = self.root.join("current.txt");
        let back = read(&pointer) == field(p, "new");
        if back {
            atomic(&pointer, field(p, "old"))?;
        }
        let mut bad = self.bad();
        let target = field(p, "target").to_owned();
        if !bad.contains(&target) {
            bad.push(target)
        }
        let quarantine = atomic(
            &self.state().join("bad-versions.json"),
            &json!(bad).to_string(),
        );
        let status = self.save(p, false, why, false, back);
        if back {
            self.restore_git(p)?
        }
        quarantine.and(status)
    }
    pub(super) fn step(&self, msg: &str) {
        use std::io::Write;
        if let Ok(mut log) = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.state().join("helper.log"))
        {
            let _ = writeln!(log, "{} {msg}", chrono::Local::now());
        }
    }
    pub(super) fn save(
        &self,
        p: &Value,
        ok: bool,
        reason: &str,
        skipped: bool,
        back: bool,
    ) -> Result<()> {
        self.step(&format!(
            "install complete: ok={ok} skipped={skipped} rolled_back={back} reason={reason}"
        ));
        atomic(&self.state().join("last-update.json"),&json!({"ok":ok,"reason":reason,"skipped":skipped,"rolled_back":back,"old":p["old"],"new":p["target"],"label":p["label"],"notes":p["notes"],"at":std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs()}).to_string())
    }
    /// The Python app's helper reports the update that installed this app in the
    /// folder it named after its own checkout.
    fn results(&self) -> Vec<PathBuf> {
        use sha1::{Digest, Sha1};
        let mut dirs = vec![self.state().to_path_buf()];
        let source = read(&self.root.join("source.txt"));
        if let (false, Some(update)) = (source.is_empty(), self.state().parent()) {
            let digest = Sha1::digest(source.to_lowercase().as_bytes());
            dirs.push(update.join(&hex::encode(digest)[..10]));
        }
        dirs.dedup();
        dirs.iter().map(|d| d.join("last-update.json")).collect()
    }
    pub(super) fn result(&self, app: &impl App) {
        for file in self.results() {
            let Ok(r) = serde_json::from_str::<Value>(&read(&file)) else {
                continue;
            };
            if fs::remove_file(file).is_ok() {
                if r["ok"] == true {
                    let notes = field(&r, "notes");
                    app.notify(
                        &format!("Yappr updated to {}", field(&r, "label")),
                        if notes.is_empty() { "Enjoy!" } else { notes },
                    )
                } else if r["skipped"] == true {
                    app.log_update(&format!("update skipped: {}", field(&r, "reason")))
                } else {
                    app.notify(&format!("Yappr couldn't update to {}",field(&r,"label")), if r["rolled_back"]==true {"So it went back to the version you had, which is running now. It will try the next one."}else{"Please run install.ps1 again to repair it."})
                }
            }
        }
    }
    pub(super) fn apply(&self) -> Result<()> {
        let p = self.plan()?;
        self.step("waiting for exit");
        self.wait(&p)?;
        if self.running() {
            return self.save(&p, false, "Yappr already running", true, false);
        }
        self.step("switching version");
        let status = match self.switch(&p) {
            Err(e) => self.save(&p, false, &e.to_string(), true, false),
            Ok(()) => match self.try_new(&self.root.join("versions").join(field(&p, "new"))) {
                Ok(()) => {
                    if let Err(e) = self.maintain(field(&p, "new"), field(&p, "old")) {
                        let _ = fs::write(self.state().join("maintenance.log"), e.to_string());
                    }
                    return self.save(&p, true, "", false, false);
                }
                Err(e) => {
                    self.step(&format!("rolling back: {e}"));
                    self.rollback(&p, &e.to_string())
                }
            },
        };
        // If even the pointer could not be restored, bypass the failed version.
        let old = field(&p, "old");
        let dir = if status.is_err()
            && read(self.root.join("current.txt")) == field(&p, "new")
            && version_id(old)
        {
            self.root.join("versions").join(old)
        } else {
            self.root.clone()
        };
        self.step("relaunching previous version");
        self.relaunch(&dir)?;
        status
    }
    fn maintain(&self, current: &str, previous: &str) -> io::Result<()> {
        let versions = self.root.join("versions");
        if read(self.root.join("current.txt")) != current || reparse(&versions)? {
            return Ok(());
        }
        let source = versions.join(current).join("launcher.exe");
        let dest = self.root.join("yappr.exe");
        let bytes = fs::read(source)?;
        if fs::read(&dest).ok().as_ref() != Some(&bytes) {
            let tmp = self
                .root
                .join(format!("launcher-{:032x}.tmp", rand::random::<u128>()));
            fs::write(&tmp, bytes)?;
            if let Err(e) = fs::rename(&tmp, &dest) {
                let _ = fs::remove_file(tmp);
                return Err(e);
            }
        }
        for entry in fs::read_dir(&versions)?.flatten() {
            let name = entry.file_name();
            let id = name.to_string_lossy();
            if version_id(&id)
                && !id.eq_ignore_ascii_case(current)
                && !id.eq_ignore_ascii_case(previous)
                && unused_tree(&entry.path()).unwrap_or(false)
                && read(self.root.join("current.txt")) == current
            {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
        Ok(())
    }
    fn relaunch(&self, dir: &Path) -> Result<()> {
        // The stable launcher exits immediately after spawning the versioned
        // process. A successful spawn alone does not establish that the old
        // app survived startup under the same resource pressure as the new one.
        for attempt in 0..2 {
            if self.running() {
                return Ok(());
            }
            let mut launcher = Command::new(dir.join("yappr.exe"))
                .current_dir(dir)
                .spawn()?;
            if self.mutex.is_empty() {
                return Ok(());
            }
            let deadline = Instant::now() + Duration::from_secs(15);
            while Instant::now() < deadline {
                if self.running() {
                    return Ok(());
                }
                thread::sleep(Duration::from_millis(200));
            }
            if launcher.try_wait()?.is_none() {
                return Ok(());
            }
            if attempt == 0 {
                self.step("No startup mutex after rollback, retrying launcher");
            }
        }
        ensure!(self.running(), "Restored launcher did not start Yappr");
        Ok(())
    }
}
