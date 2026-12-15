use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    #[serde(default = "default_version")]
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub permissions: Vec<String>,
    #[serde(default)]
    pub entry_css: Option<String>,
    #[serde(default)]
    pub entry_js: Option<String>,
}

fn default_version() -> String {
    "1.0.0".to_string()
}

#[derive(Debug, Clone, Serialize)]
pub struct PluginInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub enabled: bool,
    pub permissions: Vec<String>,
    pub has_css: bool,
    pub has_js: bool,
    pub dir: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct LoadedPluginPayload {
    pub id: String,
    pub name: String,
    pub css: String,
    pub js: String,
    pub permissions: Vec<String>,
    pub storage: Value,
}

pub fn sanitize_plugin_id(id: &str) -> Option<String> {
    let clean: String = id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .collect();
    if clean.is_empty() {
        None
    } else {
        Some(clean)
    }
}

fn is_forbidden_extension(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "exe"
            | "dll"
            | "bat"
            | "cmd"
            | "ps1"
            | "vbs"
            | "vbe"
            | "msi"
            | "msp"
            | "scr"
            | "com"
            | "lnk"
            | "hta"
            | "pif"
            | "reg"
            | "inf"
            | "wsf"
            | "wsh"
            | "jse"
            | "cpl"
            | "ocx"
            | "sys"
            | "drv"
            | "jar"
            | "py"
            | "pyw"
            | "sh"
    )
}

fn safe_relative_entry(plugin_dir: &Path, rel: &str) -> Option<PathBuf> {
    if rel.is_empty()
        || rel.chars().any(|c| c.is_control())
        || rel.contains("..")
        || rel.starts_with('/')
        || rel.starts_with('\\')
        || rel.contains(':')
    {
        return None;
    }
    let full = plugin_dir.join(rel);
    let meta = fs::symlink_metadata(&full).ok()?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return None;
    }
    let root_canon = fs::canonicalize(plugin_dir).ok()?;
    let full_canon = fs::canonicalize(&full).ok()?;
    if full_canon.starts_with(&root_canon) {
        Some(full_canon)
    } else {
        None
    }
}

fn validate_archive_entry_path(raw_path: &str) -> Result<(), String> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    if trimmed.chars().any(|c| c.is_control())
        || trimmed.starts_with('/')
        || trimmed.starts_with('\\')
        || trimmed.contains(':')
    {
        return Err(format!(
            "Plugin rejeitado: caminho suspeito no .zip ({trimmed})"
        ));
    }
    for seg in trimmed.split(['/', '\\']) {
        if seg == ".." {
            return Err(format!(
                "Plugin rejeitado: path traversal detectado no .zip ({trimmed})"
            ));
        }
    }
    if let Some(ext) = Path::new(trimmed).extension().and_then(|e| e.to_str())
        && is_forbidden_extension(ext)
    {
        return Err(format!(
            "Plugin rejeitado na auditoria: arquivo proibido ({trimmed})"
        ));
    }
    Ok(())
}

pub fn discover_plugins(plugins_dir: &Path) -> Vec<(PluginManifest, PathBuf)> {
    let mut found = Vec::new();
    let Ok(entries) = fs::read_dir(plugins_dir) else {
        return found;
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let manifest_path = dir.join("plugin.toml");
        if !manifest_path.is_file() {
            continue;
        }
        let Ok(raw) = fs::read_to_string(&manifest_path) else {
            continue;
        };
        let Ok(mut manifest) = toml::from_str::<PluginManifest>(&raw) else {
            continue;
        };
        let Some(clean_id) = sanitize_plugin_id(&manifest.id) else {
            continue;
        };
        manifest.id = clean_id;
        found.push((manifest, dir));
    }
    found.sort_by(|a, b| a.0.id.cmp(&b.0.id));
    found
}

