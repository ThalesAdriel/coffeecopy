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
    let mut f = fs::OpenOptions::new().create(true).append(true).open(path)?;
    let before = f.metadata()?.len();
    let result = f.write_all(data);
    if result.is_err() {
        drop(f);
        if let Ok(f) = fs::OpenOptions::new().write(true).open(path) {
            let _ = f.set_len(before);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_is_empty_but_unreadable_is_an_error() {
        let dir = std::env::temp_dir().join(format!("coffeecopy-storage-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        assert!(read(&dir.join("missing")).unwrap().is_empty());
        assert!(read(&dir).is_err()); // a folder cannot be read as a file

        let file = dir.join("data.bin");
        write(&file, b"one").unwrap();
        append(&file, b"two").unwrap();
        assert_eq!(read(&file).unwrap(), b"onetwo");

        // a failed replacement reports the error and leaves no temporary file
        let blocked = dir.join("blocked");
        fs::create_dir_all(blocked.join("child")).unwrap();
        assert!(write(&blocked, b"x").is_err());
        assert!(!dir.join("blocked.tmp").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
