<p align="center">
  <img src="assets/logo.svg" alt="Emblema TokForge" width="136" height="136" />
</p>

<h1 align="center">TokForge</h1>

<p align="center">
  <strong>Cliente desktop nativo ultrarrápido (~5 MB) em Rust + Edge WebView2 para o TikTok Web no Windows.</strong><br/>
  Modo Vídeo Puro · 100 FPS · Shaders GLSL MIT Originais · Plugin SDK v2 · SMTC Win11 · Split View Nativo · Cofre SQLite Offline.
</p>

<p align="center">
  <a href="README.md">🇺🇸 English</a> &nbsp;|&nbsp; <strong>🇧🇷 Português (BR)</strong>
</p>

<p align="center">
  <a href="https://github.com/DevilNine/tokforge/releases/latest"><img src="https://img.shields.io/github/v/release/DevilNine/tokforge?style=flat-square&color=22D3EE&labelColor=111827" alt="GitHub Release" /></a>
  <a href="https://github.com/DevilNine/tokforge/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/DevilNine/tokforge/ci.yml?branch=main&style=flat-square&label=CI&labelColor=111827" alt="CI Status" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/Licen%C3%A7a-MIT-F91880?style=flat-square&labelColor=111827" alt="Licença MIT" /></a>
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/Rust-1.85%2B%20(2024)-DEA584?style=flat-square&logo=rust&logoColor=white&labelColor=111827" alt="Rust 1.85+" /></a>
  <img src="https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-6366F1?style=flat-square&logo=windows&logoColor=white&labelColor=111827" alt="Windows 10/11 x64" />
  <img src="https://img.shields.io/badge/Bin%C3%A1rio-~5.3%20MB-10B981?style=flat-square&labelColor=111827" alt="Binário ~5.3 MB" />
  <a href="https://github.com/DevilNine/tokforge/stargazers"><img src="https://img.shields.io/github/stars/DevilNine/tokforge?style=flat-square&color=F59E0B&labelColor=111827" alt="GitHub Stars" /></a>
</p>

<p align="center">
  <a href="#galeria">Galeria</a> ·
  <a href="#por-que-tokforge">Por que TokForge</a> ·
  <a href="#arquitetura">Arquitetura</a> ·
  <a href="#recursos">Recursos</a> ·
  <a href="#instalação">Instalação</a> ·
  <a href="#atalhos-de-teclado">Atalhos</a> ·
  <a href="#referência-de-cli">CLI</a> ·
  <a href="#plugin-sdk-v2">Plugin SDK v2</a> ·
  <a href="#privacidade-e-filosofia-anti-ban">Privacidade</a>
</p>

---

## Galeria

Capturas reais renderizadas ao vivo em `tiktok.com` via `tokforge.exe --capture-docs docs/screenshots`:

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/01-pure-video-aurora.png" alt="Modo Vídeo Puro com Shader Aurora Cyber" width="100%" /><br/>
      <sub><strong>Vídeo Puro + Aurora Cyber</strong> — Barras laterais removidas + shader GLSL aurora 100% MIT</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/02-studio-presets.png" alt="TokForge Studio Aba Presets e Estilo" width="100%" /><br/>
      <sub><strong>TokForge Studio v0.4 (<code>Alt + L</code>)</strong> — 8 presets MIT originais, tipografia e controles ao vivo</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/03-studio-player-audio.png" alt="TokForge Studio Aba Player Pro e Áudio" width="100%" /><br/>
      <sub><strong>Player Pro &amp; Áudio</strong> — Frame-step, Loop A-B, EQ 5 bandas, Audio-Reactive, MPV e clipes Discord</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/04-theme-terminal-crt.png" alt="Tema Phosphor Terminal com Shader CRT Subtle" width="100%" /><br/>
      <sub><strong>Phosphor Terminal + Shader CRT</strong> — Estética terminal de alto contraste + scanlines GLSL leves</sub>
    </td>
  </tr>
</table>

---

## Por que TokForge?

