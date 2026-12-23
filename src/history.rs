//! Persistent history: an append-only file (`history.bin`) with the items
//! and an `img/` folder with the copied bitmaps (DIB).

use std::collections::HashSet;
use std::fs;
use std::rc::Rc;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::storage;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Text = 0,
    Image = 1,
}

#[derive(Clone)]
pub struct Entry {
    pub kind: Kind,
    pub ts: u64,
    pub hash: u64,
    /// Copied text; for images, a label like "[Image 800x600]".
    pub text: Rc<String>,
}

pub struct History {
    /// Oldest first, most recently used last.
    pub entries: Vec<Entry>,
    known: HashSet<u64>,
    /// false when `history.bin` exists but could not be read: it must not be rewritten then,
    /// or everything in it would be lost.
    loaded: bool,
}

/// FNV-1a 64-bit: stable across runs and Rust versions.
pub fn fnv(tag: u32, bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325 ^ tag as u64;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

pub const CF_UNICODETEXT: u32 = 13;

pub fn text_hash(s: &str) -> u64 {
    let bytes: Vec<u8> = s.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    fnv(CF_UNICODETEXT, &bytes)
}

fn appdata() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_else(|| ".".into()))
}

pub fn data_dir() -> PathBuf {
    // COFFEECOPY_DATA overrides the folder (used by the demo mode so it never touches real data)
    if let Some(d) = std::env::var_os("COFFEECOPY_DATA") {
        return PathBuf::from(d);
    }
    appdata().join("CoffeeCopy")
}

/// The app used to be called CopySound: brings the old data over to the new folder.
pub fn migrate_old_data() {
    let old = appdata().join("CopySound");
    if old.exists() && !data_dir().exists() {
        let _ = fs::rename(old, data_dir());
    }
}

