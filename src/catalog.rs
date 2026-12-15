use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
pub struct FontSpec {
    pub family: String,
    pub label: String,
    /// Empty for built-in system fonts; filename under `assets/fonts/files/` for user-supplied fonts.
    pub file: String,
    pub weight: String,
    pub system: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThemePreset {
    pub id: String,
    pub name: String,
    pub background: String,
    #[serde(default)]
    pub shader: String,
    pub font: String,
    pub text_color: String,
    pub accent: String,
    pub bg_dim: f32,
    pub bg_blur: u8,
    pub surface_opacity: f32,
    #[serde(default)]
    pub builtin: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct CatalogSnapshot {
    pub fonts: Vec<FontSpec>,
    pub shaders: Vec<String>,
    pub builtin_presets: Vec<ThemePreset>,
    pub custom_bg_files: Vec<String>,
    pub custom_sticker_files: Vec<String>,
}

const SYSTEM_FONTS: &[(&str, &str)] = &[
    ("Segoe UI Variable", "Segoe UI Variable (Windows 11)"),
    ("Cascadia Code", "Cascadia Code (Monospace)"),
    ("Consolas", "Consolas (Terminal)"),
    ("Bahnschrift", "Bahnschrift (Geometric)"),
    ("Trebuchet MS", "Trebuchet MS (Clean Sans)"),
    ("Georgia", "Georgia (Editorial Serif)"),
];

pub fn builtin_presets() -> Vec<ThemePreset> {
    vec![
        ThemePreset {
            id: "oled-obsidian".into(),
            name: "OLED Obsidian".into(),
            background: "none".into(),
            shader: "none".into(),
            font: "Segoe UI Variable".into(),
            text_color: "#f4f4f5".into(),
            accent: "#22d3ee".into(),
            bg_dim: 0.0,
            bg_blur: 0,
            surface_opacity: 0.94,
            builtin: true,
        },
        ThemePreset {
            id: "aurora-cyber".into(),
            name: "Aurora Cyber".into(),
            background: "shader:aurora-mesh".into(),
            shader: "none".into(),
            font: "Segoe UI Variable".into(),
            text_color: "#e2f5ff".into(),
            accent: "#22d3ee".into(),
            bg_dim: 0.22,
            bg_blur: 0,
            surface_opacity: 0.66,
            builtin: true,
        },
        ThemePreset {
            id: "starfield-deep".into(),
            name: "Starfield Deep".into(),
            background: "shader:starfield-oled".into(),
            shader: "none".into(),
            font: "Bahnschrift".into(),
            text_color: "#dbeafe".into(),
            accent: "#8b5cf6".into(),
            bg_dim: 0.18,
            bg_blur: 0,
            surface_opacity: 0.68,
            builtin: true,
        },
        ThemePreset {
            id: "midnight-cyan".into(),
            name: "Midnight Cyan".into(),
            background: "shader:aurora-mesh".into(),
            shader: "film-grain".into(),
            font: "Trebuchet MS".into(),
            text_color: "#cffafe".into(),
            accent: "#06b6d4".into(),
            bg_dim: 0.36,
            bg_blur: 0,
            surface_opacity: 0.72,
            builtin: true,
        },
        ThemePreset {
            id: "crimson-studio".into(),
            name: "Crimson Studio".into(),
            background: "shader:aurora-mesh".into(),
            shader: "audio-neon-pulse".into(),
            font: "Segoe UI Variable".into(),
            text_color: "#ffe4e6".into(),
            accent: "#f91880".into(),
            bg_dim: 0.34,
            bg_blur: 0,
            surface_opacity: 0.70,
            builtin: true,
        },
        ThemePreset {
            id: "phosphor-terminal".into(),
            name: "Phosphor Terminal".into(),
            background: "shader:starfield-oled".into(),
            shader: "crt-subtle".into(),
            font: "Cascadia Code".into(),
            text_color: "#86efac".into(),
            accent: "#10b981".into(),
            bg_dim: 0.44,
            bg_blur: 0,
            surface_opacity: 0.76,
            builtin: true,
        },
        ThemePreset {
            id: "crt-retro".into(),
            name: "CRT Retro".into(),
            background: "shader:starfield-oled".into(),
            shader: "dither-matrix".into(),
            font: "Consolas".into(),
            text_color: "#fef08a".into(),
            accent: "#f59e0b".into(),
            bg_dim: 0.40,
            bg_blur: 0,
            surface_opacity: 0.74,
            builtin: true,
        },
        ThemePreset {
            id: "native".into(),
            name: "TikTok Native".into(),
            background: "none".into(),
            shader: "none".into(),
            font: "".into(),
            text_color: "".into(),
            accent: "#22d3ee".into(),
            bg_dim: 0.0,
            bg_blur: 0,
            surface_opacity: 1.0,
            builtin: true,
        },
    ]
}

pub fn sanitize_filename(name: &str) -> Option<String> {
    let clean: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        .collect();
    if clean.is_empty() || clean.contains("..") || clean.starts_with('.') {
        None
    } else {
        Some(clean)
    }
}

fn prettify_font_stem(stem: &str) -> String {
    stem.split(['-', '_'])
        .filter(|s| !s.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Returns built-in Windows system fonts plus any user-supplied `.woff2`/`.ttf`/`.otf` in `assets/fonts/files/`.
pub fn list_fonts(assets_dir: &Path) -> Vec<FontSpec> {
    let mut out: Vec<FontSpec> = SYSTEM_FONTS
        .iter()
        .map(|(family, label)| FontSpec {
            family: (*family).to_string(),
            label: (*label).to_string(),
            file: String::new(),
            weight: "100 900".to_string(),
            system: true,
        })
        .collect();

    let dir = assets_dir.join("fonts").join("files");
    if let Ok(entries) = fs::read_dir(dir) {
        let mut custom = Vec::new();
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file()
                && let Some(ext) = p.extension().and_then(|e| e.to_str())
                && matches!(ext.to_ascii_lowercase().as_str(), "woff2" | "ttf" | "otf")
                && let Some(file_name) = p.file_name().and_then(|s| s.to_str())
                && let Some(stem) = p.file_stem().and_then(|s| s.to_str())
            {
                let family = prettify_font_stem(stem);
                if !family.is_empty()
                    && !out
                        .iter()
                        .any(|f| f.family.eq_ignore_ascii_case(&family))
                {
                    custom.push(FontSpec {
                        label: format!("{family} (Custom)"),
                        family,
                        file: file_name.to_string(),
                        weight: "100 900".to_string(),
                        system: false,
                    });
                }
            }
        }
        custom.sort_by(|a, b| a.family.cmp(&b.family));
        out.extend(custom);
    }

    out
}

fn list_images_in_dir(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file()
                && let Some(ext) = p.extension().and_then(|e| e.to_str())
                && matches!(
                    ext.to_ascii_lowercase().as_str(),
                    "webp" | "png" | "jpg" | "jpeg" | "gif"
                )
                && let Some(name) = p.file_name().and_then(|s| s.to_str())
            {
                out.push(name.to_string());
            }
        }
    }
    out.sort();
    out
}

pub fn list_shaders(assets_dir: &Path) -> Vec<String> {
    let dir = assets_dir.join("shaders");
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("frag"))
                && let Some(stem) = p.file_stem().and_then(|s| s.to_str())
            {
                out.push(stem.to_string());
            }
        }
    }
    out.sort();
    out
}

