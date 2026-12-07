//! Per-file parse cache, so a rescan only reads what changed.
//!
//! Parsing a transcript is split in two. The expensive half — decoding every
//! JSON line — depends only on that file, so its result (a [`LineFold`]) is
//! kept here between scans. The cheap half, deduplicating requests across
//! files, runs over the cached folds on every scan, because which file claims
//! a replayed request depends on all the files before it.
//!
//! Both tools only ever append to a transcript, so a file that grew is read
//! from where the last parse stopped. A file that shrank, was replaced, or
//! whose first bytes changed is parsed again from the start.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// One file's parse as a fold over its lines, independent of every other file.
pub(crate) trait LineFold: Default + Clone {
    /// `line_no` is 0-based and counts every line, blank ones included, the
    /// way `str::lines().enumerate()` does.
    fn feed(&mut self, line_no: u32, line: &str);
}

/// Compared on every scan: an unchanged stamp means the cached fold is current.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stamp {
    len: u64,
    modified: Option<SystemTime>,
    ino: u64,
}

impl Stamp {
    fn of(meta: &fs::Metadata) -> Self {
        #[cfg(unix)]
        let ino = std::os::unix::fs::MetadataExt::ino(meta);
        #[cfg(not(unix))]
        let ino = 0;
        Self { len: meta.len(), modified: meta.modified().ok(), ino }
    }
}

/// How many leading bytes are kept to notice a file rewritten in place.
const HEAD: usize = 4096;

struct Entry<R> {
    stamp: Stamp,
    /// Every line up to and including the last `\n` — safe to extend.
    committed: R,
    committed_len: u64,
    committed_lines: u32,
    head: Vec<u8>,
    /// `committed` plus a last line with no `\n` yet (a write in flight).
    /// That line may still change, so it is never folded into `committed`.
    with_tail: Option<R>,
}

impl<R> Entry<R> {
    fn view(&self) -> &R {
        self.with_tail.as_ref().unwrap_or(&self.committed)
    }
}

pub struct FileCache<R> {
    entries: HashMap<PathBuf, Entry<R>>,
    visited: HashSet<PathBuf>,
}

impl<R> Default for FileCache<R> {
    fn default() -> Self {
        Self { entries: HashMap::new(), visited: HashSet::new() }
    }
}

impl<R: LineFold> FileCache<R> {
    /// Bring `path`'s fold up to date with the file on disk.
    pub(crate) fn refresh(&mut self, path: &Path) -> io::Result<()> {
        self.visited.insert(path.to_path_buf());
        let meta = fs::metadata(path)?;
        if !meta.is_file() {
            self.entries.remove(path);
            return Err(io::Error::other("not a regular file"));
        }
        let stamp = Stamp::of(&meta);
        if self.entries.get(path).is_some_and(|e| e.stamp == stamp) {
            return Ok(());
        }

        let mut file = File::open(path)?;
        let resumable = match self.entries.get(path) {
            Some(e) => e.stamp.ino == stamp.ino && stamp.len >= e.committed_len && still_starts_with(&mut file, e)?,
            None => false,
        };
        let mut entry = match self.entries.remove(path) {
            Some(mut e) if resumable => {
                e.with_tail = None;
                e
            }
            _ => Entry {
                stamp,
                committed: R::default(),
                committed_len: 0,
                committed_lines: 0,
                head: Vec::new(),
                with_tail: None,
            },
        };

        file.seek(SeekFrom::Start(entry.committed_len))?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;

        let split = bytes.iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1);
        let (done, tail) = bytes.split_at(split);
        if entry.head.len() < HEAD {
            let want = (HEAD - entry.head.len()).min(done.len());
            entry.head.extend_from_slice(&done[..want]);
        }
        // `\n` never falls inside a multi-byte character, so decoding the
        // completed lines apart from the tail gives what decoding the whole
        // file would.
        let mut line_no = entry.committed_lines;
        for line in lossy(done).lines() {
            entry.committed.feed(line_no, line);
            line_no += 1;
        }
        entry.committed_lines = line_no;
        entry.committed_len += done.len() as u64;
        if !tail.is_empty() {
            let mut view = entry.committed.clone();
            view.feed(line_no, &lossy(tail));
            entry.with_tail = Some(view);
        }
        entry.stamp = stamp;
        self.entries.insert(path.to_path_buf(), entry);
        Ok(())
    }

    /// The fold for a file `refresh` succeeded on.
    pub(crate) fn get(&self, path: &Path) -> Option<&R> {
        self.entries.get(path).map(Entry::view)
    }

    /// Forget files that weren't refreshed since the last call — deleted
    /// transcripts, or a root that is no longer scanned.
    pub(crate) fn end_pass(&mut self) {
        let visited = std::mem::take(&mut self.visited);
        self.entries.retain(|path, _| visited.contains(path));
    }
}

