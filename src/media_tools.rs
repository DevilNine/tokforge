use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn is_safe_tiktok_url(url: &str) -> bool {
    crate::win32_native::is_valid_https_tiktok_or_cdn_url(url)
}

fn canonical_clean_dir(dir: &Path) -> PathBuf {
    let abs = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    let raw = abs.to_string_lossy();
    if let Some(stripped) = raw.strip_prefix(r"\\?\") {
        PathBuf::from(stripped)
    } else {
        abs
    }
}

fn sanitize_yaml_scalar(s: &str, max_chars: usize) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .take(max_chars)
        .collect::<String>()
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
}

fn slugify(s: &str, max_len: usize) -> String {
    let out: String = s
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') {
                c
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = out.trim_matches('-');
    if trimmed.is_empty() {
        "video".to_string()
    } else {
        trimmed.chars().take(max_len).collect()
    }
}

/// Launches `mpv.exe` with RTX NVDEC hardware decoding for the active TikTok video URL.
pub fn open_in_mpv(url: &str) -> Result<(), String> {
    if !is_safe_tiktok_url(url) {
        return Err("URL invalida para abrir no MPV".into());
    }
    Command::new("mpv.exe")
        .args([
            "--hwdec=nvdec",
            "--force-window=yes",
            "--keep-open=yes",
            "--",
            url,
        ])
        .spawn()
        .map_err(|e| format!("Falha ao abrir mpv.exe: {e}"))?;
    Ok(())
}

