// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Shared metadata signatures, byte-span readers, posting-list helpers and bounded caches.

use super::words;
use payday_super_checker::pyre::is_word;
use sha2::Digest;
use sha2::Sha256;
use std::borrow::Cow;
use std::collections::HashMap;
use std::fs;
use std::hash::Hash;
use std::io;
use std::io::Read;
use std::io::Seek;
use std::io::SeekFrom;
use std::path::Path;
use std::sync::Arc;
use std::time::SystemTime;

const SAMPLE_WINDOW: u64 = 4096;
const FULL_SAMPLE_LIMIT: u64 = 16_384;

/// Cross-platform file metadata fingerprint for validating cached indexes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct FileSig {
    len: u64,
    modified: SystemTime,
    #[cfg(unix)]
    identity: (u64, u64, i64, i64),
    #[cfg(windows)]
    identity: (u32, u64, u64),
    sample: [u8; 32],
}

/// Hashes all bytes when `len <= 16 KiB`, or head 4 KiB, middle 4 KiB and
/// tail 4 KiB otherwise, then rewinds `file` to offset 0.
/// Bounded sampling keeps warm checks O(1) on large files; an edit strictly
/// between sample windows with identical metadata is not detected by sampling alone.
fn sample_digest(file: &mut fs::File, len: u64) -> io::Result<[u8; 32]> {
    let mut hasher = Sha256::new();
    let mut buf = [0u8; SAMPLE_WINDOW as usize];
    file.seek(SeekFrom::Start(0))?;
    if len <= FULL_SAMPLE_LIMIT {
        let mut remaining = len;
        while remaining > 0 {
            let chunk = remaining.min(SAMPLE_WINDOW) as usize;
            file.read_exact(&mut buf[..chunk])?;
            hasher.update(&buf[..chunk]);
            remaining -= chunk as u64;
        }
    } else {
        for offset in [0, (len - SAMPLE_WINDOW) / 2, len - SAMPLE_WINDOW] {
            file.seek(SeekFrom::Start(offset))?;
            file.read_exact(&mut buf)?;
            hasher.update(buf);
        }
    }
    file.seek(SeekFrom::Start(0))?;
    Ok(hasher.finalize().into())
}

impl FileSig {
    pub(super) fn from_metadata(metadata: &fs::Metadata) -> Option<Self> {
        let modified = metadata.modified().ok()?;
        #[cfg(unix)]
        let identity = {
            use std::os::unix::fs::MetadataExt;
            (
                metadata.dev(),
                metadata.ino(),
                metadata.ctime(),
                metadata.ctime_nsec(),
            )
        };
        #[cfg(windows)]
        let identity = {
            use std::os::windows::fs::MetadataExt;
            (
                metadata.file_attributes(),
                metadata.creation_time(),
                metadata.last_write_time(),
            )
        };
        Some(Self {
            len: metadata.len(),
            modified,
            identity,
            sample: [0u8; 32],
        })
    }

    pub(super) fn of_file(file: &fs::File) -> Option<Self> {
        Self::from_metadata(&file.metadata().ok()?)
    }

    pub(super) fn attach_sample(
        sig: Option<Self>,
        file: &mut fs::File,
    ) -> io::Result<Option<Self>> {
        let Some(mut sig) = sig else {
            return Ok(None);
        };
        sig.sample = sample_digest(file, sig.len)?;
        Ok(Some(sig))
    }

    pub(super) fn of_sampled_file(file: &mut fs::File) -> io::Result<Option<Self>> {
        Self::attach_sample(Self::of_file(file), file)
    }

    pub(super) fn of(path: &Path) -> io::Result<Option<Self>> {
        Ok(Self::from_metadata(&fs::symlink_metadata(path)?))
    }
}

/// Exact byte range of one decoded UTF-8 line payload (excluding its line terminator).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct LineSpan {
    pub(super) offset: u64,
    pub(super) len: usize,
}

/// Reads and UTF-8-validates `span` from `file` into `buf`.
pub(super) fn read_span<'a>(
    file: &mut fs::File,
    span: LineSpan,
    buf: &'a mut Vec<u8>,
) -> io::Result<&'a str> {
    file.seek(SeekFrom::Start(span.offset))?;
    buf.resize(span.len, 0);
    file.read_exact(buf)?;
    std::str::from_utf8(buf).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