pub fn image_path(hash: u64) -> PathBuf {
    data_dir().join("img").join(format!("{hash:016x}.dib"))
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn encode(e: &Entry) -> Vec<u8> {
    let t = e.text.as_bytes();
    let mut v = Vec::with_capacity(21 + t.len());
    v.push(e.kind as u8);
    v.extend_from_slice(&e.ts.to_le_bytes());
    v.extend_from_slice(&e.hash.to_le_bytes());
    v.extend_from_slice(&(t.len() as u32).to_le_bytes());
    v.extend_from_slice(t);
    v
}

/// Decodes the records. The flag is true if the file ended in a truncated one.
fn decode(data: &[u8]) -> (Vec<Entry>, bool) {
    let mut all: Vec<Entry> = Vec::new();
    let mut p = 0usize;
    while p + 21 <= data.len() {
        let kind = if data[p] == 1 { Kind::Image } else { Kind::Text };
        let ts = u64::from_le_bytes(data[p + 1..p + 9].try_into().unwrap());
        let hash = u64::from_le_bytes(data[p + 9..p + 17].try_into().unwrap());
        let len = u32::from_le_bytes(data[p + 17..p + 21].try_into().unwrap()) as usize;
        if p + 21 + len > data.len() {
            break; // truncated record
        }
        let text = String::from_utf8_lossy(&data[p + 21..p + 21 + len]).into_owned();
        all.push(Entry { kind, ts, hash, text: Rc::new(text) });
        p += 21 + len;
    }
    (all, p < data.len())
}

/// Writes an image through a temporary file, so a failed write never leaves half an image.
fn write_image(hash: u64, bytes: &[u8]) -> bool {
    let path = image_path(hash);
    let tmp = path.with_extension("tmp");
    let _ = fs::create_dir_all(data_dir().join("img"));
    let ok = fs::write(&tmp, bytes).and_then(|_| fs::rename(&tmp, &path)).is_ok();
    if !ok {
        let _ = fs::remove_file(&tmp);
    }
    ok
}

impl History {
    pub fn load() -> Self {
        let dir = data_dir();
        let _ = fs::create_dir_all(dir.join("img"));
        let mut h = History { entries: Vec::new(), known: HashSet::new(), loaded: false };
        if let Ok(data) = storage::read_retry(&dir.join("history.bin")) {
            h.merge(&data);
        }
        h
    }

    /// If the file could not be read before, tries again. False while it is still unreadable.
    fn ensure_loaded(&mut self) -> bool {
        if !self.loaded {
            if let Ok(data) = storage::read(&data_dir().join("history.bin")) {
                self.merge(&data);
            }
        }
        self.loaded
    }

    /// Puts what is on disk before what is already in memory, and compacts the file if needed.
    fn merge(&mut self, data: &[u8]) {
        let (mut all, truncated) = decode(data);
        let on_disk = all.len();
        let pending = !self.entries.is_empty();
        all.append(&mut self.entries);

        // Keep only the last occurrence of each hash (the most recent one).
        self.known.clear();
        for e in all.into_iter().rev() {
            if self.known.insert(e.hash) {
                self.entries.push(e);
            }
        }
        self.entries.reverse();
        self.loaded = true;
        if truncated || pending || on_disk > self.entries.len() {
            self.rewrite();
        }
    }

    fn rewrite(&self) {
        let mut buf = Vec::new();
        for e in &self.entries {
            buf.extend_from_slice(&encode(e));
        }
        let _ = storage::write(&data_dir().join("history.bin"), &buf);
    }

    fn append(&self, e: &Entry) {
        // while the file is unreadable, new items wait in memory for `merge`
        if self.loaded {
            let _ = storage::append(&data_dir().join("history.bin"), &encode(e));
        }
    }

    /// Records a copy. Returns `true` if the content was already in the history.
    pub fn add(&mut self, hash: u64, kind: Kind, text: String, image: Option<&[u8]>) -> bool {
        self.ensure_loaded();
        if self.known.contains(&hash) {
            // the image file may be missing or incomplete: this copy repairs it
            if let Some(bytes) = image {
                if fs::metadata(image_path(hash)).map(|m| m.len()).ok() != Some(bytes.len() as u64) {
                    write_image(hash, bytes);
                }
            }
            self.touch(hash);
            return true;
        }
        if let Some(bytes) = image {
            if !write_image(hash, bytes) {
                return false; // not recorded, so copying it again retries
            }
        }
        let e = Entry { kind, ts: now(), hash, text: Rc::new(text) };
        self.append(&e);
        self.known.insert(hash);
        self.entries.push(e);
        false
    }

    /// Deletes an item from the history (and its image on disk, if any). Returns `false`, and
    /// deletes nothing, while the history file is unreadable: the item would come back later.
    pub fn remove(&mut self, hash: u64) -> bool {
        if !self.ensure_loaded() {
            return false;
        }
        if let Some(pos) = self.entries.iter().position(|e| e.hash == hash) {
            let e = self.entries.remove(pos);
            self.known.remove(&hash);
            if e.kind == Kind::Image {
                let _ = fs::remove_file(image_path(hash));
            }
            self.rewrite();
        }
        true
    }

    /// Deletes everything except the hashes in `keep`. Returns how many items were removed.
    pub fn clear_except(&mut self, keep: &HashSet<u64>) -> usize {
        if !self.ensure_loaded() {
            return 0;
        }
        let before = self.entries.len();
        self.entries.retain(|e| {
            if keep.contains(&e.hash) {
                return true;
            }
            self.known.remove(&e.hash);
            if e.kind == Kind::Image {
                let _ = fs::remove_file(image_path(e.hash));
            }
            false
        });
        self.rewrite();
        before - self.entries.len()
    }

    /// How many items were last used before `cutoff` (unix seconds) and are not in `keep`.
    pub fn count_older(&self, cutoff: u64, keep: &HashSet<u64>) -> usize {
        self.entries.iter().filter(|e| e.ts < cutoff && !keep.contains(&e.hash)).count()
    }

    /// Deletes the items last used before `cutoff` that are not in `keep`. Returns how many went.
    pub fn remove_older(&mut self, cutoff: u64, keep: &HashSet<u64>) -> usize {
        if !self.ensure_loaded() || self.count_older(cutoff, keep) == 0 {
            return 0;
        }
        let stay: HashSet<u64> =
            self.entries.iter().filter(|e| e.ts >= cutoff || keep.contains(&e.hash)).map(|e| e.hash).collect();
        self.clear_except(&stay)
    }

    /// Moves an existing item to the top (used on repeated copies and on paste).
    pub fn touch(&mut self, hash: u64) {
        if let Some(pos) = self.entries.iter().position(|e| e.hash == hash) {
            let mut e = self.entries.remove(pos);
            e.ts = now();
            self.append(&e);
            self.entries.push(e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::tests::{TestDir, Unreadable};

    const DIB: &[u8] = b"fake-dib-bytes";

    fn add_text(h: &mut History, s: &str) -> bool {
        h.add(text_hash(s), Kind::Text, s.to_string(), None)
    }
    fn add_image(h: &mut History) -> bool {
        h.add(fnv(8, DIB), Kind::Image, "[Image 2x2]".to_string(), Some(DIB))
    }
    fn texts(h: &History) -> Vec<&str> {
        h.entries.iter().map(|e| e.text.as_str()).collect()
    }

    #[test]
    fn repeated_copies_move_to_the_top_and_are_compacted() {
        let _dir = TestDir::new();
        let mut h = History::load();
        for s in ["a", "b", "c"] {
            assert!(!add_text(&mut h, s));
        }
        assert!(add_text(&mut h, "a"));
        assert_eq!(texts(&h), ["b", "c", "a"]);
        let size = || fs::metadata(data_dir().join("history.bin")).unwrap().len();
        let before = size();
        assert_eq!(texts(&History::load()), ["b", "c", "a"]);
        assert!(size() < before); // the duplicate record is gone
    }

    #[test]
    fn cleanup_keeps_recent_items_and_favorites() {
        let _dir = TestDir::new();
        let mut h = History::load();
        for s in ["old", "favorite", "recent"] {
            add_text(&mut h, s);
        }
        for e in &mut h.entries {
            e.ts = if e.text.as_str() == "recent" { 5_000 } else { 100 };
        }
        let keep = HashSet::from([text_hash("favorite")]);
        assert_eq!(h.count_older(1_000, &keep), 1);
        assert_eq!(h.remove_older(1_000, &keep), 1);
        assert_eq!(h.remove_older(1_000, &keep), 0);
        assert_eq!(texts(&History::load()), ["favorite", "recent"]);
    }

    #[test]
    fn removing_an_image_deletes_its_file() {
        let _dir = TestDir::new();
        let mut h = History::load();
        assert!(!add_image(&mut h));
        assert_eq!(fs::read(image_path(fnv(8, DIB))).unwrap(), DIB);
        assert!(h.remove(fnv(8, DIB)));
        assert!(!image_path(fnv(8, DIB)).exists());
        assert!(History::load().entries.is_empty());
    }

    #[test]
    fn an_image_that_cannot_be_saved_is_not_recorded_and_can_be_copied_again() {
        let dir = TestDir::new();
        let mut h = History::load();
        fs::remove_dir_all(dir.path.join("img")).unwrap();
        fs::write(dir.path.join("img"), b"in the way").unwrap();
        assert!(!add_image(&mut h));
        assert!(h.entries.is_empty());
        assert!(History::load().entries.is_empty());

        fs::remove_file(dir.path.join("img")).unwrap();
        assert!(!add_image(&mut h));
        assert_eq!(h.entries.len(), 1);
        assert_eq!(fs::read(image_path(fnv(8, DIB))).unwrap(), DIB);
    }

    #[test]
    fn a_new_copy_repairs_a_missing_or_incomplete_image() {
        let _dir = TestDir::new();
        let path = image_path(fnv(8, DIB));
        let mut h = History::load();
        add_image(&mut h);
        fs::remove_file(&path).unwrap();
        assert!(add_image(&mut h));
        assert_eq!(fs::read(&path).unwrap(), DIB);
        fs::write(&path, b"half").unwrap();
        assert!(add_image(&mut h));
        assert_eq!(fs::read(&path).unwrap(), DIB);
        assert_eq!(h.entries.len(), 1);
    }

    #[test]
    fn an_unreadable_history_is_never_overwritten() {
        let dir = TestDir::new();
        let bin = dir.path.join("history.bin");
        let mut h = History::load();
        for i in 0..50 {
            add_text(&mut h, &format!("item {i}"));
        }
        let original = fs::read(&bin).unwrap();

        let blocked = Unreadable::new(&bin);
        let mut h = History::load();
        assert!(!add_text(&mut h, "while locked"));
        assert!(!h.remove(text_hash("while locked")));
        assert_eq!(h.clear_except(&HashSet::new()), 0);
        assert_eq!(h.remove_older(u64::MAX, &HashSet::new()), 0);
        assert_eq!(texts(&h), ["while locked"]); // still usable meanwhile
        drop(blocked);
        assert_eq!(fs::read(&bin).unwrap(), original);

        // readable again: old and new items are merged, in memory and on disk
        add_text(&mut h, "after");
        for list in [texts(&h), texts(&History::load())] {
            assert_eq!(list.len(), 52);
            assert_eq!(list[0], "item 0");
            assert_eq!(list[50..], ["while locked", "after"]);
        }
    }

    /// The bug as it happened: the file is locked when the app starts, then one item is deleted.
    #[cfg(windows)]
    #[test]
    fn a_locked_history_survives_startup_and_a_delete() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = TestDir::new();
        let mut h = History::load();
        for i in 0..50 {
            add_text(&mut h, &format!("item {i}"));
        }
        let lock = fs::OpenOptions::new().read(true).share_mode(0).open(dir.path.join("history.bin")).unwrap();
        let mut h = History::load();
        assert!(h.entries.is_empty());
        drop(lock);
        add_text(&mut h, "new");
        assert!(h.remove(text_hash("new")));
        assert_eq!(History::load().entries.len(), 50);
    }

    /// Cut anywhere (power loss), the file only loses the record that was cut.
    #[test]
    fn a_truncated_file_keeps_every_complete_record() {
        let dir = TestDir::new();
        let bin = dir.path.join("history.bin");
        let mut h = History::load();
        let mut ends = Vec::new();
        for s in ["one", "two", "três"] {
            add_text(&mut h, s);
            ends.push(fs::metadata(&bin).unwrap().len() as usize);
        }
        let data = fs::read(&bin).unwrap();
        for cut in 0..=data.len() {
            let whole = ends.iter().filter(|&&e| e <= cut).count();
            let (entries, truncated) = decode(&data[..cut]);
            assert_eq!(entries.len(), whole, "cut at {cut}");
            assert_eq!(truncated, cut != 0 && !ends.contains(&cut), "cut at {cut}");
        }
        fs::write(&bin, &data[..data.len() - 1]).unwrap();
        let mut h = History::load();
        add_text(&mut h, "next");
        assert_eq!(texts(&History::load()), ["one", "two", "next"]);
    }
}