pub fn build_catalog_snapshot(assets_dir: &Path) -> CatalogSnapshot {
    CatalogSnapshot {
        fonts: list_fonts(assets_dir),
        shaders: list_shaders(assets_dir),
        builtin_presets: builtin_presets(),
        custom_bg_files: list_images_in_dir(&assets_dir.join("custom-bg")),
        custom_sticker_files: list_images_in_dir(&assets_dir.join("custom-stickers")),
    }
}

fn font_mime(file: &str) -> &'static str {
    let lower = file.to_ascii_lowercase();
    if lower.ends_with(".woff2") {
        "font/woff2"
    } else if lower.ends_with(".ttf") {
        "font/ttf"
    } else {
        "font/otf"
    }
}

fn image_mime(file: &str) -> &'static str {
    let lower = file.to_ascii_lowercase();
    if lower.ends_with(".png") {
        "image/png"
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        "image/jpeg"
    } else if lower.ends_with(".gif") {
        "image/gif"
    } else {
        "image/webp"
    }
}

pub fn load_font_data_uri(assets_dir: &Path, family: &str) -> Option<(String, String)> {
    let trimmed = family.trim();
    if trimmed.is_empty()
        || SYSTEM_FONTS
            .iter()
            .any(|(sys, _)| sys.eq_ignore_ascii_case(trimmed))
    {
        return None;
    }
    let fonts = list_fonts(assets_dir);
    let spec = fonts
        .into_iter()
        .find(|f| !f.system && f.family.eq_ignore_ascii_case(trimmed))?;
    let safe_file = sanitize_filename(&spec.file)?;
    let path = assets_dir.join("fonts").join("files").join(&safe_file);
    let bytes = fs::read(path).ok()?;
    let uri = format!(
        "data:{};base64,{}",
        font_mime(&safe_file),
        BASE64.encode(bytes)
    );
    Some((uri, spec.weight))
}

pub fn load_background_image_data_uri(assets_dir: &Path, bg_spec: &str) -> Option<String> {
    let custom = bg_spec.strip_prefix("custom:")?;
    let safe = sanitize_filename(custom)?;
    let path = assets_dir.join("custom-bg").join(&safe);
    let bytes = fs::read(path).ok()?;
    let mime = image_mime(&safe);
    Some(format!("data:{mime};base64,{}", BASE64.encode(bytes)))
}

