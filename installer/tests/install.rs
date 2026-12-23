//! Runs the real installer and uninstaller in temporary folders.
#![cfg(windows)]

use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};
use std::{env, fs};

const SETUP: &str = env!("CARGO_BIN_EXE_coffeecopy-setup");
const RUN: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const UNINSTALL: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\CoffeeCopy";

/// Temporary folder, removed at the end.
struct Tmp(PathBuf);
impl Tmp {
    fn new(name: &str) -> Self {
        let d = env::temp_dir().join(format!("coffeecopy-setup-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        Tmp(d)
    }
}
impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn system(exe: &str) -> PathBuf {
    PathBuf::from(env::var_os("SystemRoot").unwrap()).join("System32").join(exe)
}

fn wait_until(what: &str, f: impl Fn() -> bool) {
    let start = Instant::now();
    while !f() {
        assert!(start.elapsed() < Duration::from_secs(30), "timed out: {what}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Exit code; a message box nobody can close would hang, so it counts as a failure.
fn finish(mut child: Child) -> i32 {
    let start = Instant::now();
    loop {
        if let Some(s) = child.try_wait().unwrap() {
            return s.code().unwrap();
        }
        if start.elapsed() > Duration::from_secs(40) {
            let _ = child.kill();
            panic!("the program did not finish");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn install_files(dir: &Path) {
    let c = Command::new(SETUP).args(["--silent", "--no-integration", "--dir"]).arg(dir).spawn().unwrap();
    assert_eq!(finish(c), 0);
    assert!(dir.join("coffeecopy.exe").exists() && dir.join("uninstall.exe").exists());
}

fn uninstall_files(dir: &Path) -> i32 {
    // no --uninstall: the same as a double click on uninstall.exe
    finish(Command::new(dir.join("uninstall.exe")).args(["--silent", "--no-integration"]).current_dir(dir).spawn().unwrap())
}

#[test]
fn uninstall_removes_its_own_folder() {
    let tmp = Tmp::new("own");
    // characters that are special to cmd
    let dir = tmp.0.join("Olá & 100% %TEMP% (x) ^!");
    install_files(&dir);
    assert_eq!(uninstall_files(&dir), 0);
    wait_until("folder removed", || !dir.exists());
}

#[test]
fn uninstall_keeps_the_files_of_the_user() {
    let tmp = Tmp::new("keep");
    let dir = tmp.0.join("Tools");
    fs::create_dir_all(dir.join("photos")).unwrap();
    fs::write(dir.join("notes.txt"), "mine").unwrap();
    fs::write(dir.join("photos").join("a.jpg"), "mine too").unwrap();
    install_files(&dir);
    assert_eq!(uninstall_files(&dir), 0);
    wait_until("uninstall.exe removed", || !dir.join("uninstall.exe").exists());
    std::thread::sleep(Duration::from_secs(2)); // the rmdir comes right after
    assert!(!dir.join("coffeecopy.exe").exists());
    assert_eq!(fs::read_to_string(dir.join("notes.txt")).unwrap(), "mine");
    assert_eq!(fs::read_to_string(dir.join("photos").join("a.jpg")).unwrap(), "mine too");
}

#[test]
fn a_setup_file_never_uninstalls() {
    let tmp = Tmp::new("setup");
    let setup = tmp.0.join("CoffeeCopy-Setup.exe");
    fs::copy(SETUP, &setup).unwrap();
    fs::write(tmp.0.join("coffeecopy.exe"), "x").unwrap();
    let c = Command::new(&setup).args(["--uninstall", "--silent", "--no-integration"]).spawn().unwrap();
    assert_eq!(finish(c), 1);
    assert!(setup.exists() && tmp.0.join("coffeecopy.exe").exists());
}

#[test]
fn a_silent_failure_only_sets_the_exit_code() {
    let tmp = Tmp::new("fail");
    let file = tmp.0.join("file");
    fs::write(&file, "x").unwrap();
    let c = Command::new(SETUP).args(["--silent", "--no-integration", "--dir"]).arg(file.join("sub")).spawn().unwrap();
    assert_eq!(finish(c), 1);
}

/// Not a test: when copied as coffeecopy.exe, it plays the running app.
#[test]
fn helper_running_app() {
    if env::var_os("CC_TEST_APP").is_some() {
        std::thread::sleep(Duration::from_secs(120));
    }
}

fn reg(args: &[&str]) -> Option<String> {
    let o = Command::new(system("reg.exe")).args(args).output().unwrap();
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

#[test]
#[ignore = "changes the registry and closes CoffeeCopy"]
fn full_cycle_never_runs_programs_from_its_own_folder() {
    let tmp = Tmp::new("full");
    let downloads = tmp.0.join("Downloads");
    let appdata = tmp.0.join("AppData");
    let programs = appdata.join(r"Microsoft\Windows\Start Menu\Programs");
    let dir = tmp.0.join("Coffee Copy");
    for d in [&downloads, &programs, &dir] {
        fs::create_dir_all(d).unwrap();
    }
    // Planted programs do nothing useful, so a step that runs one of them fails below.
    let planted = ["reg.exe", "taskkill.exe", "powershell.exe", "cmd.exe", "ping.exe"];
    for name in planted {
        fs::copy(system("hostname.exe"), downloads.join(name)).unwrap();
        fs::copy(system("hostname.exe"), dir.join(name)).unwrap();
    }
    let setup = downloads.join("CoffeeCopy-Setup.exe");
    fs::copy(SETUP, &setup).unwrap();

    // an old version is running from the install folder, with "Start with Windows" on
    let exe = dir.join("coffeecopy.exe");
    let start_old_app = || {
        fs::copy(env::current_exe().unwrap(), &exe).unwrap();
        Command::new(&exe).args(["--exact", "helper_running_app"]).env("CC_TEST_APP", "1").spawn().unwrap()
    };
    let mut old = start_old_app();
    reg(&["add", RUN, "/v", "CoffeeCopy", "/d", "old", "/f"]).unwrap();

    let c = Command::new(&setup).args(["--silent", "--dir"]).arg(&dir)
        .env("APPDATA", &appdata).current_dir(&downloads).spawn().unwrap();
    assert_eq!(finish(c), 0);
    assert!(old.try_wait().unwrap().is_some(), "the old app is still running");
    let link = programs.join("CoffeeCopy.lnk");
    let bytes = fs::read(&link).expect("no shortcut");
    let target: Vec<u8> = "coffeecopy.exe".bytes().flat_map(|b| [b, 0]).collect();
    assert!(
        bytes.windows(target.len()).any(|w| w == target) || bytes.windows(14).any(|w| w == b"coffeecopy.exe"),
        "the shortcut does not point to the app"
    );
    let entry = reg(&["query", UNINSTALL]).expect("not in the app list");
    for text in ["uninstall.exe\" --uninstall", env!("CARGO_PKG_VERSION"), "Coffee Copy"] {
        assert!(entry.contains(text), "{text} missing in {entry}");
    }
    assert!(reg(&["query", RUN, "/v", "CoffeeCopy"]).unwrap().contains("Coffee Copy\\coffeecopy.exe"));

    // uninstall with the app running
    let _ = fs::remove_file(&exe);
    let mut app = start_old_app();
    let c = Command::new(dir.join("uninstall.exe")).args(["--uninstall", "--silent"])
        .env("APPDATA", &appdata).current_dir(&dir).spawn().unwrap();
    assert_eq!(finish(c), 0);
    assert!(app.try_wait().unwrap().is_some(), "the app is still running");
    assert!(!exe.exists() && !link.exists());
    assert!(reg(&["query", UNINSTALL]).is_none());
    assert!(reg(&["query", RUN, "/v", "CoffeeCopy"]).is_none());
    wait_until("uninstall.exe removed", || !dir.join("uninstall.exe").exists());
    for name in planted {
        assert!(dir.join(name).exists(), "{name} is not from CoffeeCopy and was deleted");
    }
}