Usar o TikTok em uma aba comum de navegador mistura sessões, não oferece controle fino de reprodução nem biblioteca offline pesquisável. Já um app Electron empacota outro Chromium de ~250 MB. O **TokForge** combina um executável nativo em **Rust** de `5,26 MiB` (`tao` + `wry` + `webview2-com` + Win32/WinRT + `rusqlite` embutido) com o **Microsoft Edge WebView2** já presente no Windows.

| Capacidade | Aba de Navegador | Wrapper Electron | **TokForge (v0.4.1)** |
| :--- | :---: | :---: | :---: |
| Tamanho do Executável | Navegador completo | ~180–280 MB | **`5,26 MiB` (`.exe` único)** |
| Fluidez no Feed (`--foryou-audit`) | Variável | Overhead de IPC | **100+ FPS · p95 `10,1 ms` · `0` janks** |
| Latência de Estado IPC | N/A | JSON multi-processo | **`< 1 ms`** (snapshots em cache) |
| CPU em Standby | Timers de aba | Renderer + Node | **`0%`** (Game Mode em `Condvar`) |
| SMTC & Teclas de Mídia Win11 | Parcial | Depende de plugin | **WinRT SMTC nativo (`src/smtc.rs`)** |
| Split View Nativo (Zero Re-Login) | Abas separadas | Raro | **2 WebViews no mesmo `WebContext`** |
| Cofre SQLite & Anti-Perda de Favs | Não possui | Não possui | **SQLite v2 + JSON/CSV/Obsidian `.base`** |
| Segurança Auth & Anti-Bot | Nativo | Frequentemente alterado | **100% Intocado (Sovereign Allowlist)** |

---

## Arquitetura

```mermaid
flowchart LR
    subgraph RUST["Host Nativo Rust (src/)"]
        WIN["tao + Win32 / DWM\nTray · Global Hotkeys · Presets · CF_HDROP"]
        SMTC["SMTC Windows 11\n(src/smtc.rs)"]
        NET["Sovereign Allowlist\n& Escudo Seletivo (src/net_filter.rs)"]
        DB["Cofre SQLite v2\n(data/library.db)"]
        MEDIA["Batch Pool & Media Tools\nyt-dlp · ffmpeg · mpv · NanaZipC"]
        PLUG["Plugin Loader & Hot-Reload\n(plugins/ + themes/)"]
    end

    subgraph WV["Edge WebView2 (Mesmo WebContext / Sessão)"]
        MAIN["WebView Principal\ntiktok.com"]
        SPLIT["Split View Opcional\n(35%–80%, zero re-login)"]
        ENG["Camada Injetada (engine/)\npro-modules.js · launcher-bridge.js\ntiktok-clean-engine.user.js"]
    end

    WIN <--> MAIN
    WIN <--> SPLIT
    SMTC <--> MAIN
    NET -. "Filtros direcionados\n(zero wildcard *)" .-> MAIN
    ENG <--> |"IPC JSON tipado (<1ms)"| RUST
    PLUG -. "Hot-reload CSS/JS\n+ state.json" .-> ENG
    DB <--> |"Cofre / Fila / Watchlist"| RUST
    MEDIA <--> |"CREATE_NO_WINDOW"| RUST
```

---

## Recursos

Pressione **`Alt + L`** em qualquer tela para abrir o **TokForge Studio** (6 abas):

### 1. Modo Vídeo Puro & Shader Studio GLSL (100% MIT)
- **8 presets originais MIT:** `OLED Obsidian`, `Aurora Cyber`, `Starfield Deep`, `Midnight Cyan`, `Crimson Studio`, `Phosphor Terminal`, `CRT Retro` e `TikTok Native` — além de presets personalizados salvos em `config.toml`.
- **6 shaders GLSL originais MIT:** `aurora-mesh.frag`, `starfield-oled.frag`, `audio-neon-pulse.frag`, `crt-subtle.frag`, `dither-matrix.frag` e `film-grain.frag` (buffer limitado a `1280×720`, pausado automaticamente em `document.hidden` e `prefers-reduced-motion`).
- **Modo Vídeo Puro:** remove barras laterais (pillarbox) ao redor de vídeos verticais.
- **Temas CSS com hot-reload & assets próprios:** 6 fontes nativas do Windows (`Segoe UI Variable`, `Cascadia Code`, `Consolas`, `Bahnschrift`, `Trebuchet MS`, `Georgia`), edição ao vivo de `themes/*.css` e descoberta automática de wallpapers (`assets/custom-bg/`), stickers (`assets/custom-stickers/`) e fontes locais (`assets/fonts/files/`).