pub fn load_background_shader_frag(assets_dir: &Path, bg_spec: &str) -> Option<(String, String)> {
    let id = bg_spec.strip_prefix("shader:")?;
    let safe = sanitize_filename(id)?;
    let frag = load_shader_frag(assets_dir, &safe)?;
    Some((safe, frag))
}

pub fn load_sticker_data_uri(assets_dir: &Path, sticker_spec: &str) -> Option<String> {
    let custom = sticker_spec.strip_prefix("custom:")?;
    let safe = sanitize_filename(custom)?;
    let bytes = fs::read(assets_dir.join("custom-stickers").join(&safe)).ok()?;
    Some(format!(
        "data:{};base64,{}",
        image_mime(&safe),
        BASE64.encode(bytes)
    ))
}

pub fn load_shader_frag(assets_dir: &Path, shader_id: &str) -> Option<String> {
    if shader_id.is_empty() || shader_id == "none" {
        return None;
    }
    let safe = sanitize_filename(shader_id)?;
    fs::read_to_string(assets_dir.join("shaders").join(format!("{safe}.frag"))).ok()
}

fn save_uploaded_image(
    dir: &Path,
    filename: &str,
    data_url: &str,
    max_bytes: usize,
) -> Result<String, String> {
    let (header, b64) = data_url
        .split_once(";base64,")
        .ok_or_else(|| "Invalid image format".to_string())?;
    let ext = match header {
        "data:image/webp" => "webp",
        "data:image/png" => "png",
        "data:image/jpeg" => "jpg",
        "data:image/gif" => "gif",
        _ => return Err("Unsupported image type (use webp/png/jpg/gif)".to_string()),
    };

    let raw = BASE64
        .decode(b64)
        .map_err(|e| format!("Failed to decode base64: {e}"))?;
    if raw.len() > max_bytes {
        return Err(format!(
            "Image exceeds {} MB limit",
            max_bytes / (1024 * 1024)
        ));
    }

    let stem = filename
        .rsplit_once('.')
        .map(|(s, _)| s)
        .unwrap_or(filename);
    let safe_stem: String = stem
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .take(40)
        .collect();
    let final_name = if safe_stem.is_empty() {
        format!("custom.{ext}")
    } else {
        format!("{safe_stem}.{ext}")
    };

    fs::create_dir_all(dir).map_err(|e| format!("mkdir {}: {e}", dir.display()))?;
    fs::write(dir.join(&final_name), raw).map_err(|e| format!("write: {e}"))?;
    Ok(final_name)
}

pub fn save_custom_bg_data_url(
    assets_dir: &Path,
    filename: &str,
    data_url: &str,
) -> Result<String, String> {
    save_uploaded_image(
        &assets_dir.join("custom-bg"),
        filename,
        data_url,
        8 * 1024 * 1024,
    )
}

pub fn save_custom_sticker_data_url(
    assets_dir: &Path,
    filename: &str,
    data_url: &str,
) -> Result<String, String> {
    save_uploaded_image(
        &assets_dir.join("custom-stickers"),
        filename,
        data_url,
        4 * 1024 * 1024,
    )
}

#[derive(Debug, Clone, Serialize)]
pub struct AssetCounts {
    pub system_fonts: usize,
    pub custom_fonts: usize,
    pub shaders: usize,
    pub builtin_presets: usize,
    pub custom_backgrounds: usize,
    pub custom_stickers: usize,
}

pub fn verify_assets_on_disk(assets_dir: &Path) -> AssetCounts {
    let all_fonts = list_fonts(assets_dir);
    let system_fonts = all_fonts.iter().filter(|f| f.system).count();
    let custom_fonts = all_fonts.len().saturating_sub(system_fonts);
    AssetCounts {
        system_fonts,
        custom_fonts,
        shaders: list_shaders(assets_dir).len(),
        builtin_presets: builtin_presets().len(),
        custom_backgrounds: list_images_in_dir(&assets_dir.join("custom-bg")).len(),
        custom_stickers: list_images_in_dir(&assets_dir.join("custom-stickers")).len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mit_shaders_and_presets_exist_without_third_party_assets() {
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        let counts = verify_assets_on_disk(&assets);
        assert!(counts.system_fonts >= 6);
        assert!(counts.shaders >= 6, "expected >= 6 original MIT GLSL shaders");
        assert_eq!(counts.builtin_presets, 8);
        assert!(load_shader_frag(&assets, "aurora-mesh").is_some());
        assert!(load_shader_frag(&assets, "starfield-oled").is_some());
        assert!(load_shader_frag(&assets, "crt-subtle").is_some());
    }

    #[test]
    fn sanitize_filename_rejects_traversal() {
        assert_eq!(sanitize_filename("../evil.png"), None);
        assert_eq!(sanitize_filename(".hidden.png"), None);
        assert_eq!(
            sanitize_filename("wallpaper_01.webp"),
            Some("wallpaper_01.webp".to_string())
        );
    }
}
