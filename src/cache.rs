use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

/// Subdirectories strictly limited to disposable browser caches.
/// NEVER includes Cookies, Network, Local Storage, IndexedDB, or Preferences (login stays intact).
const SAFE_CACHE_REL_PATHS: &[&str] = &[
    "EBWebView/Default/Cache/Cache_Data",
    "EBWebView/Default/Code Cache",
    "EBWebView/Default/GPUCache",
    "EBWebView/Default/DawnGraphiteCache",
    "EBWebView/Default/DawnWebGPUCache",
    "EBWebView/Default/Service Worker/CacheStorage",
    "EBWebView/GrShaderCache",
    "EBWebView/ShaderCache",
];

#[derive(Debug, Clone, Serialize)]
pub struct CacheReport {
    pub profile_dir: String,
    pub total_profile_bytes: u64,
    pub disposable_cache_bytes: u64,
    pub removed_bytes: u64,
    pub removed_files: u64,
    pub skipped_locked_files: u64,
}

fn is_safe_cache_rel(rel_norm: &str) -> bool {
    SAFE_CACHE_REL_PATHS.iter().any(|prefix| {
        rel_norm.eq_ignore_ascii_case(prefix)
            || (rel_norm.len() > prefix.len()
                && rel_norm[..prefix.len()].eq_ignore_ascii_case(prefix)
                && rel_norm.as_bytes()[prefix.len()] == b'/')
    })
}

fn walk_profile_sizes(
    root: &Path,
    dir: &Path,
    in_disposable: bool,
    total_bytes: &mut u64,
    disposable_bytes: &mut u64,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let p = entry.path();
        if meta.is_dir() {
            let child_disposable = if in_disposable {
                true
            } else if let Ok(rel) = p.strip_prefix(root) {
                let rel_norm = rel.to_string_lossy().replace('\\', "/");
                is_safe_cache_rel(&rel_norm)
            } else {
                false
            };
            walk_profile_sizes(root, &p, child_disposable, total_bytes, disposable_bytes);
        } else {
            let len = meta.len();
            *total_bytes = total_bytes.saturating_add(len);
            if in_disposable {
                *disposable_bytes = disposable_bytes.saturating_add(len);
            }
        }
    }
}

fn safe_cache_dirs(profile_dir: &Path) -> Vec<PathBuf> {
    SAFE_CACHE_REL_PATHS
        .iter()
        .map(|rel| profile_dir.join(rel))
        .collect()
}

pub fn measure_profile_cache(profile_dir: &Path) -> CacheReport {
    let mut total_profile_bytes = 0u64;
    let mut disposable_cache_bytes = 0u64;
    if profile_dir.exists() {
        walk_profile_sizes(
            profile_dir,
            profile_dir,
            false,
            &mut total_profile_bytes,
            &mut disposable_cache_bytes,
        );
    }

    CacheReport {
        profile_dir: profile_dir.display().to_string(),
        total_profile_bytes,
        disposable_cache_bytes,
        removed_bytes: 0,
        removed_files: 0,
        skipped_locked_files: 0,
    }
}

fn remove_contents_best_effort(dir: &Path, removed_bytes: &mut u64, removed_files: &mut u64, skipped: &mut u64) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.is_dir() {
            remove_contents_best_effort(&path, removed_bytes, removed_files, skipped);
            let _ = fs::remove_dir(&path);
        } else {
            let len = meta.len();
            match fs::remove_file(&path) {
                Ok(()) => {
                    *removed_bytes = removed_bytes.saturating_add(len);
                    *removed_files += 1;
                }
                Err(_) => {
                    // File currently held open by active WebView2 process; skip safely.
                    *skipped += 1;
                }
            }
        }
    }
}

/// Safely purges disposable disk/GPU caches while strictly preserving cookies & session storage.
pub fn purge_disposable_cache(profile_dir: &Path) -> CacheReport {
    let mut removed_bytes = 0u64;
    let mut removed_files = 0u64;
    let mut skipped_locked_files = 0u64;

    for cache_dir in safe_cache_dirs(profile_dir) {
        if cache_dir.is_dir() {
            remove_contents_best_effort(
                &cache_dir,
                &mut removed_bytes,
                &mut removed_files,
                &mut skipped_locked_files,
            );
        }
    }

    let mut report = measure_profile_cache(profile_dir);
    report.removed_bytes = removed_bytes;
    report.removed_files = removed_files;
    report.skipped_locked_files = skipped_locked_files;
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn purge_deletes_cache_but_preserves_cookies_and_storage() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_root = std::env::temp_dir().join(format!("ttrl_cache_test_{stamp}"));

        let cache_file = temp_root.join("EBWebView/Default/Cache/Cache_Data/f_0001");
        let cookie_file = temp_root.join("EBWebView/Default/Network/Cookies");
        let ls_file = temp_root.join("EBWebView/Default/Local Storage/leveldb/000003.log");

        fs::create_dir_all(cache_file.parent().unwrap()).unwrap();
        fs::create_dir_all(cookie_file.parent().unwrap()).unwrap();
        fs::create_dir_all(ls_file.parent().unwrap()).unwrap();

        fs::write(&cache_file, vec![42u8; 2048]).unwrap();
        fs::write(&cookie_file, b"session_cookie_data").unwrap();
        fs::write(&ls_file, b"local_storage_data").unwrap();

        let before = measure_profile_cache(&temp_root);
        assert_eq!(before.disposable_cache_bytes, 2048);
        assert_eq!(
            before.total_profile_bytes,
            2048 + b"session_cookie_data".len() as u64 + b"local_storage_data".len() as u64
        );

        let report = purge_disposable_cache(&temp_root);
        assert_eq!(report.removed_files, 1);
        assert_eq!(report.removed_bytes, 2048);
        assert!(!cache_file.exists());
        assert!(cookie_file.exists(), "Cookies must NEVER be deleted");
        assert!(ls_file.exists(), "Local Storage must NEVER be deleted");

        let _ = fs::remove_dir_all(&temp_root);
    }
}