### 2. Player Pro & Engine Web Audio
- **Controle fino de vídeo:** avanço frame a frame (`,` / `.`), **Loop A-B** (`[` / `]` / `\`), velocidade `0.25x–4.0x` com `preservesPitch`, zoom suave + arrastar para mover (`Ctrl + Scroll` / `0`), filtros de brilho/contraste/saturação em tempo real e **Auto-Advance** opcional (OFF por padrão).
- **Suíte Web Audio (OFF por padrão):** normalizador de volume, **equalizador de 5 bandas** (`60Hz`, `230Hz`, `910Hz`, `3.6kHz`, `14kHz`, `-12` a `+12 dB`), seletor de saída de áudio e uniforms `AnalyserNode` (`u_bass`, `u_mid`, `u_high`) para shaders reativos ao som.
- **Ponte MPV em 1 clique:** abre o vídeo ativo direto no `mpv.exe` com decodificação por hardware (`--hwdec=nvdec`).

### 3. Suíte Criador & Recortes Discord no `Ctrl+V`
- **Download em Lote Concorrente (`src/batch_dl.rs`):** worker pool Rust (2 workers) via `yt-dlp` com deduplicação, `--embed-metadata --embed-thumbnail` e extração limpa de áudio (`WAV` / `MP3`).
- **Clipe A-B → Discord `< 10 MB` no `Ctrl+V`:** recorta o trecho A-B via `ffmpeg` em **MP4**, **GIF**, **WebP animado** ou **MP4 otimizado para o limite de 10 MB do Discord** e copia o arquivo direto para o Clipboard do Windows (`CF_HDROP`), pronto para colar no Discord/WhatsApp.
- **Snapshots & Clipper Markdown:** captura PNG 1:1 do frame ativo (`Alt + Shift + S` → `captures/`) e salva notas Markdown com frontmatter YAML (`Alt + S` → `creator.obsidian_inbox_dir`, padrão `data/notes`).

### 4. Cofre SQLite Offline v2 & Anti-Perda de Favoritos
- **Biblioteca local (`data/library.db`):** busca instantânea no histórico e favoritos locais, coleções/pastas, notas e tags editáveis inline por vídeo, fila **Assistir Depois** (`Shift + Q`) e **Watchlist offline de criadores** com marcador de último vídeo visto.
- **Fila anti-perda de favoritos:** detecta respostas HTTP ≠ 2xx passivamente e enfileira favoritos falhos localmente para nunca perder um vídeo salvo.
- **Portabilidade aberta:** exportação em **JSON**, **CSV** (protegido contra CSV formula injection) e **Obsidian `.base`**, importação do `user_data_tiktok.json` oficial e backups compactados `zstd` via `NanaZipC`.

### 5. Escudo de Rede Seletivo & Auto-Diagnóstico DOM
- **3 modos (`off` / `safe` / `strict`):** inicia em `off`; aceita regras extras em `net_rules.toml` sempre subordinadas à **Sovereign Allowlist**.
- **Monitor passivo de engajamento & Bypass em 1 clique (`Alt + Shift + B`):** acompanha respostas HTTP de `FAVORITO`, `LIKE`, `SEGUIR` e `COMENTARIO` sem alterar requisições, com bypass diagnóstico imediato.
- **Filtros client-side de feed (`feed_rules.toml`, OFF por padrão):** pula vídeos por palavras-chave, `#hashtags`, `@autores`, patrocínio, LIVE ou faixa de duração (100% DOM).
- **DOM Doctor (`--doctor`) + Auditor de Telemetria (`--net-audit`) + `selectors_override.toml`:** verifica seletores críticos do TikTok sem interface gráfica, audita passivamente todos os hosts de rede ao vivo contra a Allowlist Soberana e aplica hotfixes CSS/DOM sem recompilar o binário Rust.

### 6. Integração Nativa Windows 11 & Hardware Guard
- **SMTC (`src/smtc.rs`):** integra título, autor e estado de reprodução às teclas de mídia físicas/Bluetooth e ao overlay do Windows 11.
- **Split View Nativo:** abre um segundo WebView2 lateral (`35%–80%`) no mesmo `WebContext` (mesma sessão, zero re-login; libera RAM ao desativar).
- **Acabamento Win32 & Presets de Monitor:** encaixe rápido (`Principal`, `Coluna Esq.`, `Coluna Dir.`, `Cinema`, `Mini Topo`), Mini-Player PiP (`Alt + P`), DWM Dark Titlebar / Mica / Acrylic / Frameless, System Tray, Global Hotkeys opcionais + **Boss Key** (`Ctrl + Alt + H`) e deep links `tiktok-rust://`.
- **Hardware Guard:** Multi-Perfis isolados (`--profile <nome>`), cota `--disk-cache-size` (`disk_cache_mb`) para proteger SSDs NVMe DRAM-less, **Game/Render Mode** automático e **Perf HUD** opcional.

---

## Instalação

### Pré-requisitos
- **Windows 10 ou Windows 11 (x64)**
- **Microsoft Edge WebView2 Runtime** (pré-instalado no Windows 11; [Evergreen Standalone Installer](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) no Windows 10)
- **Ferramentas CLI opcionais no `PATH`** (para downloads, recortes A-B, MPV e backup `zstd`):
  ```powershell
  winget install yt-dlp.yt-dlp Gyan.FFmpeg M2Team.NanaZip
  ```

### Opção A — Baixar Release Pronto (Mais Rápido)
1. Baixe `tokforge-v0.4.1-windows-x64.zip` em [**GitHub Releases**](https://github.com/DevilNine/tokforge/releases/latest).
2. Verifique o hash com `SHA256SUMS.txt` e extraia em qualquer pasta.
3. Execute `tokforge.exe` (ou `Abrir-TikTok-Launcher.bat`). O arquivo `config.toml` é criado automaticamente no 1º uso.

### Opção B — Compilar do Código-Fonte (Rust 1.85+)
```powershell
# 1. Clone o repositório
git clone https://github.com/DevilNine/tokforge.git
cd tokforge

# 2. (Opcional) Copie a configuração comentada de exemplo
Copy-Item config.example.toml config.toml

# 3. Compile o binário release (~5,3 MB)
cargo build --release

# 4. Execute o self-check silencioso
.\target\release\tokforge.exe --check

# 5. Inicie o TokForge
.\Abrir-TikTok-Launcher.bat
```

---

## Atalhos de Teclado

### Dentro do Launcher
| Atalho | Ação |
| :--- | :--- |
| `Alt + L` | Abrir / fechar **TokForge Studio** (6 abas) |
| `Alt + T` | Abrir / fechar **TikTok Clean Engine** |
| `Alt + P` | Alternar **Mini-Player PiP** (`430×780` + Always-on-Top) |
| `Alt + Shift + B` | Ativar / desativar **Bypass Diagnóstico de Rede** em 1 clique |
| `Shift + Q` | Adicionar vídeo atual à fila **Assistir Depois** |
| `Alt + S` | Salvar nota Markdown do vídeo atual (`creator.obsidian_inbox_dir`) |
| `Alt + Shift + S` | Salvar snapshot PNG 1:1 do frame atual (`captures/`) |
| `,` / `.` | Voltar / avançar 1 frame (**Player Pro**) |
| `[` / `]` / `\` | Marcar ponto A / ponto B / limpar **Loop A-B** |
| `Ctrl + Scroll` / `0` | Zoom suave (+ arrastar para mover) / resetar zoom para `100%` |
| `←` / `→` | Retroceder / avançar 5 segundos |
| `Espaço` | Play / Pause sem rolar o feed |
| `H` | Alternar **Clean Mode** (oculta overlays do feed) |
| `Shift + C` | Copiar link limpo canônico do vídeo ativo |

### Atalhos Globais do Windows *(OFF por padrão — ative `windows_native.enable_global_hotkeys = true`)*
| Atalho Global | Ação |
| :--- | :--- |
| `Ctrl + Alt + H` | **Boss Key** (pausa, silencia e oculta a janela imediatamente) |
| `Ctrl + Alt + Espaço` | Play / Pause global |
| `Ctrl + Alt + ↓` / `↑` | Próximo vídeo / vídeo anterior |
| `Ctrl + Alt + M` | Mutar / desmutar |

---

## Referência de CLI

Todos os 14 flags e modificadores aceitos por `tokforge.exe`:

```powershell
# Uso diário e modificadores de inicialização
.\target\release\tokforge.exe                         # Abre a interface gráfica
.\target\release\tokforge.exe --safe-mode             # Inicia sem plugins e sem Clean Engine
.\target\release\tokforge.exe --profile trabalho      # Abre em perfil isolado (data/profiles/trabalho)
.\target\release\tokforge.exe "tiktok-rust://..."     # Abre deep link validado na instância ativa

# Diagnóstico, configuração e manutenção (headless)
.\target\release\tokforge.exe --help                  # Exibe ajuda da CLI
.\target\release\tokforge.exe --check                 # Self-check em JSON (WebView2, ícone, flags, SQLite)
.\target\release\tokforge.exe --doctor                # Auto-diagnóstico de seletores DOM críticos
.\target\release\tokforge.exe --net-audit             # Auditoria passiva (read-only) de hosts de rede ao vivo
.\target\release\tokforge.exe --print-config          # Exibe config.toml efetiva após sanitização
.\target\release\tokforge.exe --list-themes           # Lista presets, plugins e perfis disponíveis
.\target\release\tokforge.exe --test-filter "https://analytics.tiktok.com/api/v2/pixel"
.\target\release\tokforge.exe --purge-cache           # Limpa cache descartável preservando cookies/login
.\target\release\tokforge.exe --register-protocol     # Registra tiktok-rust:// em HKCU
.\target\release\tokforge.exe --unregister-protocol   # Remove tiktok-rust:// de HKCU

# Suítes automatizadas silenciosas (off-screen)
.\target\release\tokforge.exe --e2e [pasta]           # Suíte E2E completa contra tiktok.com
.\target\release\tokforge.exe --foryou-audit [pasta]  # Auditoria de FPS, p95, janks e DOM no For You
.\target\release\tokforge.exe --capture-docs [pasta]  # Captura 4 screenshots de vitrine off-screen
```

---

## Plugin SDK v2

Crie `plugins/meu-plugin/plugin.toml` + `main.js` (recarregamento automático ao salvar, ou instale pacotes `.zip` auditados pela Aba 5; expõe `window.TokForge.api`, com alias `window.TikTokRust.api`):

**`plugins/meu-plugin/plugin.toml`**
```toml
id = "meu-plugin"
name = "Contador de Sessão"
version = "1.0.0"
description = "Conta vídeos assistidos usando storage isolado por plugin."
enabled = false
permissions = ["js", "storage"]
entry_js = "main.js"
```

**`plugins/meu-plugin/main.js`**
```js
// `ttrl` expõe: toast, getActiveVideo, getActiveMeta, onVideoChange,
// onFavoriteResult, registerShortcut, registerStudioCard, pluginId e storage
const offVideo = ttrl.onVideoChange((meta) => {
  const count = (ttrl.storage.get('seen', 0) || 0) + 1;
  ttrl.storage.set('seen', count);
  ttrl.registerStudioCard(
    'session-counter',
    `<strong>Vídeos nesta sessão:</strong> ${count} (${meta.author || '@'})`
  );
});

ttrl.registerShortcut('alt+shift+k', () => {
  ttrl.toast(`Total assistido: ${ttrl.storage.get('seen', 0)}`);
});

// Retorne uma função de limpeza chamada no hot-reload ou ao desativar o plugin
return () => offVideo();
```

> **Auditoria Estática de `.zip`:** pacotes `.zip` são auditados antes e depois da extração. Executáveis/scripts do SO, symlinks, zip bombs e path traversal (`..`) são bloqueados automaticamente. Plugins instalados sempre começam em `enabled = false`.

---

## Privacidade e Filosofia Anti-Ban

1. **Sovereign Allowlist inegociável (`src/net_filter.rs`):** endpoints de autenticação, anti-bot, CAPTCHA e engajamento (`passport`, `mssdk`, `sec_sdk`, `verify`, `captcha`, `mcs-*.tiktokv.com`, `/login`, `oauth`, `tiktok.com/api/`, `/api/commit/`, `/api/item/collect`, `webcast`, `tiktokcdn`, `/video/tos/`) **nunca são bloqueados ou modificados**, mesmo em modo `strict` ou com regras em `net_rules.toml`.
2. **Zero wildcard `"*"`:** `WebResourceRequested` nunca registra `"*"`; o tráfego legítimo passa nativamente pelo Chromium sem overhead.
3. **Zero telemetria:** o TokForge não faz chamadas externas de métricas, crash-reporting ou atualização, e aplica flags anti-telemetria no WebView2 (`--disable-metrics`, `--disable-breakpad`, `--disable-sync`) por padrão.
4. **Flags experimentais OFF por padrão:** todos os recursos experimentais, filtros de rede, FX e atalhos globais começam desligados até ativação explícita.

Consulte [SECURITY.md](SECURITY.md) para detalhes do modelo de ameaças e política de reporte de vulnerabilidades.

---

## Solução de Problemas

| Sintoma | Causa Comum | Solução |
| :--- | :--- | :--- |
| `--check` retorna `MISSING_WEBVIEW2` | Edge WebView2 ausente no Windows 10 | Instale o [Evergreen Standalone Installer](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) e rode `--check` novamente. |
| `cargo build` reclama de `edition 2024` | Toolchain Rust anterior à `1.85` | Execute `rustup update stable` e confirme `rustc --version`. |
| Downloads, recortes A-B ou MPV falham | Ferramenta CLI ausente no `PATH` | Instale `yt-dlp`, `ffmpeg`, `mpv` ou `NanaZipC` e reinicie o TokForge. |
| Layout alterado após update do TikTok | Seletor DOM alterado pelo site | Rode `tokforge.exe --doctor`, use `--safe-mode` ou aplique hotfix CSS em `selectors_override.toml`. |
| Suspeita de interferência em likes/favoritos | Modo `strict` ou `net_rules.toml` | Pressione `Alt + Shift + B` para **Bypass Diagnóstico** imediato e veja o log na Aba 5. |

---

## Roadmap e Contribuição

- **Planejado:** manifesto Winget/MSIX assinado, backend opcional WebGPU para shaders, widgets ricos no Plugin SDK v2 e auxiliar de diff de seletores sem telemetria.
- Contribuições são bem-vindas! Veja [CONTRIBUTING.md](CONTRIBUTING.md), [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md), [CHANGELOG.md](CHANGELOG.md) e [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

---

## Histórico de Estrelas

<p align="center">
  <a href="https://star-history.com/#DevilNine/tokforge&Date">
    <img src="https://api.star-history.com/svg?repos=DevilNine/tokforge&type=Date" alt="TokForge Star History" width="680" />
  </a>
</p>

---

<p align="center">
  Distribuído sob a <a href="LICENSE"><strong>Licença MIT</strong></a> · Feito com Rust + Edge WebView2 para Windows.
</p>
