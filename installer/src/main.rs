//! CoffeeCopy installer / uninstaller (a single .exe, no dependencies).
//!
//! Usage:
//!   CoffeeCopy-Setup.exe                installs (asks first)
//!   CoffeeCopy-Setup.exe --silent       installs without asking
//!   uninstall.exe [--silent]            uninstalls (lives in the install folder)
//! The exit code is 0 on success (or when the user gives up) and 1 on error.
//! Test options: --dir <folder>, --no-integration (does not touch shortcuts, registry or processes).
//!
//! Everything is done through Windows APIs instead of helper programs: `Command::new("reg")`
//! would first look for a reg.exe next to this file, usually in the Downloads folder.
#![windows_subsystem = "windows"]

use std::ffi::{c_void, OsStr};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::ptr::{null, null_mut};
use std::time::Duration;
use std::{env, fs, io};

use windows_sys::core::{GUID, HRESULT};
use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Registry::{
    RegDeleteKeyValueW, RegDeleteTreeW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_DWORD, REG_SZ,
    RRF_RT_ANY,
};
use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows_sys::Win32::System::Threading::{
    OpenProcess, TerminateProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    MessageBoxW, IDYES, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONQUESTION, MB_OK, MB_YESNO,
};

/// The app, embedded in the installer (build CoffeeCopy in release first).
static APP_EXE: &[u8] = include_bytes!("../../target/release/coffeecopy.exe");

const NO_WINDOW: u32 = 0x0800_0000;
const APP: &str = "CoffeeCopy";
const EXE: &str = "coffeecopy.exe";
const UNINSTALLER: &str = "uninstall.exe";
// both under HKEY_CURRENT_USER
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\CoffeeCopy";
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain(std::iter::once(0)).collect()
}

fn msgbox(text: &str, flags: u32) -> i32 {
    unsafe { MessageBoxW(null_mut(), wide(text).as_ptr(), wide(APP).as_ptr(), flags) }
}

/// Reports an error (a silent run has nobody to close a message box: only the exit code tells).
fn fail(silent: bool, text: &str) -> ExitCode {
    if !silent {
        msgbox(text, MB_OK | MB_ICONERROR);
    }
    ExitCode::FAILURE
}

/// An absolute folder from an environment variable. Without it, a relative path would point
/// to whatever folder the installer was started from.
fn env_dir(name: &str) -> Option<PathBuf> {
    env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute())
}

fn system_dir() -> Option<PathBuf> {
    let mut buf = [0u16; 260];
    let n = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    (n > 0 && n < buf.len()).then(|| PathBuf::from(std::ffi::OsString::from_wide(&buf[..n])))
}

/// Tries again for a few seconds: a file can stay in use for a moment after its program ends.
fn retry(mut f: impl FnMut() -> io::Result<()>) -> io::Result<()> {
    for _ in 0..9 {
        if f().is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(400));
    }
    f()
}

// ── Registry (HKEY_CURRENT_USER) ──

fn reg_set(key: &str, name: &str, kind: u32, data: *const c_void, len: usize) -> bool {
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr(), kind, data, len as u32) == 0 }
}

fn reg_set_str(key: &str, name: &str, value: impl AsRef<OsStr>) -> bool {
    let v = wide(value);
    reg_set(key, name, REG_SZ, v.as_ptr().cast(), v.len() * 2)
}

fn reg_set_u32(key: &str, name: &str, value: u32) -> bool {
    reg_set(key, name, REG_DWORD, (&value as *const u32).cast(), 4)
}

fn reg_has(key: &str, name: &str) -> bool {
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr(), RRF_RT_ANY, null_mut(), null_mut(), null_mut(),
        ) == 0
    }
}

fn reg_delete_value(key: &str, name: &str) {
    unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr()) };
}

fn reg_delete_key(key: &str) {
    unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(key).as_ptr()) };
}

// ── Start menu shortcut ──

fn start_menu_link() -> Option<PathBuf> {
    Some(env_dir("APPDATA")?.join(r"Microsoft\Windows\Start Menu\Programs").join(format!("{APP}.lnk")))
}

const CLSID_SHELL_LINK: GUID = GUID::from_u128(0x00021401_0000_0000_c000_000000000046);
const IID_ISHELL_LINK_W: GUID = GUID::from_u128(0x000214f9_0000_0000_c000_000000000046);
const IID_IPERSIST_FILE: GUID = GUID::from_u128(0x0000010b_0000_0000_c000_000000000046);

/// A COM pointer, released on drop. windows-sys has no COM interfaces, so methods are
/// called by their position in the interface's table.
struct Com(*mut c_void);

impl Com {
    /// Safety: `F` must be the exact signature of the method at `index`.
    unsafe fn method<F: Copy>(&self, index: usize) -> F {
        let table = *(self.0 as *const *const *const c_void);
        std::mem::transmute_copy(&*table.add(index))
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        unsafe { self.method::<unsafe extern "system" fn(*mut c_void) -> u32>(2)(self.0) };
    }
}