/// Whether the file still begins with the bytes that were parsed, and still
/// has a line break where the parse stopped. Leaves the cursor anywhere.
fn still_starts_with<R>(file: &mut File, entry: &Entry<R>) -> io::Result<bool> {
    let mut head = vec![0; entry.head.len()];
    file.seek(SeekFrom::Start(0))?;
    file.read_exact(&mut head)?;
    if head != entry.head {
        return Ok(false);
    }
    if entry.committed_len == 0 {
        return Ok(true);
    }
    let mut last = [0u8];
    file.seek(SeekFrom::Start(entry.committed_len - 1))?;
    file.read_exact(&mut last)?;
    Ok(last[0] == b'\n')
}

/// See [`crate::sources::read_lossy`].
fn lossy(bytes: &[u8]) -> std::borrow::Cow<'_, str> {
    String::from_utf8_lossy(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// Records every line it was fed.
    #[derive(Default, Clone)]
    struct Lines(Vec<(u32, String)>);

    impl LineFold for Lines {
        fn feed(&mut self, line_no: u32, line: &str) {
            self.0.push((line_no, line.to_string()));
        }
    }

    fn fed(cache: &mut FileCache<Lines>, path: &Path) -> Vec<(u32, String)> {
        cache.refresh(path).unwrap();
        cache.get(path).unwrap().0.clone()
    }

    fn whole(path: &Path) -> Vec<(u32, String)> {
        let text = crate::sources::read_lossy(path).unwrap();
        text.lines().enumerate().map(|(i, l)| (i as u32, l.to_string())).collect()
    }

    fn append(path: &Path, bytes: &[u8]) {
        fs::OpenOptions::new().create(true).append(true).open(path).unwrap().write_all(bytes).unwrap();
    }

    #[test]
    fn appends_are_read_from_where_the_last_parse_stopped() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.jsonl");
        let mut cache = FileCache::<Lines>::default();

        append(&path, b"one\n\ntwo\nthr");
        assert_eq!(fed(&mut cache, &path), whole(&path));
        // The unfinished line is shown but not committed.
        assert_eq!(cache.entries[&path].committed_lines, 3);

        append(&path, b"ee\nfour\n");
        assert_eq!(fed(&mut cache, &path), whole(&path));
        append(&path, "五\n".as_bytes());
        assert_eq!(fed(&mut cache, &path), whole(&path));
    }

    #[test]
    fn a_line_cut_mid_character_is_completed_by_the_next_write() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.jsonl");
        let mut cache = FileCache::<Lines>::default();
        append(&path, b"x\n\xE8\xA8");
        assert_eq!(fed(&mut cache, &path), whole(&path));
        append(&path, b"\xAD\n");
        assert_eq!(fed(&mut cache, &path), whole(&path));
        assert_eq!(cache.get(&path).unwrap().0[1].1, "設");
    }

    #[test]
    fn a_rewritten_file_is_parsed_again() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.jsonl");
        let mut cache = FileCache::<Lines>::default();
        append(&path, b"one\ntwo\n");
        fed(&mut cache, &path);

        // Same length, different content, written in place.
        fs::write(&path, b"uno\ndos\n").unwrap();
        // Same inode and length; force a new modification time.
        let later = SystemTime::now() + std::time::Duration::from_secs(5);
        File::options().write(true).open(&path).unwrap().set_modified(later).unwrap();
        assert_eq!(fed(&mut cache, &path), whole(&path));

        // Shorter.
        fs::write(&path, b"x\n").unwrap();
        assert_eq!(fed(&mut cache, &path), whole(&path));
    }

    #[test]
    fn files_not_seen_in_a_pass_are_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a.jsonl"), dir.path().join("b.jsonl"));
        append(&a, b"a\n");
        append(&b, b"b\n");
        let mut cache = FileCache::<Lines>::default();
        cache.refresh(&a).unwrap();
        cache.refresh(&b).unwrap();
        cache.end_pass();
        cache.refresh(&a).unwrap();
        cache.end_pass();
        assert!(cache.get(&a).is_some());
        assert!(cache.get(&b).is_none());
    }

    #[test]
    fn a_directory_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let mut cache = FileCache::<Lines>::default();
        assert!(cache.refresh(dir.path()).is_err());
        assert!(cache.get(dir.path()).is_none());
    }
}
