//! Port of tests/test_startup.py (fake Run key: the real registry is never touched) plus
//! single-instance interop with the Python app.
use super::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

#[derive(Default)]
struct FakeRun(RefCell<HashMap<String, String>>);
impl RunKey for FakeRun {
    fn get(&self, name: &str) -> Option<String> {
        self.0.borrow().get(name).cloned()
    }
    fn set(&self, name: &str, value: &str) -> anyhow::Result<()> {
        self.0.borrow_mut().insert(name.into(), value.into());
        Ok(())
    }
    fn delete(&self, name: &str) -> anyhow::Result<bool> {
        Ok(self.0.borrow_mut().remove(name).is_some())
    }
}

const CMD: &str = r#""C:\Program Files\Yappr\yappr.exe""#;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("yappr-win-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn startup_toggle_writes_and_removes_run_value() {
    let k = FakeRun::default();
    assert!(!startup_enabled_in(&k));
    set_startup_in(&k, true, CMD).unwrap();
    assert!(startup_enabled_in(&k));
    assert_eq!(k.get("Yappr").as_deref(), Some(CMD));
    set_startup_in(&k, false, CMD).unwrap();
    assert!(!startup_enabled_in(&k));
    set_startup_in(&k, false, CMD).unwrap(); // idempotent
}

#[test]
fn migrate_moves_the_murmur_run_value() {
    let k = FakeRun::default();
    let lnk = tmp("run").join("Murmur.lnk");
    k.set("Murmur", r#""pythonw.exe" -m murmur"#).unwrap();
    assert!(migrate_startup_in(&k, &lnk, CMD));
    assert_eq!(
        *k.0.borrow(),
        HashMap::from([("Yappr".to_string(), CMD.to_string())])
    );
}

#[test]
fn migrate_replaces_the_murmur_startup_folder_shortcut() {
    let k = FakeRun::default();
    let lnk = tmp("lnk").join("Murmur.lnk");
    let mut data = b"L\x00\x00\x00".to_vec();
    data.extend(
        "pythonw.exe -m murmur"
            .encode_utf16()
            .flat_map(|u| u.to_le_bytes()),
    );
    std::fs::write(&lnk, data).unwrap();
    assert!(migrate_startup_in(&k, &lnk, CMD));
    assert!(!lnk.exists());
    assert_eq!(
        *k.0.borrow(),
        HashMap::from([("Yappr".to_string(), CMD.to_string())])
    );
    assert!(!migrate_startup_in(&k, &lnk, CMD)); // nothing left to do the second time
}

#[test]
fn migrate_leaves_an_unrelated_shortcut_and_startup_off() {
    let k = FakeRun::default();
    let lnk = tmp("other").join("Murmur.lnk");
    let mut data = b"L\x00\x00\x00".to_vec();
    data.extend("notepad.exe".encode_utf16().flat_map(|u| u.to_le_bytes()));
    std::fs::write(&lnk, data).unwrap();
    assert!(!migrate_startup_in(&k, &lnk, CMD));
    assert!(lnk.exists() && k.0.borrow().is_empty());
}

#[test]
fn startup_command_is_the_quoted_running_exe() {
    // replaces test_startup_command_uses_windowless_python: the Rust app starts its own exe
    let cmd = startup_command();
    let exe = cmd.split('"').nth(1).unwrap();
    assert!(Path::new(exe).exists() && cmd.starts_with('"') && cmd.ends_with('"'));
}

#[test]
fn real_run_key_reads_without_writing() {
    // read-only check against the real registry; never writes the user's Run key
    let _ = HkcuRun.get("YapprTestNeverSet-xyz").is_none();
    assert!(HkcuRun.get("YapprTestNeverSet-xyz").is_none());
}

#[test]
fn instance_names() {
    assert_eq!(instance_name_for(None), r"Local\YapprDictation");
    assert_eq!(instance_name_for(Some("")), r"Local\YapprDictation");
    let a = instance_name_for(Some(r"C:\Temp\X"));
    assert_eq!(a, instance_name_for(Some(r"c:\temp\x")));
    assert_eq!(a, instance_name_for(Some(r"C:\Temp\Y\..\X\.")));
    assert!(
        a.starts_with(r"Local\YapprDictation-") && a.len() == r"Local\YapprDictation-".len() + 10
    );
}

#[test]
fn mutex_excludes_a_second_instance() {
    let name = format!(r"Local\YapprWinTest-{}", std::process::id());
    assert!(acquire_mutex(&name));
    assert!(!acquire_mutex(&name));
}

/// The Python app and the Rust app compute the same lock name and exclude each other.
#[test]
fn single_instance_interoperates_with_python() {
    let py = std::env::var("YAPPR_TEST_PYTHON").unwrap_or_default(); // a Python for the interop check
    let py = py.as_str();
    if !Path::new(py).is_file() {
        eprintln!("python venv not found; interop not checked");
        return;
    }
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (i, dir) in [
        tmp("py-a"),
        tmp("py-b").join("Not Yet").join("..").join("Mixed Case"),
    ]
    .iter()
    .enumerate()
    {
        let dir_s = dir.to_string_lossy().to_string();
        let mut child = Command::new(py)
            .args([
                "-c",
                "import sys\nfrom yappr.app import instance_name, single_instance\nprint(instance_name()); print(single_instance()); sys.stdout.flush(); sys.stdin.readline()\nprint(single_instance()); sys.stdout.flush()",
            ])
            .current_dir(&repo)
            .env("YAPPR_DATA_DIR", &dir_s)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut out = BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        out.read_line(&mut line).unwrap();
        let py_name = line.trim().to_string();
        assert_eq!(py_name, instance_name_for(Some(&dir_s)), "case {i}");
        line.clear();
        out.read_line(&mut line).unwrap();
        assert_eq!(line.trim(), "True");
        // Python holds the lock: Rust must see it taken
        assert!(!acquire_mutex(&py_name));
        child.stdin.as_mut().unwrap().write_all(b"\n").unwrap();
        child.stdin.as_mut().unwrap().flush().unwrap();
        child.wait().unwrap();
    }
    // Rust holds the lock: Python must see it taken
    let dir = tmp("rust-holds");
    let dir_s = dir.to_string_lossy().to_string();
    assert!(acquire_mutex(&instance_name_for(Some(&dir_s))));
    let out = Command::new(py)
        .args([
            "-c",
            "from yappr.app import single_instance; print(single_instance())",
        ])
        .current_dir(&repo)
        .env("YAPPR_DATA_DIR", &dir_s)
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "False");
}