fn create_shortcut(link: &Path, target: &Path, dir: &Path) -> bool {
    type SetStr = unsafe extern "system" fn(*mut c_void, *const u16) -> HRESULT;
    type Query = unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT;
    type Save = unsafe extern "system" fn(*mut c_void, *const u16, i32) -> HRESULT;
    unsafe {
        CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
        let mut p = null_mut();
        if CoCreateInstance(&CLSID_SHELL_LINK, null_mut(), CLSCTX_INPROC_SERVER, &IID_ISHELL_LINK_W, &mut p) < 0 {
            return false;
        }
        let shell_link = Com(p);
        // IShellLinkW: 7 = SetDescription, 9 = SetWorkingDirectory, 20 = SetPath
        for (index, value) in [
            (20, wide(target)),
            (9, wide(dir)),
            (7, wide("CoffeeCopy - clipboard history")),
        ] {
            if shell_link.method::<SetStr>(index)(p, value.as_ptr()) < 0 {
                return false;
            }
        }
        let mut f = null_mut();
        if shell_link.method::<Query>(0)(p, &IID_IPERSIST_FILE, &mut f) < 0 {
            return false;
        }
        // IPersistFile: 6 = Save
        let file = Com(f);
        file.method::<Save>(6)(f, wide(link).as_ptr(), 1) >= 0
    }
}

// ── Running app ──

/// Closes every running CoffeeCopy and waits until each one is gone.
fn kill_app() {
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snap, &mut e);
        while more != 0 {
            let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            if String::from_utf16_lossy(&e.szExeFile[..len]).eq_ignore_ascii_case(EXE) {
                let p = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, 0, e.th32ProcessID);
                if !p.is_null() {
                    TerminateProcess(p, 1);
                    WaitForSingleObject(p, 5000);
                    CloseHandle(p);
                }
            }
            more = Process32NextW(snap, &mut e);
        }
        CloseHandle(snap);
    }
}

fn arg_value(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
}

fn install(args: &[String]) -> ExitCode {
    let silent = args.iter().any(|a| a == "--silent");
    let no_int = args.iter().any(|a| a == "--no-integration");
    let dir = match arg_value(args, "--dir") {
        // absolute: the folder ends up in the shortcut and in the registry
        Some(d) => std::path::absolute(d).ok(),
        None => env_dir("LOCALAPPDATA").map(|d| d.join("Programs").join(APP)),
    };
    let Some(dir) = dir else {
        return fail(silent, "Could not find the installation folder.");
    };

    if !silent
        && msgbox(
            &format!("Install CoffeeCopy to:\n\n{}\n\nYour data and settings are kept if they already exist.", dir.display()),
            MB_YESNO | MB_ICONQUESTION,
        ) != IDYES
    {
        return ExitCode::SUCCESS;
    }

    if !no_int {
        kill_app(); // update: the old exe must not be in use
    }
    if let Err(e) = fs::create_dir_all(&dir) {
        return fail(silent, &format!("Could not create the installation folder:\n{e}"));
    }
    let exe = dir.join(EXE);
    if let Err(e) = retry(|| fs::write(&exe, APP_EXE)) {
        return fail(silent, &format!("Could not write CoffeeCopy:\n{e}"));
    }
    // the installer itself becomes the uninstaller
    let uninstaller = dir.join(UNINSTALLER);
    if let Err(e) = env::current_exe().and_then(|me| retry(|| fs::copy(&me, &uninstaller).map(|_| ()))) {
        return fail(silent, &format!("Could not write the uninstaller:\n{e}"));
    }

    if !no_int {
        let shortcut = start_menu_link().is_some_and(|link| create_shortcut(&link, &exe, &dir));

        // Cargo stores the letter suffix as SemVer build metadata.
        let version = env!("CARGO_PKG_VERSION").replace('+', "");
        let quoted = |p: &Path| {
            let mut s = std::ffi::OsString::from("\"");
            s.push(p);
            s.push("\"");
            s
        };
        let mut unin = quoted(&uninstaller);
        unin.push(" --uninstall");
        let mut registered = reg_set_str(UNINSTALL_KEY, "DisplayName", APP)
            & reg_set_str(UNINSTALL_KEY, "DisplayVersion", &version)
            & reg_set_str(UNINSTALL_KEY, "Publisher", APP)
            & reg_set_str(UNINSTALL_KEY, "InstallLocation", &dir)
            & reg_set_str(UNINSTALL_KEY, "DisplayIcon", &exe)
            & reg_set_str(UNINSTALL_KEY, "UninstallString", &unin)
            & reg_set_u32(UNINSTALL_KEY, "NoModify", 1)
            & reg_set_u32(UNINSTALL_KEY, "NoRepair", 1)
            & reg_set_u32(UNINSTALL_KEY, "EstimatedSize", (APP_EXE.len() / 1024 * 2) as u32);

        // if "Start with Windows" was already on, point it to the installed exe
        if reg_has(RUN_KEY, APP) {
            registered &= reg_set_str(RUN_KEY, APP, quoted(&exe));
        }
        if !shortcut || !registered {
            let what = if shortcut { "add it to the Windows app list" } else { "create the Start menu shortcut" };
            return fail(silent, &format!("CoffeeCopy was copied to:\n\n{}\n\nbut the installer could not {what}.", dir.display()));
        }
    }

    if !silent
        && msgbox("CoffeeCopy installed!\n\nOpen it now? (Ctrl+Alt+H opens the history.)", MB_YESNO | MB_ICONINFORMATION) == IDYES
        && !no_int
    {
        let _ = Command::new(&exe).current_dir(&dir).spawn();
    }
    ExitCode::SUCCESS
}