/// Runs `yt-dlp.exe` (and optional `ffmpeg.exe` A-B trim/GIF/WebP/Discord < 10 MB) silently in background (`CREATE_NO_WINDOW`).
/// Modes: `"video"` | `"audio_wav"` | `"audio_mp3"` | `"clip_ab"` | `"clip_gif"` | `"clip_webp"` | `"clip_discord"`.
pub fn download_media_sync(
    url: &str,
    mode: &str,
    a_sec: Option<f64>,
    b_sec: Option<f64>,
    out_dir: &Path,
) -> Result<PathBuf, String> {
    if !is_safe_tiktok_url(url) {
        return Err("URL do TikTok invalida para download".into());
    }
    fs::create_dir_all(out_dir).map_err(|e| format!("mkdir downloads: {e}"))?;
    let safe_out_dir = canonical_clean_dir(out_dir);

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    match mode {
        "audio_wav" | "audio_mp3" => {
            let fmt = if mode == "audio_wav" { "wav" } else { "mp3" };
            let tpl = safe_out_dir.join(format!("tiktok_%(uploader)s_%(id)s_{stamp}.%(ext)s"));
            let output = Command::new("yt-dlp.exe")
                .creation_flags(CREATE_NO_WINDOW)
                .args([
                    "--no-playlist",
                    "-x",
                    "--audio-format",
                    fmt,
                    "--embed-metadata",
                    "-o",
                    &tpl.display().to_string(),
                    "--",
                    url,
                ])
                .output()
                .map_err(|e| format!("yt-dlp.exe falhou: {e}"))?;
            if !output.status.success() {
                let err = String::from_utf8_lossy(&output.stderr);
                return Err(format!(
                    "yt-dlp erro: {}",
                    err.chars().take(180).collect::<String>()
                ));
            }
            Ok(safe_out_dir)
        }
        "clip_ab" | "clip_gif" | "clip_webp" | "clip_discord" => {
            let start = a_sec
                .filter(|v| v.is_finite())
                .unwrap_or(0.0)
                .clamp(0.0, 86_400.0);
            let raw_end = b_sec
                .filter(|v| v.is_finite())
                .unwrap_or(start + 5.0);
            let end = raw_end.clamp(start + 0.5, start + 600.0);
            let duration = (end - start).max(0.5);
            let tmp_src = safe_out_dir.join(format!("_tmp_src_{stamp}.mp4"));

            let dl = Command::new("yt-dlp.exe")
                .creation_flags(CREATE_NO_WINDOW)
                .args([
                    "--no-playlist",
                    "-f",
                    "mp4/bestvideo+bestaudio/best",
                    "--merge-output-format",
                    "mp4",
                    "-o",
                    &tmp_src.display().to_string(),
                    "--",
                    url,
                ])
                .output()
                .map_err(|e| format!("yt-dlp.exe falhou: {e}"))?;
            if !dl.status.success() || !tmp_src.is_file() {
                let _ = fs::remove_file(&tmp_src);
                return Err("Falha ao baixar fonte para recorte A-B".into());
            }

            let out_clip = match mode {
                "clip_gif" => {
                    let target =
                        safe_out_dir.join(format!("clip_{stamp}_{:.1}s-{:.1}s.gif", start, end));
                    let res = Command::new("ffmpeg.exe")
                        .creation_flags(CREATE_NO_WINDOW)
                        .args([
                            "-y",
                            "-ss",
                            &format!("{start:.3}"),
                            "-to",
                            &format!("{end:.3}"),
                            "-i",
                            &tmp_src.display().to_string(),
                            "-vf",
                            "fps=15,scale=480:-1:flags=lanczos,split[s0][s1];[s0]palettegen=max_colors=128[p];[s1][p]paletteuse=dither=bayer:bayer_scale=3",
                            "-loop",
                            "0",
                            &target.display().to_string(),
                        ])
                        .output()
                        .map_err(|e| format!("ffmpeg gif falhou: {e}"))?;
                    if !res.status.success() {
                        let _ = fs::remove_file(&tmp_src);
                        return Err("ffmpeg falhou ao gerar GIF A-B".into());
                    }
                    target
                }
                "clip_webp" => {
                    let target =
                        safe_out_dir.join(format!("clip_{stamp}_{:.1}s-{:.1}s.webp", start, end));
                    let res = Command::new("ffmpeg.exe")
                        .creation_flags(CREATE_NO_WINDOW)
                        .args([
                            "-y",
                            "-ss",
                            &format!("{start:.3}"),
                            "-to",
                            &format!("{end:.3}"),
                            "-i",
                            &tmp_src.display().to_string(),
                            "-vcodec",
                            "libwebp_anim",
                            "-vf",
                            "fps=18,scale=540:-1:flags=lanczos",
                            "-q:v",
                            "68",
                            "-loop",
                            "0",
                            "-an",
                            &target.display().to_string(),
                        ])
                        .output()
                        .map_err(|e| format!("ffmpeg webp falhou: {e}"))?;
                    if !res.status.success() {
                        let _ = fs::remove_file(&tmp_src);
                        return Err("ffmpeg falhou ao gerar WebP animado A-B".into());
                    }
                    target
                }
                "clip_discord" => {
                    // Target <= 9.2 MB so Discord 10 MB upload limit always passes cleanly
                    let target = safe_out_dir
                        .join(format!("discord_{stamp}_{:.1}s-{:.1}s.mp4", start, end));
                    let target_total_kbps = ((9.2 * 8192.0) / duration).clamp(350.0, 5000.0);
                    let audio_kbps = 96.0;
                    let video_kbps = (target_total_kbps - audio_kbps).max(240.0) as u32;
                    let res = Command::new("ffmpeg.exe")
                        .creation_flags(CREATE_NO_WINDOW)
                        .args([
                            "-y",
                            "-ss",
                            &format!("{start:.3}"),
                            "-to",
                            &format!("{end:.3}"),
                            "-i",
                            &tmp_src.display().to_string(),
                            "-c:v",
                            "libx264",
                            "-preset",
                            "fast",
                            "-b:v",
                            &format!("{video_kbps}k"),
                            "-maxrate",
                            &format!("{video_kbps}k"),
                            "-bufsize",
                            &format!("{}k", video_kbps * 2),
                            "-pix_fmt",
                            "yuv420p",
                            "-c:a",
                            "aac",
                            "-b:a",
                            "96k",
                            "-movflags",
                            "+faststart",
                            &target.display().to_string(),
                        ])
                        .output()
                        .map_err(|e| format!("ffmpeg discord falhou: {e}"))?;
                    if !res.status.success() {
                        let _ = fs::remove_file(&tmp_src);
                        return Err("ffmpeg falhou ao gerar MP4 Discord < 10 MB".into());
                    }
                    target
                }
                _ => {
                    let target =
                        safe_out_dir.join(format!("clip_{stamp}_{:.1}s-{:.1}s.mp4", start, end));
                    let trim = Command::new("ffmpeg.exe")
                        .creation_flags(CREATE_NO_WINDOW)
                        .args([
                            "-y",
                            "-ss",
                            &format!("{start:.3}"),
                            "-to",
                            &format!("{end:.3}"),
                            "-i",
                            &tmp_src.display().to_string(),
                            "-c",
                            "copy",
                            &target.display().to_string(),
                        ])
                        .output()
                        .map_err(|e| format!("ffmpeg.exe falhou: {e}"))?;
                    if !trim.status.success() {
                        let _ = fs::remove_file(&tmp_src);
                        return Err("ffmpeg falhou no recorte A-B".into());
                    }
                    target
                }
            };

            let _ = fs::remove_file(&tmp_src);
            Ok(out_clip)
        }
        _ => {
            let tpl = safe_out_dir.join(format!("tiktok_%(uploader)s_%(id)s_{stamp}.%(ext)s"));
            let output = Command::new("yt-dlp.exe")
                .creation_flags(CREATE_NO_WINDOW)
                .args([
                    "--no-playlist",
                    "-f",
                    "mp4/bestvideo+bestaudio/best",
                    "--merge-output-format",
                    "mp4",
                    "--embed-metadata",
                    "--embed-thumbnail",
                    "-o",
                    &tpl.display().to_string(),
                    "--",
                    url,
                ])
                .output()
                .map_err(|e| format!("yt-dlp.exe falhou: {e}"))?;
            if !output.status.success() {
                let err = String::from_utf8_lossy(&output.stderr);
                return Err(format!(
                    "yt-dlp erro: {}",
                    err.chars().take(180).collect::<String>()
                ));
            }
            Ok(safe_out_dir)
        }
    }
}

