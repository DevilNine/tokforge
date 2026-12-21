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
    let path = rel_norm.as_bytes();
    SAFE_CACHE_REL_PATHS.iter().any(|prefix| {
        // Compare ASCII allowlist entries without slicing through a UTF-8 character.
        path.get(..prefix.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(prefix.as_bytes()))
            && matches!(path.get(prefix.len()), None | Some(b'/'))
    })
}

fn is_link_or_reparse(meta: &fs::Metadata) -> bool {
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    {
        false
    }
}

fn is_plain_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir() && !is_link_or_reparse(&m))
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
        if is_link_or_reparse(&meta) {
            continue;
        }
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
    if !is_plain_dir(profile_dir) {
        return Vec::new();
    }
    SAFE_CACHE_REL_PATHS
        .iter()
        .filter_map(|rel| {
            // Checking only the final directory misses a redirected parent further up.
            let mut dir = profile_dir.to_owned();
            for component in Path::new(rel).components() {
                dir.push(component);
                if !is_plain_dir(&dir) {
                    return None;
                }
            }
            Some(dir)
        })
        .collect()
}

pub fn measure_profile_cache(profile_dir: &Path) -> CacheReport {
    let mut total_profile_bytes = 0u64;
    let mut disposable_cache_bytes = 0u64;
    if is_plain_dir(profile_dir) {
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

fn remove_contents_best_effort(
    dir: &Path,
    removed_bytes: &mut u64,
    removed_files: &mut u64,
    skipped: &mut u64,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if is_link_or_reparse(&meta) {
            continue;
        }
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
        if is_plain_dir(&cache_dir) {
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
    fn allowlist_handles_unicode_and_requires_a_component_boundary() {
        for prefix in SAFE_CACHE_REL_PATHS {
            // The allowlist's byte length may fall inside a localized directory name.
            let localized = format!("{}é/dados", "a".repeat(prefix.len() - 1));
            assert!(!is_safe_cache_rel(&localized));
            assert!(is_safe_cache_rel(&prefix.to_ascii_uppercase()));
            assert!(is_safe_cache_rel(&format!("{prefix}/vídeos")));
            assert!(!is_safe_cache_rel(&format!("{prefix}Extra")));
        }
    }

    #[cfg(any(unix, windows))]
    #[test]
    fn directory_aliases_are_not_part_of_the_disposable_cache() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let test_dir = std::env::temp_dir().join(format!("tokforge-cache-alias-{stamp}"));
        let profile = test_dir.join("profile");
        let other = test_dir.join("other");
        let payload = Path::new("Cache/Cache_Data");
        fs::create_dir_all(other.join(payload)).unwrap();
        fs::write(other.join(payload).join("sample.txt"), b"keep").unwrap();
        let base = profile.join("EBWebView");
        fs::create_dir_all(&base).unwrap();
        let alias = base.join("Default");

        #[cfg(unix)]
        std::os::unix::fs::symlink(&other, &alias).unwrap();
        #[cfg(windows)]
        {
            // A directory junction needs no Developer Mode or elevation.
            let status = std::process::Command::new("powershell.exe")
                .args(["-NoProfile", "-NonInteractive", "-Command",
                    "$ErrorActionPreference='Stop'; New-Item -ItemType Junction -Path $env:TOKFORGE_TEST_LINK -Target $env:TOKFORGE_TEST_TARGET | Out-Null"])
                .env("TOKFORGE_TEST_LINK", &alias)
                .env("TOKFORGE_TEST_TARGET", &other)
                .status().unwrap();
            assert!(status.success(), "create fixture directory junction");
        }

        assert!(!is_plain_dir(&alias));
        assert_eq!(measure_profile_cache(&alias).total_profile_bytes, 0);
        assert!(safe_cache_dirs(&profile).is_empty());
        let report = measure_profile_cache(&profile);
        assert_eq!(
            (report.total_profile_bytes, report.disposable_cache_bytes),
            (0, 0)
        );
        assert_eq!(purge_disposable_cache(&profile).removed_files, 0);
        assert_eq!(
            fs::read(other.join(payload).join("sample.txt")).unwrap(),
            b"keep"
        );

        // Exercise the independent recursive walk too, not just root validation.
        let parked = base.join("parked");
        fs::rename(&alias, &parked).unwrap();
        let real_cache = base.join("Default").join(payload);
        fs::create_dir_all(&real_cache).unwrap();
        let inner_alias = real_cache.join("alias");
        fs::rename(&parked, &inner_alias).unwrap();
        fs::write(real_cache.join("disposable.bin"), b"ok").unwrap();
        assert_eq!(measure_profile_cache(&profile).disposable_cache_bytes, 2);
        let purged = purge_disposable_cache(&profile);
        assert_eq!((purged.removed_files, purged.removed_bytes), (1, 2));
        assert_eq!(
            fs::read(other.join(payload).join("sample.txt")).unwrap(),
            b"keep"
        );

        #[cfg(unix)]
        fs::remove_file(&inner_alias).unwrap();
        #[cfg(windows)]
        fs::remove_dir(&inner_alias).unwrap();
        fs::remove_dir_all(test_dir).unwrap();
    }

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
