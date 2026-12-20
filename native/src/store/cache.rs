//! Disk cache under `cache/`. Total 32MB LRU, 2MB per key.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub const MAX_TOTAL_BYTES: u64 = 32 * 1024 * 1024;
pub const MAX_KEY_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Debug)]
pub struct Cache {
    dir: PathBuf,
    max_total: u64,
    max_key: u64,
}

impl Cache {
    pub fn open(dir: &Path) -> Result<Self, String> {
        let dir = dir.join("cache");
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        Ok(Self {
            dir,
            max_total: MAX_TOTAL_BYTES,
            max_key: MAX_KEY_BYTES,
        })
    }

    pub fn put(&self, key: &str, bytes: &[u8]) -> Result<(), String> {
        if bytes.len() as u64 > self.max_key {
            return Err(format!("cache key {key} exceeds 2MB"));
        }
        validate_key(key)?;
        let path = self.path_for(key)?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(&path, bytes).map_err(|e| e.to_string())?;
        self.evict_if_needed()?;
        Ok(())
    }

    pub fn get(&self, key: &str) -> Result<Option<Vec<u8>>, String> {
        validate_key(key)?;
        let path = self.path_for(key)?;
        if !path.exists() {
            return Ok(None);
        }
        let bytes = fs::read(&path).map_err(|e| e.to_string())?;
        let _ = filetime_touch(&path);
        Ok(Some(bytes))
    }

    pub fn path_for(&self, key: &str) -> Result<PathBuf, String> {
        validate_key(key)?;
        let sep = std::path::MAIN_SEPARATOR.to_string();
        Ok(self.dir.join(key.replace('/', &sep)))
    }

    fn evict_if_needed(&self) -> Result<(), String> {
        loop {
            let mut files = list_files(&self.dir)?;
            let total: u64 = files.iter().map(|f| f.size).sum();
            if total <= self.max_total || files.is_empty() {
                return Ok(());
            }
            files.sort_by_key(|f| f.modified);
            let victim = &files[0];
            fs::remove_file(&victim.path).map_err(|e| e.to_string())?;
        }
    }
}

struct FileInfo {
    path: PathBuf,
    size: u64,
    modified: SystemTime,
}

fn list_files(dir: &Path) -> Result<Vec<FileInfo>, String> {
    let mut out = Vec::new();
    fn walk(dir: &Path, out: &mut Vec<FileInfo>) -> Result<(), String> {
        let rd = match fs::read_dir(dir) {
            Ok(rd) => rd,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e.to_string()),
        };
        for e in rd {
            let e = e.map_err(|e| e.to_string())?;
            let p = e.path();
            if p.is_dir() {
                walk(&p, out)?;
            } else {
                let meta = e.metadata().map_err(|e| e.to_string())?;
                out.push(FileInfo {
                    path: p,
                    size: meta.len(),
                    modified: meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                });
            }
        }
        Ok(())
    }
    walk(dir, &mut out)?;
    Ok(out)
}

fn validate_key(key: &str) -> Result<(), String> {
    if key.is_empty() || key.contains("..") || key.starts_with('/') || key.starts_with('\\') {
        return Err(format!("bad cache key {key}"));
    }
    Ok(())
}

fn filetime_touch(path: &Path) -> Result<(), String> {
    let now = filetime_now();
    fs::OpenOptions::new()
        .write(true)
        .open(path)
        .and_then(|f| f.set_modified(now))
        .map_err(|e| e.to_string())
}

fn filetime_now() -> SystemTime {
    SystemTime::now()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn cache_evicts_when_over_32mb() {
        let dir = tempdir().unwrap();
        let cache = Cache::open(dir.path()).unwrap();
        let chunk = vec![0u8; MAX_KEY_BYTES as usize];
        // 16 × 2MB = 32MB; the 17th byte-identical key must drop the oldest file.
        for i in 0..16 {
            cache.put(&format!("k{i}"), &chunk).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        assert!(cache.path_for("k0").unwrap().exists());
        cache.put("k16", &chunk).unwrap();
        assert!(
            !cache.path_for("k0").unwrap().exists(),
            "oldest key must leave when total exceeds 32MB"
        );
        assert!(cache.path_for("k16").unwrap().exists());
    }

    #[test]
    fn cache_rejects_over_2mb_key() {
        let dir = tempdir().unwrap();
        let cache = Cache::open(dir.path()).unwrap();
        let too_big = vec![1u8; (MAX_KEY_BYTES + 1) as usize];
        assert!(cache.put("github", &too_big).is_err());
    }
}