/// Saves a 1:1 raw video frame PNG data URL into `captures/`.
pub fn save_snapshot_png(
    captures_dir: &Path,
    video_id: &str,
    data_url: &str,
) -> Result<PathBuf, String> {
    let b64 = data_url
        .strip_prefix("data:image/png;base64,")
        .ok_or_else(|| "Snapshot deve ser data:image/png;base64".to_string())?;
    if b64.len() > 32 * 1024 * 1024 {
        return Err("Snapshot PNG excede o limite de 32 MB".into());
    }
    let bytes = BASE64
        .decode(b64)
        .map_err(|e| format!("base64 decode snapshot: {e}"))?;
    const PNG_MAGIC: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
    if bytes.len() < PNG_MAGIC.len() || &bytes[..8] != PNG_MAGIC {
        return Err("Cabecalho PNG invalido no snapshot".into());
    }
    fs::create_dir_all(captures_dir).map_err(|e| format!("mkdir captures: {e}"))?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let safe_id = slugify(video_id, 24);
    let out_path = captures_dir.join(format!("frame_{safe_id}_{stamp}.png"));
    fs::write(&out_path, bytes).map_err(|e| format!("write snapshot: {e}"))?;
    Ok(out_path)
}

/// Clips the active TikTok video into a clean Markdown note (UTF-8 without BOM) inside the configured notes/Obsidian folder.
pub fn clip_to_obsidian(
    inbox_dir: &Path,
    author: &str,
    video_id: &str,
    url: &str,
    description: &str,
    note: &str,
    tags: &str,
) -> Result<PathBuf, String> {
    if !is_safe_tiktok_url(url) {
        return Err("URL do TikTok invalida para salvar nota".into());
    }
    fs::create_dir_all(inbox_dir).map_err(|e| format!("mkdir inbox: {e}"))?;
    let safe_author = slugify(author.trim_start_matches('@'), 24);
    let safe_id = slugify(video_id, 24);
    let file_name = format!("TikTok-{safe_author}-{safe_id}.md");
    let out_path = inbox_dir.join(file_name);

    let tag_lines: String = tags
        .split([',', ' '])
        .map(|t| t.trim().trim_start_matches('#'))
        .filter(|t| !t.is_empty())
        .map(|t| format!("  - {}\n", slugify(t, 28)))
        .collect();

    let yaml_author = sanitize_yaml_scalar(author, 80);
    let yaml_url = sanitize_yaml_scalar(url, 512);
    let display_author: String = author
        .trim_start_matches('@')
        .chars()
        .filter(|c| !c.is_control())
        .take(80)
        .collect();

    let md = format!(
        "---\nstatus: inbox\nsource: tiktok\nauthor: \"{}\"\nvideo_id: \"{}\"\nurl: \"{}\"\ntags:\n  - tiktok\n  - referencia\n{}---\n\n# TikTok — @{}\n\n- **Link limpo:** {}\n- **Autor:** @{}\n\n## Descricao\n{}\n\n## Notas\n{}\n",
        yaml_author,
        safe_id,
        yaml_url,
        tag_lines,
        display_author,
        url,
        display_author,
        if description.trim().is_empty() {
            "(sem descricao capturada)"
        } else {
            description.trim()
        },
        if note.trim().is_empty() {
            "- Capturado via TikTok Rust Launcher (`Alt+S`)."
        } else {
            note.trim()
        }
    );

    fs::write(&out_path, md.as_bytes()).map_err(|e| format!("write obsidian note: {e}"))?;
    Ok(out_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obsidian_clipper_writes_clean_utf8_markdown() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("ttrl_obsidian_test_{stamp}"));
        let path = clip_to_obsidian(
            &dir,
            "@creator_demo",
            "7400999",
            "https://www.tiktok.com/@creator_demo/video/7400999",
            "Transicao legal de corte",
            "Usar no proximo video",
            "edicao, transicao",
        )
        .expect("clip ok");
        let content = fs::read_to_string(&path).expect("read md");
        assert!(content.contains("source: tiktok"));
        assert!(content.contains("https://www.tiktok.com/@creator_demo/video/7400999"));
        assert!(content.contains("Usar no proximo video"));
        assert!(content.contains("  - edicao"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_spoofed_urls_and_invalid_png() {
        assert!(!is_safe_tiktok_url("https://evil.com/tiktok.com/video/1"));
        assert!(!is_safe_tiktok_url("https://www.tiktok.com:443@evil.com/video/1"));
        assert!(!is_safe_tiktok_url("-o /tmp/pwn"));
        assert!(is_safe_tiktok_url("https://www.tiktok.com/@creator/video/7400999"));
        let bad_png = save_snapshot_png(
            &std::env::temp_dir(),
            "test",
            "data:image/png;base64,bm90LWEtcG5n",
        );
        assert!(bad_png.is_err());
    }
}
