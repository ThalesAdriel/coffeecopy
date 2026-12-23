//! Safe file access: "could not read" is never mistaken for "does not exist", and an
//! interrupted write never leaves a half-written file behind.

use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::time::Duration;

/// Reads a file. A missing file is empty; any other failure is an error.
pub fn read(path: &Path) -> io::Result<Vec<u8>> {
    match fs::read(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        r => r,
    }
}

/// Same as `read`, waiting a little for a file briefly locked by another program (antivirus, backup).
pub fn read_retry(path: &Path) -> io::Result<Vec<u8>> {
    for _ in 0..4 {
        if let Ok(data) = read(path) {
            return Ok(data);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    read(path)
}

/// Replaces a file through a temporary one, so the old content survives a failed write.
pub fn write(path: &Path, data: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension("tmp");
    let result = (|| {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
        drop(f); // Windows cannot rename an open file
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// Appends one record. A partial write is undone: it would hide every record after it.
pub fn append(path: &Path, data: &[u8]) -> io::Result<()> {
    append_with(path, |f| f.write_all(data))
}

fn append_with(path: &Path, write: impl FnOnce(&mut fs::File) -> io::Result<()>) -> io::Result<()> {
    let mut f = fs::OpenOptions::new().create(true).append(true).open(path)?;
    let before = f.metadata()?.len();
    let result = write(&mut f);
    if result.is_err() {
        drop(f);
        if let Ok(f) = fs::OpenOptions::new().write(true).open(path) {
            let _ = f.set_len(before);
        }
    }
    result
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::{Mutex, MutexGuard};

    static DATA_DIR: Mutex<()> = Mutex::new(());

    /// An empty throw-away data folder. The folder comes from an environment variable, shared by
    /// the whole process, so the tests that use it run one at a time.
    pub struct TestDir {
        pub path: PathBuf,
        _lock: MutexGuard<'static, ()>,
    }

    impl TestDir {
        pub fn new() -> Self {
            let lock = DATA_DIR.lock().unwrap_or_else(|e| e.into_inner());
            let path = std::env::temp_dir().join(format!("coffeecopy-test-{}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            std::env::set_var("COFFEECOPY_DATA", &path);
            TestDir { path, _lock: lock }
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    /// Makes a file unreadable until dropped, by putting a folder in its place.
    pub struct Unreadable(PathBuf);

    impl Unreadable {
        pub fn new(path: &Path) -> Self {
            fs::rename(path, path.with_extension("aside")).unwrap();
            fs::create_dir(path).unwrap();
            Unreadable(path.to_path_buf())
        }
    }

    impl Drop for Unreadable {
        fn drop(&mut self) {
            fs::remove_dir(&self.0).unwrap();
            fs::rename(self.0.with_extension("aside"), &self.0).unwrap();
        }
    }

    #[test]
    fn missing_is_empty_but_unreadable_is_an_error() {
        let dir = TestDir::new();
        assert!(read(&dir.path.join("missing")).unwrap().is_empty());
        assert!(read(&dir.path).is_err()); // a folder cannot be read as a file
        assert!(read_retry(&dir.path).is_err());
    }

    #[test]
    fn a_failed_write_keeps_the_target_and_leaves_no_temporary_file() {
        let dir = TestDir::new();
        let target = dir.path.join("data.bin");
        fs::create_dir_all(target.join("child")).unwrap(); // cannot be replaced by a file
        assert!(write(&target, b"x").is_err());
        assert!(target.join("child").exists());
        assert!(!dir.path.join("data.tmp").exists());
    }

    #[test]
    fn a_partial_append_is_undone() {
        let dir = TestDir::new();
        let file = dir.path.join("data.bin");
        write(&file, b"one").unwrap();
        let failed = append_with(&file, |f| {
            f.write_all(b"ha")?; // half of the record, then the disk is full
            Err(io::Error::other("disk full"))
        });
        assert!(failed.is_err());
        assert_eq!(read(&file).unwrap(), b"one");
        append(&file, b"two").unwrap();
        assert_eq!(read(&file).unwrap(), b"onetwo");
    }

    /// The real case: another program holds the file open without sharing it.
    #[cfg(windows)]
    #[test]
    fn a_file_locked_by_another_program_is_an_error_until_released() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = TestDir::new();
        let file = dir.path.join("data.bin");
        write(&file, b"precious").unwrap();
        let lock = fs::OpenOptions::new().read(true).share_mode(0).open(&file).unwrap();
        assert!(read_retry(&file).is_err());
        assert!(write(&file, b"overwritten").is_err());
        drop(lock);
        assert_eq!(read(&file).unwrap(), b"precious");

        // released while waiting: the retry gets the content
        let lock = fs::OpenOptions::new().read(true).share_mode(0).open(&file).unwrap();
        let t = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(75));
            drop(lock);
        });
        assert_eq!(read_retry(&file).unwrap(), b"precious");
        t.join().unwrap();
    }
}
