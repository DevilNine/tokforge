// ==UserScript==
// @name         TikTok Clean Engine
// @namespace    https://github.com/tiktok-rust-launcher/tiktok-clean-engine
// @version      1.3.0
// @description  Efficiency, GPU hardware codec selection, background playback without decoder leaks, exact clean link copying in For You feed, and granular UI customization for TikTok Web.
// @author       TikTok Rust Launcher Contributors
// @match        https://www.tiktok.com/*
// @match        https://tiktok.com/*
// @match        https://m.tiktok.com/*
// @run-at       document-start
// @inject-into  auto
// @grant        GM_getValue
// @grant        GM_setValue
// @grant        GM_addValueChangeListener
// @grant        GM_registerMenuCommand
// @grant        unsafeWindow
// @noframes
// ==/UserScript==

(function () {
  'use strict';

  // --- config.js -------------------------------------------
const STORAGE_KEY = '__ttce_cfg_v1';

const DEFAULT_CONFIG = Object.freeze({
  version: 3,

  // Privacy & Clean Links
  cleanLinks: true,
  cleanAddressBar: true,
  embedHost: '', // '' | 'vxtiktok.com' | 'tnktok.com'
  // OFF by default: blocking TikTok telemetry beacons can cause silent drops on likes/favorites/comments
  blockTelemetryBeacons: false,

  // Background Playback
  backgroundPlay: true,
  spoofVisibility: false,

  // Quality, Codec & GPU
  // OFF by default: hooking window.fetch/MediaSource can trigger webmssdk anti-tamper on likes/favorites
  interceptFetch: false,
  qualityMode: 'auto-hw', // 'auto-hw' | 'max-bitrate' | 'prefer-av1' | 'prefer-hevc' | 'prefer-h264' | 'native'
  blockSoftwareCodecs: false,
  gpuRelief: true,

  // Clean Mode & Granular Video Overlays
  cleanMode: false,
  cleanHoverReveal: true,
  hideAuthorInfo: false,
  hideCaptions: false,
  hideMusic: false,
  hideEngagementBar: false,
  hideActionCounts: false,
  hideComments: false,
  hideScrollArrows: false,
  hideProgressBar: false,

  // Granular Left Sidebar Controls
  hideSidebar: false,
  hideNavSearch: false,
  hideNavExplore: false,
  hideNavFollowing: false,
  hideNavFriends: false,
  hideNavShortDrama: false,
  hideNavLive: false,
  hideNavMessages: false,
  hideNavActivity: false,
  hideNavUpload: false,
  hideNavProfile: false,
  hideNavMore: false,
  hideFollowingAccounts: false,
  hideSidebarUtilities: false,

  // Feed Cleanup & Prompts
  hidePrompts: true,
  autoSkipAds: true,
  autoSkipLive: false,

  // Player UX & Controls
  persistVolume: true,
  savedVolume: 0.5,
  savedMuted: false,
  enableRightClick: true,
  enableShortcuts: true,
  showFab: true,

  // Panel Theme Foundation
  themeAccent: 'cyan', // 'cyan' | 'emerald' | 'amber' | 'rose'
});

function sanitizeConfig(raw) {
  const merged = { ...DEFAULT_CONFIG };
  if (!raw || typeof raw !== 'object') return merged;
  const prevVersion = Number(raw.version) || 1;
  for (const key of Object.keys(DEFAULT_CONFIG)) {
    if (key in raw && typeof raw[key] === typeof DEFAULT_CONFIG[key]) {
      merged[key] = raw[key];
    }
  }
  // Safe v3 migration: disable invasive network/beacon hooks & reset poisoned savedMuted from <=1.2.0
  // while preserving 100% of user's sidebar, overlay, and UX preferences
  if (prevVersion < 3) {
    merged.blockTelemetryBeacons = false;
    merged.interceptFetch = false;
    merged.blockSoftwareCodecs = false;
    merged.savedMuted = false;
  }
  merged.version = DEFAULT_CONFIG.version;
  merged.savedVolume = Math.max(0, Math.min(1, Number(merged.savedVolume) || 0.5));
  if (
    !['auto-hw', 'max-bitrate', 'prefer-av1', 'prefer-hevc', 'prefer-h264', 'native'].includes(
      merged.qualityMode
    )
  ) {
    merged.qualityMode = 'auto-hw';
  }
  if (!['', 'vxtiktok.com', 'tnktok.com'].includes(merged.embedHost)) {
    merged.embedHost = '';
  }
  if (!['cyan', 'emerald', 'amber', 'rose'].includes(merged.themeAccent)) {
    merged.themeAccent = 'cyan';
  }
  return merged;
}

function loadConfig() {
  try {
    if (typeof GM_getValue === 'function') {
      const stored = GM_getValue(STORAGE_KEY, null);
      if (stored && typeof stored === 'object') {
        return sanitizeConfig(stored);
      }
      if (typeof stored === 'string') {
        return sanitizeConfig(JSON.parse(stored));
      }
    }
  } catch {
    // Fallback to localStorage
  }

  try {
    const ls = globalThis.localStorage?.getItem(STORAGE_KEY);
    if (ls) return sanitizeConfig(JSON.parse(ls));
  } catch {
    // Ignore blocked storage
  }
  return { ...DEFAULT_CONFIG };
}

function saveConfig(cfg) {
  const clean = sanitizeConfig(cfg);
  try {
    if (typeof GM_setValue === 'function') {
      GM_setValue(STORAGE_KEY, clean);
    }
  } catch {
    // Fallback below
  }
  try {
    globalThis.localStorage?.setItem(STORAGE_KEY, JSON.stringify(clean));
  } catch {
    // Ignore blocked storage
  }
  return clean;
}

/**
 * Keeps configuration strictly synchronized across all open TikTok tabs
 * (For You, Friends, Messages, Profile) via GM_addValueChangeListener + storage events.
 */
function subscribeConfigChanges(domWin, onExternalChange) {
  try {
    if (typeof GM_addValueChangeListener === 'function') {
      GM_addValueChangeListener(STORAGE_KEY, (_key, _oldVal, newVal, remote) => {
        if (!remote) return;
        try {
          const parsed = typeof newVal === 'string' ? JSON.parse(newVal) : newVal;
          onExternalChange(sanitizeConfig(parsed));
        } catch {
          onExternalChange(loadConfig());
        }
      });
    }
  } catch {
    // Ignore if manager lacks GM_addValueChangeListener
  }

  domWin?.addEventListener?.('storage', (e) => {
    if (e.key !== STORAGE_KEY || !e.newValue) return;
    try {
      onExternalChange(sanitizeConfig(JSON.parse(e.newValue)));
    } catch {
      // Ignore malformed JSON
    }
  });
}


  // --- firefox-bridge.js -------------------------------------------
/**
 * Firefox Xray Vision & Chromium bridge for Violentmonkey/Tampermonkey
 * running under @inject-into auto / content.
 *
 * Critical SpiderMonkey compartment rules:
 * 1. NEVER call `original.apply(receiver, arguments)` directly on a function obtained
 *    from `wrappedJSObject`: `original.apply` lives in the unprivileged page realm and
 *    throws `Permission denied to access property "length"` on content-script `arguments`.
 *    Always route calls through `safeApply` / `safeCall` using `Reflect.apply`.
 * 2. Always pass `{ allowCrossOriginArguments: true }` to `exportFunction`.
 * 3. Keep `domWin` (Xray-safe DOM/Shadow DOM/Observers) separate from `pageWin`
 *    (`wrappedJSObject` used solely for JS prototype/window hooks).
 */

function getDomWindow() {
  return globalThis.window || globalThis;
}

function getPageWindow() {
  try {
    if (typeof unsafeWindow !== 'undefined' && unsafeWindow) {
      return unsafeWindow.wrappedJSObject || unsafeWindow;
    }
  } catch {
    // fallback
  }
  const w = getDomWindow();
  return w.wrappedJSObject || w;
}

function getExportScope() {
  return getPageWindow();
}

function safeApply(fn, thisArg, argsLike) {
  const list = argsLike ? Array.from(argsLike) : [];
  return Reflect.apply(fn, thisArg, list);
}

function safeCall(fn, thisArg, ...args) {
  return Reflect.apply(fn, thisArg, args);
}

function exportToPage(fn, scope) {
  const targetScope = scope || getExportScope();
  try {
    if (typeof exportFunction === 'function') {
      return exportFunction(fn, targetScope, { allowCrossOriginArguments: true });
    }
  } catch {
    try {
      if (typeof exportFunction === 'function') {
        return exportFunction(fn, targetScope);
      }
    } catch {
      // Fallback when executing directly in page context
    }
  }
  return fn;
}

function cloneToPage(data, scope, opts) {
  const targetScope = scope || getExportScope();
  try {
    if (typeof cloneInto === 'function') {
      return cloneInto(data, targetScope, opts || {});
    }
  } catch {
    // Direct fallback
  }
  return data;
}

/**
 * Instantiates a Promise in the page compartment to prevent
 * "Permission denied to access property 'then'" under Firefox Xray Vision.
 */
function createPagePromise(pageWin, executor) {
  const PromiseCtor = pageWin?.Promise || Promise;
  const scope = getExportScope();
  const wrappedExec = exportToPage((resolve, reject) => {
    executor(resolve, reject);
  }, scope);
  return new PromiseCtor(wrappedExec);
}

function patchPageMethod(targetObj, propName, wrapperBuilder, scope) {
  if (!targetObj || typeof targetObj[propName] !== 'function') {
    return null;
  }
  const original = targetObj[propName];
  const wrapped = wrapperBuilder(original);
  const targetScope = scope || getExportScope();
  const pageFn = exportToPage(wrapped, targetScope);

  try {
    targetObj[propName] = pageFn;
  } catch {
    try {
      const desc = cloneToPage(
        {
          value: pageFn,
          writable: true,
          configurable: true,
        },
        targetScope,
        { cloneFunctions: true }
      );
      const PageObject = targetScope?.Object || Object;
      PageObject.defineProperty(targetObj, propName, desc);
    } catch {
      return null;
    }
  }
  return original;
}

function definePageGetter(targetObj, propName, getterFn, scope) {
  if (!targetObj) return false;
  const exportScope = scope || getExportScope();
  const pageGetter = exportToPage(getterFn, exportScope);
  try {
    const desc = cloneToPage(
      {
        get: pageGetter,
        configurable: true,
      },
      exportScope,
      { cloneFunctions: true }
    );
    const PageObject = exportScope?.Object || Object;
    PageObject.defineProperty(targetObj, propName, desc);
    return true;
  } catch {
    return false;
  }
}


  // --- url-cleaner.js -------------------------------------------
const TIKTOK_HOST_RE = /(^|\.)(tiktok\.com|tiktokv\.com)$/i;
const TRACKING_PARAMS = new Set([
  'is_from_webapp',
  'sender_device',
  'sender_web_id',
  'web_id',
  '_r',
  '_t',
  't',
  'u_code',
  'sec_uid',
  'share_app_id',
  'share_link_id',
  'share_item_id',
  'share_author_id',
  'sharer_language',
  'social_share_type',
  'checksum',
  'tt_from',
  'refer',
  'enter_from',
  'enter_method',
  'source',
  'timestamp',
  'user_id',
  'lang',
  'q_id',
  'search_id',
  'ug_source',
  'ug_medium',
  'fbclid',
  'gclid',
  'igshid',
  'si',
]);

const VIDEO_OR_PHOTO_PATH_RE = /^\/@[^/]+\/(video|photo)\/\d+\/?$/i;
const URL_IN_TEXT_RE = /https?:\/\/[^\s"'<>()]+/gi;
const VIDEO_ID_ATTR_RE = /(\d{15,22})/;

function extractVideoIdFromWrapperId(id) {
  if (typeof id !== 'string') return null;
  const match = id.match(/^xgwrapper-\d+-(\d{10,25})$/);
  return match ? match[1] : null;
}

function cleanTikTokUrl(rawUrl, options = {}) {
  if (typeof rawUrl !== 'string' || !rawUrl.trim()) return rawUrl;

  let parsed;
  try {
    parsed = new URL(rawUrl.trim());
  } catch {
    return rawUrl;
  }

  if (!TIKTOK_HOST_RE.test(parsed.hostname)) {
    return rawUrl;
  }

  // Normalize mobile host to www for canonical links
  if (parsed.hostname.toLowerCase() === 'm.tiktok.com') {
    parsed.hostname = 'www.tiktok.com';
  }

  const isContentPath = VIDEO_OR_PHOTO_PATH_RE.test(parsed.pathname);

  if (isContentPath) {
    // Strip all tracking query params and fragments on content URLs
    parsed.search = '';
    parsed.hash = '';
    parsed.pathname = parsed.pathname.replace(/\/+$/, '');
    if (options.embedHost) {
      parsed.hostname = options.embedHost;
    }
    return parsed.toString();
  }

  // Preserve functional query params (e.g., ?q= on /search) while removing trackers
  const keys = Array.from(parsed.searchParams.keys());
  for (const key of keys) {
    const lower = key.toLowerCase();
    if (TRACKING_PARAMS.has(lower) || lower.startsWith('utm_') || lower.startsWith('share_')) {
      parsed.searchParams.delete(key);
    }
  }

  return parsed.toString();
}

function cleanTextUrls(text, options = {}) {
  if (typeof text !== 'string' || !text.includes('tiktok.com')) return text;
  return text.replace(URL_IN_TEXT_RE, (matched) => {
    const trailingMatch = matched.match(/[.,;:!?]+$/);
    const trailing = trailingMatch ? trailingMatch[0] : '';
    const candidate = trailing ? matched.slice(0, -trailing.length) : matched;
    return cleanTikTokUrl(candidate, options) + trailing;
  });
}

function getVisibleOverlap(rect, vh) {
  if (!rect || rect.height <= 0 || rect.width <= 0) return 0;
  const top = Math.max(0, rect.top);
  const bottom = Math.min(vh, rect.bottom);
  return Math.max(0, bottom - top);
}

function findMostVisibleElement(elements, vh) {
  let best = null;
  let bestScore = -1;
  for (const el of elements) {
    const rect = el.getBoundingClientRect?.();
    const overlap = getVisibleOverlap(rect, vh);
    if (overlap <= 0) continue;
    const playingBonus = el.tagName === 'VIDEO' && !el.paused ? 100 : 0;
    const score = overlap + playingBonus;
    if (score > bestScore) {
      bestScore = score;
      best = el;
    }
  }
  return best;
}

function extractHandleFromScope(scope) {
  if (!scope || typeof scope.querySelectorAll !== 'function') return '';

  // 1. Prefer explicit profile anchor hrefs (always contain real @uniqueId, not display name)
  const anchors = scope.querySelectorAll(
    '[data-e2e="cinema-creator-identity"] a[href*="/@"], [data-e2e="cinema-creator-avatar"] a[href*="/@"], [data-e2e="video-author-avatar"] a[href*="/@"], [data-e2e="anchoring-description-layer"] a[href*="/@"], a[href*="/@"]'
  );
  for (const a of anchors) {
    const href = a.getAttribute?.('href') || a.href || '';
    const m = href.match(/\/(@[a-zA-Z0-9._]{2,32})(?:[/?#]|$)/);
    if (m) return m[1];
  }

  // 2. Fallback to author text when it already looks like a valid handle
  const label = scope.querySelector?.(
    '[data-e2e="browser-nickname"], [data-e2e="video-author-uniqueid"], [data-e2e="cinema-creator-identity"]'
  );
  if (label?.textContent) {
    const raw = label.textContent.trim().split(/\s+/)[0];
    if (/^@?[a-zA-Z0-9._]{2,32}$/.test(raw)) {
      return raw.startsWith('@') ? raw : `@${raw}`;
    }
  }
  return '';
}

function extractVideoIdFromNode(node) {
  if (!node) return null;

  // Direct xgwrapper id on node, ancestor, or descendant
  const direct = extractVideoIdFromWrapperId(node.id || '');
  if (direct) return direct;

  const ancestorWrapper = node.closest?.('[id^="xgwrapper-"]');
  if (ancestorWrapper) {
    const id = extractVideoIdFromWrapperId(ancestorWrapper.id || '');
    if (id) return id;
  }

  const childWrapper = node.querySelector?.('[id^="xgwrapper-"]');
  if (childWrapper) {
    const id = extractVideoIdFromWrapperId(childWrapper.id || '');
    if (id) return id;
  }

  // Fallback: check data attributes or anchor links containing /video/<id> or /photo/<id>
  const contentAnchor = node.querySelector?.('a[href*="/video/"], a[href*="/photo/"]');
  if (contentAnchor) {
    const href = contentAnchor.getAttribute?.('href') || contentAnchor.href || '';
    const m = href.match(/\/(video|photo)\/(\d{10,25})/);
    if (m) return m[2];
  }

  const dataId =
    node.getAttribute?.('data-item-id') ||
    node.getAttribute?.('data-aweme-id') ||
    node.getAttribute?.('data-video-id') ||
    '';
  const dm = dataId.match(VIDEO_ID_ATTR_RE);
  return dm ? dm[1] : null;
}

function buildCanonicalContentUrl({ videoId, uniqueId, kind = 'video', embedHost = '' }) {
  if (!videoId) return '';
  const cleanHandle = uniqueId
    ? uniqueId.startsWith('@')
      ? uniqueId
      : `@${uniqueId}`
    : '@_';
  const mediaKind = kind === 'photo' ? 'photo' : 'video';
  const host = embedHost || 'www.tiktok.com';
  return `https://${host}/${cleanHandle}/${mediaKind}/${videoId}`;
}

function resolveActiveVideoCleanUrl(doc, win, options = {}) {
  const embedHost = options.embedHost || '';
  const metaCache = options.metaCache || null;

  // 1. If already on a direct video/photo page, sanitize the current URL immediately
  const currentHref = win?.location?.href || '';
  try {
    const u = new URL(currentHref);
    if (VIDEO_OR_PHOTO_PATH_RE.test(u.pathname)) {
      return cleanTikTokUrl(currentHref, { embedHost });
    }
  } catch {
    // Continue to active feed inspection
  }

  if (!doc) return cleanTikTokUrl(currentHref, { embedHost });

  const vh = win?.innerHeight || 900;

  // 2. Locate the active video or feed container in the viewport (For You / Following / Explore)
  const videos = Array.from(doc.querySelectorAll?.('video') || []);
  const activeVideo = findMostVisibleElement(videos, vh);

  const containers = Array.from(
    doc.querySelectorAll?.(
      '[data-e2e="recommend-list-item-container"], [data-e2e="feed-video"], article[data-e2e]'
    ) || []
  );
  const activeContainer =
    activeVideo?.closest?.(
      '[data-e2e="recommend-list-item-container"], [data-e2e="feed-video"], article'
    ) || findMostVisibleElement(containers, vh);

  // Also check all visible xgwrappers directly (2026 Anchoring/Cinema layout)
  const wrappers = Array.from(doc.querySelectorAll?.('[id^="xgwrapper-"]') || []);
  const activeWrapper = findMostVisibleElement(wrappers, vh);

  const videoId =
    extractVideoIdFromNode(activeVideo) ||
    extractVideoIdFromNode(activeWrapper) ||
    extractVideoIdFromNode(activeContainer);

  // 3. Best source of truth: intercepted API metadata cache (exact uniqueId + video/photo kind)
  if (videoId && metaCache && typeof metaCache.get === 'function') {
    const cached = metaCache.get(videoId);
    if (cached?.uniqueId) {
      return buildCanonicalContentUrl({
        videoId,
        uniqueId: cached.uniqueId,
        kind: cached.kind || 'video',
        embedHost,
      });
    }
  }

  // 4. Direct anchor link inside the active container
  const directLink = activeContainer?.querySelector?.('a[href*="/video/"], a[href*="/photo/"]');
  if (directLink?.href) {
    return cleanTikTokUrl(directLink.href, { embedHost });
  }

  // 5. Extract @handle from active container OR visible 2026 Anchoring/Cinema chrome host
  const chromeHosts = Array.from(
    doc.querySelectorAll?.(
      '[data-e2e="anchoring-description-layer"], [data-e2e="anchoring-chrome-host"], [data-e2e="anchoring-player-column"]'
    ) || []
  );
  const visibleChrome = findMostVisibleElement(chromeHosts, vh);

  const handle =
    extractHandleFromScope(activeContainer) ||
    extractHandleFromScope(visibleChrome) ||
    extractHandleFromScope(doc);

  if (videoId) {
    // Even if @handle is unavailable in DOM, TikTok & embed proxies resolve /@_/video/<id>
    return buildCanonicalContentUrl({
      videoId,
      uniqueId: handle,
      kind: 'video',
      embedHost,
    });
  }

  return cleanTikTokUrl(currentHref, { embedHost });
}


  // --- telemetry-guard.js -------------------------------------------
const LOGIN_ROUTE_RE = /\/(login|signup|auth|register|passport)/i;

// Critical endpoints for login, anti-bot (mssdk/captcha), session, and media — NEVER block
const CRITICAL_ALLOW_RE = [
  /mssdk/i,
  /passport/i,
  /verify/i,
  /captcha/i,
  /sec_sdk/i,
  /mcs-[a-z0-9-]*\.tiktokv\.com/i,
  /^https?:\/\/(www\.|m\.)?tiktok\.com\/api\//i,
  /\/login/i,
  /oauth/i,
  /webcast/i,
  /tiktokcdn/i,
  /\/video\/tos\//i,
];

// Pure browser telemetry and monitoring endpoints
const TELEMETRY_BLOCK_RE = [
  /^https?:\/\/mon([-.][a-z0-9-]+)?\.(tiktokv|byteoversea|tiktok)\.com\//i,
  /^https?:\/\/analytics\.tiktok\.com\//i,
  /^https?:\/\/log([-.][a-z0-9-]+)?\.(tiktokv|byteoversea)\.com\/service\/2\/app_log/i,
  /\/monitor_browser\/collect/i,
  /\/slardar\//i,
  /sf16-telemetry/i,
];

function shouldBlockTelemetryUrl(rawUrl, currentPathname = '') {
  if (typeof rawUrl !== 'string' || !rawUrl) return false;
  if (currentPathname && LOGIN_ROUTE_RE.test(currentPathname)) {
    return false;
  }
  for (const allowRe of CRITICAL_ALLOW_RE) {
    if (allowRe.test(rawUrl)) return false;
  }
  for (const blockRe of TELEMETRY_BLOCK_RE) {
    if (blockRe.test(rawUrl)) return true;
  }
  return false;
}

function installTelemetryGuard(pageWin, getConfig, onBlocked) {
  // Keep Navigator.prototype.sendBeacon completely untouched when disabled (anti-tamper safe)
  if (!getConfig()?.blockTelemetryBeacons) return;

  const navProto = pageWin?.Navigator?.prototype || pageWin?.navigator;
  if (!navProto) return;

  patchPageMethod(
    navProto,
    'sendBeacon',
    (originalSendBeacon) =>
      function interceptedSendBeacon(url) {
        try {
          const cfg = getConfig();
          const pathname = pageWin?.location?.pathname || '';
          const urlStr = typeof url === 'string' ? url : String(url || '');
          if (cfg.blockTelemetryBeacons && shouldBlockTelemetryUrl(urlStr, pathname)) {
            onBlocked?.(urlStr);
            return true;
          }
        } catch {
          // Never break normal execution
        }
        return safeApply(originalSendBeacon, this || pageWin.navigator, arguments);
      },
    getExportScope()
  );
}


  // --- codec-quality.js -------------------------------------------
const CODEC_PROBES = {
  av1: ['video/mp4; codecs="av01.0.08M.08"', 'video/mp4; codecs="av01.0.04M.08"'],
  hevc: ['video/mp4; codecs="hvc1.1.6.L120.90"', 'video/mp4; codecs="hev1.1.6.L120.90"'],
  vp9: ['video/webm; codecs="vp09.00.41.08"'],
  h264: ['video/mp4; codecs="avc1.64002a"', 'video/mp4; codecs="avc1.4d401f"'],
};

const FEED_API_RE =
  /\/api\/(recommend|post|item\/detail|related|following|search|favorite|repost|explore)\b/i;

const MAX_META_CACHE = 500;

function normalizeCodecName(raw) {
  const s = String(raw || '').toLowerCase();
  if (!s) return 'unknown';
  if (s.includes('av01') || s.includes('av1')) return 'av1';
  if (
    s.includes('h265') ||
    s.includes('hevc') ||
    s.includes('hvc1') ||
    s.includes('hev1') ||
    s.includes('bytevc1') ||
    s.includes('bytevc2')
  ) {
    return 'hevc';
  }
  if (s.includes('vp09') || s.includes('vp9')) return 'vp9';
  if (s.includes('h264') || s.includes('avc1') || s.includes('avc')) return 'h264';
  return 'unknown';
}

function getDefaultCodecCaps() {
  return {
    av1: { supported: true, smooth: true, powerEfficient: false, tested: false },
    hevc: { supported: false, smooth: false, powerEfficient: false, tested: false },
    vp9: { supported: true, smooth: true, powerEfficient: false, tested: false },
    h264: { supported: true, smooth: true, powerEfficient: true, tested: false },
  };
}

async function probeHardwareCodecs(pageWin) {
  const caps = getDefaultCodecCaps();
  const nav = pageWin?.navigator;
  const MSE = pageWin?.MediaSource;
  const mediaCaps = nav?.mediaCapabilities;

  for (const [codecKey, mimeList] of Object.entries(CODEC_PROBES)) {
    let best = { supported: false, smooth: false, powerEfficient: false, tested: true };
    for (const contentType of mimeList) {
      let mseSupported = false;
      try {
        mseSupported =
          typeof MSE?.isTypeSupported === 'function' ? MSE.isTypeSupported(contentType) : false;
      } catch {
        mseSupported = false;
      }

      if (typeof mediaCaps?.decodingInfo === 'function') {
        try {
          const info = await mediaCaps.decodingInfo({
            type: 'media-source',
            video: {
              contentType,
              width: 1080,
              height: 1920,
              bitrate: 4000000,
              framerate: 30,
            },
          });
          const supported = Boolean(info?.supported || mseSupported);
          const smooth = Boolean(info?.smooth);
          const powerEfficient = Boolean(info?.powerEfficient);
          if (
            (powerEfficient && !best.powerEfficient) ||
            (supported && !best.supported) ||
            (supported && smooth && !best.smooth)
          ) {
            best = { supported, smooth, powerEfficient, tested: true };
          }
          if (best.supported && best.powerEfficient) break;
        } catch {
          if (mseSupported && !best.supported) {
            best = { supported: true, smooth: true, powerEfficient: false, tested: true };
          }
        }
      } else if (mseSupported) {
        best = { supported: true, smooth: true, powerEfficient: codecKey === 'h264', tested: true };
        break;
      }
    }
    caps[codecKey] = best;
  }

  // Safety guarantee: H.264 always remains available as universal fallback
  if (!caps.h264.supported) {
    caps.h264.supported = true;
  }
  return caps;
}

function getEntryMetrics(entry) {
  const playAddr = entry?.PlayAddr || entry?.play_addr || {};
  const width = Number(playAddr.Width || playAddr.width || entry?.Width || 0);
  const height = Number(playAddr.Height || playAddr.height || entry?.Height || 0);
  const shortEdge = Math.min(width || 0, height || 0) || Math.max(width || 0, height || 0);
  const bitrate = Number(entry?.Bitrate || entry?.bitrate || 0);
  const codec = normalizeCodecName(
    entry?.CodecType || entry?.codec_type || entry?.GearName || entry?.gear_name || ''
  );
  const gearName = String(entry?.GearName || entry?.gear_name || '');
  let inferredRes = shortEdge;
  if (!inferredRes) {
    const m = gearName.match(/(2160|1440|1080|720|540|480|360)/);
    if (m) inferredRes = Number(m[1]);
  }
  const urlList = playAddr.UrlList || playAddr.url_list || [];
  return {
    shortEdge: inferredRes,
    bitrate,
    codec,
    hasUrls: Array.isArray(urlList) && urlList.length > 0,
  };
}

function scoreBitrateEntry(entry, mode, caps) {
  const m = getEntryMetrics(entry);
  const cap = caps?.[m.codec] || {
    supported: m.codec === 'h264',
    smooth: false,
    powerEfficient: false,
  };
  const supported = Boolean(cap.supported);
  const hw = Boolean(cap.powerEfficient);

  let score = 0;

  if (m.hasUrls) score += 100000;
  if (supported) score += 50000;

  // Resolution weight (1080p > 720p > 540p)
  score += Math.min(m.shortEdge, 2160) * 10;

  if (mode === 'auto-hw') {
    if (supported && hw) score += 30000;
    if (supported && hw) {
      if (m.codec === 'av1') score += 4500;
      else if (m.codec === 'hevc') score += 3500;
      else if (m.codec === 'vp9') score += 2000;
      else if (m.codec === 'h264') score += 1500;
    }
    score += Math.min(m.bitrate / 10000, 1000);
  } else if (mode === 'max-bitrate') {
    score += Math.min(m.bitrate / 1000, 15000);
    if (hw) score += 1500;
  } else if (mode === 'prefer-av1') {
    if (m.codec === 'av1' && supported) score += 35000;
    if (hw) score += 5000;
    score += Math.min(m.bitrate / 10000, 1000);
  } else if (mode === 'prefer-hevc') {
    if (m.codec === 'hevc' && supported) score += 35000;
    if (hw) score += 5000;
    score += Math.min(m.bitrate / 10000, 1000);
  } else if (mode === 'prefer-h264') {
    if (m.codec === 'h264') score += 35000;
    if (hw) score += 5000;
    score += Math.min(m.bitrate / 10000, 1000);
  }

  return score;
}

function rankBitrateList(bitrateInfo, options = {}) {
  if (!Array.isArray(bitrateInfo) || bitrateInfo.length <= 1) {
    return bitrateInfo;
  }
  const mode = options.mode || 'auto-hw';
  if (mode === 'native') return bitrateInfo;
  const caps = options.caps || getDefaultCodecCaps();

  return [...bitrateInfo].sort((a, b) => {
    return scoreBitrateEntry(b, mode, caps) - scoreBitrateEntry(a, mode, caps);
  });
}

function storeItemMeta(metaCache, item) {
  if (!metaCache || !item || typeof item !== 'object') return;
  const id = String(item.id || item.aweme_id || '');
  const uniqueId = String(
    item.author?.uniqueId || item.author?.unique_id || item.authorId || ''
  ).trim();
  if (!/^\d{10,25}$/.test(id)) return;

  const isPhoto = Boolean(item.imagePost || item.image_post_info);
  const topBitrate = item.video?.bitrateInfo?.[0] || item.video?.bit_rate?.[0];
  const metrics = topBitrate ? getEntryMetrics(topBitrate) : null;

  if (metaCache.size >= MAX_META_CACHE) {
    const oldestKey = metaCache.keys().next().value;
    if (oldestKey) metaCache.delete(oldestKey);
  }

  metaCache.set(id, {
    id,
    uniqueId,
    kind: isPhoto ? 'photo' : 'video',
    codec: metrics?.codec || '',
    bitrate: metrics?.bitrate || 0,
    shortEdge: metrics?.shortEdge || 0,
  });
}

function indexPayloadMetadata(payload, metaCache) {
  if (!payload || typeof payload !== 'object' || !metaCache) return 0;
  let indexed = 0;
  const seen = new WeakSet();

  function walk(node) {
    if (!node || typeof node !== 'object' || seen.has(node)) return;
    seen.add(node);

    if (Array.isArray(node)) {
      for (const item of node) walk(item);
      return;
    }

    if ((node.id || node.aweme_id) && (node.author || node.video || node.imagePost)) {
      const prev = metaCache.size;
      storeItemMeta(metaCache, node);
      if (metaCache.size >= prev && (node.author?.uniqueId || node.author?.unique_id)) {
        indexed += 1;
      }
    }

    for (const key of Object.keys(node)) {
      const val = node[key];
      if (val && typeof val === 'object') walk(val);
    }
  }

  walk(payload);
  return indexed;
}

function patchApiPayloadBitrates(payload, options = {}) {
  if (!payload || typeof payload !== 'object') return 0;

  if (options.metaCache) {
    indexPayloadMetadata(payload, options.metaCache);
  }

  const mode = options.mode || 'auto-hw';
  if (mode === 'native') return 0;

  let patchedCount = 0;
  const seen = new WeakSet();

  function walk(node) {
    if (!node || typeof node !== 'object' || seen.has(node)) return;
    seen.add(node);

    if (Array.isArray(node)) {
      for (const item of node) walk(item);
      return;
    }

    const list = Array.isArray(node.bitrateInfo)
      ? node.bitrateInfo
      : Array.isArray(node.bit_rate)
        ? node.bit_rate
        : null;

    if (list && list.length > 1) {
      const ranked = rankBitrateList(list, options);
      if (Array.isArray(node.bitrateInfo)) {
        node.bitrateInfo = ranked;
      } else {
        node.bit_rate = ranked;
      }

      const best = ranked[0];
      const bestPlayAddr = best?.PlayAddr || best?.play_addr;
      const bestUrl = bestPlayAddr?.UrlList?.[0] || bestPlayAddr?.url_list?.[0];
      if (bestUrl) {
        if (typeof node.playAddr === 'string') {
          node.playAddr = bestUrl;
        }
        if (node.PlayAddrStruct && bestPlayAddr) {
          node.PlayAddrStruct = { ...node.PlayAddrStruct, ...bestPlayAddr };
        }
      }
      patchedCount += 1;
    }

    for (const key of Object.keys(node)) {
      const val = node[key];
      if (val && typeof val === 'object') {
        walk(val);
      }
    }
  }

  walk(payload);

  // Refresh metadata cache with the newly ranked top codec/bitrate
  if (options.metaCache && patchedCount > 0) {
    indexPayloadMetadata(payload, options.metaCache);
  }

  return patchedCount;
}

function shouldBlockMimeType(mimeType, options = {}) {
  if (typeof mimeType !== 'string' || !mimeType) return false;
  const mode = options.mode || 'auto-hw';
  if (mode === 'native') return false;

  // Never block audio-only or universal H.264 fallback
  const lower = mimeType.toLowerCase();
  if (lower.startsWith('audio/')) return false;

  const codec = normalizeCodecName(lower);
  if (codec === 'h264' || codec === 'unknown') return false;

  if (mode === 'prefer-h264') {
    return codec === 'av1' || codec === 'hevc' || codec === 'vp9';
  }

  if (!options.blockSoftwareCodecs) return false;

  const caps = options.caps;
  if (!caps || !caps[codec]) return false;

  // Block codec only when it would fall back to CPU software decoding
  return caps[codec].powerEfficient === false;
}

function hydrateInitialMetadata(doc, metaCache) {
  if (!doc || !metaCache) return;
  for (const id of ['__UNIVERSAL_DATA_FOR_REHYDRATION__', 'SIGI_STATE']) {
    try {
      const el = doc.getElementById?.(id);
      if (el?.textContent) {
        const parsed = JSON.parse(el.textContent);
        indexPayloadMetadata(parsed, metaCache);
      }
    } catch {
      // Ignore malformed or absent hydration JSON
    }
  }
}

function installCodecQualityEngine(pageWin, domWin, getConfig, runtimeState) {
  if (!pageWin) return;
  const scope = getExportScope();
  const uiDoc = (domWin || pageWin).document;

  // Index any initial SSR hydration payloads when DOM becomes ready
  if (uiDoc) {
    const runHydrationIndex = () => hydrateInitialMetadata(uiDoc, runtimeState.metaCache);
    if (uiDoc.readyState === 'loading') {
      uiDoc.addEventListener('DOMContentLoaded', runHydrationIndex, { once: true });
    } else {
      runHydrationIndex();
    }
  }

  const initialCfg = getConfig();

  // 1. Only hook MediaSource/canPlayType when user explicitly enabled software codec blocking
  let internalProbing = false;

  if (initialCfg.blockSoftwareCodecs) {
    const MSE = pageWin.MediaSource;
    if (MSE && typeof MSE.isTypeSupported === 'function') {
      patchPageMethod(
        MSE,
        'isTypeSupported',
        (originalIsTypeSupported) =>
          function interceptedIsTypeSupported(mimeType) {
            if (!internalProbing) {
              try {
                const cfg = getConfig();
                if (
                  shouldBlockMimeType(mimeType, {
                    mode: cfg.qualityMode,
                    blockSoftwareCodecs: cfg.blockSoftwareCodecs,
                    caps: runtimeState.caps,
                  })
                ) {
                  return false;
                }
              } catch {
                // fallback
              }
            }
            return safeCall(originalIsTypeSupported, MSE, mimeType);
          },
        scope
      );
    }

    if (pageWin.HTMLMediaElement?.prototype?.canPlayType) {
      patchPageMethod(
        pageWin.HTMLMediaElement.prototype,
        'canPlayType',
        (originalCanPlayType) =>
          function interceptedCanPlayType(mimeType) {
            if (!internalProbing) {
              try {
                const cfg = getConfig();
                if (
                  shouldBlockMimeType(mimeType, {
                    mode: cfg.qualityMode,
                    blockSoftwareCodecs: cfg.blockSoftwareCodecs,
                    caps: runtimeState.caps,
                  })
                ) {
                  return '';
                }
              } catch {
                // fallback
              }
            }
            return safeApply(originalCanPlayType, this, arguments);
          },
        scope
      );
    }
  }

  // 3. Probe real hardware decode capabilities in Firefox (read-only, zero page tampering)
  internalProbing = true;
  probeHardwareCodecs(domWin || pageWin)
    .then((caps) => {
      runtimeState.caps = caps;
      runtimeState.onStatsChange?.();
    })
    .finally(() => {
      internalProbing = false;
    });

  // 4. Only hook window.fetch when explicitly opted in (keeps webmssdk/X-Gnarly 100% native by default)
  if (!initialCfg.interceptFetch) return;

  if (typeof pageWin.fetch === 'function') {
    patchPageMethod(
      pageWin,
      'fetch',
      (originalFetch) =>
        function interceptedFetch(input) {
          let shouldInspect = false;
          try {
            const url = typeof input === 'string' ? input : input?.url || '';
            // Always inspect feed APIs so metaCache captures videoId -> @uniqueId for For You links
            shouldInspect = FEED_API_RE.test(url);
          } catch {
            shouldInspect = false;
          }

          if (!shouldInspect) {
            return safeApply(originalFetch, pageWin, arguments);
          }

          const rawPromise = safeApply(originalFetch, pageWin, arguments);
          return createPagePromise(pageWin, (resolve, reject) => {
            Promise.resolve(rawPromise).then((response) => {
              try {
                const contentType = response?.headers?.get?.('content-type') || '';
                if (!contentType.includes('json')) {
                  resolve(response);
                  return;
                }
                const cloned = response.clone();
                // .text() returns a primitive string — crosses Firefox Xray cleanly
                Promise.resolve(cloned.text())
                  .then((rawText) => {
                    try {
                      const plain = JSON.parse(rawText);
                      const cfg = getConfig();
                      const patched = patchApiPayloadBitrates(plain, {
                        mode: cfg.qualityMode,
                        caps: runtimeState.caps,
                        metaCache: runtimeState.metaCache,
                      });
                      if (patched > 0) {
                        runtimeState.patchedVideos += patched;
                        runtimeState.onStatsChange?.();

                        const pageHeaders = new pageWin.Headers(response.headers);
                        pageHeaders.delete('content-length');
                        const respInit = new pageWin.Object();
                        respInit.status = response.status;
                        respInit.statusText = response.statusText;
                        respInit.headers = pageHeaders;

                        const newResp = new pageWin.Response(JSON.stringify(plain), respInit);
                        try {
                          if (response.url) {
                            const urlDesc = new pageWin.Object();
                            urlDesc.value = response.url;
                            urlDesc.configurable = true;
                            pageWin.Object.defineProperty(newResp, 'url', urlDesc);
                          }
                        } catch {
                          // Safe fallback if url property is non-configurable
                        }

                        resolve(newResp);
                        return;
                      }
                    } catch {
                      // Fallback to original response
                    }
                    resolve(response);
                  })
                  .catch(() => resolve(response));
              } catch {
                resolve(response);
              }
            }, reject);
          });
        },
      scope
    );
  }
}


  // --- background-play.js -------------------------------------------
function shouldSuppressAutoPause({
  enabled,
  isHidden,
  isConnected,
  paused,
  ended,
  inViewport,
  manualPause,
}) {
  if (!enabled) return false;
  if (!isHidden) return false;
  if (!isConnected) return false;
  if (paused || ended) return false;
  if (!inViewport) return false;
  if (manualPause) return false;
  return true;
}

function isVideoInViewport(video, win) {
  if (!video || typeof video.getBoundingClientRect !== 'function') return false;
  const rect = video.getBoundingClientRect();
  if (rect.width === 0 || rect.height === 0) return false;
  const vh = win?.innerHeight || 900;
  const vw = win?.innerWidth || 1280;
  const visibleH = Math.min(rect.bottom, vh) - Math.max(rect.top, 0);
  const visibleW = Math.min(rect.right, vw) - Math.max(rect.left, 0);
  return visibleH > rect.height * 0.25 && visibleW > rect.width * 0.25;
}

function installBackgroundPlay(pageWin, domWin, getConfig) {
  const pageDoc = pageWin?.document;
  const domDoc = domWin?.document || pageDoc;
  if (!pageDoc || !domDoc) return;

  const scope = getExportScope();

  // Preserve real visibility getters before any optional override
  const hiddenDesc = Object.getOwnPropertyDescriptor(
    (domWin || pageWin).Document.prototype,
    'hidden'
  );
  const visDesc = Object.getOwnPropertyDescriptor(
    (domWin || pageWin).Document.prototype,
    'visibilityState'
  );

  const getRealHidden = () => {
    try {
      if (hiddenDesc?.get) return Boolean(hiddenDesc.get.call(domDoc));
      if (visDesc?.get) return visDesc.get.call(domDoc) === 'hidden';
    } catch {
      // fallback
    }
    return false;
  };

  let lastUserInteractTs = 0;
  const markManualIntent = () => {
    if (!getRealHidden()) {
      lastUserInteractTs = Date.now();
    }
  };

  // Track intentional manual pauses (player clicks or Space/K while tab is visible)
  domDoc.addEventListener(
    'pointerdown',
    (e) => {
      const target = e.target;
      if (
        target?.tagName === 'VIDEO' ||
        target?.closest?.(
          '[data-e2e="anchoring-playback-control-play"], [class*="xgplayer"], [data-e2e="feed-video"]'
        )
      ) {
        markManualIntent();
      }
    },
    true
  );

  domDoc.addEventListener(
    'keydown',
    (e) => {
      if (e.code === 'Space' || e.key === 'k' || e.key === 'K') {
        markManualIntent();
      }
    },
    true
  );

  // Optional Page Visibility spoof (disabled by default to avoid SPA hydration quirks)
  if (getConfig().spoofVisibility) {
    definePageGetter(
      pageDoc,
      'hidden',
      () => {
        const cfg = getConfig();
        if (cfg.backgroundPlay && cfg.spoofVisibility) return false;
        return getRealHidden();
      },
      scope
    );

    definePageGetter(
      pageDoc,
      'visibilityState',
      () => {
        const cfg = getConfig();
        if (cfg.backgroundPlay && cfg.spoofVisibility) return 'visible';
        return getRealHidden() ? 'hidden' : 'visible';
      },
      scope
    );
  }

  const stopVisibility = (e) => {
    const cfg = getConfig();
    if (cfg.backgroundPlay && cfg.spoofVisibility) {
      e.stopImmediatePropagation();
    }
  };
  (domWin || pageWin).addEventListener('visibilitychange', stopVisibility, true);
  domDoc.addEventListener('visibilitychange', stopVisibility, true);

  // Intercept HTMLMediaElement.prototype.pause with anti-leak viewport guard
  const originalPause = patchPageMethod(
    pageWin.HTMLMediaElement.prototype,
    'pause',
    (realPause) =>
      function interceptedPause() {
        try {
          const cfg = getConfig();
          const isVideo =
            this instanceof pageWin.HTMLVideoElement ||
            String(this?.tagName || '').toUpperCase() === 'VIDEO';
          if (
            isVideo &&
            shouldSuppressAutoPause({
              enabled: cfg.backgroundPlay,
              isHidden: getRealHidden(),
              isConnected: Boolean(this.isConnected),
              paused: Boolean(this.paused),
              ended: Boolean(this.ended),
              inViewport: isVideoInViewport(this, domWin || pageWin),
              manualPause: Date.now() - lastUserInteractTs < 450,
            })
          ) {
            return;
          }
        } catch {
          // Fallback to normal pause
        }
        return safeApply(realPause, this, arguments);
      },
    scope
  );

  // Handle background autoplay NotAllowedError without touching foreground Promises
  patchPageMethod(
    pageWin.HTMLVideoElement.prototype,
    'play',
    (realPlay) =>
      function interceptedPlay() {
        const self = this;
        const promise = safeApply(realPlay, self, arguments);
        if (!getRealHidden() || !promise || typeof promise.then !== 'function') {
          return promise;
        }
        return createPagePromise(pageWin, (resolve, reject) => {
          Promise.resolve(promise).then(resolve, (err) => {
            const cfg = getConfig();
            if (cfg.backgroundPlay && err?.name === 'NotAllowedError' && getRealHidden()) {
              try {
                self.muted = true;
                Promise.resolve(safeCall(realPlay, self)).then(resolve, () => resolve());
                return;
              } catch {
                resolve();
                return;
              }
            }
            reject(err);
          });
        });
      },
    scope
  );

  // IntersectionObserver: pause any video that leaves the viewport while hidden
  const IOCtor = (domWin || pageWin).IntersectionObserver;
  if (typeof IOCtor === 'function' && originalPause) {
    const observer = new IOCtor((entries) => {
      const cfg = getConfig();
      if (!cfg.backgroundPlay) return;
      for (const entry of entries) {
        const video = entry.target;
        if (!video.isConnected) {
          observer.unobserve(video);
        } else if (
          getRealHidden() &&
          !entry.isIntersecting &&
          !video.paused &&
          !video.ended &&
          !isVideoInViewport(video, domWin || pageWin)
        ) {
          try {
            safeCall(originalPause, video.wrappedJSObject || video);
          } catch {
            // ignore
          }
        }
      }
    });

    (domWin || pageWin).addEventListener(
      'play',
      (ev) => {
        if (String(ev.target?.tagName || '').toUpperCase() === 'VIDEO') {
          observer.observe(ev.target);
        }
      },
      true
    );
  }
}


  // --- ui-cleaner.js -------------------------------------------
const STYLE_ID = 'ttce-core-styles';

function buildCss() {
  return `
/* === TikTok Clean Engine — Granular CSS Rules (2026 Anchoring/Cinema + Legacy) === */

/* 1. Quick Clean Mode (H shortcut — hides main video overlays) */
html.ttce-clean-mode [data-e2e="anchoring-description-layer"],
html.ttce-clean-mode [data-e2e="anchoring-engagement-vertical"],
html.ttce-clean-mode [data-e2e="cinema-creator-identity"],
html.ttce-clean-mode [data-e2e="video-desc"],
html.ttce-clean-mode [data-e2e="video-music"],
html.ttce-clean-mode [data-e2e="video-author-avatar"] {
  opacity: 0 !important;
  transition: opacity 140ms ease !important;
}

html.ttce-clean-mode:not(.ttce-clean-hover) [data-e2e="anchoring-description-layer"],
html.ttce-clean-mode:not(.ttce-clean-hover) [data-e2e="anchoring-engagement-vertical"],
html.ttce-clean-mode:not(.ttce-clean-hover) [data-e2e="cinema-creator-identity"],
html.ttce-clean-mode:not(.ttce-clean-hover) [data-e2e="video-desc"],
html.ttce-clean-mode:not(.ttce-clean-hover) [data-e2e="video-music"] {
  pointer-events: none !important;
}

/* Smooth hover-to-reveal while in Clean Mode */
html.ttce-clean-mode.ttce-clean-hover [data-e2e="anchoring-player-column"]:hover [data-e2e="anchoring-description-layer"],
html.ttce-clean-mode.ttce-clean-hover [data-e2e="anchoring-player-column"]:hover [data-e2e="anchoring-engagement-vertical"],
html.ttce-clean-mode.ttce-clean-hover [data-e2e="anchoring-player-column"]:hover [data-e2e="cinema-creator-identity"],
html.ttce-clean-mode.ttce-clean-hover [data-e2e="recommend-list-item-container"]:hover [data-e2e="video-desc"],
html.ttce-clean-mode.ttce-clean-hover [data-e2e="recommend-list-item-container"]:hover [data-e2e="video-music"],
html.ttce-clean-mode.ttce-clean-hover [data-e2e="anchoring-description-layer"]:hover,
html.ttce-clean-mode.ttce-clean-hover [data-e2e="anchoring-engagement-vertical"]:hover {
  opacity: 1 !important;
  pointer-events: auto !important;
}

/* 2. Granular Video Overlay Toggles */
html.ttce-hide-author [data-e2e="cinema-creator-identity"],
html.ttce-hide-author [data-e2e="cinema-creator-avatar"],
html.ttce-hide-author [data-e2e="video-author-avatar"],
html.ttce-hide-author [data-e2e="browser-nickname"],
html.ttce-hide-author [data-e2e="video-author-uniqueid"],
html.ttce-hide-author [data-e2e="cinema-video-info-follow"] {
  display: none !important;
}

html.ttce-hide-captions [data-e2e="video-desc"],
html.ttce-hide-captions [data-e2e="anchoring-description-layer"] {
  display: none !important;
}

html.ttce-hide-music [data-e2e="video-music"] {
  display: none !important;
}

html.ttce-hide-engagement [data-e2e="anchoring-engagement-vertical"] {
  display: none !important;
}

html.ttce-hide-counts [data-e2e="like-count"],
html.ttce-hide-counts [data-e2e="comment-count"],
html.ttce-hide-counts [data-e2e="favorite-count"],
html.ttce-hide-counts [data-e2e="share-count"] {
  display: none !important;
}

html.ttce-hide-comments [data-e2e="comment-icon"],
html.ttce-hide-comments [data-e2e="comment-count"],
html.ttce-hide-comments button:has([data-e2e="comment-icon"]),
html.ttce-hide-comments [data-e2e="comment-list"],
html.ttce-hide-comments [data-e2e="comment-level-1"],
html.ttce-hide-comments [data-e2e="comment-level-2"],
html.ttce-hide-comments [class*="DivCommentMain"],
html.ttce-hide-comments [class*="DivCommentListContainer"],
html.ttce-hide-comments [class*="DivCommentContainer"] {
  display: none !important;
}

html.ttce-hide-scroll-arrows [data-e2e="anchoring-scroll-controls"],
html.ttce-hide-scroll-arrows [data-e2e="feed-navigation-prev"],
html.ttce-hide-scroll-arrows [data-e2e="feed-navigation-next"] {
  display: none !important;
}

html.ttce-hide-progress [data-e2e="anchoring-playback-chrome"],
html.ttce-hide-progress [data-e2e="anchoring-progress-bar"] {
  display: none !important;
}

/* 3. Left Sidebar — Whole Panel & Reflow-Safe Granular Per-Item Toggles
 * Uses :has() on direct children of DivMainNavContainer (h2 / TUXTooltip-reference)
 * so hidden slots collapse cleanly with zero blank gaps and zero React DOM mutation.
 */
html.ttce-hide-sidebar div[class*="DivSideNavContainer"] {
  display: none !important;
}

html.ttce-hide-nav-search div[class*="DivSearchWrapper"]:has([data-e2e="nav-search"]),
html.ttce-hide-nav-search [data-e2e="nav-search"],
html.ttce-hide-nav-search [data-e2e="nav-search-icon"] {
  display: none !important;
}

html.ttce-hide-nav-explore div[class*="DivMainNavContainer"] > :has([data-e2e="nav-explore"]),
html.ttce-hide-nav-explore [data-e2e="nav-explore"] {
  display: none !important;
}

html.ttce-hide-nav-following div[class*="DivMainNavContainer"] > :has([data-e2e="nav-following"]),
html.ttce-hide-nav-following [data-e2e="nav-following"] {
  display: none !important;
}

html.ttce-hide-nav-friends div[class*="DivMainNavContainer"] > :has([data-e2e="nav-friends"]),
html.ttce-hide-nav-friends [data-e2e="nav-friends"] {
  display: none !important;
}

html.ttce-hide-nav-short-drama div[class*="DivMainNavContainer"] > :has([data-e2e="nav-short-drama"]),
html.ttce-hide-nav-short-drama [data-e2e="nav-short-drama"] {
  display: none !important;
}

html.ttce-hide-nav-live div[class*="DivMainNavContainer"] > :has([data-e2e="nav-live"]),
html.ttce-hide-nav-live [data-e2e="nav-live"] {
  display: none !important;
}

html.ttce-hide-nav-messages div[class*="DivMainNavContainer"] > :has([data-e2e="nav-messages"]),
html.ttce-hide-nav-messages [data-e2e="nav-messages"],
html.ttce-hide-nav-messages [data-e2e="dm-total-unread-count"] {
  display: none !important;
}

html.ttce-hide-nav-activity div[class*="DivMainNavContainer"] > :has([data-e2e="nav-activity"]),
html.ttce-hide-nav-activity [data-e2e="nav-activity"] {
  display: none !important;
}

html.ttce-hide-nav-upload div[class*="DivMainNavContainer"] > :has([data-e2e="nav-upload"]),
html.ttce-hide-nav-upload [data-e2e="nav-upload"] {
  display: none !important;
}

html.ttce-hide-nav-profile div[class*="DivMainNavContainer"] > :has([data-e2e="nav-profile"]),
html.ttce-hide-nav-profile [data-e2e="nav-profile"] {
  display: none !important;
}

html.ttce-hide-nav-more div[class*="DivMainNavContainer"] > :has([data-e2e="nav-more-menu"]),
html.ttce-hide-nav-more [data-e2e="nav-more-menu"] {
  display: none !important;
}

/* "Following accounts" section in left sidebar (both expanded and collapsed states) */
html.ttce-hide-following-accounts div[class*="DivUserContainer"]:has([data-e2e="following-accounts"]),
html.ttce-hide-following-accounts div[class*="SubMainNavContentContainer"] > :has([data-e2e="following-accounts"]),
html.ttce-hide-following-accounts div[class*="SubMainNavContentContainer"]:has([data-e2e="collapsed-following-avatar-stack"]),
html.ttce-hide-following-accounts [data-e2e="following-accounts"],
html.ttce-hide-following-accounts [data-e2e="collapsed-following-avatar-stack"] {
  display: none !important;
}

/* Bottom sidebar utility buttons ("Get Coins" / "Get App") & legal copyright footer */
html.ttce-hide-sidebar-utilities div[class*="DivSideNavUtilitiesSlot"],
html.ttce-hide-sidebar-utilities div[class*="SubMainNavFooterContainer"] {
  display: none !important;
}

/* 4. Promotional Banners, "Get App" & Login Nags */
html.ttce-hide-prompts [data-e2e="get-app-btn"],
html.ttce-hide-prompts [data-e2e="bottom-cta"],
html.ttce-hide-prompts [data-e2e="floating-login-banner"],
html.ttce-hide-prompts div[class*="DivSideNavUtilityCell"]:has([data-e2e="side-nav-utilities-get-app"]),
html.ttce-hide-prompts [data-e2e="side-nav-utilities-get-app"],
html.ttce-hide-prompts [class*="DivPromotionBanner"],
html.ttce-hide-prompts [class*="DivAppBanner"],
html.ttce-hide-prompts [class*="DivGetAppContainer"] {
  display: none !important;
}

/* 5. GPU Compositor Relief (Firefox/Gecko safe, preserves virtualized feed layout) */
html.ttce-gpu-relief *:not(.captcha-verify-container):not(.captcha-verify-container *) {
  backdrop-filter: none !important;
  -webkit-backdrop-filter: none !important;
}

html.ttce-gpu-relief video {
  transform: translateZ(0);
}

html.ttce-gpu-relief [data-e2e="anchoring-engagement-vertical"] *,
html.ttce-gpu-relief [data-e2e="video-music"] * {
  animation-duration: 0.01ms !important;
  animation-iteration-count: 1 !important;
}

/* 6. Native Right-Click Unlock on Video Surface */
html.ttce-right-click [class*="xgplayer"] video,
html.ttce-right-click [data-e2e="feed-video"] video {
  pointer-events: auto !important;
}
`;
}

const CLASS_BINDINGS = [
  ['ttce-clean-mode', 'cleanMode'],
  ['ttce-clean-hover', 'cleanHoverReveal'],
  ['ttce-hide-author', 'hideAuthorInfo'],
  ['ttce-hide-captions', 'hideCaptions'],
  ['ttce-hide-music', 'hideMusic'],
  ['ttce-hide-engagement', 'hideEngagementBar'],
  ['ttce-hide-counts', 'hideActionCounts'],
  ['ttce-hide-comments', 'hideComments'],
  ['ttce-hide-scroll-arrows', 'hideScrollArrows'],
  ['ttce-hide-progress', 'hideProgressBar'],
  ['ttce-hide-sidebar', 'hideSidebar'],
  ['ttce-hide-nav-search', 'hideNavSearch'],
  ['ttce-hide-nav-explore', 'hideNavExplore'],
  ['ttce-hide-nav-following', 'hideNavFollowing'],
  ['ttce-hide-nav-friends', 'hideNavFriends'],
  ['ttce-hide-nav-short-drama', 'hideNavShortDrama'],
  ['ttce-hide-nav-live', 'hideNavLive'],
  ['ttce-hide-nav-messages', 'hideNavMessages'],
  ['ttce-hide-nav-activity', 'hideNavActivity'],
  ['ttce-hide-nav-upload', 'hideNavUpload'],
  ['ttce-hide-nav-profile', 'hideNavProfile'],
  ['ttce-hide-nav-more', 'hideNavMore'],
  ['ttce-hide-following-accounts', 'hideFollowingAccounts'],
  ['ttce-hide-sidebar-utilities', 'hideSidebarUtilities'],
  ['ttce-hide-prompts', 'hidePrompts'],
  ['ttce-gpu-relief', 'gpuRelief'],
  ['ttce-right-click', 'enableRightClick'],
];

function applyUiClasses(doc, cfg) {
  const root = doc?.documentElement;
  if (!root) return;

  for (const [className, configKey] of CLASS_BINDINGS) {
    root.classList.toggle(className, Boolean(cfg[configKey]));
  }
}

function injectUiStyles(doc) {
  if (!doc) return;
  if (doc.getElementById(STYLE_ID)) return;

  const style = doc.createElement('style');
  style.id = STYLE_ID;
  style.textContent = buildCss();

  const target = doc.head || doc.documentElement;
  if (target) {
    target.appendChild(style);
  }
}

function getActiveFeedContainer(doc, win) {
  const containers = Array.from(
    doc.querySelectorAll('[data-e2e="recommend-list-item-container"]')
  );
  if (!containers.length) return null;
  const vh = win?.innerHeight || 900;
  let best = null;
  let bestScore = -1;
  for (const el of containers) {
    const r = el.getBoundingClientRect();
    const visible = Math.max(0, Math.min(vh, r.bottom) - Math.max(0, r.top));
    if (visible > bestScore) {
      bestScore = visible;
      best = el;
    }
  }
  return best;
}

function isLiveContainer(container) {
  if (!container) return false;
  return Boolean(
    container.querySelector(
      '[data-e2e="live-tag"], [data-e2e="feed-live"], [data-e2e="live-card"], a[href*="/live"]'
    )
  );
}

function isAdContainer(container) {
  if (!container) return false;
  if (container.querySelector('[data-e2e="ad-tag"], [data-e2e="sponsored-tag"]')) {
    return true;
  }
  const badges = container.querySelectorAll('span, div[class*="Tag"], p');
  for (const el of badges) {
    if (el.children.length > 0) continue;
    const text = (el.textContent || '').trim().toLowerCase();
    if (text === 'sponsored' || text === 'promoted' || text === 'ad' || text === 'patrocinado') {
      return true;
    }
  }
  return false;
}

function installUiCleaner(domWin, getConfig, notifyToast) {
  const doc = domWin?.document;
  if (!doc) return { refresh: () => {} };

  const refresh = () => {
    injectUiStyles(doc);
    applyUiClasses(doc, getConfig());
  };

  refresh();

  const ensureMounted = () => {
    refresh();
    startFeedWatcher();
  };

  if (doc.readyState === 'loading') {
    doc.addEventListener('DOMContentLoaded', ensureMounted, { once: true });
  } else {
    startFeedWatcher();
  }

  let watcherStarted = false;
  let lastSkipTs = 0;
  let consecutiveSkips = 0;

  function triggerNextVideo() {
    const now = Date.now();
    // Prevent infinite skip loops on consecutive cards
    if (now - lastSkipTs < 1200) return;
    if (now - lastSkipTs < 4000) {
      consecutiveSkips += 1;
      if (consecutiveSkips > 3) return;
    } else {
      consecutiveSkips = 0;
    }
    lastSkipTs = now;

    const nextBtn =
      doc.querySelector('[data-e2e="feed-navigation-next"]') ||
      doc.querySelector('[data-e2e="arrow-right"]') ||
      doc.querySelector('button[data-e2e="video-switch-next"]');
    if (nextBtn) {
      nextBtn.click();
    }
  }

  function trimOffscreenVideos() {
    const cfg = getConfig();
    if (!cfg.gpuRelief) return;
    const videos = doc.querySelectorAll('video');
    if (videos.length <= 1) return;
    const vh = domWin.innerHeight || 900;
    for (const v of videos) {
      const rect = v.getBoundingClientRect();
      // Pause videos far outside the viewport (>2.5 viewports away) to free hardware decoders
      if (rect.bottom < -vh * 2.5 || rect.top > vh * 3.5) {
        if (!v.paused) {
          try {
            v.pause();
          } catch {
            // ignore
          }
        }
      }
    }
  }

  function isOverlayNode(node) {
    if (!node || node.nodeType !== 1) return false;
    const id = node.id || '';
    return (
      id === '__ttrl_ui_host' ||
      id === '__ttce_ui_host' ||
      id === 'ttrl-perf-hud' ||
      id === 'ttrl-bg-effect' ||
      id === 'ttrl-bg-image-layer' ||
      id === 'ttrl-bg-scrim' ||
      id === 'ttrl-cursor-effect' ||
      id === 'ttrl-shader-overlay' ||
      id === 'ttrl-frameless-bar' ||
      id === 'ttrl-sticker-overlay'
    );
  }

  function startFeedWatcher() {
    if (watcherStarted) return;
    watcherStarted = true;

    let timer = null;
    let lastAppliedCfgRef = null;
    const scheduleScan = () => {
      if (timer || doc.hidden) return;
      timer = domWin.setTimeout(() => {
        timer = null;
        if (doc.hidden) return;
        const cfg = getConfig();
        // Re-assert style tag and root classes only when missing or config changed
        if (!doc.getElementById(STYLE_ID)) {
          injectUiStyles(doc);
          applyUiClasses(doc, cfg);
          lastAppliedCfgRef = cfg;
        } else if (cfg !== lastAppliedCfgRef) {
          applyUiClasses(doc, cfg);
          lastAppliedCfgRef = cfg;
        }
        trimOffscreenVideos();

        if (!cfg.autoSkipLive && !cfg.autoSkipAds) return;
        const active = getActiveFeedContainer(doc, domWin);
        if (!active) return;

        if (cfg.autoSkipAds && isAdContainer(active)) {
          notifyToast?.('Skipped sponsored post');
          triggerNextVideo();
        } else if (cfg.autoSkipLive && isLiveContainer(active)) {
          notifyToast?.('Skipped LIVE stream');
          triggerNextVideo();
        }
      }, 450);
    };

    const mo = new domWin.MutationObserver((records) => {
      if (timer || doc.hidden) return;
      for (let i = 0; i < records.length; i++) {
        const t = records[i].target;
        if (t && !isOverlayNode(t)) {
          scheduleScan();
          return;
        }
      }
    });
    if (doc.body) {
      mo.observe(doc.body, { childList: true, subtree: true });
    }
    domWin.addEventListener('scroll', scheduleScan, { passive: true, capture: true });
  }

  return { refresh };
}


  // --- player-ux.js -------------------------------------------
const PREVIEW_CONTAINER_SELECTOR = [
  '[data-e2e="user-post-item"]',
  '[data-e2e="user-liked-item"]',
  '[data-e2e="favorites-item"]',
  '[data-e2e="repost-item"]',
  '[data-e2e="explore-item"]',
  '[data-e2e="search_top-item"]',
  '[data-e2e="search_video-item"]',
  '[data-e2e="challenge-item"]',
  '[data-e2e="music-item"]',
  '[data-e2e="user-post-item-list"]',
  '[data-e2e="explore-item-list"]',
  '[data-e2e="explore-card"]',
  '[data-e2e="search-card-desc"]',
  '[data-e2e="search-card-video"]',
  '[data-e2e="video-card"]',
  '[class*="DivItemContainerV2"]',
  '[class*="DivCardContainer"]',
  '[class*="DivVideoFeedV2"]',
  '[class*="DivThreeColumnContainer"]',
].join(', ');

const MAIN_PLAYER_SELECTOR = [
  '[data-e2e="feed-video"]',
  '[data-e2e="recommend-list-item-container"]',
  '[data-e2e="browse-video"]',
  '[data-e2e="detail-video"]',
  '[data-e2e="anchoring-player-column"]',
  '[class*="DivBrowserModeContainer"]',
  '[class*="DivVideoDetailContainer"]',
  '[id^="xgwrapper-"]',
].join(', ');

const AUDIO_CONTROL_SELECTOR = [
  '[data-e2e*="volume"]',
  '[data-e2e*="mute"]',
  '[data-e2e*="sound"]',
  '[class*="Volume"]',
  '[class*="Sound"]',
  '[class*="Mute"]',
  '[aria-label*="volume" i]',
  '[aria-label*="mute" i]',
  '[aria-label*="sound" i]',
  '[aria-label*="som" i]',
  '[aria-label*="mudo" i]',
  '[role="slider"]',
  'input[type="range"]',
].join(', ');

const FEED_NAV_SELECTOR = [
  '[data-e2e="feed-navigation-next"]',
  '[data-e2e="feed-navigation-prev"]',
  '[data-e2e="arrow-right"]',
  '[data-e2e="arrow-left"]',
  '[data-e2e="arrow-down"]',
  '[data-e2e="arrow-up"]',
  'button[data-e2e="video-switch-next"]',
  'button[data-e2e="video-switch-prev"]',
].join(', ');

function isEditableTarget(el) {
  if (!el) return false;
  const tag = (el.tagName || '').toUpperCase();
  if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return true;
  if (el.isContentEditable) return true;
  if (el.closest?.('[contenteditable="true"], [role="textbox"]')) return true;
  return false;
}

/**
 * Returns true for thumbnail/grid hover-preview videos (profile, search, explore, cards)
 * that TikTok intentionally plays silently on mouse hover and must NEVER be unmuted.
 */
function isHoverPreviewVideo(video, win) {
  if (!video) return false;

  // 1. Explicit grid/profile/explore/search card containers take precedence
  if (video.closest?.(PREVIEW_CONTAINER_SELECTOR)) {
    return true;
  }

  // 2. Video wrapped directly inside a navigation anchor is a clickable thumbnail preview
  if (video.closest?.('a[href*="/video/"], a[href*="/photo/"]')) {
    return true;
  }

  // 3. Thumbnail-sized video on desktop is a hover preview even if it mounts an internal xgwrapper
  const rect = video.getBoundingClientRect?.();
  const vw = win?.innerWidth ?? globalThis.window?.innerWidth ?? 1280;
  if (vw >= 600 && rect && rect.width > 0 && rect.height > 0 && rect.width < 320 && rect.height < 460) {
    return true;
  }

  // 4. Outside any main player container, treat defaultMuted elements as silent previews
  const inMainPlayer = Boolean(video.closest?.(MAIN_PLAYER_SELECTOR));
  if (!inMainPlayer && video.defaultMuted) {
    return true;
  }

  return false;
}

/**
 * Only persists volume/muted changes caused by explicit user audio interaction
 * (never programmatic mutes fired by TikTok during ArrowDown/feed transitions or previews).
 */
function shouldPersistVolumeChange({
  isPreview,
  inViewport,
  now,
  lastAudioInteractTs,
  lastFeedNavTs,
}) {
  if (isPreview || !inViewport) return false;
  if (!lastAudioInteractTs || now - lastAudioInteractTs > 1000) return false;
  if (lastFeedNavTs && lastFeedNavTs >= lastAudioInteractTs && now - lastFeedNavTs < 800) {
    return false;
  }
  return true;
}

function isVideoVisibleInViewport(video, win) {
  const r = video?.getBoundingClientRect?.();
  if (!r || r.width === 0 || r.height === 0) return false;
  const vh = win?.innerHeight || 900;
  const vw = win?.innerWidth || 1280;
  const visH = Math.min(r.bottom, vh) - Math.max(r.top, 0);
  const visW = Math.min(r.right, vw) - Math.max(r.left, 0);
  return visH > r.height * 0.25 && visW > r.width * 0.25;
}

function getActiveVideoElement(doc, win) {
  if (!doc) return null;
  const videos = Array.from(doc.querySelectorAll('video'));
  if (!videos.length) return null;
  const vh = win?.innerHeight || 900;
  let best = null;
  let bestScore = -1;
  for (const v of videos) {
    if (isHoverPreviewVideo(v, win)) continue;
    const r = v.getBoundingClientRect();
    if (r.width === 0 || r.height === 0) continue;
    const vis = Math.max(0, Math.min(vh, r.bottom) - Math.max(0, r.top));
    const bonus = !v.paused ? 50 : 0;
    if (vis + bonus > bestScore) {
      bestScore = vis + bonus;
      best = v;
    }
  }
  return best || videos.find((v) => !isHoverPreviewVideo(v, win)) || videos[0];
}

function installPlayerUx(
  pageWin,
  domWin,
  { getConfig, updateConfig, onTogglePanel, showToast, metaCache }
) {
  const uiWin = domWin || pageWin;
  const doc = uiWin?.document;
  if (!doc) return;
  const scope = getExportScope();

  // 1. Address bar cleanup (deferred until DOMContentLoaded, preserving arguments.length)
  const sanitizeAddressBar = () => {
    const cfg = getConfig();
    if (!cfg.cleanAddressBar) return;
    try {
      const current = uiWin.location.href;
      const cleaned = cleanTikTokUrl(current, { embedHost: '' });
      if (cleaned && cleaned !== current && cleaned.startsWith(uiWin.location.origin)) {
        uiWin.history.replaceState(uiWin.history.state, '', cleaned);
      }
    } catch {
      // Ignore history API restrictions
    }
  };

  if (doc.readyState === 'loading') {
    doc.addEventListener('DOMContentLoaded', sanitizeAddressBar, { once: true });
  } else {
    sanitizeAddressBar();
  }

  for (const method of ['pushState', 'replaceState']) {
    patchPageMethod(
      pageWin.history,
      method,
      (original) =>
        function interceptedHistory() {
          const receiver = this || pageWin.history;
          if (arguments.length < 3) {
            return safeApply(original, receiver, arguments);
          }
          const args = [arguments[0], arguments[1], arguments[2]];
          try {
            const cfg = getConfig();
            const url = args[2];
            if (cfg.cleanAddressBar && typeof url === 'string' && url) {
              const abs = new URL(url, uiWin.location.href).toString();
              const cleaned = cleanTikTokUrl(abs, { embedHost: '' });
              if (cleaned && cleaned !== abs && cleaned.startsWith(uiWin.location.origin)) {
                args[2] = cleaned.slice(uiWin.location.origin.length);
              }
            }
          } catch {
            // Keep original URL
          }
          return safeApply(original, receiver, args);
        },
      scope
    );
  }

  // 2. Clean link interception (Clipboard API + copy event + native share-copy button)
  const clipProto = pageWin.Clipboard?.prototype || pageWin.navigator?.clipboard;
  if (clipProto && typeof clipProto.writeText === 'function') {
    patchPageMethod(
      clipProto,
      'writeText',
      (originalWriteText) =>
        function interceptedWriteText(text) {
          const receiver = this || pageWin.navigator.clipboard;
          try {
            const cfg = getConfig();
            if (cfg.cleanLinks && typeof text === 'string' && text.includes('tiktok.com')) {
              const cleaned = cleanTextUrls(text, { embedHost: cfg.embedHost });
              if (cleaned !== text) {
                showToast?.('Clean link copied (tracking stripped)');
                return safeCall(originalWriteText, receiver, cleaned);
              }
            }
          } catch {
            // fallback
          }
          return safeApply(originalWriteText, receiver, arguments);
        },
      scope
    );
  }

  doc.addEventListener(
    'copy',
    (e) => {
      const cfg = getConfig();
      if (!cfg.cleanLinks) return;
      try {
        const current =
          e.clipboardData?.getData('text/plain') || uiWin.getSelection?.()?.toString() || '';
        if (current && current.includes('tiktok.com')) {
          const cleaned = cleanTextUrls(current, { embedHost: cfg.embedHost });
          if (cleaned !== current && e.clipboardData) {
            e.clipboardData.setData('text/plain', cleaned);
            e.preventDefault();
            showToast?.('Clean link copied');
          }
        }
      } catch {
        // fallback
      }
    },
    true
  );

  // Reinforce cleanup when clicking TikTok's native Copy Link button ([data-e2e="share-copy"])
  doc.addEventListener(
    'click',
    (e) => {
      const cfg = getConfig();
      if (!cfg.cleanLinks) return;
      const btn = e.target?.closest?.('[data-e2e="share-copy"]');
      if (!btn) return;
      uiWin.setTimeout(async () => {
        try {
          const clean = resolveActiveVideoCleanUrl(doc, uiWin, {
            embedHost: cfg.embedHost,
            metaCache,
          });
          if (clean && uiWin.navigator?.clipboard?.writeText) {
            await uiWin.navigator.clipboard.writeText(clean);
          }
        } catch {
          // writeText hook already handled it
        }
      }, 60);
    },
    true
  );

  // 3. Persistent volume with strict user-intent tracking & hover-preview isolation
  const applyingVolume = new WeakSet();
  let lastAudioInteractTs = 0;
  let lastFeedNavTs = 0;

  const markAudioIntent = () => {
    lastAudioInteractTs = Date.now();
  };

  const markFeedNavigation = () => {
    lastFeedNavTs = Date.now();
  };

  const isAudioControlEvent = (target) => {
    if (!target) return false;
    return Boolean(target.closest?.(AUDIO_CONTROL_SELECTOR));
  };

  for (const evtType of ['pointerdown', 'click', 'input', 'change']) {
    doc.addEventListener(
      evtType,
      (e) => {
        if (isAudioControlEvent(e.target)) {
          markAudioIntent();
        } else if (evtType === 'pointerdown' && e.target?.closest?.(FEED_NAV_SELECTOR)) {
          markFeedNavigation();
        }
      },
      true
    );
  }

  const applySavedVolume = (video) => {
    const cfg = getConfig();
    if (!cfg.persistVolume || !video || isHoverPreviewVideo(video, uiWin)) return;
    applyingVolume.add(video);
    try {
      if (Math.abs(video.volume - cfg.savedVolume) > 0.01) {
        video.volume = cfg.savedVolume;
      }
      if (video.muted !== cfg.savedMuted) {
        video.muted = cfg.savedMuted;
      }
    } catch {
      // ignore
    }
    uiWin.setTimeout(() => applyingVolume.delete(video), 140);
  };

  doc.addEventListener(
    'loadedmetadata',
    (e) => {
      const video = e.target;
      if (String(video?.tagName || '').toUpperCase() !== 'VIDEO') return;
      if (isHoverPreviewVideo(video, uiWin)) return;
      applySavedVolume(video);
    },
    true
  );

  doc.addEventListener(
    'play',
    (e) => {
      const video = e.target;
      if (String(video?.tagName || '').toUpperCase() !== 'VIDEO') return;
      if (isHoverPreviewVideo(video, uiWin)) return;
      applySavedVolume(video);
    },
    true
  );

  let volSaveTimer = null;
  doc.addEventListener(
    'volumechange',
    (e) => {
      const video = e.target;
      if (String(video?.tagName || '').toUpperCase() !== 'VIDEO') return;
      const cfg = getConfig();
      if (!cfg.persistVolume || applyingVolume.has(video)) return;

      const isPreview = isHoverPreviewVideo(video, uiWin);
      if (isPreview) return;

      const inViewport = isVideoVisibleInViewport(video, uiWin);
      const userDriven = shouldPersistVolumeChange({
        isPreview,
        inViewport,
        now: Date.now(),
        lastAudioInteractTs,
        lastFeedNavTs,
      });

      if (!userDriven) {
        // Programmatic volume/mute reset by TikTok during feed scroll — restore user's preference on active video
        if (inViewport && !video.paused) {
          applySavedVolume(video);
        }
        return;
      }

      if (volSaveTimer) uiWin.clearTimeout(volSaveTimer);
      volSaveTimer = uiWin.setTimeout(() => {
        updateConfig({
          savedVolume: Number(video.volume.toFixed(2)),
          savedMuted: Boolean(video.muted),
        });
      }, 200);
    },
    true
  );

  // 4. Native right-click unlock over videos (enables Firefox Picture-in-Picture & frame save)
  doc.addEventListener(
    'contextmenu',
    (e) => {
      const cfg = getConfig();
      if (!cfg.enableRightClick) return;
      if (
        e.target?.tagName === 'VIDEO' ||
        e.target?.closest?.('[class*="xgplayer"], [data-e2e="feed-video"]')
      ) {
        e.stopImmediatePropagation();
      }
    },
    true
  );

  // 5. Conflict-free keyboard shortcuts (keeps TikTok's native C for captions and L for like)
  doc.addEventListener(
    'keydown',
    (e) => {
      if (isEditableTarget(e.target)) return;

      // Track feed navigation keys even when shortcuts are disabled so programmatic mutes are ignored
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        markFeedNavigation();
      }

      const key = (e.key || '').toLowerCase();
      if (!e.ctrlKey && !e.metaKey && !e.altKey && !e.shiftKey && key === 'm') {
        markAudioIntent();
      }

      const cfg = getConfig();
      if (!cfg.enableShortcuts) return;

      // Alt + T: toggle settings panel
      if (e.altKey && !e.ctrlKey && !e.metaKey && !e.shiftKey && key === 't') {
        e.preventDefault();
        e.stopImmediatePropagation();
        onTogglePanel?.();
        return;
      }

      // Shift + C: copy active video's exact clean link (works directly in For You feed)
      if (e.shiftKey && !e.ctrlKey && !e.metaKey && !e.altKey && key === 'c') {
        e.preventDefault();
        e.stopImmediatePropagation();
        const cleanUrl = resolveActiveVideoCleanUrl(doc, uiWin, {
          embedHost: cfg.embedHost,
          metaCache,
        });
        if (cleanUrl && uiWin.navigator?.clipboard?.writeText) {
          uiWin.navigator.clipboard
            .writeText(cleanUrl)
            .then(() => showToast?.(`Copied: ${cleanUrl.replace('https://', '')}`))
            .catch(() => showToast?.('Clipboard write failed'));
        }
        return;
      }

      if (e.ctrlKey || e.metaKey || e.altKey || e.shiftKey) return;

      // H: toggle Clean Mode
      if (key === 'h') {
        e.preventDefault();
        e.stopImmediatePropagation();
        const next = !cfg.cleanMode;
        updateConfig({ cleanMode: next });
        showToast?.(next ? 'Clean Mode enabled (H)' : 'Clean Mode disabled');
        return;
      }

      const video = getActiveVideoElement(doc, uiWin);
      if (!video) return;

      // Left / Right arrows: seek ±5s
      if (e.key === 'ArrowRight' || e.key === 'ArrowLeft') {
        const delta = e.key === 'ArrowRight' ? 5 : -5;
        if (Number.isFinite(video.duration) && video.duration > 0) {
          e.preventDefault();
          e.stopImmediatePropagation();
          video.currentTime = Math.max(0, Math.min(video.duration - 0.1, video.currentTime + delta));
          showToast?.(delta > 0 ? '+5s' : '-5s');
        }
        return;
      }

      // Space: reliable play/pause without scrolling the feed
      if (e.code === 'Space') {
        e.preventDefault();
        e.stopImmediatePropagation();
        if (video.paused) {
          video.play().catch(() => {});
        } else {
          video.pause();
        }
        return;
      }

      // M: mute/unmute (explicitly updates savedMuted)
      if (key === 'm') {
        e.preventDefault();
        e.stopImmediatePropagation();
        markAudioIntent();
        video.muted = !video.muted;
        if (cfg.persistVolume) {
          updateConfig({ savedMuted: Boolean(video.muted) });
        }
        showToast?.(video.muted ? 'Audio muted' : 'Audio unmuted');
      }
    },
    true
  );
}


  // --- panel-ui.js -------------------------------------------
const HOST_ID = 'ttce-shadow-host';

const ACCENT_MAP = {
  cyan: { accent: '#22d3ee', accentSoft: 'rgba(34, 211, 238, 0.14)' },
  emerald: { accent: '#34d399', accentSoft: 'rgba(52, 211, 153, 0.14)' },
  amber: { accent: '#fbbf24', accentSoft: 'rgba(251, 191, 36, 0.14)' },
  rose: { accent: '#fb7185', accentSoft: 'rgba(251, 113, 133, 0.14)' },
};

function renderCodecBadge(cap) {
  if (!cap || !cap.tested) return '<span class="tag tag-muted">Probing...</span>';
  if (cap.supported && cap.powerEfficient) return '<span class="tag tag-hw">GPU (HW)</span>';
  if (cap.supported) return '<span class="tag tag-sw">CPU (SW)</span>';
  return '<span class="tag tag-off">Unavailable</span>';
}

function createPanelUi(domWin, { getConfig, updateConfig, resetConfig, runtimeState }) {
  const doc = domWin?.document;
  if (!doc) {
    return { toggle: () => {}, showToast: () => {}, refreshStats: () => {}, syncControls: () => {} };
  }

  let shadow = null;
  let isOpen = false;
  let activeTab = 'engine';
  let toastTimer = null;

  function ensureHost() {
    if (shadow && shadow.host?.isConnected) return shadow;
    const existing = doc.getElementById(HOST_ID);
    if (existing) existing.remove();

    const host = doc.createElement('div');
    host.id = HOST_ID;
    host.style.cssText =
      'position:fixed;right:0;bottom:0;width:0;height:0;overflow:visible;z-index:2147483640;font-family:system-ui,-apple-system,Segoe UI,Roboto,sans-serif;';
    shadow = host.attachShadow({ mode: 'open' });

    shadow.innerHTML = `
      <style>
        :host {
          --ttce-bg: #0f1115;
          --ttce-surface: #171a21;
          --ttce-border: #272c38;
          --ttce-text: #eef1f6;
          --ttce-muted: #98a2b3;
          --ttce-accent: #22d3ee;
          --ttce-accent-soft: rgba(34, 211, 238, 0.14);
          color-scheme: dark;
        }
        * { box-sizing: border-box; }
        .fab {
          position: fixed;
          right: 16px;
          bottom: 16px;
          width: 38px;
          height: 38px;
          border-radius: 10px;
          border: 1px solid var(--ttce-border);
          background: var(--ttce-bg);
          color: var(--ttce-text);
          display: grid;
          place-items: center;
          cursor: pointer;
          pointer-events: auto;
          box-shadow: 0 6px 20px rgba(0,0,0,0.45);
          transition: border-color 120ms ease, transform 120ms ease;
        }
        .fab:hover { border-color: var(--ttce-accent); transform: translateY(-1px); }
        .fab:focus-visible, button:focus-visible, select:focus-visible, input:focus-visible {
          outline: 2px solid var(--ttce-accent);
          outline-offset: 2px;
        }
        .fab.hidden { display: none; }
        .panel {
          position: fixed;
          right: 16px;
          bottom: 64px;
          width: min(416px, calc(100vw - 32px));
          max-height: calc(100vh - 88px);
          display: none;
          flex-direction: column;
          background: var(--ttce-bg);
          color: var(--ttce-text);
          border: 1px solid var(--ttce-border);
          border-radius: 12px;
          box-shadow: 0 18px 48px rgba(0,0,0,0.65);
          pointer-events: auto;
          font-size: 13px;
          line-height: 1.4;
          overflow: hidden;
        }
        .panel.open { display: flex; }
        .hdr {
          display: flex;
          align-items: center;
          justify-content: space-between;
          padding: 12px 14px 10px;
          border-bottom: 1px solid var(--ttce-border);
          background: var(--ttce-bg);
          flex-shrink: 0;
        }
        .title {
          font-size: 13.5px;
          font-weight: 600;
          letter-spacing: 0.01em;
        }
        .sub {
          font-size: 11px;
          color: var(--ttce-muted);
          margin-top: 1px;
        }
        .close-btn {
          background: transparent;
          border: 1px solid var(--ttce-border);
          color: var(--ttce-muted);
          border-radius: 7px;
          width: 28px;
          height: 28px;
          cursor: pointer;
          font-size: 15px;
        }
        .close-btn:hover { color: var(--ttce-text); border-color: var(--ttce-accent); }
        .tabs {
          display: grid;
          grid-template-columns: repeat(4, 1fr);
          gap: 4px;
          padding: 8px 12px;
          border-bottom: 1px solid var(--ttce-border);
          background: var(--ttce-bg);
          flex-shrink: 0;
        }
        .tab-btn {
          background: transparent;
          border: 1px solid transparent;
          color: var(--ttce-muted);
          border-radius: 7px;
          padding: 6px 4px;
          font-size: 11.5px;
          font-weight: 500;
          cursor: pointer;
          transition: color 120ms ease, background 120ms ease, border-color 120ms ease;
        }
        .tab-btn:hover { color: var(--ttce-text); }
        .tab-btn.active {
          color: var(--ttce-accent);
          background: var(--ttce-accent-soft);
          border-color: var(--ttce-accent);
        }
        .body {
          padding: 12px 14px;
          overflow-y: auto;
          display: flex;
          flex-direction: column;
          gap: 10px;
        }
        .tab-pane { display: none; flex-direction: column; gap: 10px; }
        .tab-pane.active { display: flex; }
        .section {
          background: var(--ttce-surface);
          border: 1px solid var(--ttce-border);
          border-radius: 9px;
          padding: 10px 12px;
          display: flex;
          flex-direction: column;
          gap: 8px;
        }
        .sec-title {
          font-size: 11px;
          font-weight: 600;
          text-transform: uppercase;
          letter-spacing: 0.06em;
          color: var(--ttce-muted);
        }
        .row {
          display: flex;
          align-items: center;
          justify-content: space-between;
          gap: 10px;
          min-height: 24px;
        }
        .row label {
          flex: 1;
          cursor: pointer;
          color: var(--ttce-text);
          font-size: 12.5px;
        }
        .hint {
          display: block;
          font-size: 11px;
          color: var(--ttce-muted);
        }
        .toggle-grid {
          display: grid;
          grid-template-columns: repeat(2, 1fr);
          gap: 6px 12px;
        }
        .toggle-grid .row {
          min-height: 24px;
          gap: 6px;
        }
        .toggle-grid .row label {
          font-size: 12px;
        }
        input[type="checkbox"] {
          width: 15px;
          height: 15px;
          accent-color: var(--ttce-accent);
          cursor: pointer;
          flex-shrink: 0;
        }
        select {
          background: var(--ttce-bg);
          color: var(--ttce-text);
          border: 1px solid var(--ttce-border);
          border-radius: 6px;
          padding: 4px 8px;
          font-size: 12px;
          cursor: pointer;
        }
        .diag-grid {
          display: grid;
          grid-template-columns: repeat(2, 1fr);
          gap: 6px;
        }
        .diag-item {
          display: flex;
          align-items: center;
          justify-content: space-between;
          background: var(--ttce-bg);
          border: 1px solid var(--ttce-border);
          border-radius: 6px;
          padding: 5px 8px;
          font-size: 11.5px;
        }
        .tag {
          font-size: 10.5px;
          font-weight: 600;
          padding: 1px 6px;
          border-radius: 5px;
        }
        .tag-hw { background: var(--ttce-accent-soft); color: var(--ttce-accent); }
        .tag-sw { background: rgba(251, 191, 36, 0.14); color: #fbbf24; }
        .tag-off { background: rgba(148, 163, 184, 0.12); color: var(--ttce-muted); }
        .tag-muted { background: rgba(148, 163, 184, 0.1); color: var(--ttce-muted); }
        .metrics {
          display: flex;
          flex-wrap: wrap;
          gap: 6px 12px;
          font-size: 11.5px;
          color: var(--ttce-muted);
        }
        .metrics b { color: var(--ttce-text); font-weight: 600; }
        .footer {
          padding: 10px 14px 12px;
          border-top: 1px solid var(--ttce-border);
          display: flex;
          flex-direction: column;
          gap: 8px;
          background: var(--ttce-bg);
          flex-shrink: 0;
        }
        .actions { display: flex; gap: 8px; }
        .btn {
          flex: 1;
          background: var(--ttce-surface);
          color: var(--ttce-text);
          border: 1px solid var(--ttce-border);
          border-radius: 7px;
          padding: 7px 10px;
          font-size: 12px;
          font-weight: 500;
          cursor: pointer;
        }
        .btn:hover { border-color: var(--ttce-accent); }
        .btn-primary {
          background: var(--ttce-accent-soft);
          border-color: var(--ttce-accent);
          color: var(--ttce-accent);
        }
        .kbd-list {
          display: flex;
          flex-wrap: wrap;
          gap: 6px;
          font-size: 11px;
          color: var(--ttce-muted);
        }
        kbd {
          background: var(--ttce-surface);
          border: 1px solid var(--ttce-border);
          border-radius: 4px;
          padding: 1px 5px;
          color: var(--ttce-text);
          font-family: ui-monospace, SFMono-Regular, Consolas, monospace;
          font-size: 10.5px;
        }
        .toast {
          position: fixed;
          left: 50%;
          bottom: 24px;
          transform: translateX(-50%) translateY(8px);
          background: #12151c;
          color: var(--ttce-text);
          border: 1px solid var(--ttce-border);
          border-radius: 8px;
          padding: 7px 14px;
          font-size: 12.5px;
          opacity: 0;
          pointer-events: none;
          transition: opacity 150ms ease, transform 150ms ease;
          box-shadow: 0 10px 28px rgba(0,0,0,0.5);
        }
        .toast.show { opacity: 1; transform: translateX(-50%) translateY(0); }
      </style>

      <button class="fab" id="ttce-fab" type="button" title="TikTok Clean Engine (Alt+T)" aria-label="Open TikTok Clean Engine settings">
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M12 3v3m0 12v3M3 12h3m12 0h3"/>
          <circle cx="12" cy="12" r="4"/>
        </svg>
      </button>

      <section class="panel" id="ttce-panel" role="dialog" aria-label="TikTok Clean Engine">
        <header class="hdr">
          <div>
            <div class="title">TikTok Clean Engine</div>
            <div class="sub">Efficiency, GPU Codecs & Granular UI</div>
          </div>
          <button class="close-btn" id="ttce-close" type="button" aria-label="Close">×</button>
        </header>

        <nav class="tabs" role="tablist" aria-label="Settings sections">
          <button class="tab-btn active" type="button" data-tab="engine" role="tab" aria-selected="true">Engine</button>
          <button class="tab-btn" type="button" data-tab="overlays" role="tab" aria-selected="false">Overlays</button>
          <button class="tab-btn" type="button" data-tab="sidebar" role="tab" aria-selected="false">Sidebar</button>
          <button class="tab-btn" type="button" data-tab="privacy" role="tab" aria-selected="false">Privacy</button>
        </nav>

        <div class="body">
          <!-- TAB 1: ENGINE -->
          <div class="tab-pane active" data-pane="engine">
            <div class="section">
              <div class="sec-title">Hardware Decode Diagnostics</div>
              <div class="diag-grid" id="ttce-codec-grid"></div>
              <div class="metrics" id="ttce-metrics"></div>
            </div>

            <div class="section">
              <div class="sec-title">Quality, Codec & Playback</div>
              <div class="row">
                <label for="opt-interceptFetch">Enable fetch quality/codec hook (advanced)
                  <span class="hint">Off by default to keep webmssdk/likes/favorites untouched (reload required)</span>
                </label>
                <input id="opt-interceptFetch" type="checkbox" data-key="interceptFetch" />
              </div>
              <div class="row">
                <label for="opt-qualityMode">Quality / codec policy</label>
                <select id="opt-qualityMode" data-key="qualityMode">
                  <option value="auto-hw">Auto Best (GPU HW)</option>
                  <option value="max-bitrate">Highest Raw Bitrate</option>
                  <option value="prefer-av1">Prefer AV1</option>
                  <option value="prefer-hevc">Prefer HEVC / ByteVC1</option>
                  <option value="prefer-h264">Force H.264 (lightweight)</option>
                  <option value="native">TikTok Native</option>
                </select>
              </div>
              <div class="row">
                <label for="opt-blockSoftwareCodecs">Avoid CPU software decoding
                  <span class="hint">Blocks non-HW codecs (always keeps H.264; reload required)</span>
                </label>
                <input id="opt-blockSoftwareCodecs" type="checkbox" data-key="blockSoftwareCodecs" />
              </div>
              <div class="row">
                <label for="opt-gpuRelief">GPU compositor & memory relief
                  <span class="hint">Disables heavy blur/spinners and pauses distant videos</span>
                </label>
                <input id="opt-gpuRelief" type="checkbox" data-key="gpuRelief" />
              </div>
              <div class="row">
                <label for="opt-backgroundPlay">Keep playing on tab switch
                  <span class="hint">Keeps active video running, pauses off-screen players</span>
                </label>
                <input id="opt-backgroundPlay" type="checkbox" data-key="backgroundPlay" />
              </div>
            </div>
          </div>

          <!-- TAB 2: OVERLAYS -->
          <div class="tab-pane" data-pane="overlays">
            <div class="section">
              <div class="sec-title">Quick Clean Mode</div>
              <div class="row">
                <label for="opt-cleanMode">Clean Mode (hide main overlays) <kbd>H</kbd></label>
                <input id="opt-cleanMode" type="checkbox" data-key="cleanMode" />
              </div>
              <div class="row">
                <label for="opt-cleanHoverReveal">Reveal overlays on hover</label>
                <input id="opt-cleanHoverReveal" type="checkbox" data-key="cleanHoverReveal" />
              </div>
            </div>

            <div class="section">
              <div class="sec-title">Granular Video Elements</div>
              <div class="row">
                <label for="opt-hideAuthorInfo">Hide creator name, avatar & follow button</label>
                <input id="opt-hideAuthorInfo" type="checkbox" data-key="hideAuthorInfo" />
              </div>
              <div class="row">
                <label for="opt-hideCaptions">Hide video description & hashtags</label>
                <input id="opt-hideCaptions" type="checkbox" data-key="hideCaptions" />
              </div>
              <div class="row">
                <label for="opt-hideMusic">Hide sound / music ticker</label>
                <input id="opt-hideMusic" type="checkbox" data-key="hideMusic" />
              </div>
              <div class="row">
                <label for="opt-hideEngagementBar">Hide right action rail (Like/Bookmark/Share)</label>
                <input id="opt-hideEngagementBar" type="checkbox" data-key="hideEngagementBar" />
              </div>
              <div class="row">
                <label for="opt-hideActionCounts">Hide numeric counters (likes, shares, saves)</label>
                <input id="opt-hideActionCounts" type="checkbox" data-key="hideActionCounts" />
              </div>
              <div class="row">
                <label for="opt-hideComments">Hide comments section & comment button</label>
                <input id="opt-hideComments" type="checkbox" data-key="hideComments" />
              </div>
              <div class="row">
                <label for="opt-hideScrollArrows">Hide up/down feed scroll arrows</label>
                <input id="opt-hideScrollArrows" type="checkbox" data-key="hideScrollArrows" />
              </div>
              <div class="row">
                <label for="opt-hideProgressBar">Hide bottom playback chrome / progress bar</label>
                <input id="opt-hideProgressBar" type="checkbox" data-key="hideProgressBar" />
              </div>
            </div>
          </div>

          <!-- TAB 3: SIDEBAR -->
          <div class="tab-pane" data-pane="sidebar">
            <div class="section">
              <div class="sec-title">Left Navigation Panel</div>
              <div class="row">
                <label for="opt-hideSidebar">Hide entire left sidebar
                  <span class="hint">Expands player area across the full width</span>
                </label>
                <input id="opt-hideSidebar" type="checkbox" data-key="hideSidebar" />
              </div>
            </div>

            <div class="section">
              <div class="sec-title">Individual Sidebar Items</div>
              <div class="toggle-grid">
                <div class="row">
                  <label for="opt-hideNavSearch">Search</label>
                  <input id="opt-hideNavSearch" type="checkbox" data-key="hideNavSearch" />
                </div>
                <div class="row">
                  <label for="opt-hideNavExplore">Explore</label>
                  <input id="opt-hideNavExplore" type="checkbox" data-key="hideNavExplore" />
                </div>
                <div class="row">
                  <label for="opt-hideNavFollowing">Following</label>
                  <input id="opt-hideNavFollowing" type="checkbox" data-key="hideNavFollowing" />
                </div>
                <div class="row">
                  <label for="opt-hideNavFriends">Friends</label>
                  <input id="opt-hideNavFriends" type="checkbox" data-key="hideNavFriends" />
                </div>
                <div class="row">
                  <label for="opt-hideNavShortDrama">Short Drama</label>
                  <input id="opt-hideNavShortDrama" type="checkbox" data-key="hideNavShortDrama" />
                </div>
                <div class="row">
                  <label for="opt-hideNavLive">LIVE</label>
                  <input id="opt-hideNavLive" type="checkbox" data-key="hideNavLive" />
                </div>
                <div class="row">
                  <label for="opt-hideNavMessages">Messages</label>
                  <input id="opt-hideNavMessages" type="checkbox" data-key="hideNavMessages" />
                </div>
                <div class="row">
                  <label for="opt-hideNavActivity">Activity</label>
                  <input id="opt-hideNavActivity" type="checkbox" data-key="hideNavActivity" />
                </div>
                <div class="row">
                  <label for="opt-hideNavUpload">Upload</label>
                  <input id="opt-hideNavUpload" type="checkbox" data-key="hideNavUpload" />
                </div>
                <div class="row">
                  <label for="opt-hideNavProfile">Profile</label>
                  <input id="opt-hideNavProfile" type="checkbox" data-key="hideNavProfile" />
                </div>
                <div class="row">
                  <label for="opt-hideNavMore">More Menu</label>
                  <input id="opt-hideNavMore" type="checkbox" data-key="hideNavMore" />
                </div>
              </div>
            </div>

            <div class="section">
              <div class="sec-title">Sidebar Sections</div>
              <div class="row">
                <label for="opt-hideFollowingAccounts">Hide "Following accounts" list
                  <span class="hint">Works in both expanded and collapsed sidebar</span>
                </label>
                <input id="opt-hideFollowingAccounts" type="checkbox" data-key="hideFollowingAccounts" />
              </div>
              <div class="row">
                <label for="opt-hideSidebarUtilities">Hide bottom "Get Coins / Get App" & footer</label>
                <input id="opt-hideSidebarUtilities" type="checkbox" data-key="hideSidebarUtilities" />
              </div>
            </div>

            <div class="section">
              <div class="sec-title">Feed Clutter & Auto-Skip</div>
              <div class="row">
                <label for="opt-hidePrompts">Hide "Get App" banners & login prompts</label>
                <input id="opt-hidePrompts" type="checkbox" data-key="hidePrompts" />
              </div>
              <div class="row">
                <label for="opt-autoSkipAds">Auto-skip sponsored posts</label>
                <input id="opt-autoSkipAds" type="checkbox" data-key="autoSkipAds" />
              </div>
              <div class="row">
                <label for="opt-autoSkipLive">Auto-skip LIVE streams in For You</label>
                <input id="opt-autoSkipLive" type="checkbox" data-key="autoSkipLive" />
              </div>
            </div>
          </div>

          <!-- TAB 4: PRIVACY & UX -->
          <div class="tab-pane" data-pane="privacy">
            <div class="section">
              <div class="sec-title">Clean Links & Telemetry</div>
              <div class="row">
                <label for="opt-cleanLinks">Strip tracking parameters on copy
                  <span class="hint">Removes sender_web_id, is_from_webapp, _r, _t, share_*</span>
                </label>
                <input id="opt-cleanLinks" type="checkbox" data-key="cleanLinks" />
              </div>
              <div class="row">
                <label for="opt-cleanAddressBar">Clean tracking params in address bar</label>
                <input id="opt-cleanAddressBar" type="checkbox" data-key="cleanAddressBar" />
              </div>
              <div class="row">
                <label for="opt-embedHost">Copied link host</label>
                <select id="opt-embedHost" data-key="embedHost">
                  <option value="">tiktok.com (canonical)</option>
                  <option value="vxtiktok.com">vxtiktok.com (embed)</option>
                  <option value="tnktok.com">tnktok.com (embed)</option>
                </select>
              </div>
              <div class="row">
                <label for="opt-blockTelemetryBeacons">Drop telemetry beacons (optional)
                  <span class="hint">Off by default — may affect likes/favorites/comments sync (reload required)</span>
                </label>
                <input id="opt-blockTelemetryBeacons" type="checkbox" data-key="blockTelemetryBeacons" />
              </div>
            </div>

            <div class="section">
              <div class="sec-title">Player Controls & Appearance</div>
              <div class="row">
                <label for="opt-persistVolume">Remember volume across videos</label>
                <input id="opt-persistVolume" type="checkbox" data-key="persistVolume" />
              </div>
              <div class="row">
                <label for="opt-enableRightClick">Unlock native right-click menu (PiP)</label>
                <input id="opt-enableRightClick" type="checkbox" data-key="enableRightClick" />
              </div>
              <div class="row">
                <label for="opt-enableShortcuts">Enable keyboard shortcuts</label>
                <input id="opt-enableShortcuts" type="checkbox" data-key="enableShortcuts" />
              </div>
              <div class="row">
                <label for="opt-themeAccent">Panel accent color</label>
                <select id="opt-themeAccent" data-key="themeAccent">
                  <option value="cyan">Cyan</option>
                  <option value="emerald">Emerald</option>
                  <option value="amber">Amber</option>
                  <option value="rose">Rose</option>
                </select>
              </div>
            </div>
          </div>
        </div>

        <footer class="footer">
          <div class="actions">
            <button class="btn btn-primary" id="ttce-copy-now" type="button">Copy clean link (Shift+C)</button>
            <button class="btn" id="ttce-reset" type="button">Reset defaults</button>
          </div>
          <div class="kbd-list">
            <span><kbd>H</kbd> Clean Mode</span>
            <span><kbd>Shift+C</kbd> Copy link</span>
            <span><kbd>←</kbd>/<kbd>→</kbd> ±5s</span>
            <span><kbd>Space</kbd> Play</span>
            <span><kbd>M</kbd> Mute</span>
            <span><kbd>Alt+T</kbd> Panel</span>
          </div>
        </footer>
      </section>

      <div class="toast" id="ttce-toast" role="status" aria-live="polite"></div>
    `;

    (doc.body || doc.documentElement).appendChild(host);

    const fab = shadow.getElementById('ttce-fab');
    const closeBtn = shadow.getElementById('ttce-close');
    const copyBtn = shadow.getElementById('ttce-copy-now');
    const resetBtn = shadow.getElementById('ttce-reset');

    fab.addEventListener('click', () => setOpen(!isOpen));
    closeBtn.addEventListener('click', () => setOpen(false));

    shadow.querySelectorAll('.tab-btn').forEach((btn) => {
      btn.addEventListener('click', () => {
        activeTab = btn.dataset.tab || 'engine';
        syncTabs();
      });
    });

    copyBtn.addEventListener('click', () => {
      const cfg = getConfig();
      const url = resolveActiveVideoCleanUrl(doc, domWin, {
        embedHost: cfg.embedHost,
        metaCache: runtimeState?.metaCache,
      });
      if (url && domWin.navigator?.clipboard?.writeText) {
        domWin.navigator.clipboard
          .writeText(url)
          .then(() => showToast(`Copied: ${url.replace('https://', '')}`))
          .catch(() => showToast('Clipboard access denied'));
      }
    });

    resetBtn.addEventListener('click', () => {
      resetConfig();
      syncControls();
      showToast('Defaults restored');
    });

    shadow.querySelectorAll('[data-key]').forEach((input) => {
      input.addEventListener('change', () => {
        const key = input.dataset.key;
        const val = input.type === 'checkbox' ? input.checked : input.value;
        updateConfig({ [key]: val });
        syncTheme();
        if (
          key === 'qualityMode' ||
          key === 'blockSoftwareCodecs' ||
          key === 'interceptFetch' ||
          key === 'blockTelemetryBeacons'
        ) {
          showToast('Network/codec option updated (reload tab to apply)');
        }
      });
    });

    doc.addEventListener('keydown', (e) => {
      if (e.key === 'Escape' && isOpen) {
        setOpen(false);
      }
    });

    syncTabs();
    syncControls();
    refreshStats();
    return shadow;
  }

  function syncTabs() {
    if (!shadow) return;
    shadow.querySelectorAll('.tab-btn').forEach((btn) => {
      const on = btn.dataset.tab === activeTab;
      btn.classList.toggle('active', on);
      btn.setAttribute('aria-selected', on ? 'true' : 'false');
    });
    shadow.querySelectorAll('.tab-pane').forEach((pane) => {
      pane.classList.toggle('active', pane.dataset.pane === activeTab);
    });
  }

  function syncTheme() {
    if (!shadow) return;
    const cfg = getConfig();
    const palette = ACCENT_MAP[cfg.themeAccent] || ACCENT_MAP.cyan;
    const host = shadow.host;
    host.style.setProperty('--ttce-accent', palette.accent);
    host.style.setProperty('--ttce-accent-soft', palette.accentSoft);
    const fab = shadow.getElementById('ttce-fab');
    if (fab) fab.classList.toggle('hidden', !cfg.showFab);
  }

  function syncControls() {
    if (!shadow) return;
    const cfg = getConfig();
    shadow.querySelectorAll('[data-key]').forEach((input) => {
      const key = input.dataset.key;
      if (!(key in DEFAULT_CONFIG)) return;
      if (input.type === 'checkbox') {
        input.checked = Boolean(cfg[key]);
      } else {
        input.value = String(cfg[key] ?? '');
      }
    });
    syncTheme();
  }

  function refreshStats() {
    if (!shadow) return;
    const grid = shadow.getElementById('ttce-codec-grid');
    const metrics = shadow.getElementById('ttce-metrics');
    if (grid && runtimeState?.caps) {
      const c = runtimeState.caps;
      grid.innerHTML = `
        <div class="diag-item"><span>AV1</span>${renderCodecBadge(c.av1)}</div>
        <div class="diag-item"><span>HEVC / ByteVC1</span>${renderCodecBadge(c.hevc)}</div>
        <div class="diag-item"><span>VP9</span>${renderCodecBadge(c.vp9)}</div>
        <div class="diag-item"><span>H.264 (AVC)</span>${renderCodecBadge(c.h264)}</div>
      `;
    }
    if (metrics) {
      const activeVideo = getActiveVideoElement(doc, domWin);
      const res =
        activeVideo && activeVideo.videoWidth > 0
          ? `${activeVideo.videoWidth}×${activeVideo.videoHeight}`
          : '—';
      const wrapperId = activeVideo?.closest?.('[id^="xgwrapper-"]')?.id || '';
      const activeId = extractVideoIdFromWrapperId(wrapperId);
      const cached = activeId ? runtimeState?.metaCache?.get(activeId) : null;
      const streamInfo = cached?.codec
        ? `${cached.codec.toUpperCase()}${cached.bitrate ? ` · ${(cached.bitrate / 1e6).toFixed(2)} Mbps` : ''}`
        : '—';

      metrics.innerHTML = `
        <span>Active video: <b>${res}</b></span>
        <span>Stream: <b>${streamInfo}</b></span>
        <span>Indexed: <b>${runtimeState?.metaCache?.size || 0}</b></span>
        <span>Optimized: <b>${runtimeState.patchedVideos}</b></span>
        <span>Beacons dropped: <b>${runtimeState.blockedBeacons}</b></span>
      `;
    }
  }

  function setOpen(next) {
    ensureHost();
    isOpen = Boolean(next);
    const panel = shadow.getElementById('ttce-panel');
    if (panel) panel.classList.toggle('open', isOpen);
    if (isOpen) {
      syncTabs();
      syncControls();
      refreshStats();
    }
  }

  function showToast(msg) {
    if (!doc.body) return;
    ensureHost();
    const toast = shadow.getElementById('ttce-toast');
    if (!toast) return;
    toast.textContent = msg;
    toast.classList.add('show');
    if (toastTimer) domWin.clearTimeout(toastTimer);
    toastTimer = domWin.setTimeout(() => {
      toast.classList.remove('show');
    }, 2200);
  }

  const mountWhenReady = () => {
    if (doc.body) {
      ensureHost();
    } else {
      doc.addEventListener('DOMContentLoaded', () => ensureHost(), { once: true });
    }
  };
  mountWhenReady();

  return {
    toggle: () => setOpen(!isOpen),
    open: () => setOpen(true),
    showToast,
    refreshStats,
    syncControls,
  };
}


  // --- main.js -------------------------------------------
function bootstrap() {
  const domWin = getDomWindow();
  const pageWin = getPageWindow();
  if (!domWin || !pageWin || domWin.__TTCE_BOOTED__) return;
  domWin.__TTCE_BOOTED__ = true;

  let config = loadConfig();
  const runtimeState = {
    caps: getDefaultCodecCaps(),
    metaCache: new Map(),
    patchedVideos: 0,
    blockedBeacons: 0,
    onStatsChange: null,
  };

  let uiCleaner = null;
  let panelUi = null;

  const getConfig = () => config;
  const updateConfig = (patch) => {
    config = saveConfig({ ...config, ...patch });
    uiCleaner?.refresh();
    panelUi?.syncControls();
  };
  const resetConfig = () => {
    config = saveConfig({ ...DEFAULT_CONFIG });
    uiCleaner?.refresh();
    panelUi?.syncControls();
  };

  // 1. Synchronous document-start hooks on pageWin via exportFunction + Reflect.apply
  installTelemetryGuard(pageWin, getConfig, () => {
    runtimeState.blockedBeacons += 1;
    panelUi?.refreshStats();
  });

  installCodecQualityEngine(pageWin, domWin, getConfig, runtimeState);
  installBackgroundPlay(pageWin, domWin, getConfig);

  // 2. Immediate CSS injection & feed watcher (Xray-safe domWin)
  uiCleaner = installUiCleaner(domWin, getConfig, (msg) => panelUi?.showToast(msg));

  // 3. Isolated Shadow DOM settings panel
  panelUi = createPanelUi(domWin, {
    getConfig,
    updateConfig,
    resetConfig,
    runtimeState,
  });
  runtimeState.onStatsChange = () => panelUi?.refreshStats();

  // 4. Player controls, persistent volume, clean link resolver & keyboard shortcuts
  installPlayerUx(pageWin, domWin, {
    getConfig,
    updateConfig,
    onTogglePanel: () => panelUi?.toggle(),
    showToast: (msg) => panelUi?.showToast(msg),
    metaCache: runtimeState.metaCache,
  });

  // 5. Cross-tab & bfcache persistence (keeps For You, Friends, Messages & Profile tabs in sync)
  const applySyncedConfig = (nextCfg) => {
    config = nextCfg;
    uiCleaner?.refresh();
    panelUi?.syncControls();
  };

  subscribeConfigChanges(domWin, applySyncedConfig);
  domWin.addEventListener('pageshow', () => applySyncedConfig(loadConfig()));
  domWin.document?.addEventListener('visibilitychange', () => {
    if (!domWin.document.hidden) {
      applySyncedConfig(loadConfig());
    }
  });

  // Register manager menu commands (Violentmonkey / Tampermonkey)
  try {
    if (typeof GM_registerMenuCommand === 'function') {
      GM_registerMenuCommand('Open Panel — TikTok Clean Engine (Alt+T)', () => {
        panelUi?.toggle();
      });
      GM_registerMenuCommand('Toggle Clean Mode (H)', () => {
        const next = !config.cleanMode;
        updateConfig({ cleanMode: next });
        panelUi?.showToast(next ? 'Clean Mode enabled' : 'Clean Mode disabled');
      });
    }
  } catch {
    // Ignore if manager lacks menu command support
  }
}

// Auto-boot in browser environments
if (typeof window !== 'undefined' && typeof document !== 'undefined') {
  bootstrap();
}

})();