pub fn list_plugins(plugins_dir: &Path) -> Vec<PluginInfo> {
    discover_plugins(plugins_dir)
        .into_iter()
        .map(|(m, dir)| {
            let has_css = m
                .entry_css
                .as_deref()
                .and_then(|r| safe_relative_entry(&dir, r))
                .is_some();
            let has_js = m
                .entry_js
                .as_deref()
                .and_then(|r| safe_relative_entry(&dir, r))
                .is_some();
            PluginInfo {
                id: m.id,
                name: m.name,
                version: m.version,
                description: m.description,
                enabled: m.enabled,
                permissions: m.permissions,
                has_css,
                has_js,
                dir: dir.display().to_string(),
            }
        })
        .collect()
}

fn load_plugin_storage(plugin_dir: &Path) -> Value {
    let path = plugin_dir.join("state.json");
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
        .filter(|v| v.is_object())
        .unwrap_or_else(|| serde_json::json!({}))
}

/// Persists isolated per-plugin JSON storage (`plugins/<id>/state.json`), capped at 256 KB.
pub fn save_plugin_storage(
    plugins_dir: &Path,
    plugin_id: &str,
    storage: &Value,
) -> Result<(), String> {
    let clean_id =
        sanitize_plugin_id(plugin_id).ok_or_else(|| "ID de plugin invalido".to_string())?;
    if !storage.is_object() {
        return Err("Storage do plugin deve ser um objeto JSON".into());
    }
    let serialized =
        serde_json::to_string_pretty(storage).map_err(|e| format!("serialize storage: {e}"))?;
    if serialized.len() > 256 * 1024 {
        return Err("Storage do plugin excede 256 KB".into());
    }
    for (manifest, dir) in discover_plugins(plugins_dir) {
        if manifest.id == clean_id {
            fs::write(dir.join("state.json"), serialized.as_bytes())
                .map_err(|e| format!("write state.json: {e}"))?;
            return Ok(());
        }
    }
    Err(format!("Plugin nao encontrado: {clean_id}"))
}

/// Loads all enabled plugins' CSS, JS and isolated storage payloads. Empty in `--safe-mode`.
pub fn load_active_plugin_payloads(
    plugins_dir: &Path,
    safe_mode: bool,
) -> Vec<LoadedPluginPayload> {
    if safe_mode {
        return Vec::new();
    }
    discover_plugins(plugins_dir)
        .into_iter()
        .filter(|(m, _)| m.enabled)
        .map(|(m, dir)| {
            let allow_css = m.permissions.iter().any(|p| p == "css");
            let allow_js = m.permissions.iter().any(|p| p == "js");
            let css = if allow_css {
                m.entry_css
                    .as_deref()
                    .and_then(|r| safe_relative_entry(&dir, r))
                    .and_then(|p| fs::read_to_string(p).ok())
                    .unwrap_or_default()
            } else {
                String::new()
            };
            let js = if allow_js {
                m.entry_js
                    .as_deref()
                    .and_then(|r| safe_relative_entry(&dir, r))
                    .and_then(|p| fs::read_to_string(p).ok())
                    .unwrap_or_default()
            } else {
                String::new()
            };
            let storage = load_plugin_storage(&dir);
            LoadedPluginPayload {
                id: m.id,
                name: m.name,
                css,
                js,
                permissions: m.permissions,
                storage,
            }
        })
        .collect()
}

pub fn set_plugin_enabled(
    plugins_dir: &Path,
    plugin_id: &str,
    enabled: bool,
) -> Result<String, String> {
    let clean_id =
        sanitize_plugin_id(plugin_id).ok_or_else(|| "ID de plugin invalido".to_string())?;
    for (mut manifest, dir) in discover_plugins(plugins_dir) {
        if manifest.id == clean_id {
            manifest.enabled = enabled;
            let toml_out = toml::to_string_pretty(&manifest)
                .map_err(|e| format!("serialize plugin.toml: {e}"))?;
            fs::write(dir.join("plugin.toml"), toml_out)
                .map_err(|e| format!("write plugin.toml: {e}"))?;
            return Ok(manifest.name);
        }
    }
    Err(format!("Plugin nao encontrado: {clean_id}"))
}