/// Inserts every whole-word token from casefolded text into `index` for `id`.
/// Callers must pass `id` values in strictly non-decreasing order so each posting
/// list stays sorted and deduplicated.
pub(super) fn index_folded_doc<T: Copy + Eq>(
    index: &mut HashMap<String, Vec<T>>,
    folded: &str,
    id: T,
) {
    for token in folded.split(|c: char| !is_word(c as u32)) {
        if token.is_empty() {
            continue;
        }
        if let Some(list) = index.get_mut(token) {
            if list.last() != Some(&id) {
                list.push(id);
            }
        } else {
            index.insert(token.to_owned(), vec![id]);
        }
    }
}

pub(super) fn intersect_sorted<T: Copy + Ord>(left: &[T], right: &[T]) -> Vec<T> {
    let mut out = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < left.len() && j < right.len() {
        match left[i].cmp(&right[j]) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => {
                out.push(left[i]);
                i += 1;
                j += 1;
            }
        }
    }
    out
}

pub(super) fn union_sorted<T: Copy + Ord>(left: &[T], right: &[T]) -> Vec<T> {
    let mut out = Vec::with_capacity(left.len() + right.len());
    let (mut i, mut j) = (0, 0);
    while i < left.len() && j < right.len() {
        match left[i].cmp(&right[j]) {
            std::cmp::Ordering::Less => {
                out.push(left[i]);
                i += 1;
            }
            std::cmp::Ordering::Greater => {
                out.push(right[j]);
                j += 1;
            }
            std::cmp::Ordering::Equal => {
                out.push(left[i]);
                i += 1;
                j += 1;
            }
        }
    }
    out.extend_from_slice(&left[i..]);
    out.extend_from_slice(&right[j..]);
    out
}

fn postings<'a, T: Copy>(index: &'a HashMap<String, Vec<T>>, token: &str) -> &'a [T] {
    index.get(token).map_or(&[], Vec::as_slice)
}

fn word_candidates<'a, T: Copy + Ord>(
    index: &'a HashMap<String, Vec<T>>,
    word: &str,
) -> Cow<'a, [T]> {
    if word == "can not" {
        let both = intersect_sorted(postings(index, "can"), postings(index, "not"));
        Cow::Owned(union_sorted(postings(index, "cannot"), &both))
    } else if let Some(modal) = word.strip_suffix(" not") {
        Cow::Owned(intersect_sorted(
            postings(index, modal),
            postings(index, "not"),
        ))
    } else {
        Cow::Borrowed(postings(index, word))
    }
}

fn word_or_opposite<'a, T: Copy + Ord>(
    index: &'a HashMap<String, Vec<T>>,
    word: &str,
) -> Cow<'a, [T]> {
    if word == "can" || word == "can not" {
        Cow::Owned(union_sorted(
            postings(index, "can"),
            postings(index, "cannot"),
        ))
    } else {
        let head = word.split(' ').next().unwrap_or(word);
        if words::is_modal(head) {
            Cow::Borrowed(postings(index, head))
        } else {
            Cow::Borrowed(postings(index, word))
        }
    }
}

/// Sorted superset of document ids that may match every word in `words`.
pub(super) fn all_candidates<T: Copy + Ord>(
    index: &HashMap<String, Vec<T>>,
    words: &[String],
) -> Vec<T> {
    let mut lists: Vec<Cow<'_, [T]>> = Vec::with_capacity(words.len());
    for word in words {
        let found = word_candidates(index, word);
        if found.is_empty() {
            return Vec::new();
        }
        lists.push(found);
    }
    lists.sort_by_key(|list| list.len());
    let mut iter = lists.into_iter();
    let Some(first) = iter.next() else {
        return Vec::new();
    };
    let mut acc = first.into_owned();
    for next in iter {
        acc = intersect_sorted(&acc, &next);
        if acc.is_empty() {
            break;
        }
    }
    acc
}

/// Sorted superset of document ids matching at least `min_hits` query words
/// (allowing modal opposites) and every word that holds a digit.
pub(super) fn partial_candidates<T: Copy + Ord + Hash>(
    index: &HashMap<String, Vec<T>>,
    words: &[String],
    min_hits: usize,
) -> Vec<T> {
    let mut required: Option<Vec<T>> = None;
    for word in words {
        if words::has_digit(word) {
            let found = word_candidates(index, word);
            if found.is_empty() {
                return Vec::new();
            }
            required = Some(match required {
                None => found.into_owned(),
                Some(prev) => intersect_sorted(&prev, &found),
            });
            if required.as_ref().is_some_and(Vec::is_empty) {
                return Vec::new();
            }
        }
    }
    let mut counts: HashMap<T, usize> = HashMap::new();
    for word in words {
        let list = word_or_opposite(index, word);
        if let Some(req) = &required {
            for id in intersect_sorted(req, &list) {
                *counts.entry(id).or_insert(0) += 1;
            }
        } else {
            for &id in list.iter() {
                *counts.entry(id).or_insert(0) += 1;
            }
        }
    }
    let mut out: Vec<T> = counts
        .into_iter()
        .filter(|&(_, count)| count >= min_hits)
        .map(|(id, _)| id)
        .collect();
    out.sort_unstable();
    out
}