#[test]
fn python_startup_entry_of_this_install_moves_to_the_exe() {
    let k = FakeRun::default();
    let root = Path::new(r"C:\Users\x\AppData\Local\Programs\Yappr");
    k.set("Yappr", r#""C:\Users\x\AppData\Local\Programs\Yappr\.venv\Scripts\pythonw.exe" -m yappr"#).unwrap();
    assert!(adopt_python_startup_in(&k, root, CMD));
    assert_eq!(k.get("Yappr").as_deref(), Some(CMD));
    assert!(!adopt_python_startup_in(&k, root, CMD)); // already the exe
}

#[test]
fn startup_entry_of_another_install_or_none_is_left_alone() {
    let k = FakeRun::default();
    let root = Path::new(r"C:\dev\yappr-test");
    assert!(!adopt_python_startup_in(&k, root, CMD));
    assert!(k.get("Yappr").is_none()); // never turns start-with-Windows on
    let other = r#""C:\Users\x\AppData\Local\Programs\Yappr\.venv\Scripts\pythonw.exe" -m yappr"#;
    k.set("Yappr", other).unwrap();
    assert!(!adopt_python_startup_in(&k, root, CMD));
    assert_eq!(k.get("Yappr").as_deref(), Some(other));
    // a folder whose name merely starts the same is another install too
    assert!(!adopt_python_startup_in(&k, Path::new(r"C:\Users\x\AppData\Local\Programs\Yap"), CMD));
}