struct TempDirGuard(PathBuf);

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn verify_stage_tree_contained(root_canon: &Path, dir: &Path) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("readdir stage: {e}"))?;
    for entry in entries.flatten() {
        let p = entry.path();
        let meta = fs::symlink_metadata(&p).map_err(|e| format!("stat stage: {e}"))?;
        if meta.file_type().is_symlink() {
            return Err("Plugin rejeitado: links simbolicos nao sao permitidos".into());
        }
        let canon = fs::canonicalize(&p).map_err(|e| format!("canonicalize stage: {e}"))?;
        if !canon.starts_with(root_canon) {
            return Err("Plugin rejeitado: zip-slip detectado fora da pasta de staging".into());
        }
        if meta.is_dir() {
            verify_stage_tree_contained(root_canon, &p)?;
        } else if let Some(ext) = p.extension().and_then(|e| e.to_str())
            && is_forbidden_extension(ext)
        {
            return Err(format!(
                "Plugin rejeitado na auditoria: arquivo proibido ({})",
                p.file_name().unwrap_or_default().to_string_lossy()
            ));
        }
    }
    Ok(())
}

fn audit_zip_archive_listing(zip_path: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(zip_path)
        .map_err(|_| "Arquivo .zip de plugin nao encontrado".to_string())?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err("Arquivo .zip de plugin invalido".into());
    }
    if !zip_path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
    {
        return Err("Somente pacotes .zip sao aceitos para plugins".into());
    }
    if meta.len() > 20 * 1024 * 1024 {
        return Err("Pacote .zip de plugin excede o limite de 20 MB".into());
    }

    let list = Command::new("NanaZipC.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "l",
            "-slt",
            "-sccUTF-8",
            "--",
            &zip_path.display().to_string(),
        ])
        .output()
        .map_err(|_| "Falha ao inspecionar .zip (verifique NanaZipC.exe)".to_string())?;
    if !list.status.success() {
        return Err("Falha ao listar conteudo do .zip (arquivo corrompido ou protegido)".into());
    }

    let stdout = String::from_utf8_lossy(&list.stdout);
    let mut in_entries = false;
    let mut entry_count: usize = 0;
    let mut total_uncompressed: u64 = 0;

    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed == "----------" {
            in_entries = true;
            continue;
        }
        if !in_entries {
            continue;
        }
        if let Some(p) = trimmed.strip_prefix("Path = ") {
            entry_count += 1;
            if entry_count > 200 {
                return Err("Plugin rejeitado: excesso de arquivos no .zip (> 200)".into());
            }
            validate_archive_entry_path(p)?;
        } else if let Some(sz) = trimmed.strip_prefix("Size = ") {
            if let Ok(n) = sz.trim().parse::<u64>() {
                total_uncompressed = total_uncompressed.saturating_add(n);
                if total_uncompressed > 50 * 1024 * 1024 {
                    return Err("Plugin rejeitado: tamanho descompactado excede 50 MB".into());
                }
            }
        } else if let Some(sym) = trimmed.strip_prefix("Symbolic Link = ") {
            if !sym.trim().is_empty() {
                return Err("Plugin rejeitado: links simbolicos no .zip nao sao permitidos".into());
            }
        } else if let Some(attrs) = trimmed.strip_prefix("Attributes = ")
            && (attrs.contains('l') || attrs.contains('L'))
        {
            return Err("Plugin rejeitado: links/reparse points no .zip nao sao permitidos".into());
        }
    }

    Ok(())
}

