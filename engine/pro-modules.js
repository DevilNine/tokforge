(function () {
  'use strict';

  if (window.top !== window.self) return;
  if (!/(^|\.)tiktok\.com$/i.test((window.location && window.location.hostname) || '')) return;
  if (window.__TTRL_PRO_BOOTED__) return;
  window.__TTRL_PRO_BOOTED__ = true;

  function postIpc(payload) {
    try {
      if (window.ipc && typeof window.ipc.postMessage === 'function') {
        window.ipc.postMessage(JSON.stringify(payload));
        return true;
      }
    } catch {
      // Ignore
    }
    return false;
  }

  function toast(msg) {
    if (typeof window.__TTRL_TOAST__ === 'function') window.__TTRL_TOAST__(msg);
  }

  // -------------------------------------------------------------------------
  // 1. Active Video Discovery & Metadata Extractor (for SQLite / MPV / Obsidian / Download)
  // -------------------------------------------------------------------------
  function getActiveVideo() {
    const videos = Array.from(document.querySelectorAll('video'));
    if (!videos.length) return null;
    const vh = window.innerHeight || 860;
    let best = null;
    let bestScore = -1;
    for (const v of videos) {
      const r = v.getBoundingClientRect();
      if (r.width < 100 || r.height < 100) continue;
      const vis = Math.max(0, Math.min(r.bottom, vh) - Math.max(r.top, 0));
      const score = (vis / Math.max(1, r.height)) * 100 + (v.paused ? 0 : 30);
      if (score > bestScore) {
        bestScore = score;
        best = v;
      }
    }
    return best;
  }

  function extractActiveVideoMeta() {
    const v = getActiveVideo();
    let videoId = '';
    let author = '';
    let description = '';

    const container =
      v?.closest?.('[data-e2e="recommend-list-item-container"], [data-e2e="feed-video"], article') ||
      document;

    // Try xgwrapper ID
    const wrapper = v?.closest?.('[id^="xgwrapper-"]') || container.querySelector?.('[id^="xgwrapper-"]');
    const wm = wrapper?.id?.match(/^xgwrapper-\d+-(\d{10,25})$/);
    if (wm) videoId = wm[1];

    // Try current URL
    const um = location.pathname.match(/\/(@[^/]+)\/(video|photo)\/(\d{10,25})/i);
    if (um) {
      if (!author) author = um[1];
      if (!videoId) videoId = um[3];
    }

    // Try DOM author & description
    const authorEl =
      container.querySelector?.('[data-e2e="video-author-uniqueid"], [data-e2e="cinema-creator-identity"] a, a[href^="/@"]');
    if (authorEl) {
      const href = authorEl.getAttribute?.('href') || '';
      const hm = href.match(/\/(@[a-zA-Z0-9._]{2,32})/);
      if (hm) author = hm[1];
      else if (!author && authorEl.textContent) author = authorEl.textContent.trim().split(/\s+/)[0];
    }
    if (author && !author.startsWith('@')) author = '@' + author;

    const descEl = container.querySelector?.('[data-e2e="video-desc"], [data-e2e="browse-video-desc"]');
    if (descEl?.textContent) description = descEl.textContent.trim().slice(0, 320);

    const cleanUrl = videoId
      ? `https://www.tiktok.com/${author || '@_'}/video/${videoId}`
      : location.href.split('?')[0];

    return { videoId, author: author || '@_', description, url: cleanUrl, video: v };
  }

  window.__TTRL_GET_ACTIVE_META__ = extractActiveVideoMeta;

  // Passive watched history recorder + SMTC Now Playing + Feed Rules + Plugin SDK v2 video/favorite events
  let lastRecordedId = '';
  let lastFeedSkipAt = 0;
  let hasAnyHookedVideo = false;
  let lastVideoFilterKey = '1.00|1.00|1.00';
  const reducedMotionQuery = window.matchMedia
    ? window.matchMedia('(prefers-reduced-motion: reduce)')
    : { matches: false };
  const pluginVideoListeners = new Set();
  const pluginFavListeners = new Set();
  const pluginShortcuts = new Map();
  const pluginStudioCards = new Map();

  function pushNowPlaying(playing) {
    if (!proState.enableSmtc) return;
    const meta = extractActiveVideoMeta();
    postIpc({
      cmd: 'update_now_playing',
      title: meta.description || meta.videoId || 'TikTok',
      author: meta.author || '@tiktok',
      playing: Boolean(playing),
    });
  }

  window.__TTRL_ON_FAVORITE_RESULT__ = function (detail) {
    if (!detail || pluginFavListeners.size === 0) return;
    for (const cb of pluginFavListeners) {
      try {
        cb(detail);
      } catch {
        // Ignore plugin error
      }
    }
  };

  function evaluateFeedRules(meta) {
    const rules = proState.feedRules;
    if (!rules || !rules.enabled) return false;
    if (Date.now() - lastFeedSkipAt < 1600) return false;
    const text = `${meta.author || ''} ${meta.description || ''}`.toLowerCase();
    const container =
      meta.video?.closest?.('[data-e2e="recommend-list-item-container"], [data-e2e="feed-video"], article') ||
      document;
    const containerText = (container?.textContent || '').toLowerCase();

    let reason = '';
    if (rules.skip_sponsored && /\b(patrocinado|sponsored|an[uú]ncio|paid partnership)\b/i.test(containerText)) {
      reason = 'patrocinado';
    } else if (rules.skip_live && (location.pathname.includes('/live') || /\b(assistir live|tap to watch live)\b/i.test(containerText))) {
      reason = 'LIVE';
    } else if (Array.isArray(rules.blocked_authors)) {
      const aLow = (meta.author || '').toLowerCase();
      const hit = rules.blocked_authors.find((a) => a && aLow.includes(a.trim().toLowerCase().replace(/^@/, '')));
      if (hit) reason = `autor ${hit}`;
    }
    if (!reason && Array.isArray(rules.blocked_hashtags)) {
      const hit = rules.blocked_hashtags.find((h) => h && text.includes(h.trim().toLowerCase()));
      if (hit) reason = `hashtag ${hit}`;
    }
    if (!reason && Array.isArray(rules.blocked_keywords)) {
      const hit = rules.blocked_keywords.find((k) => k && text.includes(k.trim().toLowerCase()));
      if (hit) reason = `palavra "${hit}"`;
    }
    if (!reason && meta.video && Number.isFinite(meta.video.duration) && meta.video.duration > 0) {
      if (rules.min_duration_sec > 0 && meta.video.duration < rules.min_duration_sec) {
        reason = `curto (< ${rules.min_duration_sec}s)`;
      } else if (rules.max_duration_sec > 0 && meta.video.duration > rules.max_duration_sec) {
        reason = `longo (> ${rules.max_duration_sec}s)`;
      }
    }
    if (!reason) return false;
    lastFeedSkipAt = Date.now();
    toast(`Feed Rule: pulado (${reason})`);
    window.__TTRL_MEDIA_ACTION__?.('next');
    return true;
  }

  document.addEventListener(
    'play',
    (e) => {
      const v = e.target;
      if (!v || v.tagName !== 'VIDEO') return;
      applyVideoTransformAndFilters(v);
      if (proState.autoAdvance && !proState.defaultLoop) {
        v.loop = false;
      }
      if (proState.audio.normalizer_enabled || proState.audio.eq_enabled || proState.audio.audio_reactive) {
        attachAudioEngine(v);
      }
      if (proState.audio.output_device_id && typeof v.setSinkId === 'function') {
        v.setSinkId(proState.audio.output_device_id).catch(() => {});
      }
      setTimeout(() => {
        const meta = extractActiveVideoMeta();
        pushNowPlaying(true);
        if (evaluateFeedRules(meta)) return;
        if (meta.videoId && meta.videoId !== lastRecordedId) {
          lastRecordedId = meta.videoId;
          postIpc({
            cmd: 'record_watched_video',
            video_id: meta.videoId,
            url: meta.url,
            author: meta.author,
            description: meta.description,
            kind: 'video',
          });
          for (const cb of pluginVideoListeners) {
            try {
              cb(meta);
            } catch {
              // Ignore plugin error
            }
          }
        }
      }, 300);
    },
    true
  );

  document.addEventListener(
    'pause',
    (e) => {
      if (e.target?.tagName === 'VIDEO' && e.target === getActiveVideo()) {
        pushNowPlaying(false);
      }
    },
    true
  );

  // Auto-Advance (#3): when video ends and autoAdvance is ON (and loop OFF), advance Watch Queue or Feed
  document.addEventListener(
    'ended',
    (e) => {
      const v = e.target;
      if (!v || v.tagName !== 'VIDEO' || v !== getActiveVideo()) return;
      if (!proState.autoAdvance || proState.defaultLoop) return;
      if (proState.watchQueueCount > 0) {
        postIpc({ cmd: 'play_next_watch_queue' });
      } else {
        window.__TTRL_MEDIA_ACTION__?.('next');
      }
    },
    true
  );

  // -------------------------------------------------------------------------
  // 2. Player Pro Engine (Frame-step, Loop A-B, Zoom/Pan, Snapshot 1:1, Video Filters)
  // -------------------------------------------------------------------------
  const proState = {
    loopA: null,
    loopB: null,
    zoom: 1.0,
    panX: 0,
    panY: 0,
    preservesPitch: true,
    defaultLoop: false,
    autoAdvance: false,
    enableSmtc: window.__TTRL_BOOT__ ? window.__TTRL_BOOT__.enableSmtc !== false : true,
    frameless: Boolean(window.__TTRL_BOOT__ && window.__TTRL_BOOT__.frameless),
    watchQueueCount: 0,
    feedRules: { enabled: false },
    videoFilters: { brightness: 1.0, contrast: 1.0, saturate: 1.0 },
    audio: {
      normalizer_enabled: false,
      eq_enabled: false,
      eq_bands: [0, 0, 0, 0, 0],
      output_device_id: '',
      audio_reactive: false,
    },
    audioLevels: { bass: 0, mid: 0, high: 0 },
    gameModePaused: false,
    perfHudEnabled: false,
    rustRamMb: 0,
    cacheMb: 0,
  };

  function applyVideoTransformAndFilters(v) {
    if (!v) return;
    const vf = proState.videoFilters;
    const hasFilter =
      Math.abs(vf.brightness - 1) > 0.01 ||
      Math.abs(vf.contrast - 1) > 0.01 ||
      Math.abs(vf.saturate - 1) > 0.01;
    v.style.filter = hasFilter
      ? `brightness(${vf.brightness}) contrast(${vf.contrast}) saturate(${vf.saturate})`
      : '';
    if (proState.zoom > 1.01) {
      v.style.transform = `scale(${proState.zoom.toFixed(2)}) translate(${proState.panX}px, ${proState.panY}px)`;
      v.style.transformOrigin = 'center center';
    } else {
      v.style.transform = '';
    }
    try {
      v.preservesPitch = proState.preservesPitch;
    } catch {
      // Ignore
    }
  }

  document.addEventListener(
    'timeupdate',
    (e) => {
      if (proState.loopA === null || proState.loopB === null) return;
      const v = e.target;
      if (!v || v.tagName !== 'VIDEO') return;
      if (proState.loopB > proState.loopA + 0.15) {
        if (v.currentTime >= proState.loopB || v.currentTime < proState.loopA - 0.1) {
          v.currentTime = proState.loopA;
        }
      }
    },
    true
  );

  function stepFrame(direction) {
    const v = getActiveVideo();
    if (!v) return;
    if (!v.paused) v.pause();
    const dt = (1 / 30) * direction;
    v.currentTime = Math.max(0, Math.min(v.duration || 9999, (v.currentTime || 0) + dt));
    toast(`Frame ${direction > 0 ? '+1' : '-1'} (${v.currentTime.toFixed(2)}s)`);
  }

  function setLoopPoint(which) {
    const v = getActiveVideo();
    if (!v) return;
    if (which === 'A') {
      proState.loopA = v.currentTime || 0;
      if (proState.loopB !== null && proState.loopB <= proState.loopA) proState.loopB = null;
      toast(`Loop Ponto A: ${proState.loopA.toFixed(2)}s`);
    } else if (which === 'B') {
      proState.loopB = v.currentTime || 0;
      if (proState.loopA === null || proState.loopA >= proState.loopB) proState.loopA = 0;
      toast(`Loop A-B ativo: ${proState.loopA.toFixed(2)}s → ${proState.loopB.toFixed(2)}s`);
    } else {
      proState.loopA = null;
      proState.loopB = null;
      toast('Loop A-B limpo');
    }
  }

  function captureSnapshot() {
    const meta = extractActiveVideoMeta();
    const v = meta.video;
    if (!v || !v.videoWidth || !v.videoHeight) {
      toast('Nenhum video carregado para capturar frame');
      return;
    }
    try {
      const canvas = document.createElement('canvas');
      canvas.width = v.videoWidth;
      canvas.height = v.videoHeight;
      const ctx = canvas.getContext('2d');
      ctx.drawImage(v, 0, 0, canvas.width, canvas.height);
      const dataUrl = canvas.toDataURL('image/png');
      postIpc({ cmd: 'save_snapshot', video_id: meta.videoId || 'frame', data_url: dataUrl });
    } catch {
      toast('Falha ao capturar frame (CORS/protegido)');
    }
  }

  // Ctrl+Wheel Zoom & Drag-to-Pan on zoomed active video
  window.addEventListener(
    'wheel',
    (e) => {
      if (!e.ctrlKey) return;
      const v = getActiveVideo();
      if (!v) return;
      e.preventDefault();
      const delta = e.deltaY < 0 ? 0.15 : -0.15;
      proState.zoom = Math.max(1.0, Math.min(3.5, proState.zoom + delta));
      if (proState.zoom <= 1.01) {
        proState.zoom = 1.0;
        proState.panX = 0;
        proState.panY = 0;
      }
      applyVideoTransformAndFilters(v);
      toast(`Zoom: ${Math.round(proState.zoom * 100)}%`);
    },
    { passive: false }
  );

  let panDrag = null;
  window.addEventListener(
    'pointerdown',
    (e) => {
      if (proState.zoom <= 1.01 || e.button !== 0) return;
      if (e.target?.closest?.('#__ttrl_ui_host, #ttrl-frameless-bar')) return;
      const v = getActiveVideo();
      if (!v) return;
      const r = v.getBoundingClientRect();
      if (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom) return;
      panDrag = { startX: e.clientX, startY: e.clientY, origX: proState.panX, origY: proState.panY, video: v };
    },
    { passive: true }
  );
  window.addEventListener(
    'pointermove',
    (e) => {
      if (!panDrag) return;
      const maxPan = 220 * (proState.zoom - 1);
      proState.panX = Math.max(-maxPan, Math.min(maxPan, panDrag.origX + (e.clientX - panDrag.startX) / proState.zoom));
      proState.panY = Math.max(-maxPan, Math.min(maxPan, panDrag.origY + (e.clientY - panDrag.startY) / proState.zoom));
      applyVideoTransformAndFilters(panDrag.video);
    },
    { passive: true }
  );
  window.addEventListener(
    'pointerup',
    () => {
      panDrag = null;
    },
    { passive: true }
  );

  // -------------------------------------------------------------------------
  // 3. Audio Pro Engine (WebAudio Normalizer + 5-Band EQ — OFF by default!)
  // -------------------------------------------------------------------------
  const EQ_FREQS = [60, 230, 910, 3600, 14000];
  let audioCtx = null;
  const hookedVideos = new WeakMap();

  function attachAudioEngine(v) {
    if (!v || hookedVideos.has(v)) {
      updateAudioNodes(v);
      return;
    }
    try {
      if (!audioCtx) {
        const Ctor = window.AudioContext || window.webkitAudioContext;
        if (!Ctor) return;
        audioCtx = new Ctor();
      }
      if (audioCtx.state === 'suspended') audioCtx.resume().catch(() => {});
      const src = audioCtx.createMediaElementSource(v);
      const comp = audioCtx.createDynamicsCompressor();
      comp.threshold.value = -24;
      comp.knee.value = 18;
      comp.ratio.value = 6;
      comp.attack.value = 0.005;
      comp.release.value = 0.18;

      const filters = EQ_FREQS.map((freq, idx) => {
        const f = audioCtx.createBiquadFilter();
        f.type = idx === 0 ? 'lowshelf' : idx === EQ_FREQS.length - 1 ? 'highshelf' : 'peaking';
        f.frequency.value = freq;
        f.Q.value = 1.1;
        f.gain.value = 0;
        return f;
      });

      const analyser = audioCtx.createAnalyser();
      analyser.fftSize = 256;
      analyser.smoothingTimeConstant = 0.78;
      const freqData = new Uint8Array(analyser.frequencyBinCount);

      hookedVideos.set(v, { src, comp, filters, analyser, freqData });
      hasAnyHookedVideo = true;
      updateAudioNodes(v);
    } catch {
      // Some cross-origin videos without crossorigin attr cannot be routed via WebAudio
    }
  }

  let reactiveRaf = 0;
  function stopAudioReactiveLoop() {
    cancelAnimationFrame(reactiveRaf);
    reactiveRaf = 0;
    proState.audioLevels = { bass: 0, mid: 0, high: 0 };
    document.documentElement?.style.removeProperty('--ttrl-bass');
    document.documentElement?.style.removeProperty('--ttrl-mid');
    document.documentElement?.style.removeProperty('--ttrl-high');
  }

  function startAudioReactiveLoop() {
    if (reactiveRaf || !proState.audio.audio_reactive) return;
    let lastTs = 0;
    const step = (now) => {
      if (!proState.audio.audio_reactive || document.hidden || proState.gameModePaused) {
        stopAudioReactiveLoop();
        return;
      }
      if (now - lastTs >= 33) {
        lastTs = now;
        const v = getActiveVideo();
        const chain = v ? hookedVideos.get(v) : null;
        if (chain && chain.analyser && !v.paused) {
          chain.analyser.getByteFrequencyData(chain.freqData);
          const d = chain.freqData;
          let bass = 0;
          let mid = 0;
          let high = 0;
          for (let i = 0; i < 8; i++) bass += d[i];
          for (let i = 8; i < 36; i++) mid += d[i];
          for (let i = 36; i < 96; i++) high += d[i];
          proState.audioLevels.bass = bass / (8 * 255);
          proState.audioLevels.mid = mid / (28 * 255);
          proState.audioLevels.high = high / (60 * 255);
          const rootStyle = document.documentElement?.style;
          if (rootStyle) {
            rootStyle.setProperty('--ttrl-bass', proState.audioLevels.bass.toFixed(3));
            rootStyle.setProperty('--ttrl-mid', proState.audioLevels.mid.toFixed(3));
            rootStyle.setProperty('--ttrl-high', proState.audioLevels.high.toFixed(3));
          }
        }
      }
      reactiveRaf = requestAnimationFrame(step);
    };
    reactiveRaf = requestAnimationFrame(step);
  }

  function updateAudioNodes(v) {
    const chain = v ? hookedVideos.get(v) : null;
    if (!chain || !audioCtx) return;
    try {
      chain.src.disconnect();
      chain.comp.disconnect();
      chain.analyser.disconnect();
      for (const f of chain.filters) f.disconnect();

      let tail = chain.src;
      if (proState.audio.eq_enabled) {
        for (let i = 0; i < chain.filters.length; i++) {
          chain.filters[i].gain.value = Number(proState.audio.eq_bands[i]) || 0;
          tail.connect(chain.filters[i]);
          tail = chain.filters[i];
        }
      }
      if (proState.audio.normalizer_enabled) {
        tail.connect(chain.comp);
        tail = chain.comp;
      }
      if (proState.audio.audio_reactive) {
        tail.connect(chain.analyser);
        chain.analyser.connect(audioCtx.destination);
      } else {
        tail.connect(audioCtx.destination);
      }
    } catch {
      // Ignore routing errors
    }
  }

  function applyAudioConfig(audioCfg) {
    if (!audioCfg) return;
    proState.audio = { ...proState.audio, ...audioCfg };
    const anyAudioFeature =
      proState.audio.normalizer_enabled ||
      proState.audio.eq_enabled ||
      proState.audio.audio_reactive;
    const hasSink = Boolean(proState.audio.output_device_id);
    if (!anyAudioFeature && !hasSink && !hasAnyHookedVideo) {
      stopAudioReactiveLoop();
      return;
    }
    const videos = document.querySelectorAll('video');
    for (const v of videos) {
      if (anyAudioFeature) {
        attachAudioEngine(v);
      } else if (hookedVideos.has(v)) {
        updateAudioNodes(v);
      }
      if (hasSink && typeof v.setSinkId === 'function') {
        v.setSinkId(proState.audio.output_device_id).catch(() => {});
      }
    }
    if (proState.audio.audio_reactive) startAudioReactiveLoop();
    else stopAudioReactiveLoop();
  }

  // -------------------------------------------------------------------------
  // 4. Custom Stickers & GLSL Overlay Shaders
  // -------------------------------------------------------------------------
  function applySticker(dataUri, corner, sizePx) {
    if (!document.body) {
      if (dataUri) {
        document.addEventListener('DOMContentLoaded', () => applySticker(dataUri, corner, sizePx), { once: true });
      }
      return;
    }
    let el = document.getElementById('ttrl-sticker-overlay');
    if (!dataUri) {
      el?.remove();
      return;
    }
    if (!el) {
      el = document.createElement('img');
      el.id = 'ttrl-sticker-overlay';
      el.alt = '';
      el.setAttribute('aria-hidden', 'true');
      document.body.appendChild(el);
    }
    const pos =
      corner === 'top-left'
        ? 'top:16px;left:16px;right:auto;bottom:auto;'
        : corner === 'top-right'
          ? 'top:54px;right:18px;left:auto;bottom:auto;'
          : corner === 'bottom-right'
            ? 'bottom:68px;right:18px;left:auto;top:auto;'
            : 'bottom:18px;left:18px;right:auto;top:auto;';
    el.src = dataUri;
    el.style.cssText = `position:fixed;${pos}width:${sizePx || 110}px;height:auto;z-index:2147483634;pointer-events:none;user-select:none;opacity:0.94;`;
  }

  let shaderCleanup = null;
  function disposeShader() {
    if (shaderCleanup) {
      try {
        shaderCleanup();
      } catch {
        // Ignore
      }
      shaderCleanup = null;
    }
    const c = document.getElementById('ttrl-shader-overlay');
    if (c) {
      try {
        const gl = c.getContext('webgl2') || c.getContext('webgl');
        gl?.getExtension?.('WEBGL_lose_context')?.loseContext?.();
      } catch {
        // Ignore
      }
      c.remove();
    }
  }

  function applyShader(fragSrc) {
    disposeShader();
    if (!fragSrc || proState.gameModePaused) return;
    if (!document.body) {
      document.addEventListener('DOMContentLoaded', () => applyShader(fragSrc), { once: true });
      return;
    }
    const canvas = document.createElement('canvas');
    canvas.id = 'ttrl-shader-overlay';
    canvas.setAttribute('aria-hidden', 'true');
    canvas.style.cssText =
      'position:fixed;inset:0;width:100vw;height:100vh;z-index:2147483635;pointer-events:none;contain:strict;';
    document.body.appendChild(canvas);

    const gl = canvas.getContext('webgl', { alpha: true, premultipliedAlpha: false, antialias: false });
    if (!gl) {
      canvas.remove();
      return;
    }
    const vertSrc = `attribute vec2 a_pos; void main(){ gl_Position = vec4(a_pos, 0.0, 1.0); }`;
    const compile = (type, src) => {
      const s = gl.createShader(type);
      gl.shaderSource(s, src);
      gl.compileShader(s);
      if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) {
        gl.deleteShader(s);
        return null;
      }
      return s;
    };
    const vs = compile(gl.VERTEX_SHADER, vertSrc);
    const fs = compile(gl.FRAGMENT_SHADER, fragSrc);
    if (!vs || !fs) {
      canvas.remove();
      return;
    }
    const prog = gl.createProgram();
    gl.attachShader(prog, vs);
    gl.attachShader(prog, fs);
    gl.linkProgram(prog);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
      canvas.remove();
      return;
    }
    const buf = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, -1, 1, 1, -1, 1, 1]), gl.STATIC_DRAW);
    const posLoc = gl.getAttribLocation(prog, 'a_pos');
    gl.enableVertexAttribArray(posLoc);
    gl.vertexAttribPointer(posLoc, 2, gl.FLOAT, false, 0, 0);
    gl.useProgram(prog);
    const uRes = gl.getUniformLocation(prog, 'u_res');
    const uTime = gl.getUniformLocation(prog, 'u_time');
    const uBass = gl.getUniformLocation(prog, 'u_bass');
    const uMid = gl.getUniformLocation(prog, 'u_mid');
    const uHigh = gl.getUniformLocation(prog, 'u_high');
    const uIsBg = gl.getUniformLocation(prog, 'u_is_bg');

    let rafId = 0;
    let disposed = false;
    let lastTick = 0;
    const startMs = performance.now();
    const syncSize = () => {
      const w = Math.max(1, Math.min(1280, Math.floor(window.innerWidth * 0.75)));
      const h = Math.max(1, Math.min(720, Math.floor(window.innerHeight * 0.75)));
      if (canvas.width !== w || canvas.height !== h) {
        canvas.width = w;
        canvas.height = h;
        gl.viewport(0, 0, w, h);
      }
    };
    const drawFrame = (timeSec) => {
      syncSize();
      gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT);
      if (uRes) gl.uniform2f(uRes, canvas.width, canvas.height);
      if (uTime) gl.uniform1f(uTime, timeSec);
      if (uBass) gl.uniform1f(uBass, proState.audioLevels.bass || 0);
      if (uMid) gl.uniform1f(uMid, proState.audioLevels.mid || 0);
      if (uHigh) gl.uniform1f(uHigh, proState.audioLevels.high || 0);
      if (uIsBg) gl.uniform1f(uIsBg, 0.0);
      gl.drawArrays(gl.TRIANGLES, 0, 6);
    };
    const tick = (now) => {
      if (disposed || document.hidden || proState.gameModePaused || reducedMotionQuery.matches) {
        rafId = 0;
        return;
      }
      if (now - lastTick >= 41) {
        lastTick = now;
        drawFrame((now - startMs) / 1000);
      }
      rafId = requestAnimationFrame(tick);
    };
    const onVis = () => {
      cancelAnimationFrame(rafId);
      rafId = 0;
      if (disposed || document.hidden || proState.gameModePaused) return;
      if (reducedMotionQuery.matches) {
        drawFrame(0);
        return;
      }
      rafId = requestAnimationFrame(tick);
    };
    document.addEventListener('visibilitychange', onVis);
    reducedMotionQuery.addEventListener?.('change', onVis);
    onVis();
    shaderCleanup = () => {
      disposed = true;
      cancelAnimationFrame(rafId);
      document.removeEventListener('visibilitychange', onVis);
      reducedMotionQuery.removeEventListener?.('change', onVis);
    };
  }

  // -------------------------------------------------------------------------
  // 5. Plugin SDK v2 Runner (Hot-Reload CSS + JS + Isolated storage + API)
  // -------------------------------------------------------------------------
  const pluginDisposers = new Map();
  window.TikTokRust = {
    version: (window.__TTRL_BOOT__ && window.__TTRL_BOOT__.version) || '0.4.0',
    api: {
      toast,
      getActiveVideo,
      getActiveMeta: extractActiveVideoMeta,
      onVideoChange(fn) {
        if (typeof fn === 'function') pluginVideoListeners.add(fn);
        return () => pluginVideoListeners.delete(fn);
      },
      onFavoriteResult(fn) {
        if (typeof fn === 'function') pluginFavListeners.add(fn);
        return () => pluginFavListeners.delete(fn);
      },
      registerShortcut(combo, fn) {
        if (typeof combo === 'string' && typeof fn === 'function') {
          pluginShortcuts.set(combo.toLowerCase(), fn);
        }
      },
      registerStudioCard(id, html) {
        if (id && typeof html === 'string') {
          pluginStudioCards.set(String(id), html);
          window.__TTRL_ON_PLUGIN_CARDS_CHANGE__?.();
        }
      },
    },
  };
  window.TokForge = window.TikTokRust;

  window.__TTRL_APPLY_SELECTORS_OVERRIDE__ = function (css) {
    let el = document.getElementById('ttrl-selectors-override');
    if (!css || !css.trim()) {
      el?.remove();
      return;
    }
    if (!el) {
      el = document.createElement('style');
      el.id = 'ttrl-selectors-override';
      (document.head || document.documentElement).appendChild(el);
    }
    el.textContent = css;
  };

  window.__TTRL_APPLY_PLUGINS__ = function (plugins) {
    for (const old of document.querySelectorAll('style[data-ttrl-plugin]')) old.remove();
    pluginVideoListeners.clear();
    pluginFavListeners.clear();
    pluginShortcuts.clear();
    pluginStudioCards.clear();
    for (const [id, dispose] of pluginDisposers.entries()) {
      try {
        dispose?.();
      } catch {
        // Ignore
      }
      pluginDisposers.delete(id);
    }
    if (!Array.isArray(plugins)) return;
    const root = document.head || document.documentElement;
    for (const p of plugins) {
      if (p.css) {
        const st = document.createElement('style');
        st.dataset.ttrlPlugin = p.id;
        st.textContent = p.css;
        root.appendChild(st);
      }
      if (p.js) {
        try {
          const storeObj = p.storage && typeof p.storage === 'object' ? { ...p.storage } : {};
          const allowStorage = Array.isArray(p.permissions) && p.permissions.includes('storage');
          const storageApi = {
            get(key, fallback) {
              return Object.prototype.hasOwnProperty.call(storeObj, key) ? storeObj[key] : fallback;
            },
            set(key, val) {
              storeObj[key] = val;
              if (allowStorage) {
                postIpc({ cmd: 'save_plugin_storage', id: p.id, storage: storeObj });
              }
            },
          };
          const fn = new Function('ttrl', p.js);
          const ret = fn({
            ...window.TikTokRust.api,
            pluginId: p.id,
            storage: storageApi,
          });
          if (typeof ret === 'function') pluginDisposers.set(p.id, ret);
        } catch (err) {
          console.warn('[TTRL Plugin Error]', p.id, err);
        }
      }
    }
    window.__TTRL_ON_PLUGIN_CARDS_CHANGE__?.();
  };

  // -------------------------------------------------------------------------
  // 6. Frameless Custom Titlebar & Perf HUD Overlay (OFF by default)
  // -------------------------------------------------------------------------
  function syncFramelessTitlebar(enabled) {
    proState.frameless = Boolean(enabled);
    if (!document.body) {
      if (enabled) {
        document.addEventListener('DOMContentLoaded', () => syncFramelessTitlebar(proState.frameless), { once: true });
      }
      return;
    }
    let bar = document.getElementById('ttrl-frameless-bar');
    let styleEl = document.getElementById('ttrl-frameless-style');
    const perfEl = document.getElementById('ttrl-perf-hud');
    if (perfEl) perfEl.style.top = proState.frameless ? '76px' : '46px';
    if (!proState.frameless) {
      bar?.remove();
      styleEl?.remove();
      return;
    }
    if (!styleEl) {
      styleEl = document.createElement('style');
      styleEl.id = 'ttrl-frameless-style';
      styleEl.textContent =
        ':root{--ttrl-titlebar-h:28px;}' +
        'html{padding-top:28px !important;box-sizing:border-box !important;}' +
        'header,div[class*="DivHeaderContainer"],div[class*="DivFixedHeader"],[data-e2e="nav-side-bar"]{top:28px !important;}';
      (document.head || document.documentElement).appendChild(styleEl);
    }
    if (bar) return;
    bar = document.createElement('div');
    bar.id = 'ttrl-frameless-bar';
    bar.style.cssText =
      'position:fixed;top:0;left:0;right:0;height:28px;z-index:2147483644;display:flex;align-items:center;justify-content:space-between;padding:0 10px;background:rgba(10,11,16,0.94);border-bottom:1px solid rgba(255,255,255,0.08);font:600 11px system-ui,sans-serif;color:#e4e4e7;user-select:none;';
    bar.innerHTML =
      '<div id="ttrl-drag-zone" style="flex:1;height:100%;display:flex;align-items:center;gap:8px;cursor:move;"><span>TokForge</span></div>' +
      '<div style="display:flex;gap:4px;">' +
      '<button data-act="mini" style="border:0;background:transparent;color:#d4d4d8;cursor:pointer;padding:2px 7px;border-radius:4px;">PiP</button>' +
      '<button data-act="min" style="border:0;background:transparent;color:#d4d4d8;cursor:pointer;padding:2px 7px;border-radius:4px;">_</button>' +
      '<button data-act="close" style="border:0;background:transparent;color:#f87171;cursor:pointer;padding:2px 7px;border-radius:4px;">X</button>' +
      '</div>';
    bar.querySelector('#ttrl-drag-zone').addEventListener('mousedown', (e) => {
      if (e.button === 0) postIpc({ cmd: 'window_drag' });
    });
    bar.addEventListener('click', (e) => {
      const act = e.target?.dataset?.act;
      if (act === 'mini') postIpc({ cmd: 'toggle_mini_player' });
      else if (act === 'min') postIpc({ cmd: 'window_minimize' });
      else if (act === 'close') postIpc({ cmd: 'window_close' });
    });
    document.body.appendChild(bar);
  }

  let perfRaf = 0;
  let perfVisCleanup = null;
  function syncPerfHud(enabled) {
    const next = Boolean(enabled);
    if (next && proState.perfHudEnabled && document.getElementById('ttrl-perf-hud')) {
      return;
    }
    proState.perfHudEnabled = next;
    cancelAnimationFrame(perfRaf);
    perfRaf = 0;
    if (perfVisCleanup) {
      perfVisCleanup();
      perfVisCleanup = null;
    }
    let el = document.getElementById('ttrl-perf-hud');
    if (!proState.perfHudEnabled || !document.body) {
      el?.remove();
      return;
    }
    if (!el) {
      el = document.createElement('div');
      el.id = 'ttrl-perf-hud';
      el.style.cssText =
        `position:fixed;top:${proState.frameless ? '76px' : '46px'};right:16px;z-index:2147483639;padding:6px 10px;border-radius:8px;background:rgba(8,9,13,0.88);border:1px solid rgba(34,211,238,0.35);font:600 11px ui-monospace,Consolas,monospace;color:#67e8f9;pointer-events:none;line-height:1.45;`;
      document.body.appendChild(el);
    }
    const samples = [];
    let last = performance.now();
    let lastDraw = 0;
    const loop = (now) => {
      if (!proState.perfHudEnabled || document.hidden) {
        perfRaf = 0;
        return;
      }
      samples.push(now - last);
      last = now;
      if (samples.length > 60) samples.shift();
      if (now - lastDraw >= 500) {
        lastDraw = now;
        const avg = samples.reduce((a, b) => a + b, 0) / Math.max(1, samples.length);
        const sorted = [...samples].sort((a, b) => a - b);
        const p95 = sorted[Math.floor(sorted.length * 0.95)] || 0;
        const v = getActiveVideo();
        const q = v?.getVideoPlaybackQuality?.();
        const res = v && v.videoWidth ? `${v.videoWidth}x${v.videoHeight}` : 'idle';
        const drop = q ? q.droppedVideoFrames : 0;
        el.textContent = `FPS ${(1000 / Math.max(1, avg)).toFixed(0)} | p95 ${p95.toFixed(1)}ms | ${res} drop:${drop} | Rust ${proState.rustRamMb}MB`;
      }
      perfRaf = requestAnimationFrame(loop);
    };
    const onVis = () => {
      cancelAnimationFrame(perfRaf);
      perfRaf = 0;
      if (proState.perfHudEnabled && !document.hidden) {
        last = performance.now();
        perfRaf = requestAnimationFrame(loop);
      }
    };
    document.addEventListener('visibilitychange', onVis);
    perfVisCleanup = () => document.removeEventListener('visibilitychange', onVis);
    if (!document.hidden) perfRaf = requestAnimationFrame(loop);
  }

  // -------------------------------------------------------------------------
  // 7. Global Media Action Hook + Game Mode Hook + Pro Shortcuts
  // -------------------------------------------------------------------------
  window.__TTRL_MEDIA_ACTION__ = function (action) {
    const v = getActiveVideo();
    if (action === 'play_pause' && v) {
      if (v.paused) v.play().catch(() => {});
      else v.pause();
    } else if (action === 'play' && v) {
      v.play().catch(() => {});
    } else if (action === 'pause' && v) {
      v.pause();
    } else if (action === 'mute' && v) {
      v.muted = !v.muted;
    } else if (action === 'next') {
      (document.querySelector('[data-e2e="feed-navigation-next"]') || document.querySelector('[data-e2e="arrow-right"]'))?.click?.();
    } else if (action === 'prev') {
      (document.querySelector('[data-e2e="feed-navigation-prev"]') || document.querySelector('[data-e2e="arrow-left"]'))?.click?.();
    }
  };

  window.__TTRL_SET_GAME_MODE__ = function (active) {
    proState.gameModePaused = Boolean(active);
    if (active) {
      window.__TTRL_DISPOSE_EFFECT__?.();
      disposeShader();
      stopAudioReactiveLoop();
    } else if (proState.audio.audio_reactive) {
      startAudioReactiveLoop();
    }
  };

  window.addEventListener(
    'keydown',
    (e) => {
      const tag = (e.target && e.target.tagName) || '';
      if (tag === 'INPUT' || tag === 'TEXTAREA' || (e.target && e.target.isContentEditable)) return;
      if (e.shiftKey && !e.ctrlKey && !e.altKey && !e.metaKey && e.code === 'KeyQ') {
        e.preventDefault();
        const meta = extractActiveVideoMeta();
        if (meta.url && meta.url.startsWith('https://')) {
          postIpc({
            cmd: 'enqueue_watch',
            video_id: meta.videoId || '',
            url: meta.url,
            author: meta.author || '',
            description: meta.description || '',
          });
        }
        return;
      }
      if (pluginShortcuts.size > 0) {
        const parts = [];
        if (e.ctrlKey) parts.push('ctrl');
        if (e.altKey) parts.push('alt');
        if (e.shiftKey) parts.push('shift');
        parts.push((e.key || '').toLowerCase());
        const handler = pluginShortcuts.get(parts.join('+'));
        if (handler) {
          e.preventDefault();
          try {
            handler(e);
          } catch {
            // Ignore
          }
          return;
        }
      }
      if (!e.ctrlKey && !e.altKey && !e.metaKey) {
        if (e.key === '.') {
          e.preventDefault();
          stepFrame(1);
        } else if (e.key === ',') {
          e.preventDefault();
          stepFrame(-1);
        } else if (e.key === '[') {
          e.preventDefault();
          setLoopPoint('A');
        } else if (e.key === ']') {
          e.preventDefault();
          setLoopPoint('B');
        } else if (e.key === '\\') {
          e.preventDefault();
          setLoopPoint('clear');
        } else if (e.key === '0' && proState.zoom > 1.01) {
          proState.zoom = 1.0;
          proState.panX = 0;
          proState.panY = 0;
          applyVideoTransformAndFilters(getActiveVideo());
          toast('Zoom resetado (100%)');
        }
      } else if (e.altKey && e.shiftKey && e.code === 'KeyS') {
        e.preventDefault();
        captureSnapshot();
      } else if (e.altKey && !e.shiftKey && !e.ctrlKey && e.code === 'KeyS') {
        e.preventDefault();
        const meta = extractActiveVideoMeta();
        postIpc({
          cmd: 'clip_to_obsidian',
          author: meta.author,
          video_id: meta.videoId || 'clip',
          url: meta.url,
          description: meta.description,
          note: '',
          tags: '',
        });
      }
    },
    true
  );

  // Public bridge API for launcher-bridge.js
  window.__TTRL_PRO__ = {
    state: proState,
    stepFrame,
    setLoopPoint,
    captureSnapshot,
    resetZoom() {
      proState.zoom = 1.0;
      proState.panX = 0;
      proState.panY = 0;
      applyVideoTransformAndFilters(getActiveVideo());
    },
    applyVideoFilters(filters) {
      proState.videoFilters = { ...proState.videoFilters, ...filters };
      const key = `${Number(proState.videoFilters.brightness || 1).toFixed(2)}|${Number(proState.videoFilters.contrast || 1).toFixed(2)}|${Number(proState.videoFilters.saturate || 1).toFixed(2)}`;
      if (key === lastVideoFilterKey && key === '1.00|1.00|1.00') return;
      lastVideoFilterKey = key;
      for (const v of document.querySelectorAll('video')) applyVideoTransformAndFilters(v);
    },
    applyAudioConfig,
    applySticker,
    applyShader,
    syncFramelessTitlebar,
    syncPerfHud,
    extractActiveVideoMeta,
    applyFeedRules(rules) {
      proState.feedRules = rules || { enabled: false };
    },
    getPluginStudioCards() {
      return Array.from(pluginStudioCards.entries());
    },
  };
})();