/// Deletes the running uninstaller right after it exits, then its folder **only if empty**.
fn remove_after_exit(dir: &Path) -> io::Result<()> {
    let sys = system_dir().ok_or_else(io::Error::last_os_error)?;
    // The paths go in variables: cmd would expand a % in a folder name written in the command.
    // raw_arg: cmd has its own quoting rules; the default Rust escaping would break the command.
    let attempt = r#"(if exist "%CC_FILE%" ("%CC_PING%" -n 2 127.0.0.1 >nul & del /F /Q "%CC_FILE%" 2>nul)) & "#;
    let script = format!(r#"/D /V:OFF /C {}rmdir "%CC_DIR%" 2>nul"#, attempt.repeat(8));
    Command::new(sys.join("cmd.exe"))
        .raw_arg(script)
        .env("CC_DIR", dir)
        .env("CC_FILE", dir.join(UNINSTALLER))
        .env("CC_PING", sys.join("ping.exe"))
        .current_dir(&sys) // a folder in use as the current one cannot be removed
        .creation_flags(NO_WINDOW)
        .spawn()
        .map(|_| ())
}

fn is_uninstaller(exe: &Path) -> bool {
    exe.file_name().is_some_and(|n| n.eq_ignore_ascii_case(UNINSTALLER))
}

fn uninstall(args: &[String]) -> ExitCode {
    let silent = args.iter().any(|a| a == "--silent");
    let no_int = args.iter().any(|a| a == "--no-integration");
    // Only the installed uninstall.exe, next to the app, knows which folder to clean up.
    let me = env::current_exe().unwrap_or_default();
    let dir = match me.parent() {
        Some(d) if is_uninstaller(&me) && d.join(EXE).exists() => d.to_path_buf(),
        _ => return fail(silent, "Run uninstall.exe from the CoffeeCopy installation folder to remove it."),
    };

    if !silent
        && msgbox(&format!("Remove CoffeeCopy from:\n\n{}?", dir.display()), MB_YESNO | MB_ICONQUESTION) != IDYES
    {
        return ExitCode::SUCCESS;
    }

    if !no_int {
        kill_app();
    }
    // first the app: if it cannot be deleted, it stays in the Windows app list to try again
    if let Err(e) = retry(|| fs::remove_file(dir.join(EXE))) {
        return fail(silent, &format!("Could not remove CoffeeCopy:\n{e}"));
    }
    if !no_int {
        if let Some(link) = start_menu_link() {
            let _ = fs::remove_file(link);
        }
        reg_delete_value(RUN_KEY, APP);
        reg_delete_key(UNINSTALL_KEY);
    }

    let mut done = String::from("CoffeeCopy was removed.");
    if !silent {
        if let Some(data) = env_dir("APPDATA").map(|d| d.join(APP)).filter(|d| d.exists()) {
            let remove = msgbox(
                "Also remove the history, favorites and settings?\n\n(If you choose No, they are kept in case you reinstall.)",
                MB_YESNO | MB_ICONQUESTION,
            ) == IDYES;
            if remove && fs::remove_dir_all(&data).is_err() {
                done += &format!("\n\nSome data could not be removed from:\n{}", data.display());
            }
        }
        // anything else in the folder belongs to the user
        let others = fs::read_dir(&dir)
            .is_ok_and(|mut d| d.any(|e| e.is_ok_and(|e| !is_uninstaller(&e.path()))));
        if others {
            done += &format!("\n\nThe other files in this folder were kept:\n{}", dir.display());
        }
        msgbox(&done, MB_OK | MB_ICONINFORMATION);
    }

    // last: this very file stays in use until the messages above are closed
    match remove_after_exit(&dir) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => fail(silent, &format!("Could not remove uninstall.exe:\n{e}")),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    // a double click on the installed uninstall.exe comes without arguments
    let uninstalling = args.iter().any(|a| a == "--uninstall") || env::current_exe().is_ok_and(|me| is_uninstaller(&me));
    if uninstalling {
        uninstall(&args)
    } else {
        install(&args)
    }
}