fn copy_dir_safe(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("mkdir {}: {e}", dst.display()))?;
    for entry in fs::read_dir(src)
        .map_err(|e| format!("readdir: {e}"))?
        .flatten()
    {
        let p = entry.path();
        let meta = fs::symlink_metadata(&p).map_err(|e| format!("stat: {e}"))?;
        if meta.file_type().is_symlink() {
            return Err("Plugin rejeitado: link simbolico detectado na copia".into());
        }
        let name = entry.file_name();
        let target = dst.join(name);
        if meta.is_dir() {
            copy_dir_safe(&p, &target)?;
        } else if meta.is_file() {
            fs::copy(&p, &target).map_err(|e| format!("copy: {e}"))?;
        }
    }
    Ok(())
}

/// Audits and installs a `.zip` plugin package safely (OFF by default until the user enables it).
/// Rejects zip-slip path traversal, symlinks, zip bombs, executables/scripts, and invalid manifests.
pub fn install_plugin_zip(plugins_dir: &Path, zip_path: &Path) -> Result<PluginInfo, String> {
    audit_zip_archive_listing(zip_path)?;

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let stage_guard = TempDirGuard(std::env::temp_dir().join(format!("ttrl_plugin_stage_{stamp}")));
    let stage = &stage_guard.0;
    fs::create_dir_all(stage).map_err(|e| format!("mkdir stage: {e}"))?;
    let stage_canon = fs::canonicalize(stage).map_err(|e| format!("canonicalize stage: {e}"))?;

    let out = Command::new("NanaZipC.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "x",
            "-y",
            "-sccUTF-8",
            &format!("-o{}", stage.display()),
            "--",
            &zip_path.display().to_string(),
        ])
        .output();
    let extracted = out.is_ok_and(|o| o.status.success());
    if !extracted {
        return Err("Falha ao extrair .zip (verifique NanaZipC.exe)".into());
    }

    verify_stage_tree_contained(&stage_canon, stage)?;

    // Locate plugin.toml either at stage root or one level down
    let plugin_root = if stage.join("plugin.toml").is_file() {
        stage.clone()
    } else {
        let sub = fs::read_dir(stage).ok().and_then(|mut it| {
            it.find_map(|e| {
                let p = e.ok()?.path();
                if p.is_dir() && p.join("plugin.toml").is_file() {
                    Some(p)
                } else {
                    None
                }
            })
        });
        match sub {
            Some(p) => p,
            None => {
                return Err("plugin.toml nao encontrado dentro do .zip".into());
            }
        }
    };

    let raw = fs::read_to_string(plugin_root.join("plugin.toml"))
        .map_err(|e| format!("ler plugin.toml: {e}"))?;
    let mut manifest =
        toml::from_str::<PluginManifest>(&raw).map_err(|e| format!("plugin.toml invalido: {e}"))?;
    let Some(clean_id) = sanitize_plugin_id(&manifest.id) else {
        return Err("ID do plugin invalido".into());
    };
    manifest.id = clean_id.clone();
    manifest.name = manifest.name.chars().filter(|c| !c.is_control()).take(80).collect();
    manifest.description = manifest
        .description
        .chars()
        .filter(|c| !c.is_control())
        .take(300)
        .collect();
    manifest.version = manifest
        .version
        .chars()
        .filter(|c| !c.is_control())
        .take(32)
        .collect();
    // Always install disabled first so the user reviews permissions before enabling!
    manifest.enabled = false;
    manifest
        .permissions
        .retain(|p| matches!(p.as_str(), "css" | "js" | "storage"));
    manifest.permissions.sort();
    manifest.permissions.dedup();

    if let Some(css_rel) = manifest.entry_css.as_deref()
        && (!css_rel.to_ascii_lowercase().ends_with(".css")
            || safe_relative_entry(&plugin_root, css_rel).is_none())
    {
        return Err("entry_css invalido ou fora da pasta do plugin".into());
    }
    if let Some(js_rel) = manifest.entry_js.as_deref()
        && (!js_rel.to_ascii_lowercase().ends_with(".js")
            || safe_relative_entry(&plugin_root, js_rel).is_none())
    {
        return Err("entry_js invalido ou fora da pasta do plugin".into());
    }

    fs::create_dir_all(plugins_dir).map_err(|e| format!("mkdir plugins: {e}"))?;
    let dest = plugins_dir.join(&clean_id);
    if dest.exists() {
        let _ = fs::remove_dir_all(&dest);
    }
    copy_dir_safe(&plugin_root, &dest)?;
    let audited_toml = toml::to_string_pretty(&manifest)
        .map_err(|e| format!("serialize audited manifest: {e}"))?;
    fs::write(dest.join("plugin.toml"), audited_toml)
        .map_err(|e| format!("write audited manifest: {e}"))?;

    list_plugins(plugins_dir)
        .into_iter()
        .find(|p| p.id == clean_id)
        .ok_or_else(|| "Falha ao registrar plugin instalado".into())
}