/// Approximate heap bytes owned by a posting-list map (including `String` + `Vec`
/// slots and `HashMap` load-factor slack).
pub(super) fn index_bytes<T>(index: &HashMap<String, Vec<T>>, rows: usize) -> usize {
    let map_bytes: usize = index
        .iter()
        .map(|(token, list)| token.len() + 64 + list.capacity() * std::mem::size_of::<T>())
        .sum();
    map_bytes + rows * 16
}

struct CacheEntry<V> {
    sig: FileSig,
    bytes: usize,
    tick: u64,
    value: Arc<V>,
}

/// Bounded in-memory cache keyed by `K`, invalidated by `FileSig` and evicted LRU.
pub(super) struct ByteCache<K, V> {
    entries: HashMap<K, CacheEntry<V>>,
    total_bytes: usize,
    max_bytes: usize,
    max_entries: usize,
    tick: u64,
}

impl<K: Clone + Eq + Hash, V> ByteCache<K, V> {
    pub(super) fn new(max_bytes: usize, max_entries: usize) -> Self {
        Self {
            entries: HashMap::new(),
            total_bytes: 0,
            max_bytes,
            max_entries,
            tick: 0,
        }
    }

    pub(super) fn get_signed(&mut self, key: &K, sig: Option<FileSig>) -> Option<Arc<V>> {
        let sig = sig?;
        self.get(key, sig)
    }

    pub(super) fn get(&mut self, key: &K, sig: FileSig) -> Option<Arc<V>> {
        let matches = self.entries.get(key).is_some_and(|entry| entry.sig == sig);
        if !matches {
            if let Some(stale) = self.entries.remove(key) {
                self.total_bytes = self.total_bytes.saturating_sub(stale.bytes);
            }
            return None;
        }
        self.tick += 1;
        let entry = self.entries.get_mut(key).expect("verified cache key");
        entry.tick = self.tick;
        Some(Arc::clone(&entry.value))
    }

    pub(super) fn insert_signed(
        &mut self,
        key: K,
        sig: Option<FileSig>,
        bytes: usize,
        value: Arc<V>,
    ) {
        if let Some(sig) = sig {
            self.insert(key, sig, bytes, value);
        }
    }

