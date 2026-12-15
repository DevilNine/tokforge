use crate::config::resolve_rel_path;
use std::fs;
use std::path::{Path, PathBuf};

pub fn sanitize_profile_name(name: &str) -> String {
    let clean: String = name
        .trim()
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .take(32)
        .collect();
    if clean.is_empty() {
        "default".to_string()
    } else {
        clean
    }
}

/// Keeps `"default"` mapped to the existing `user_data_dir` (`data/webview2-profile`) so
/// the user's existing login is never disturbed, while additional profiles live in `data/profiles/<name>/`.
pub fn resolve_named_profile_dir(base_dir: &Path, profile_name: &str, default_rel: &str) -> PathBuf {
    let clean = sanitize_profile_name(profile_name);
    if clean == "default" {
        resolve_rel_path(base_dir, default_rel)
    } else {
        base_dir.join("data").join("profiles").join(clean)
    }
}

pub fn list_profiles(base_dir: &Path) -> Vec<String> {
    let mut out = vec!["default".to_string()];
    let profiles_root = base_dir.join("data").join("profiles");
    if let Ok(entries) = fs::read_dir(profiles_root) {
        for entry in entries.flatten() {
            if entry.path().is_dir()
                && let Some(name) = entry.file_name().to_str()
            {
                let clean = sanitize_profile_name(name);
                if clean != "default" {
                    out.push(clean);
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

pub fn create_profile(base_dir: &Path, name: &str) -> Result<String, String> {
    let clean = sanitize_profile_name(name);
    if clean == "default" {
        return Ok(clean);
    }
    let dir = base_dir.join("data").join("profiles").join(&clean);
    fs::create_dir_all(&dir).map_err(|e| format!("criar perfil {clean}: {e}"))?;
    Ok(clean)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_profile_preserves_existing_path_and_blocks_traversal() {
        let base = Path::new("C:/app");
        let p = resolve_named_profile_dir(base, "default", "data/webview2-profile");
        assert!(p.ends_with("webview2-profile"));
        let p2 = resolve_named_profile_dir(base, "../CreatorProfile!!", "data/webview2-profile");
        assert!(p2.ends_with("creatorprofile"));
    }
}