pub fn spawn_plugins_watcher<F>(plugins_dir: PathBuf, on_change: F) -> Option<RecommendedWatcher>
where
    F: Fn() + Send + 'static,
{
    let _ = fs::create_dir_all(&plugins_dir);
    let (tx, rx) = mpsc::channel::<notify::Result<Event>>();
    let mut watcher = notify::recommended_watcher(move |res| {
        let _ = tx.send(res);
    })
    .ok()?;

    if watcher.watch(&plugins_dir, RecursiveMode::Recursive).is_err() {
        return None;
    }

    std::thread::spawn(move || {
        let mut last_fire = Instant::now() - Duration::from_secs(5);
        while let Ok(evt_res) = rx.recv() {
            if let Ok(evt) = evt_res {
                let relevant = evt.paths.iter().any(|p| {
                    p.extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|ext| matches!(ext.to_ascii_lowercase().as_str(), "css" | "js" | "toml"))
                });
                if relevant && last_fire.elapsed() >= Duration::from_millis(240) {
                    last_fire = Instant::now();
                    std::thread::sleep(Duration::from_millis(50));
                    on_change();
                }
            }
        }
    });

    Some(watcher)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovers_starter_plugins_and_respects_safe_mode() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("plugins");
        let list = list_plugins(&dir);
        assert!(list.len() >= 2, "Expected at least 2 starter plugins");
        assert!(list.iter().any(|p| p.id == "cinema-focus" && !p.enabled));
        assert!(load_active_plugin_payloads(&dir, true).is_empty());
    }

    #[test]
    fn rejects_path_traversal_in_entry() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("plugins")
            .join("cinema-focus");
        assert!(safe_relative_entry(&dir, "../../Cargo.toml").is_none());
        assert!(safe_relative_entry(&dir, "style.css").is_some());
        assert!(validate_archive_entry_path("../escape.js").is_err());
        assert!(validate_archive_entry_path("sub/../../escape.js").is_err());
        assert!(validate_archive_entry_path("/abs/path.js").is_err());
        assert!(validate_archive_entry_path("C:\\Windows\\evil.css").is_err());
        assert!(validate_archive_entry_path("dropper.exe").is_err());
        assert!(validate_archive_entry_path("shortcut.lnk").is_err());
        assert!(validate_archive_entry_path("my-plugin/style.css").is_ok());
    }

    #[test]
    fn plugin_isolated_storage_persists_json() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("ttrl_plug_store_{stamp}"));
        let pdir = dir.join("demo");
        fs::create_dir_all(&pdir).unwrap();
        fs::write(
            pdir.join("plugin.toml"),
            "id = \"demo\"\nname = \"Demo\"\nenabled = true\npermissions = [\"storage\"]\n",
        )
        .unwrap();
        save_plugin_storage(&dir, "demo", &serde_json::json!({"clicks": 42})).unwrap();
        let payloads = load_active_plugin_payloads(&dir, false);
        assert_eq!(payloads.len(), 1);
        assert_eq!(payloads[0].storage["clicks"], 42);
        let _ = fs::remove_dir_all(&dir);
    }
}