    pub(super) fn insert(&mut self, key: K, sig: FileSig, bytes: usize, value: Arc<V>) {
        if let Some(old) = self.entries.remove(&key) {
            self.total_bytes = self.total_bytes.saturating_sub(old.bytes);
        }
        if bytes > self.max_bytes || self.max_entries == 0 {
            return;
        }
        while self.entries.len() >= self.max_entries
            || self.total_bytes.saturating_add(bytes) > self.max_bytes
        {
            let oldest_key = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.tick)
                .map(|(k, _)| k.clone())
                .expect("non-empty cache when evicting");
            let evicted = self.entries.remove(&oldest_key).expect("oldest key exists");
            self.total_bytes = self.total_bytes.saturating_sub(evicted.bytes);
        }
        self.tick += 1;
        self.total_bytes += bytes;
        self.entries.insert(
            key,
            CacheEntry {
                sig,
                bytes,
                tick: self.tick,
                value,
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(words: &[&str]) -> Vec<String> {
        words.iter().map(|w| (*w).to_owned()).collect()
    }

    #[test]
    fn posting_operations_cover_modals_digits_and_empty_inputs() {
        let mut idx: HashMap<String, Vec<u32>> = HashMap::new();
        index_folded_doc(&mut idx, "you must not lodge 40", 0);
        index_folded_doc(&mut idx, "you cannot lodge", 1);
        index_folded_doc(&mut idx, "you can not lodge", 2);
        index_folded_doc(&mut idx, "you must lodge 40", 3);
        index_folded_doc(&mut idx, "tax tax receipt", 4);
        index_folded_doc(&mut idx, "you must lodge 50", 5);
        assert_eq!(all_candidates(&idx, &[]), Vec::<u32>::new());
        assert_eq!(
            all_candidates(&idx, &strings(&["missing"])),
            Vec::<u32>::new()
        );
        assert_eq!(
            all_candidates(&idx, &strings(&["can not", "lodge"])),
            vec![1, 2]
        );
        assert_eq!(
            all_candidates(&idx, &strings(&["must not", "lodge"])),
            vec![0]
        );
        assert_eq!(all_candidates(&idx, &strings(&["tax", "receipt"])), vec![4]);
        assert_eq!(
            all_candidates(&idx, &strings(&["tax", "missing"])),
            Vec::<u32>::new()
        );
        assert_eq!(
            partial_candidates(&idx, &strings(&["can", "lodge"]), 2),
            vec![1, 2]
        );
        assert_eq!(
            partial_candidates(&idx, &strings(&["must not", "lodge"]), 2),
            vec![0, 3, 5]
        );
        assert_eq!(
            partial_candidates(&idx, &strings(&["must", "40", "lodge"]), 2),
            vec![0, 3]
        );
        assert_eq!(
            partial_candidates(&idx, &strings(&["must", "999", "lodge"]), 2),
            Vec::<u32>::new()
        );
        assert_eq!(
            partial_candidates(&idx, &strings(&["40", "50", "lodge"]), 2),
            Vec::<u32>::new()
        );
        assert!(index_bytes(&idx, 5) > 0);
        assert_eq!(union_sorted(&[1, 3], &[2, 3, 4]), vec![1, 2, 3, 4]);
    }

    #[test]
    fn byte_cache_invalidates_and_evicts_lru() {
        let sig1 = FileSig {
            len: 10,
            modified: SystemTime::UNIX_EPOCH,
            #[cfg(unix)]
            identity: (1, 1, 0, 0),
            #[cfg(windows)]
            identity: (0, 1, 1),
            sample: [0u8; 32],
        };
        let sig2 = FileSig { len: 20, ..sig1 };
        let mut cache: ByteCache<String, u32> = ByteCache::new(100, 2);
        let a = String::from("a");
        let b = String::from("b");
        let c = String::from("c");
        let huge = String::from("huge");
        cache.insert(a.clone(), sig1, 40, Arc::new(1));
        cache.insert(b.clone(), sig1, 40, Arc::new(2));
        // Oversized entry is ignored without evicting valid entries.
        cache.insert(huge, sig1, 150, Arc::new(9));
        // Touch "a" so "b" becomes LRU.
        assert_eq!(cache.get(&a, sig1).as_deref(), Some(&1));
        cache.insert(c.clone(), sig1, 40, Arc::new(3));
        assert!(cache.get(&b, sig1).is_none());
        assert_eq!(cache.get(&a, sig1).as_deref(), Some(&1));
        assert_eq!(cache.get(&c, sig1).as_deref(), Some(&3));
        // Signature mismatch drops stale entry.
        assert!(cache.get(&a, sig2).is_none());
        // Replacing existing key updates accounting cleanly.
        cache.insert(c.clone(), sig2, 40, Arc::new(30));
        assert_eq!(cache.get(&c, sig2).as_deref(), Some(&30));
        // Missing signature bypasses cache entirely.
        cache.insert_signed(String::from("u"), None, 10, Arc::new(99));
        assert!(cache.get_signed(&String::from("u"), None).is_none());
        assert_eq!(cache.get_signed(&c, Some(sig2)).as_deref(), Some(&30));
    }

    #[test]
    fn sampled_signature_detects_same_size_changes_and_handles_none() {
        let dir = crate::retrieval::tests::Tree(crate::retrieval::tests::scratch(
            "aus-accounting-mcp-sample-sig",
        ));
        fs::create_dir_all(&dir.0).unwrap();
        let small_path = dir.0.join("small.bin");
        let mut small = vec![b'x'; 10_000];
        fs::write(&small_path, &small).unwrap();
        let mut sf1 = fs::File::open(&small_path).unwrap();
        let ss1 = FileSig::of_sampled_file(&mut sf1).unwrap().unwrap();
        small[5000] = b'y';
        fs::write(&small_path, &small).unwrap();
        let mut sf2 = fs::File::open(&small_path).unwrap();
        assert_ne!(ss1, FileSig::of_sampled_file(&mut sf2).unwrap().unwrap());

        let path = dir.0.join("big.bin");
        let mut content = vec![b'a'; 20_000];
        fs::write(&path, &content).unwrap();
        let mut f1 = fs::File::open(&path).unwrap();
        assert!(FileSig::attach_sample(None, &mut f1).unwrap().is_none());
        let s1 = FileSig::of_sampled_file(&mut f1).unwrap().unwrap();
        // Flip a byte in the middle sample window (> 16 KiB) keeping the same size.
        content[10_000] = b'b';
        fs::write(&path, &content).unwrap();
        let mut f2 = fs::File::open(&path).unwrap();
        let s2 = FileSig::of_sampled_file(&mut f2).unwrap().unwrap();
        assert_ne!(s1, s2);
    }
}
