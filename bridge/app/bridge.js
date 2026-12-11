'use strict';

// Headless official runtime bridge for TikTok Studio Lite.
// Runs inside staged TikTok LIVE Studio 1.41.2 runtime with 0 persistent BrowserWindows,
// 0 Lynx views, 0 AISDK (ggml-vulkan/onnxruntime), and 0 AR effects (effect.dll excluded).

const fs = require('node:fs');
const http = require('node:http');
const https = require('node:https');
const net = require('node:net');
const tls = require('node:tls');
const os = require('node:os');
const path = require('node:path');
const crypto = require('node:crypto');
const { execFile } = require('node:child_process');
const electron = require('electron');
const { app, session, BrowserWindow, nativeImage } = electron;
const {
  createProtoCodec,
  dispatchRpcLine,
  DEFAULT_AUDIO_DEVICE_ID,
  isDefaultAudioDeviceId,
  filterEnumeratedCaptureWindows,
  mergeCaptureWindows,
  filterEnumeratedAppAudios,
  resolveAudioDeviceForChannel,
  detectDefaultAudioChanges,
  resolveAppAudioTarget,
  normalizeEnumeratedAudioEncoders,
  normalizeVideoCodecLabel,
  resolveAudioEncoder,
  resolveVideoEncoder,
  normalizeStartStreamConfig,
  classifyStreamEvent,
  normalizeAudioOptions,
  shouldCaptureGameViaWindowWgc,
  resolveLiveWindowParam,
  computeWindowClientCrop,
  selectWindowClientCropForCapturedSize,
  normalizeClientCropFromVisualAttr,
  resolveVisualClientCropState,
  buildClientAreaWindowCreateParams,
  resolveLayerWithLiveSourceSize,
  shouldResyncDynamicVisual,
  composeLayerTransformWithClientCrop,
  parseGameTagsResponse,
  buildCreateRoomTopicParams,
  buildBoostCardListQuery,
  normalizeBoostCardListResponse,
  buildConsumeBoostCardPayload,
  normalizeConsumeBoostCardResponse,
  buildAckBoostCardPayload,
  normalizeAckBoostCardResponse,
  buildBoostedUsersQuery,
  normalizeBoostedUsersResponse,
  buildVisualFilterPayload,
  normalizeAecOption,
  buildAudioSettingParam,
  buildFavCreateParam,
  buildRecordStreamConfig,
  buildCanvasTransitionFilterPayload,
  shouldUseMediaSdkSceneTransition,
  analyzeBitmapPixels,
  createWebcastImCodec,
  selectPreferredImageUrl,
  isSupportedRawAvatarBuffer,
  buildImFetchUrl,
  buildImWebSocketUrl,
  buildRoomChatPayload,
} = require('./protocol_core.js');

const GAME_HOOK_FALLBACK_TIMEOUT_MS = 3000;

const TIKTOK_STUDIO_AID = 8311;
const MSSDK_DISPATCH_URL = 'https://mssdk-sg.tiktokv.com/';
// Verified from TikTok LIVE Studio 1.41.2 resources/app/electron/main-bundle.js (win32 license)
const WIN32_METASEC_LICENSE =
  'lryhz5gpXkOUjl1KMJKmoa/P0Ah8Fhe2Fpcu31ICqdOEobkMZqERd4eBfBqoudz5uxXFV0U9ZW/jVb6HdVEK0mk7gUQS6chM3UxDfX0Fd29dyNU93uUpA8XcDkScP2BFGQ1iiUceZPT+nrjTUyL4o+3oZm1j2ScTlu3LAqf/hlUF0l8MG71HtAQYuSZnUxbrP4Bn9EyBcAUn7uS8VLKedkDArZahKxRM8x/0DaM6ECb7hAddSs2cyhpwR0lXuJxqHWdRq9frQ7rbr22APga20vf5rQtuSWA2k8tyD5fuZPzfeKlM3expC+McFAzCIQyxYBW60g==';

// Verified from main.041f3e00.js (_loginAssuranceDomain M) and main-bundle.js (pse cookie domains)
const QR_ASSURANCE_DOMAINS = [
  'api16-normal-c-alisg.tiktokv.com',
  'api16-normal-useast5.tiktokv.us',
  'api16-normal-no1a.tiktokv.eu',
  'api.tiktokv.com',
  'www.tiktok.com',
];

const SYNC_COOKIE_DOMAINS = [
  '.tiktok.com',
  '.tiktokv.com',
  '.tiktokv.us',
  '.tiktokv.eu',
  '.tiktokw.us',
  '.tiktokw.eu',
];

const AUTH_COOKIE_NAMES = new Set([
  'sessionid',
  'sessionid_ss',
  'sid_tt',
  'sid_guard',
  'uid_tt',
  'uid_tt_ss',
  'odin_tt',
  'sid_ucp_v1',
  'ssid_ucp_v1',
  'store-idc',
  'tt-target-idc',
  'store-country-code',
  'cmpl_token',
  'passport_csrf_token',
  'passport_csrf_token_default',
  'ttwid',
  'msToken',
]);

const userDataDir =
  process.env.TTL_USERDATA_DIR || path.resolve(__dirname, '..', '..', '..', '.userdata');
fs.mkdirSync(userDataDir, { recursive: true });
app.setPath('userData', userDataDir);

// Headless bridge never renders UI except on-demand Browser Login; avoid GPU process VRAM/RAM.
app.disableHardwareAcceleration();
for (const [flag, val] of [
  ['disable-gpu', null],
  ['disable-gpu-compositing', null],
  ['in-process-gpu', null],
  ['disable-background-networking', null],
  ['disable-component-update', null],
  ['disable-domain-reliability', null],
  ['disable-sync', null],
  ['disable-extensions', null],
  ['disable-speech-api', null],
  ['disable-default-apps', null],
  [
    'disable-features',
    'MediaRouter,OptimizationHints,Translate,BackForwardCache,SpareRendererForSitePerProcess,AudioServiceOutOfProcess',
  ],
  ['disk-cache-size', '1048576'],
  ['media-cache-size', '1048576'],
  ['renderer-process-limit', '1'],
]) {
  if (val === null) {
    app.commandLine.appendSwitch(flag);
  } else {
    app.commandLine.appendSwitch(flag, val);
  }
}

// Keep headless process alive with zero BrowserWindows open
app.on('window-all-closed', () => {});

const state = {
  ttnetReady: false,
  metaSecReady: false,
  mediaSdkReady: false,
  mediaServerPid: null,
  dxFeatureLevel: null,
  deviceId: '',
  installId: '',
  userRegion: '',
  webcastBaseUrl: 'https://webcast.tiktokv.com',
  regionalWebcastBaseUrl: 'https://webcast16-normal-c-alisg.tiktokv.com',
  passportBaseUrl: 'https://api16-normal-c-alisg.tiktokv.com',
  previewEnabled: false,
  activeSceneId: 'obs_scene_main',
  activeClientSceneId: '',
  sceneSwitchSeq: 0,
  activeLayoutMode: 0, // 0 = LIVE_MODE_LANDSCAPE, 1 = LIVE_MODE_PORTRAIT
  activeCanvasId: null,
  usingLayoutScene: false,
  canvasWidth: 1920,
  canvasHeight: 1080,
  canvasFps: 60,
  mixParamApplied: false,
  lastLayoutWidth: 0,
  lastLayoutHeight: 0,
  lastSceneSyncAt: 0,
  stChannelName: '',
  stConnected: false,
  stPreviewId: 0,
  stTextureWidth: 0,
  stTextureHeight: 0,
  stTextureId: '',
  stTextureSeq: 0,
  // clientLayerId -> { visualId, kind, effectiveType, backend, method, windowParam, matchedLive, clientCrop, sourceWidth, sourceHeight, layer, signature }
  visualLayerMap: new Map(),
  // visualId -> { ready, size, visualSize, transform, captureType, capturePid, captureHwnd, updatedAt }
  visualRuntimeState: new Map(),
  // clientLayerId -> Timeout handle for 3s game-hook -> client-area WGC fallback
  gameFallbackTimers: new Map(),
  // visualId -> Timeout handle for debounced dynamic game/window resize resync
  visualResyncTimers: new Map(),
  allVisualSizeCheckTimer: null,
  visualSizeWatchInflight: false,
  // clientAudioId -> { audioId, kind, deviceId, usesDefault, isLyrax }
  audioChannelMap: new Map(),
  // audioId -> { leftDbNorm, rightDbNorm, updatedAt }
  rawAudioPeaks: new Map(),
  activeVisualIds: [],
  activeAudioIds: [],
  activeStreamId: null,
  isStreaming: false,
  activeRecordStreamId: null,
  activeRecordOutputPath: '',
  isRecording: false,
  recordStartedAtMs: 0,
  activeCanvasTransitionFilterId: null,
  activeCanvasTransitionType: 0,
  activeCanvasTransitionKey: '',
  activeTransitionConfig: { kind: 'fade', durationMs: 300, direction: 0, color: 0 },
  // oldCanvasId -> { sceneId, canvasId, layoutMode, visualEntries, filterId, timer }
  pendingTransitionCleanups: new Map(),
  lastStreamError: null,
  lastStreamEvent: null,
  activeVideoEncoder: null,
  activeAudioEncoder: null,
  seiSentForStreamId: null,
  mediaSdkInitAt: 0,
  snapshotCounter: 0,
  recentPassportSetCookies: [],
  resSocket: null,
};

function loadOrCreateDeviceIds() {
  const idFile = path.join(userDataDir, 'ttl_device_identity.json');
  try {
    if (fs.existsSync(idFile)) {
      const saved = JSON.parse(fs.readFileSync(idFile, 'utf8'));
      if (saved.deviceId && saved.installId) {
        state.deviceId = String(saved.deviceId);
        state.installId = String(saved.installId);
        return;
      }
    }
  } catch {}
  const randDigits = () =>
    '73' + Array.from(crypto.randomBytes(17), (b) => String(b % 10)).join('');
  state.deviceId = randDigits();
  state.installId = randDigits();
  fs.writeFileSync(
    idFile,
    JSON.stringify({ deviceId: state.deviceId, installId: state.installId }, null, 2)
  );
}

function sendEvent(eventName, data) {
  if (state.resSocket && !state.resSocket.destroyed) {
    state.resSocket.write(JSON.stringify({ event: eventName, data }) + '\n');
  }
}

// Peak linear (0..1) -> OBS logarithmic dB scale (-60 dB .. 0 dB => 0.0 .. 1.0), matching SI() in main-bundle.js
function peakToDbNormalized(linear) {
  const v = Number(linear) || 0;
  if (v <= 0.000001) return 0;
  const norm = (60 + 20 * Math.log10(Math.min(1, v))) / 60;
  if (!Number.isFinite(norm) || norm <= 0) return 0;
  if (norm >= 1) return 1;
  return Number(norm.toFixed(4));
}

function installPassportWebRequestHooks() {
  const filter = {
    urls: [
      '*://*.tiktok.com/*',
      '*://*.tiktokv.com/*',
      '*://*.tiktokv.us/*',
      '*://*.tiktokv.eu/*',
      '*://*.ttapis.com/*',
      '*://*.tiktokw.us/*',
      '*://*.tiktokw.eu/*',
    ],
  };

  session.defaultSession.webRequest.onBeforeSendHeaders(filter, (details, callback) => {
    const headers = { ...(details.requestHeaders || {}) };
    if (details.url.includes('/passport/')) {
      const hasReferer = Object.keys(headers).some((k) => k.toLowerCase() === 'referer');
      if (!hasReferer) {
        headers.Referer = 'https://www.tiktok.com/ucenter_web/live_studio/login';
      }
      const cookieEntry = Object.entries(headers).find(([k]) => k.toLowerCase() === 'cookie');
      if (cookieEntry && cookieEntry[1]) {
        const cookieMap = {};
        for (const part of String(cookieEntry[1]).split(';')) {
          const eq = part.indexOf('=');
          if (eq > 0) {
            cookieMap[part.slice(0, eq).trim()] = part.slice(eq + 1).trim();
          }
        }
        const csrf = cookieMap.passport_csrf_token || cookieMap.passport_csrf_token_default || '';
        if (csrf && !headers['x-tt-passport-csrf-token']) {
          headers['x-tt-passport-csrf-token'] = csrf;
        }
      }
    }
    callback({ cancel: false, requestHeaders: headers });
  });

  session.defaultSession.webRequest.onHeadersReceived(filter, (details, callback) => {
    const respHeaders = { ...(details.responseHeaders || {}) };
    if (details.url.includes('/passport/')) {
      const isGetQr =
        details.url.includes('/passport/web/get_qrcode/') ||
        details.url.includes('/passport/mobile/get_qrcode/');

      for (const key of Object.keys(respHeaders)) {
        if (key.toLowerCase() === 'set-cookie' && Array.isArray(respHeaders[key])) {
          const rewritten = [];
          for (const rawCookie of respHeaders[key]) {
            if (!rawCookie) continue;
            // Matching LWo rule in main-bundle.js: drop pre-login store-idc on get_qrcode so QR polling never misroutes
            if (isGetQr && (rawCookie.includes('store-idc=') || rawCookie.includes('tt-target-idc='))) {
              continue;
            }
            state.recentPassportSetCookies.push(rawCookie);
            if (state.recentPassportSetCookies.length > 60) {
              state.recentPassportSetCookies.shift();
            }
            let fixed = rawCookie;
            if (!/samesite=none/i.test(fixed)) {
              fixed = /;\s*secure/i.test(fixed)
                ? `${fixed}; SameSite=None`
                : `${fixed}; Secure; SameSite=None`;
            }
            rewritten.push(fixed);
          }
          respHeaders[key] = rewritten;
        }
      }
    }
    callback({ cancel: false, responseHeaders: respHeaders });
  });
}

function parseSetCookieLine(line) {
  if (!line || typeof line !== 'string') return null;
  const segments = line.split(';').map((s) => s.trim());
  const firstEq = segments[0].indexOf('=');
  if (firstEq <= 0) return null;
  const name = segments[0].slice(0, firstEq).trim();
  const value = segments[0].slice(firstEq + 1).trim();
  if (!name || !value || value === 'deleted') return null;
  let httpOnly = false;
  let expirationDate = Math.floor(Date.now() / 1000) + 60 * 86400;
  for (let i = 1; i < segments.length; i++) {
    const seg = segments[i];
    if (/^httponly$/i.test(seg)) httpOnly = true;
    if (/^max-age=/i.test(seg)) {
      const sec = Number(seg.split('=')[1]);
      if (Number.isFinite(sec) && sec > 0) {
        expirationDate = Math.floor(Date.now() / 1000) + sec;
      }
    }
  }
  return { name, value, httpOnly, expirationDate };
}

// Mirrors session cookies across all TikTok Web & API domains (exact port of CD / syncSessionInfo in main-bundle.js)
async function syncSessionCookiesAcrossDomains(extraRawCookieLines = []) {
  const existing = await session.defaultSession.cookies.get({});
  const mergedByName = new Map();

  for (const c of existing) {
    if (c && c.name && c.value && AUTH_COOKIE_NAMES.has(c.name)) {
      mergedByName.set(c.name, {
        name: c.name,
        value: c.value,
        httpOnly: Boolean(c.httpOnly),
        expirationDate:
          c.expirationDate || Math.floor(Date.now() / 1000) + 60 * 86400,
      });
    }
  }

  for (const rawLine of [...state.recentPassportSetCookies, ...extraRawCookieLines]) {
    const parsed = parseSetCookieLine(rawLine);
    if (parsed && AUTH_COOKIE_NAMES.has(parsed.name)) {
      mergedByName.set(parsed.name, parsed);
    }
  }

  // Synthesize sessionid from sessionid_ss when mobile/regional passport returns sessionid_ss (matching CD in main-bundle.js)
  if (!mergedByName.has('sessionid') && mergedByName.has('sessionid_ss')) {
    const ss = mergedByName.get('sessionid_ss');
    mergedByName.set('sessionid', { ...ss, name: 'sessionid' });
  }
  if (!mergedByName.has('uid_tt') && mergedByName.has('uid_tt_ss')) {
    const uss = mergedByName.get('uid_tt_ss');
    mergedByName.set('uid_tt', { ...uss, name: 'uid_tt' });
  }

  const countryCookie = mergedByName.get('store-country-code');
  if (countryCookie && countryCookie.value) {
    state.userRegion = String(countryCookie.value).trim().toUpperCase();
  }

  const idcCookie = mergedByName.get('store-idc') || mergedByName.get('tt-target-idc');
  if (idcCookie && idcCookie.value) {
    const idc = idcCookie.value.toLowerCase();
    if (idc.includes('useast') || idc.includes('maliva') || idc.includes('us')) {
      state.regionalWebcastBaseUrl = 'https://webcast16-normal-c-useast1a.tiktokv.com';
    } else if (idc.includes('eu') || idc.includes('no1a') || idc.includes('ie')) {
      state.regionalWebcastBaseUrl = 'https://webcast16-normal-no1a.tiktokv.eu';
    } else {
      state.regionalWebcastBaseUrl = 'https://webcast16-normal-c-alisg.tiktokv.com';
    }
  }

  const items = Array.from(mergedByName.values());
  for (const domain of SYNC_COOKIE_DOMAINS) {
    const host = domain.startsWith('.') ? `www${domain}` : domain;
    const tasks = items.map((c) =>
      session.defaultSession.cookies
        .set({
          url: `https://${host}/`,
          domain,
          path: '/',
          name: c.name,
          value: c.value,
          httpOnly: c.httpOnly,
          secure: true,
          sameSite: 'no_restriction',
          expirationDate: c.expirationDate,
        })
        .catch(() => {})
    );
    await Promise.all(tasks);
  }
  await session.defaultSession.cookies.flushStore().catch(() => {});
  await refreshMetaSecDomain().catch(() => {});
}

async function refreshMetaSecDomain() {
  if (!electron.metaSecOV || typeof electron.metaSecOV.setParams !== 'function') {
    return;
  }
  let domain = MSSDK_DISPATCH_URL;
  if (state.ttnetReady && electron.ttnet && typeof electron.ttnet.urlDispatch === 'function') {
    try {
      const disp = await electron.ttnet.urlDispatch(MSSDK_DISPATCH_URL);
      if (disp && disp.finalURL) domain = disp.finalURL;
    } catch {}
  }
  await electron.metaSecOV.setParams({
    appID: String(TIKTOK_STUDIO_AID),
    license: WIN32_METASEC_LICENSE,
    deviceID: state.deviceId,
    clientType: 0,
    bdeviceID: '',
    installID: state.installId,
    ovRegionType: 0,
    channel: 'studio',
    sessionID: '',
    domain,
  });
}

function getInstalledStudioVersion() {
  const candidates = [
    typeof app.getVersion === 'function' ? app.getVersion() : '',
    process.env.TTL_TIKTOK_VERSION || '',
  ];
  for (const raw of candidates) {
    const m = /^\d+\.\d+\.\d+/.exec(String(raw || '').trim());
    if (m) return m[0];
  }
  return '1.41.2';
}

function initTtnetBeforeReady() {
  loadOrCreateDeviceIds();

  const exeDir = path.dirname(app.getPath('exe'));
  const ttnetJsonPath = path.join(exeDir, 'ttnet.json');

  if (electron.ttnet && fs.existsSync(ttnetJsonPath)) {
    try {
      const bootCfg = JSON.parse(fs.readFileSync(ttnetJsonPath, 'utf8'));
      const pkgVersion = getInstalledStudioVersion();
      bootCfg.persistParams = true;
      bootCfg.enableCheckResult = false;
      bootCfg.enableModifyMode = true;
      if (bootCfg.ttnetParams) {
        bootCfg.ttnetParams.deviceID = state.deviceId;
        bootCfg.ttnetParams.versionCode = pkgVersion;
        bootCfg.ttnetParams.devicePlatform = 'windows';
      }
      try {
        fs.writeFileSync(ttnetJsonPath, JSON.stringify(bootCfg, null, 2), 'utf8');
      } catch {}
      electron.ttnet.startWithParams(bootCfg);
      state.ttnetReady = true;
    } catch (err) {
      sendEvent('bridge.warn', { stage: 'ttnet', message: String(err) });
    }
  }
}

async function initTtnetAndMetaSec() {
  if (!state.deviceId) {
    initTtnetBeforeReady();
  }
  installPassportWebRequestHooks();

  if (electron.metaSecOV && typeof electron.metaSecOV.init === 'function') {
    try {
      let domain = MSSDK_DISPATCH_URL;
      if (state.ttnetReady && typeof electron.ttnet.urlDispatch === 'function') {
        try {
          const disp = await electron.ttnet.urlDispatch(MSSDK_DISPATCH_URL);
          if (disp && disp.finalURL) domain = disp.finalURL;
        } catch {}
      }
      const res = await electron.metaSecOV.init({
        appID: String(TIKTOK_STUDIO_AID),
        license: WIN32_METASEC_LICENSE,
        deviceID: state.deviceId,
        clientType: 0,
        bdeviceID: '',
        installID: state.installId,
        ovRegionType: 0,
        channel: 'studio',
        sessionID: '',
        domain,
        ttnetWithMetaSec: true,
      });
      state.metaSecReady = Boolean(res);
    } catch (err) {
      sendEvent('bridge.warn', { stage: 'metaSecOV', message: String(err) });
    }
  }
}

function getPrimaryScreenSize() {
  try {
    if (electron.screen && typeof electron.screen.getPrimaryDisplay === 'function') {
      const disp = electron.screen.getPrimaryDisplay();
      if (disp && disp.size && disp.size.width > 0 && disp.size.height > 0) {
        return { width: disp.size.width, height: disp.size.height };
      }
    }
  } catch {}
  return { width: 1920, height: 1080 };
}

function sendElectronNetRequest(urlStr, method, headers, bodyStr, timeoutMs = 45000) {
  return new Promise((resolve, reject) => {
    const req = electron.net.request({
      url: urlStr,
      method,
      session: session.defaultSession,
      credentials: 'include',
      redirect: 'follow',
    });

    for (const [k, v] of Object.entries(headers)) {
      if (v !== undefined && v !== null && String(v).length > 0) {
        req.setHeader(k, String(v));
      }
    }

    let settled = false;
    const timer = setTimeout(() => {
      if (!settled) {
        settled = true;
        try {
          req.abort();
        } catch {}
        reject(new Error(`TTNet request timed out after ${timeoutMs}ms: ${urlStr}`));
      }
    }, timeoutMs);

    req.on('response', (resp) => {
      const chunks = [];
      resp.on('data', (chunk) => {
        chunks.push(Buffer.isBuffer(chunk) ? chunk : Buffer.from(chunk));
      });
      resp.on('error', (err) => {
        if (!settled) {
          settled = true;
          clearTimeout(timer);
          reject(err);
        }
      });
      resp.on('end', () => {
        if (settled) return;
        settled = true;
        clearTimeout(timer);
        const rawHeaders = resp.headers || {};
        const setCookieRaw = rawHeaders['set-cookie'] || rawHeaders['Set-Cookie'] || [];
        const setCookies = Array.isArray(setCookieRaw)
          ? setCookieRaw
          : setCookieRaw
            ? [String(setCookieRaw)]
            : [];
        const bodyBuffer = Buffer.concat(chunks);
        const text = bodyBuffer.toString('utf8').replace(/^\uFEFF/, '');
        resolve({
          text,
          bodyBuffer,
          setCookies,
          status: resp.statusCode || 200,
          headers: rawHeaders,
        });
      });
    });

    req.on('error', (err) => {
      if (!settled) {
        settled = true;
        clearTimeout(timer);
        reject(err);
      }
    });

    if (bodyStr !== undefined && bodyStr !== null && String(bodyStr).length > 0) {
      req.end(Buffer.from(String(bodyStr), 'utf8'));
    } else {
      req.end();
    }
  });
}

// Exact port of NX + Vvr + jvr + uEe request pipeline from TikTok LIVE Studio 1.41.2 main-bundle.js
async function ttFetchWithMeta(rawUrl, options = {}) {
  let finalUrl = rawUrl;
  if (
    !options.skipDispatch &&
    state.ttnetReady &&
    electron.ttnet &&
    typeof electron.ttnet.urlDispatch === 'function'
  ) {
    try {
      const d = await electron.ttnet.urlDispatch(rawUrl);
      if (d && d.finalURL) finalUrl = d.finalURL;
    } catch {}
  }

  const pkgVersion = getInstalledStudioVersion();
  const webcastSdkVersion = String(Number(pkgVersion.split('.').join('')) || 1412);
  const lang = 'en';
  const tz =
    (Intl &&
      Intl.DateTimeFormat &&
      Intl.DateTimeFormat().resolvedOptions &&
      Intl.DateTimeFormat().resolvedOptions().timeZone) ||
    'UTC';
  const { width: scrW, height: scrH } = getPrimaryScreenSize();
  const locale = (typeof app.getLocale === 'function' && app.getLocale()) || 'en-US';
  const defaultUa = session.defaultSession.getUserAgent() || '';
  const browserVersion = defaultUa.replace(/^Mozilla\//, '');

  const u = new URL(finalUrl);
  const commonParams = {
    aid: String(TIKTOK_STUDIO_AID),
    app_name: 'tiktok_live_studio',
    channel: 'studio',
    device_platform: 'windows',
    version_code: pkgVersion,
    version_name: pkgVersion,
    webcast_sdk_version: webcastSdkVersion,
    live_mode: '6',
    language: lang,
    app_language: lang,
    webcast_language: lang,
    device_id: state.deviceId,
    install_id: state.installId,
    timezone_name: tz,
    screen_width: String(scrW),
    screen_height: String(scrH),
    browser_language: locale,
    browser_platform: 'Win32',
    browser_name: 'Mozilla',
    browser_version: browserVersion,
  };
  if (state.userRegion) {
    commonParams.priority_region = state.userRegion;
  }

  for (const [k, v] of Object.entries(commonParams)) {
    if (v !== undefined && v !== null && String(v).length > 0 && !u.searchParams.has(k)) {
      u.searchParams.set(k, String(v));
    }
  }

  const method = String(options.method || 'GET').toUpperCase();
  const bodyStr =
    options.body !== undefined && options.body !== null ? String(options.body) : undefined;

  const headers = {
    sdk_aid: String(TIKTOK_STUDIO_AID),
    'webcast-ntp-t0': String(performance.now()),
    ...(state.userRegion ? { 'x-tt-store-region': state.userRegion } : {}),
    ...(options.headers || {}),
  };

  if (['POST', 'PUT', 'PATCH'].includes(method) && bodyStr !== undefined) {
    const md5Hex = crypto
      .createHash('md5')
      .update(Buffer.from(bodyStr, 'utf8'))
      .digest('hex');
    if (!headers['x-ss-stub']) {
      headers['x-ss-stub'] = md5Hex;
    }
  }

  let text = '';
  let bodyBuffer = Buffer.alloc(0);
  let setCookies = [];
  let status = 200;
  let respHeaders = {};

  if (electron.net && typeof electron.net.request === 'function') {
    const netRes = await sendElectronNetRequest(
      u.toString(),
      method,
      headers,
      bodyStr,
      options.timeoutMs || 45000
    );
    text = netRes.text;
    bodyBuffer = netRes.bodyBuffer || Buffer.from(text, 'utf8');
    setCookies = netRes.setCookies;
    status = netRes.status;
    respHeaders = netRes.headers;
  } else {
    const resp = await session.defaultSession.fetch(u.toString(), {
      method,
      headers,
      body: bodyStr,
      credentials: 'include',
    });
    if (resp.headers && typeof resp.headers.getSetCookie === 'function') {
      setCookies = resp.headers.getSetCookie();
    } else if (resp.headers && resp.headers.get('set-cookie')) {
      setCookies = [resp.headers.get('set-cookie')];
    }
    const ab = await resp.arrayBuffer();
    bodyBuffer = Buffer.from(ab);
    text = bodyBuffer.toString('utf8').replace(/^\uFEFF/, '');
    status = resp.status;
    respHeaders = resp.headers;
  }

  let json = null;
  if (!options.binary) {
    try {
      json = JSON.parse(text);
    } catch {
      json = { rawText: text, httpStatus: status };
    }
  }
  return { json, bodyBuffer, setCookies, status, headers: respHeaders };
}

async function ttFetchJson(rawUrl, options = {}) {
  const { json } = await ttFetchWithMeta(rawUrl, options);
  return json;
}

async function ttFetchBinary(rawUrl, options = {}) {
  const { bodyBuffer, status, headers } = await ttFetchWithMeta(rawUrl, {
    ...options,
    binary: true,
  });
  return { bodyBuffer, status, headers };
}

// Fetch signed CDN image URLs verbatim via pure Node HTTPS (completely bypassing TTNet /
// Chromium hooks so CDN x-signature HMAC query parameters are never mutated or intercepted).
function fetchRawHttpsBinary(rawUrl, timeoutMs = 6500, redirectsLeft = 4) {
  const defaultUa =
    (session && session.defaultSession && session.defaultSession.getUserAgent()) ||
    'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36';
  const headers = {
    'User-Agent': defaultUa,
    Accept: 'image/jpeg,image/png,image/webp,*/*',
    Referer: 'https://www.tiktok.com/',
  };

  return new Promise((resolve, reject) => {
    let parsed;
    try {
      parsed = new URL(rawUrl);
    } catch (err) {
      reject(err);
      return;
    }
    const mod = parsed.protocol === 'http:' ? http : https;
    const req = mod.request(
      parsed,
      {
        method: 'GET',
        headers,
      },
      (resp) => {
        const status = Number(resp.statusCode) || 0;
        const loc = resp.headers && resp.headers.location;
        if (
          (status === 301 || status === 302 || status === 303 || status === 307 || status === 308) &&
          loc &&
          redirectsLeft > 0
        ) {
          resp.resume();
          clearTimeout(timer);
          let nextUrl = '';
          try {
            nextUrl = new URL(String(loc), parsed).toString();
          } catch {
            reject(new Error('invalid redirect url'));
            return;
          }
          if (!/^https:\/\//i.test(nextUrl)) {
            reject(new Error('non-https redirect blocked'));
            return;
          }
          fetchRawHttpsBinary(nextUrl, timeoutMs, redirectsLeft - 1).then(resolve, reject);
          return;
        }

        const chunks = [];
        let totalLen = 0;
        resp.on('data', (chunk) => {
          const b = Buffer.isBuffer(chunk) ? chunk : Buffer.from(chunk);
          totalLen += b.length;
          if (totalLen <= 2 * 1024 * 1024) {
            chunks.push(b);
          } else {
            resp.destroy();
          }
        });
        resp.on('error', (err) => {
          clearTimeout(timer);
          reject(err);
        });
        resp.on('end', () => {
          clearTimeout(timer);
          resolve({
            bodyBuffer: totalLen <= 2 * 1024 * 1024 ? Buffer.concat(chunks) : Buffer.alloc(0),
            status,
          });
        });
      }
    );

    const timer = setTimeout(() => {
      try {
        req.destroy(new Error(`HTTPS CDN request timed out after ${timeoutMs}ms`));
      } catch {}
    }, timeoutMs);

    req.on('error', (err) => {
      clearTimeout(timer);
      reject(err);
    });
    req.end();
  });
}

// Electron net fallback for environments behind an OS proxy where direct node:https fails.
function fetchRawCdnBinary(rawUrl, timeoutMs = 6500) {
  const defaultUa =
    (session && session.defaultSession && session.defaultSession.getUserAgent()) ||
    'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36';
  const headers = {
    'User-Agent': defaultUa,
    Accept: 'image/jpeg,image/png,image/webp,*/*',
    Referer: 'https://www.tiktok.com/',
  };

  if (electron.net && typeof electron.net.request === 'function') {
    return new Promise((resolve, reject) => {
      const req = electron.net.request({
        url: rawUrl,
        method: 'GET',
        redirect: 'follow',
      });
      for (const [k, v] of Object.entries(headers)) {
        if (v) req.setHeader(k, String(v));
      }
      let settled = false;
      const timer = setTimeout(() => {
        if (!settled) {
          settled = true;
          try {
            req.abort();
          } catch {}
          reject(new Error(`CDN request timed out after ${timeoutMs}ms`));
        }
      }, timeoutMs);

      req.on('response', (resp) => {
        const chunks = [];
        let totalLen = 0;
        resp.on('data', (chunk) => {
          const b = Buffer.isBuffer(chunk) ? chunk : Buffer.from(chunk);
          totalLen += b.length;
          if (totalLen <= 2 * 1024 * 1024) {
            chunks.push(b);
          }
        });
        resp.on('error', (err) => {
          if (!settled) {
            settled = true;
            clearTimeout(timer);
            reject(err);
          }
        });
        resp.on('end', () => {
          if (settled) return;
          settled = true;
          clearTimeout(timer);
          resolve({
            bodyBuffer: totalLen <= 2 * 1024 * 1024 ? Buffer.concat(chunks) : Buffer.alloc(0),
            status: resp.statusCode || 200,
          });
        });
      });

      req.on('error', (err) => {
        if (!settled) {
          settled = true;
          clearTimeout(timer);
          reject(err);
        }
      });

      req.end();
    });
  }

  return (async () => {
    const controller = typeof AbortController === 'function' ? new AbortController() : null;
    const timer = controller ? setTimeout(() => controller.abort(), timeoutMs) : null;
    try {
      const resp = await globalThis.fetch(rawUrl, {
        method: 'GET',
        headers,
        redirect: 'follow',
        signal: controller ? controller.signal : undefined,
      });
      const ab = await resp.arrayBuffer();
      return {
        bodyBuffer: Buffer.from(ab),
        status: resp.status || 200,
      };
    } finally {
      if (timer) clearTimeout(timer);
    }
  })();
}

// Lightweight RFC 6455 WebSocket client over node:tls / node:net so the headless bridge
// can carry authenticated Electron session cookies without spawning a BrowserWindow.
function buildWsClientFrame(opcode, payloadBuf) {
  const data = Buffer.isBuffer(payloadBuf) ? payloadBuf : Buffer.from(payloadBuf || '');
  const len = data.length;
  let headerLen = 2;
  if (len >= 126 && len <= 65535) headerLen += 2;
  else if (len > 65535) headerLen += 8;

  const mask = crypto.randomBytes(4);
  const frame = Buffer.allocUnsafe(headerLen + 4 + len);
  frame[0] = 0x80 | (opcode & 0x0f);
  if (len < 126) {
    frame[1] = 0x80 | len;
  } else if (len <= 65535) {
    frame[1] = 0x80 | 126;
    frame.writeUInt16BE(len, 2);
  } else {
    frame[1] = 0x80 | 127;
    frame.writeBigUInt64BE(BigInt(len), 2);
  }
  mask.copy(frame, headerLen);
  for (let i = 0; i < len; i++) {
    frame[headerLen + 4 + i] = data[i] ^ mask[i & 3];
  }
  return frame;
}

function connectImWebSocket(wsUrl, extraHeaders, handlers) {
  const u = new URL(wsUrl);
  const isSecure = u.protocol === 'wss:';
  const port = Number(u.port) || (isSecure ? 443 : 80);
  const host = u.hostname;
  const hostHeader = u.port ? `${host}:${u.port}` : host;
  const wsKey = crypto.randomBytes(16).toString('base64');
  const expectedAccept = crypto
    .createHash('sha1')
    .update(wsKey + '258EAFA5-E914-47DA-95CA-C5AB0DC85B11')
    .digest('base64');

  let upgraded = false;
  let closed = false;
  let recvBuf = Buffer.alloc(0);
  let fragChunks = [];
  const MAX_WS_PAYLOAD = 16 * 1024 * 1024;

  const sock = isSecure
    ? tls.connect({ host, port, servername: host })
    : net.connect({ host, port });
  sock.setTimeout(35000);

  function finishClose(err) {
    if (closed) return;
    closed = true;
    try {
      sock.destroy();
    } catch {}
    if (err && handlers.onError) handlers.onError(err);
    if (handlers.onClose) handlers.onClose();
  }

  sock.on(isSecure ? 'secureConnect' : 'connect', () => {
    const reqPath = `${u.pathname || '/'}${u.search || ''}`;
    const lines = [
      `GET ${reqPath} HTTP/1.1`,
      `Host: ${hostHeader}`,
      'Upgrade: websocket',
      'Connection: Upgrade',
      `Sec-WebSocket-Key: ${wsKey}`,
      'Sec-WebSocket-Version: 13',
      'Origin: https://www.tiktok.com',
    ];
    for (const [k, v] of Object.entries(extraHeaders || {})) {
      if (v) lines.push(`${k}: ${v}`);
    }
    lines.push('', '');
    sock.write(lines.join('\r\n'));
  });

  function drainFrames() {
    while (!closed && recvBuf.length >= 2) {
      const b0 = recvBuf[0];
      const b1 = recvBuf[1];
      const fin = (b0 & 0x80) !== 0;
      const opcode = b0 & 0x0f;
      const masked = (b1 & 0x80) !== 0;
      let payloadLen = b1 & 0x7f;
      let offset = 2;
      if (payloadLen === 126) {
        if (recvBuf.length < 4) return;
        payloadLen = recvBuf.readUInt16BE(2);
        offset = 4;
      } else if (payloadLen === 127) {
        if (recvBuf.length < 10) return;
        const bigLen = recvBuf.readBigUInt64BE(2);
        if (bigLen > BigInt(MAX_WS_PAYLOAD)) {
          finishClose(new Error('WebSocket frame exceeded max payload size'));
          return;
        }
        payloadLen = Number(bigLen);
        offset = 10;
      }
      const maskLen = masked ? 4 : 0;
      const totalLen = offset + maskLen + payloadLen;
      if (recvBuf.length < totalLen) return;

      let payload = recvBuf.subarray(offset + maskLen, totalLen);
      if (masked) {
        const maskKey = recvBuf.subarray(offset, offset + 4);
        const unmasked = Buffer.allocUnsafe(payloadLen);
        for (let i = 0; i < payloadLen; i++) {
          unmasked[i] = payload[i] ^ maskKey[i & 3];
        }
        payload = unmasked;
      } else {
        payload = Buffer.from(payload);
      }
      recvBuf = recvBuf.subarray(totalLen);

      if (opcode === 0x8) {
        finishClose(null);
        return;
      }
      if (opcode === 0x9) {
        try {
          sock.write(buildWsClientFrame(0x0a, payload));
        } catch {}
        continue;
      }
      if (opcode === 0x0a) continue;

      if (opcode === 0x1 || opcode === 0x2) {
        if (fin) {
          fragChunks = [];
          if (handlers.onMessage) handlers.onMessage(payload);
        } else {
          fragChunks = [payload];
        }
      } else if (opcode === 0x0) {
        fragChunks.push(payload);
        if (fin) {
          const full = Buffer.concat(fragChunks);
          fragChunks = [];
          if (handlers.onMessage) handlers.onMessage(full);
        }
      }
    }
  }

  sock.on('data', (chunk) => {
    if (closed) return;
    recvBuf = recvBuf.length > 0 ? Buffer.concat([recvBuf, chunk]) : Buffer.from(chunk);
    if (!upgraded) {
      const hdrEnd = recvBuf.indexOf('\r\n\r\n');
      if (hdrEnd < 0) {
        if (recvBuf.length > 16384) finishClose(new Error('WebSocket handshake header too large'));
        return;
      }
      const hdrText = recvBuf.subarray(0, hdrEnd).toString('latin1');
      recvBuf = recvBuf.subarray(hdrEnd + 4);
      const firstLine = hdrText.split('\r\n')[0] || '';
      if (!firstLine.includes(' 101 ')) {
        finishClose(new Error(`WebSocket upgrade rejected: ${firstLine}`));
        return;
      }
      const acceptMatch = /sec-websocket-accept:\s*([^\r\n]+)/i.exec(hdrText);
      if (acceptMatch && acceptMatch[1].trim() !== expectedAccept) {
        finishClose(new Error('WebSocket accept key mismatch'));
        return;
      }
      upgraded = true;
      if (handlers.onOpen) handlers.onOpen();
    }
    drainFrames();
  });

  sock.on('timeout', () => finishClose(new Error('WebSocket idle timeout')));
  sock.on('error', (err) => finishClose(err));
  sock.on('close', () => finishClose(null));

  return {
    sendBinary(buf) {
      if (closed || !upgraded || sock.destroyed) return false;
      try {
        sock.write(buildWsClientFrame(0x2, buf));
        return true;
      } catch {
        return false;
      }
    },
    close() {
      if (!closed && upgraded && !sock.destroyed) {
        try {
          sock.write(buildWsClientFrame(0x8, Buffer.alloc(0)));
        } catch {}
      }
      finishClose(null);
    },
  };
}

// Live Webcast IM Feed Manager (port of TikTok LIVE Studio 1.41.2 async/97291.67755e8f.js)
const liveIm = {
  codec: null,
  active: false,
  roomId: '',
  gen: 0,
  cursor: '',
  internalExt: '',
  fetchRule: 1,
  wsClient: null,
  wsConnected: false,
  pollTimer: null,
  hbTimer: null,
  watchdogTimer: null,
  seenIds: new Set(),
  seenOrder: [],

  ensureCodec() {
    if (!this.codec) {
      this.codec = createWebcastImCodec();
    }
    return this.codec;
  },

  clearTimers() {
    if (this.pollTimer) {
      clearTimeout(this.pollTimer);
      this.pollTimer = null;
    }
    if (this.hbTimer) {
      clearInterval(this.hbTimer);
      this.hbTimer = null;
    }
    if (this.watchdogTimer) {
      clearTimeout(this.watchdogTimer);
      this.watchdogTimer = null;
    }
  },

  closeWsOnly() {
    if (this.hbTimer) {
      clearInterval(this.hbTimer);
      this.hbTimer = null;
    }
    if (this.watchdogTimer) {
      clearTimeout(this.watchdogTimer);
      this.watchdogTimer = null;
    }
    if (this.wsClient) {
      const c = this.wsClient;
      this.wsClient = null;
      this.wsConnected = false;
      try {
        c.close();
      } catch {}
    }
  },

  stop() {
    this.gen += 1;
    this.active = false;
    const prevRoom = this.roomId;
    this.roomId = '';
    this.cursor = '';
    this.internalExt = '';
    this.fetchRule = 1;
    this.clearTimers();
    this.closeWsOnly();
    this.seenIds.clear();
    this.seenOrder = [];
    if (prevRoom) {
      sendEvent('im.status', { roomId: prevRoom, state: 'disconnected', transport: 'none' });
    }
  },

  dedupAndEmit(response, transport) {
    if (!response) return;
    const codec = this.ensureCodec();
    const { events, viewerCount, totalLikes } = codec.normalizeImMessages(response.messages);
    const fresh = [];
    for (const ev of events) {
      // Allow gift combo updates with the same msgId only when repeatEnd or count changed
      const dedupKey =
        ev.kind === 'gift'
          ? `gift:${ev.msgId}:${ev.count}:${ev.repeatEnd ? 1 : 0}`
          : ev.msgId
            ? `${ev.kind}:${ev.msgId}`
            : '';
      if (dedupKey) {
        if (this.seenIds.has(dedupKey)) continue;
        this.seenIds.add(dedupKey);
        this.seenOrder.push(dedupKey);
        if (this.seenOrder.length > 2000) {
          const old = this.seenOrder.shift();
          this.seenIds.delete(old);
        }
      }
      fresh.push(ev);
    }

    if (fresh.length > 0 || viewerCount !== null || totalLikes !== null) {
      sendEvent('im.events', {
        roomId: this.roomId,
        transport,
        events: fresh,
        viewerCount,
        totalLikes,
      });
    }
  },

  async buildCookieHeaderForUrl(urlStr) {
    try {
      const u = new URL(urlStr);
      const httpUrl = `https://${u.hostname}${u.pathname || '/'}`;
      const [hostCookies, ttCookies] = await Promise.all([
        session.defaultSession.cookies.get({ url: httpUrl }).catch(() => []),
        session.defaultSession.cookies.get({ domain: 'tiktok.com' }).catch(() => []),
      ]);
      const byName = new Map();
      for (const c of [...ttCookies, ...hostCookies]) {
        if (c && c.name) byName.set(c.name, c.value);
      }
      return Array.from(byName.entries())
        .map(([k, v]) => `${k}=${v}`)
        .join('; ');
    } catch {
      return '';
    }
  },

  async tryUpgradeWebSocket(gen, response) {
    if (!this.active || gen !== this.gen || this.wsClient || !response.pushServer) return;
    const wsUrl = buildImWebSocketUrl({
      pushServer: response.pushServer,
      routeParams: response.routeParams,
      roomId: this.roomId,
      deviceId: state.deviceId,
      cursor: this.cursor,
      internalExt: this.internalExt,
    });
    if (!wsUrl) return;

    this.fetchRule = 2;
    const cookieHdr = await this.buildCookieHeaderForUrl(wsUrl);
    if (!this.active || gen !== this.gen || this.wsClient) return;

    const ua = (session.defaultSession && session.defaultSession.getUserAgent()) || 'Mozilla/5.0';
    const codec = this.ensureCodec();
    const hbMs = Math.max(10000, Number(response.heartbeatDuration) || 10000);

    const resetWatchdog = () => {
      if (this.watchdogTimer) clearTimeout(this.watchdogTimer);
      this.watchdogTimer = setTimeout(() => {
        if (!this.active || gen !== this.gen) return;
        this.closeWsOnly();
        this.fetchRule = 1;
        sendEvent('im.status', { roomId: this.roomId, state: 'connected', transport: 'poll' });
        this.schedulePoll(gen, 500, '0');
      }, 30000);
      if (this.watchdogTimer.unref) this.watchdogTimer.unref();
    };

    this.wsClient = connectImWebSocket(
      wsUrl,
      { Cookie: cookieHdr, 'User-Agent': ua },
      {
        onOpen: () => {
          if (!this.active || gen !== this.gen) {
            this.closeWsOnly();
            return;
          }
          this.wsConnected = true;
          this.fetchRule = 1;
          if (this.pollTimer) {
            clearTimeout(this.pollTimer);
            this.pollTimer = null;
          }
          sendEvent('im.status', { roomId: this.roomId, state: 'connected', transport: 'ws' });
          resetWatchdog();
          this.hbTimer = setInterval(() => {
            if (!this.active || gen !== this.gen || !this.wsClient) return;
            this.wsClient.sendBinary(codec.encodeHeartbeatFrame());
          }, hbMs);
          if (this.hbTimer.unref) this.hbTimer.unref();
        },
        onMessage: (buf) => {
          if (!this.active || gen !== this.gen) return;
          resetWatchdog();
          try {
            const frame = codec.decodePushFrame(buf);
            if (!frame) return;
            if (frame.payloadType === 'close') {
              this.closeWsOnly();
              this.fetchRule = 1;
              this.schedulePoll(gen, 1000, '0');
              return;
            }
            if (frame.response) {
              const resp = frame.response;
              const nextCursor = (frame.headers && frame.headers.im_cursor) || resp.cursor;
              if (nextCursor) this.cursor = nextCursor;
              if (resp.internalExt) this.internalExt = resp.internalExt;
              if (resp.needAck && this.wsClient) {
                this.wsClient.sendBinary(codec.encodeAckFrame(frame.logid, resp.internalExt));
              }
              if (frame.payloadType === 'msg') {
                this.dedupAndEmit(resp, 'ws');
              }
            }
          } catch {}
        },
        onError: () => {},
        onClose: () => {
          if (!this.active || gen !== this.gen) return;
          this.closeWsOnly();
          this.fetchRule = 1;
          sendEvent('im.status', { roomId: this.roomId, state: 'connected', transport: 'poll' });
          this.schedulePoll(gen, 1500, '-1');
        },
      }
    );
  },

  schedulePoll(gen, delayMs, lastRtt) {
    if (!this.active || gen !== this.gen || this.wsConnected) return;
    if (this.pollTimer) clearTimeout(this.pollTimer);
    this.pollTimer = setTimeout(() => {
      this.pollOnce(gen, lastRtt);
    }, Math.max(250, delayMs));
    if (this.pollTimer.unref) this.pollTimer.unref();
  },

  async pollOnce(gen, lastRtt = '0') {
    if (!this.active || gen !== this.gen || this.wsConnected) return;
    const t0 = Date.now();
    const tz =
      (Intl &&
        Intl.DateTimeFormat &&
        Intl.DateTimeFormat().resolvedOptions &&
        Intl.DateTimeFormat().resolvedOptions().timeZone) ||
      'UTC';
    const locale = (typeof app.getLocale === 'function' && app.getLocale()) || 'en-US';
    const host = state.webcastBaseUrl || 'https://webcast.tiktokv.com';
    const fetchUrl = buildImFetchUrl({
      host,
      roomId: this.roomId,
      deviceId: state.deviceId,
      cursor: this.cursor,
      internalExt: this.internalExt,
      fetchRule: this.fetchRule,
      lastRtt,
      tz,
      locale,
    });

    try {
      const { bodyBuffer, status } = await ttFetchBinary(fetchUrl, {
        method: 'GET',
        headers: {
          'Content-Type': 'application/x-www-form-urlencoded; charset=UTF-8',
        },
        timeoutMs: 12000,
      });
      if (!this.active || gen !== this.gen) return;
      if (status === 200 && bodyBuffer && bodyBuffer.length > 0) {
        const resp = this.ensureCodec().decodeResponse(bodyBuffer);
        if (resp) {
          if (resp.cursor) this.cursor = resp.cursor;
          if (resp.internalExt) this.internalExt = resp.internalExt;
          if (!this.wsConnected) {
            sendEvent('im.status', { roomId: this.roomId, state: 'connected', transport: 'poll' });
          }
          this.dedupAndEmit(resp, 'poll');
          if (resp.fetchType === 1 && resp.pushServer && !this.wsClient) {
            this.tryUpgradeWebSocket(gen, resp).catch(() => {});
          }
          const nextDelay = Math.max(1000, Number(resp.fetchInterval) || 1000);
          this.schedulePoll(gen, nextDelay, String(Date.now() - t0));
          return;
        }
      }
      this.schedulePoll(gen, 5000, '-1');
    } catch (err) {
      if (!this.active || gen !== this.gen) return;
      sendEvent('im.status', {
        roomId: this.roomId,
        state: 'reconnecting',
        transport: 'poll',
        error: String(err && err.message ? err.message : err),
      });
      this.schedulePoll(gen, 5000, '-1');
    }
  },

  async start(roomId) {
    const rid = String(roomId || '').trim();
    if (!rid) throw new Error('roomId is required');
    if (this.active && this.roomId === rid) {
      return { ok: true, roomId: rid, alreadyRunning: true };
    }
    this.stop();
    this.active = true;
    this.roomId = rid;
    const gen = ++this.gen;
    await syncSessionCookiesAcrossDomains().catch(() => {});
    if (!this.active || gen !== this.gen) return { ok: false };
    sendEvent('im.status', { roomId: rid, state: 'connecting', transport: 'poll' });
    this.pollOnce(gen, '0');
    return { ok: true, roomId: rid };
  },
};

function generateClientSecret(len = 8) {
  const alphabet = '0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ';
  const bytes = crypto.randomBytes(len);
  let out = '';
  for (let i = 0; i < len; i++) {
    out += alphabet[bytes[i] % alphabet.length];
  }
  return out;
}

function injectClientSecretIntoQrUrl(indexUrl, clientSecret) {
  if (!indexUrl || typeof indexUrl !== 'string') return '';
  try {
    const outer = new URL(indexUrl, 'https://www.tiktok.com');
    const nextRaw = outer.searchParams.get('next_url');
    if (nextRaw) {
      const nextParsed = new URL(nextRaw, 'https://www.tiktok.com');
      nextParsed.searchParams.set('client_secret', clientSecret);
      outer.searchParams.set('next_url', nextParsed.toString());
    }
    return outer.toString();
  } catch {
    return indexUrl;
  }
}

function qrStatusPriority(status) {
  switch (status) {
    case 'confirmed':
      return 5;
    case 'scanned':
      return 4;
    case 'expired':
    case 'refuse':
    case 'error':
      return 3;
    case 'new':
      return 2;
    default:
      return 0;
  }
}

async function buildAuthStatus() {
  const cookies = await session.defaultSession.cookies.get({});
  const names = new Set(cookies.map((c) => c.name));
  const hasSession =
    names.has('sessionid') || names.has('sessionid_ss') || names.has('sid_tt');
  const uidCookie = cookies.find((c) => c.name === 'uid_tt' || c.name === 'uid_tt_ss');
  if (!hasSession) {
    return { loggedIn: false, uid: '', nickname: '', cookieCount: cookies.length };
  }

  const countryCookie = cookies.find((c) => c.name === 'store-country-code');
  if (countryCookie && countryCookie.value) {
    state.userRegion = String(countryCookie.value).trim().toUpperCase();
  }
  const idcCookie = cookies.find((c) => c.name === 'store-idc' || c.name === 'tt-target-idc');
  if (idcCookie && idcCookie.value) {
    const idc = idcCookie.value.toLowerCase();
    if (idc.includes('useast') || idc.includes('maliva') || idc.includes('us')) {
      state.regionalWebcastBaseUrl = 'https://webcast16-normal-c-useast1a.tiktokv.com';
    } else if (idc.includes('eu') || idc.includes('no1a') || idc.includes('ie')) {
      state.regionalWebcastBaseUrl = 'https://webcast16-normal-no1a.tiktokv.eu';
    } else {
      state.regionalWebcastBaseUrl = 'https://webcast16-normal-c-alisg.tiktokv.com';
    }
  }

  let nickname = '';
  let uid = uidCookie ? uidCookie.value : '';
  let avatarUrl = '';

  const webcastCandidates = [
    'https://webcast.tiktokv.com',
    state.regionalWebcastBaseUrl,
    'https://webcast16-normal-c-alisg.tiktokv.com',
    'https://webcast16-normal-c-useast1a.tiktokv.com',
  ];
  for (const base of new Set(webcastCandidates)) {
    try {
      const info = await ttFetchJson(`${base}/webcast/anchor/live_info/get/`);
      if (info && info.data && info.data.user) {
        state.webcastBaseUrl = base;
        uid = info.data.user.id_str || uid;
        nickname = info.data.user.nickname || info.data.user.display_id || '';
        const thumb = selectPreferredImageUrl(
          info.data.user.avatar_thumb,
          info.data.user.avatar_medium,
          info.data.user.avatar_large
        );
        if (thumb && /^https:\/\//i.test(String(thumb))) {
          avatarUrl = String(thumb);
        }
        if (nickname || uid) break;
      }
    } catch {}
  }

  if (!nickname || !avatarUrl) {
    try {
      const acc = await ttFetchJson('https://www.tiktok.com/passport/web/account/info/');
      if (acc && acc.data) {
        uid = String(acc.data.user_id_str || acc.data.user_id || uid);
        if (!nickname) {
          nickname = acc.data.username || acc.data.screen_name || '';
        }
        if (!avatarUrl && acc.data.avatar_url && /^https:\/\//i.test(String(acc.data.avatar_url))) {
          avatarUrl = String(acc.data.avatar_url);
        }
      }
    } catch {}
  }

  return { loggedIn: true, uid, nickname, avatarUrl, cookieCount: cookies.length };
}

// ---- MediaSDK Client Manager -------------------------------------------------------------------

let mediaClient = null;
let protoCodec = null;
const pendingSdkCalls = new Map();
const pendingSnapshots = new Map();
const streamEventListeners = new Set();
let stPendingConfirm = null;
let callSeq = 0;

function handleStNativeMessage(rawJson) {
  if (!rawJson || !mediaClient) return;
  let msg = null;
  try {
    msg = JSON.parse(String(rawJson));
  } catch {
    return;
  }
  if (!msg || !msg.contentType) return;
  const content = msg.content || {};
  const displayId = msg.displayId || 'headless_display_0';

  if (msg.contentType === 'createTextureRsp') {
    if (content.success && content.textureId) {
      try {
        mediaClient.NativeBridgeSendMessage(
          JSON.stringify({
            displayId,
            contentType: 'selectTextureReq',
            content: {
              type: 'selectTextureReq',
              textureId: content.textureId,
            },
          })
        );
      } catch {}
    } else if (stPendingConfirm && stPendingConfirm.textureId === content.textureId) {
      const waiter = stPendingConfirm;
      stPendingConfirm = null;
      clearTimeout(waiter.timer);
      waiter.resolve({ ok: false, stage: 'createTextureRsp' });
    }
  } else if (msg.contentType === 'selectTextureRsp') {
    if (content.success && content.textureId) {
      try {
        mediaClient.NativeBridgeSendMessage(
          JSON.stringify({
            displayId,
            contentType: 'confirmTextureReq',
            content: {
              type: 'confirmTextureReq',
              textureId: content.textureId,
            },
          })
        );
      } catch {}
    } else if (stPendingConfirm && stPendingConfirm.textureId === content.textureId) {
      const waiter = stPendingConfirm;
      stPendingConfirm = null;
      clearTimeout(waiter.timer);
      waiter.resolve({ ok: false, stage: 'selectTextureRsp' });
    }
  } else if (msg.contentType === 'confirmTextureRsp') {
    if (stPendingConfirm && stPendingConfirm.textureId === content.textureId) {
      const waiter = stPendingConfirm;
      stPendingConfirm = null;
      clearTimeout(waiter.timer);
      if (content.success) {
        state.stTextureId = String(content.textureId);
      }
      waiter.resolve({ ok: Boolean(content.success), textureId: content.textureId });
    }
  } else if (msg.contentType === 'previewTextureInfo') {
    if (content.previewId && !state.stPreviewId) {
      state.stPreviewId = Number(content.previewId) || 0;
    }
  }
}

function ensureProtoCodec() {
  if (!protoCodec) {
    protoCodec = createProtoCodec(path.join(__dirname, 'proto', 'mediasdk_proto.json'));
  }
  return protoCodec;
}

function loadMediaSdkAddon() {
  if (mediaClient) return mediaClient;
  const addonPath = path.join(__dirname, 'electron', 'sdk', 'lib', 'MediaSDK_Client.node');
  mediaClient = require(addonPath);
  const codec = ensureProtoCodec();

  if (typeof mediaClient.NativeBridgeSetRecvMessageHandler === 'function') {
    try {
      mediaClient.NativeBridgeSetRecvMessageHandler((rawMsg) => {
        handleStNativeMessage(rawMsg);
      });
    } catch {}
  }

  mediaClient.MS_API_SetCallback((code, _callId, _success, payload) => {
    if (code === 3001 && payload && payload.eventHeader) {
      try {
        const evt = codec.decodeBaseEvent(payload.eventHeader);
        if (evt.response && evt.response.callid) {
          const entry = pendingSdkCalls.get(evt.response.callid);
          if (!entry) return;
          pendingSdkCalls.delete(evt.response.callid);
          clearTimeout(entry.timer);
          if (evt.response.result) {
            const decoded = codec.decodeResponsePayload(entry.method, payload.serializedData);
            entry.resolve(decoded);
          } else {
            entry.reject(
              new Error(evt.response.errorMessage || `MediaSDK ${entry.method} failed`)
            );
          }
        } else if (evt.name) {
          if (evt.name === 'ls_state.Callback.Audio.OnAudioPeakEvent') {
            const peakData = codec.decodeEventPayload(evt.name, payload.serializedData);
            if (peakData && Array.isArray(peakData.info)) {
              const now = Date.now();
              for (const item of peakData.info) {
                if (!item || !item.audioId) continue;
                const src =
                  Array.isArray(item.peak) && item.peak.length > 0
                    ? item.peak
                    : item.devicePeak || [0, 0];
                const left = peakToDbNormalized(src[0] || 0);
                const right = peakToDbNormalized(src[1] !== undefined ? src[1] : src[0] || 0);
                state.rawAudioPeaks.set(String(item.audioId), {
                  left,
                  right,
                  updatedAt: now,
                });
              }
            }
          } else if (evt.name === 'ls_state.Callback.RTMP.OnStreamEvent') {
            const streamEvt = codec.decodeEventPayload(evt.name, payload.serializedData);
            const classified = classifyStreamEvent(streamEvt);
            state.lastStreamEvent = { ...streamEvt, ...classified };

            const matchesActive =
              !state.activeStreamId ||
              !streamEvt.streamId ||
              String(streamEvt.streamId) === String(state.activeStreamId);

            if (matchesActive) {
              if (classified.status === 'connected') {
                state.isStreaming = true;
                state.lastStreamError = null;
                if (state.activeStreamId && state.seiSentForStreamId !== state.activeStreamId) {
                  state.seiSentForStreamId = state.activeStreamId;
                  pushLiveStudioSei(state.canvasWidth, state.canvasHeight).catch(() => {});
                }
              } else if (classified.status === 'error') {
                state.isStreaming = false;
                state.lastStreamError = classified.errorMessage;
              } else if (classified.status === 'disconnected') {
                state.isStreaming = false;
              }
            }

            for (const listener of Array.from(streamEventListeners)) {
              try {
                listener(streamEvt, classified);
              } catch {}
            }

            sendEvent('mediasdk.streamEvent', {
              ...streamEvt,
              status: classified.status,
              actionName: classified.actionName,
              codeName: classified.codeName,
              errorMessage: classified.errorMessage,
            });
          } else if (evt.name === 'ls_state.Callback.RTMP.OnStreamEncodeEvent') {
            const encodeEvt = codec.decodeEventPayload(evt.name, payload.serializedData);
            sendEvent('mediasdk.streamEncodeEvent', encodeEvt);
          } else if (evt.name === 'ls_state.Callback.Snapshot.OnSnapshotCompleted') {
            const snapEvt = codec.decodeEventPayload(evt.name, payload.serializedData);
            const reqKey = snapEvt && snapEvt.requestId ? String(snapEvt.requestId) : '';
            const pending = reqKey ? pendingSnapshots.get(reqKey) : null;
            if (pending) {
              pendingSnapshots.delete(reqKey);
              clearTimeout(pending.timer);
              pending.resolve(snapEvt);
            }
          } else if (evt.name === 'ls_state.Callback.Visual.OnVisualReadyEvent') {
            const readyEvt = codec.decodeEventPayload(evt.name, payload.serializedData);
            const vid = readyEvt && readyEvt.visualId ? String(readyEvt.visualId) : '';
            if (vid) {
              const prev = state.visualRuntimeState.get(vid) || {};
              state.visualRuntimeState.set(vid, {
                ...prev,
                ready: true,
                size: readyEvt.size || prev.size || null,
                updatedAt: Date.now(),
              });
              const matched = findVisualEntryByVisualId(vid);
              if (matched) {
                scheduleVisualSizeResync(vid, 80);
              } else {
                scheduleAllDynamicVisualsSizeCheck(120);
              }
            }
          } else if (evt.name === 'ls_state.Callback.Visual.OnVisualTransformChangedEvent') {
            const txEvt = codec.decodeEventPayload(evt.name, payload.serializedData);
            const vid = txEvt && txEvt.visualId ? String(txEvt.visualId) : '';
            if (vid) {
              const prev = state.visualRuntimeState.get(vid) || {};
              const prevSize = prev.visualSize || null;
              const nextSize = txEvt.visualSize || prevSize || null;
              state.visualRuntimeState.set(vid, {
                ...prev,
                visualSize: nextSize,
                transform: txEvt.transform || prev.transform || null,
                updatedAt: Date.now(),
              });
              const matched = findVisualEntryByVisualId(vid);
              if (matched) {
                const [, entry] = matched;
                if (
                  nextSize &&
                  shouldResyncDynamicVisual({
                    liveWidth: Number(nextSize.x) || 0,
                    liveHeight: Number(nextSize.y) || 0,
                    appliedRawWidth: entry.lastAppliedRawWidth || 0,
                    appliedRawHeight: entry.lastAppliedRawHeight || 0,
                  })
                ) {
                  scheduleVisualSizeResync(vid, 90);
                }
              } else if (
                nextSize &&
                (!prevSize ||
                  Math.abs((Number(nextSize.x) || 0) - (Number(prevSize.x) || 0)) >= 2 ||
                  Math.abs((Number(nextSize.y) || 0) - (Number(prevSize.y) || 0)) >= 2)
              ) {
                scheduleAllDynamicVisualsSizeCheck(120);
              }
            }
          } else if (evt.name === 'ls_state.Callback.Visual.OnVisualCaptureTypeChangeEvent') {
            const capEvt = codec.decodeEventPayload(evt.name, payload.serializedData);
            const vid = capEvt && capEvt.visualId ? String(capEvt.visualId) : '';
            if (vid) {
              const prev = state.visualRuntimeState.get(vid) || {};
              state.visualRuntimeState.set(vid, {
                ...prev,
                captureType: capEvt.type,
                capturePid: capEvt.capturePid,
                captureHwnd: capEvt.captureHwnd,
                updatedAt: Date.now(),
              });
              const matched = findVisualEntryByVisualId(vid);
              if (matched) {
                matched[1].lastCropFrameKey = '';
                scheduleVisualSizeResync(vid, 60);
              } else {
                for (const entry of state.visualLayerMap.values()) {
                  if (isDynamicResizeVisualEntry(entry)) {
                    entry.lastCropFrameKey = '';
                  }
                }
                scheduleAllDynamicVisualsSizeCheck(100);
              }
            }
          } else if (evt.name === 'ls_state.Callback.Canvas.OnTransitionFinishedEvent') {
            const trEvt = codec.decodeEventPayload(evt.name, payload.serializedData);
            const oldCid = trEvt && trEvt.oldCanvasId ? String(trEvt.oldCanvasId) : '';
            if (oldCid && state.pendingTransitionCleanups.has(oldCid)) {
              setTimeout(() => {
                cleanupDeferredTransitionScene(oldCid).catch(() => {});
              }, 80);
            }
          } else {
            sendEvent('mediasdk.event', { name: evt.name });
          }
        }
      } catch (err) {
        sendEvent('bridge.warn', { stage: 'mediasdk.callback', message: String(err) });
      }
    } else if (code === 13) {
      state.mediaSdkReady = false;
      state.isStreaming = false;
      state.activeClientSceneId = '';
      state.activeCanvasTransitionFilterId = null;
      state.activeCanvasTransitionType = 0;
      state.activeCanvasTransitionKey = '';
      for (const entry of state.pendingTransitionCleanups.values()) {
        if (entry && entry.timer) clearTimeout(entry.timer);
      }
      state.pendingTransitionCleanups.clear();
      state.activeStreamId = null;
      state.lastStreamError = 'MediaSDK_Server IPC disconnected';
      state.activeCanvasId = null;
      state.mixParamApplied = false;
      state.lastLayoutWidth = 0;
      state.lastLayoutHeight = 0;
      state.stConnected = false;
      state.stPreviewId = 0;
      state.stTextureWidth = 0;
      state.stTextureHeight = 0;
      state.stTextureId = '';
      if (stPendingConfirm) {
        clearTimeout(stPendingConfirm.timer);
        stPendingConfirm.resolve({ ok: false, stage: 'disconnected' });
        stPendingConfirm = null;
      }
      clearAllGameFallbackTimers();
      clearAllVisualResyncTimers();
      state.visualLayerMap.clear();
      state.visualRuntimeState.clear();
      state.audioChannelMap.clear();
      for (const listener of Array.from(streamEventListeners)) {
        try {
          listener(
            { streamId: '' },
            {
              status: 'error',
              isFatal: true,
              actionName: 'IPC_DISCONNECTED',
              codeName: 'IPC_DISCONNECTED',
              errorMessage: 'MediaSDK_Server IPC disconnected',
            }
          );
        } catch {}
      }
      for (const [id, entry] of pendingSdkCalls.entries()) {
        clearTimeout(entry.timer);
        entry.reject(new Error('MediaSDK_Server IPC disconnected'));
        pendingSdkCalls.delete(id);
      }
      for (const [reqId, snapEntry] of pendingSnapshots.entries()) {
        clearTimeout(snapEntry.timer);
        snapEntry.reject(new Error('MediaSDK_Server IPC disconnected'));
        pendingSnapshots.delete(reqId);
      }
      sendEvent('mediasdk.disconnected', {});
    }
  });
  return mediaClient;
}

function callMediaSdk(methodName, paramsObj = {}, timeoutMs = 20000) {
  const rc = loadMediaSdkAddon();
  const codec = ensureProtoCodec();
  const callId = `${methodName}__${++callSeq}_${Date.now()}`;
  const { requestHeader, serializedData } = codec.encodeRpcCall(methodName, callId, paramsObj);

  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      pendingSdkCalls.delete(callId);
      reject(new Error(`MediaSDK ${methodName} timed out after ${timeoutMs}ms`));
    }, timeoutMs);

    pendingSdkCalls.set(callId, { method: methodName, resolve, reject, timer });

    const ok =
      methodName === 'ls_config.Initialize'
        ? rc.MS_API_Initialize({ requestHeader, serializedData })
        : rc.pbCall({ requestHeader, serializedData }, callId);

    if (!ok) {
      clearTimeout(timer);
      pendingSdkCalls.delete(callId);
      reject(new Error(`MediaSDK dispatch failed for ${methodName}`));
    }
  });
}

function elevateMediaProcessPriorities() {
  const prio =
    os.constants &&
    os.constants.priority &&
    typeof os.constants.priority.PRIORITY_ABOVE_NORMAL === 'number'
      ? os.constants.priority.PRIORITY_ABOVE_NORMAL
      : -7;
  try {
    os.setPriority(process.pid, prio);
  } catch {}
  if (state.mediaServerPid && Number(state.mediaServerPid) > 0) {
    try {
      os.setPriority(Number(state.mediaServerPid), prio);
    } catch {}
  }
}

async function initMediaSdk(params = {}) {
  const width = Number(params.width) || state.canvasWidth || 1920;
  const height = Number(params.height) || state.canvasHeight || 1080;
  const fps = Number(params.fps) || state.canvasFps || 60;

  if (state.mediaSdkReady) {
    return {
      ready: true,
      pid: state.mediaServerPid,
      dxFeatureLevel: state.dxFeatureLevel,
    };
  }

  const sdkLibDir = path.join(__dirname, 'electron', 'sdk', 'lib');
  const exeDir = path.dirname(app.getPath('exe'));
  const logsDir = path.join(userDataDir, 'logs');
  fs.mkdirSync(logsDir, { recursive: true });
  try {
    const oldLogs = fs
      .readdirSync(logsDir)
      .filter((name) => /\.(txt|dmp)$/i.test(name))
      .map((name) => {
        const full = path.join(logsDir, name);
        let mtimeMs = 0;
        try {
          mtimeMs = fs.statSync(full).mtimeMs;
        } catch {}
        return { full, mtimeMs };
      })
      .sort((a, b) => b.mtimeMs - a.mtimeMs);
    for (const stale of oldLogs.slice(12)) {
      try {
        fs.unlinkSync(stale.full);
      } catch {}
    }
  } catch {}

  const ts = new Date().toISOString().replace(/[:.]/g, '-');

  const initResp = await callMediaSdk(
    'ls_config.Initialize',
    {
      administrator: false,
      hwnd: 0,
      hwndMain: 0,
      workDirectory: sdkLibDir,
      resourceDirectory: sdkLibDir,
      installDirectory: exeDir,
      crashpad: {},
      reporter: {
        aid: '2021',
        uid: '0',
        did: state.deviceId || '7451138041828034064',
        osVersion: os.release(),
        oversea: true,
        reportType: 'mediasdk_log',
        dllRootPath: exeDir,
        host: '',
        reportInterval: 30000,
        parfaitCrash: false,
      },
      clientDebug: {
        logFile: path.join(logsDir, `${ts}-client.txt`),
        dumpFile: path.join(logsDir, `${ts}-client.dmp`),
      },
      serverDebug: {
        logFile: path.join(logsDir, `${ts}-server.txt`),
        dumpFile: path.join(logsDir, `${ts}-server.dmp`),
      },
      videoMix: {
        outputSize: { x: width, y: height },
        colorConfig: { colorRange: 1, colorSpace: 1 }, // VIDEO_RANGE_PARTIAL (1), COLOR_SPACE_BT709 (1)
        fps,
        pixelFormat: 3, // PIXEL_FORMAT_NV12
        focusNv12: false,
      },
      audioConfig: {
        sampleRate: 48000,
        audioChannel: 2,
      },
      audioPeakInterval: 160,
      jsonConfig: JSON.stringify({
        global_config: {
          abr: {
            common_step: 6,
            common_up_fast: 5,
            common_up_slow: 10,
            disable_quic_strategy: true,
          },
          anchor_network: { enable: true },
          async_log: { enable: true },
          capture_config: { wgc_thread: true },
          encoder_probe_timeout: { enable_10s_timeout: true },
          end_to_end_delay: { enable: true },
          graphics_impl: { graphics_enable_agfx: true },
          label: 'vbv_factor',
          lyrax_log:
            process.env.TTL_DEBUG_MEDIASDK === '1'
              ? { enable: true, min_level: 3 }
              : { enable: false, min_level: 5 },
          lyrax_stream: { disable_cuda_ctx: true },
          mediasdk: {
            dev_test: false,
            display_impl_ver: 2,
            effect_close_wait_time_ms: 0,
            enable_IME: false,
            enc_impl_ver_h264_nvenc_ex: 2,
            enc_impl_ver_hevc_nvenc_ex: 2,
            live_core_director_base_optim: false,
            live_core_director_intel_optim: false,
            nvidia_hang_recover: true,
            nvidia_hang_recover_retry_interval_ms: 5000,
            nvidia_hang_recover_timeout_ms: 3000,
            retry_audio_create: true,
            rtc_frame_optimize: true,
            vfr_encode_impl_ver: 2,
          },
          qsv_dts: { use_encoder_dts: true },
          rebuild_lyrax_when_update_config: { enable: false },
          render_config: { force_mix_once: true },
          rtc_visual_delayed_binding: { enable: true },
          safe_nv12_slot_retire: { enable: true },
          session_id: { concat_session_id: true },
          stream_config: { enable_av_sync_offset: true },
          visual_setting: { optimize_tick: true },
        },
        lyrax_audio_config: {
          abLabel: JSON.stringify({
            enable_lyrax: { val: 1 },
            enable_lyrax_agc: { val: 1 },
            enable_lyrax_auto_aec: { val: 0 },
            enable_lyrax_auto_ans: { val: 0 },
            ls_audio_codec_experiment: { val: 1 },
            lyrax_support_device_api_ctl: { val: true },
            lyrax_enable_audio_mix: { val: true },
            lyrax_enable_audio_source_process: { val: true },
            lyrax_enable_audio_source_render: { val: true },
          }),
          accessHost: [
            'https://rtc-access-sg.tiktokv.com/',
            'https://rtcpc-access-sg.tiktokv.com/',
          ],
          appId: '5dad71914d894800389238d8',
          appVersion: app.getVersion(),
          deviceId: state.deviceId || '7451138041828034064',
          logSdkWebsocketUrl: 'wss://rtc-logger-va.tiktokv.com/report',
        },
      }),
      version: app.getVersion(),
      nativeBridgeChannelName:
        state.stChannelName ||
        (state.stChannelName = `st_channel_${process.pid.toString(36)}_0`),
      enableTransition: true,
    },
    40000
  );

  state.mediaSdkReady = true;
  state.mediaSdkInitAt = Date.now();
  state.mediaServerPid = initResp.pid || null;
  elevateMediaProcessPriorities();
  state.dxFeatureLevel = initResp.dxFeatureLevel || null;
  state.canvasWidth = width;
  state.canvasHeight = height;
  state.canvasFps = fps;

  // Connect STService SharedTexture native IPC channel so display_impl_ver=2 Preview::Display
  // receives a confirmed full-resolution DX11 shared render target without opening any BrowserWindow.
  try {
    const rc = loadMediaSdkAddon();
    if (typeof rc.NativeBridgeConnect === 'function') {
      try {
        rc.NativeBridgeDisconnect();
      } catch {}
      const started = rc.NativeBridgeConnect(state.stChannelName);
      if (started) {
        const deadline = Date.now() + 3000;
        while (Date.now() < deadline) {
          if (rc.NativeBridgeIsConnected()) {
            state.stConnected = true;
            break;
          }
          await new Promise((r) => setTimeout(r, 35));
        }
      }
    }
  } catch {}

  // Keep EnablePreview false until ensureHeadlessSharedTextureSurface confirms the STService
  // DX11 shared texture, preventing any 0x0 preview.cc(134) tick before scene layout is set.
  await callMediaSdk('ls_config.EnablePreview', { enable: false }).catch(() => {});

  return {
    ready: true,
    pid: state.mediaServerPid,
    dxFeatureLevel: state.dxFeatureLevel,
  };
}

async function enumerateMediaEncoders() {
  const [audioRes, videoResInitial] = await Promise.all([
    callMediaSdk('ls_layout.EnumAudioENC', {}).catch(() => ({ audioEncoders: [] })),
    callMediaSdk('ls_layout.EnumVideoENC', {}).catch(() => ({ videoEncoders: [] })),
  ]);

  let rawVideoList = Array.isArray(videoResInitial && videoResInitial.videoEncoders)
    ? videoResInitial.videoEncoders
    : [];

  // NVENC plugins run async nv_encoder_availability_check.exe (~350ms) right after ls_config.Initialize.
  // If queried immediately after cold boot before hardware probe finishes, wait once and re-query.
  if (
    !rawVideoList.some((e) => e && e.hardware) &&
    state.mediaSdkInitAt > 0 &&
    Date.now() - state.mediaSdkInitAt < 1200
  ) {
    await new Promise((r) => setTimeout(r, 420));
    const retryVideo = await callMediaSdk('ls_layout.EnumVideoENC', {}).catch(() => null);
    if (
      retryVideo &&
      Array.isArray(retryVideo.videoEncoders) &&
      retryVideo.videoEncoders.length > 0
    ) {
      rawVideoList = retryVideo.videoEncoders;
    }
  }

  const rawAudioList = Array.isArray(audioRes && audioRes.audioEncoders)
    ? audioRes.audioEncoders.map((s) => String(s || '').trim()).filter(Boolean)
    : [];
  const audioEncoders = normalizeEnumeratedAudioEncoders(rawAudioList);

  const videoEncoders = rawVideoList
    .map((item) => {
      if (!item || !item.name) return null;
      const name = String(item.name).trim();
      return {
        name,
        codec: normalizeVideoCodecLabel(item.codec, name),
        hardware: Boolean(item.hardware),
      };
    })
    .filter(Boolean);

  return { audioEncoders, rawAudioEncoders: rawAudioList, videoEncoders };
}

async function pushLiveStudioSei(width, height) {
  if (!state.mediaSdkReady) return false;
  const w = Math.max(1, Math.round(Number(width) || state.canvasWidth || 1920));
  const h = Math.max(1, Math.round(Number(height) || state.canvasHeight || 1080));
  try {
    await callMediaSdk('ls_rtmp.SetMultipleIFrameSEI', {
      seiInfos: [
        {
          videoModelId: 0,
          flushImmediately: true,
          seiOpt: 1, // SEI_OPT_UPDATE
          seiType: 1, // SEI_VALUE_TYPE.STRING
          key: 'ttls_live_scene',
          sei: 'live_studio',
        },
        {
          videoModelId: 0,
          flushImmediately: true,
          seiOpt: 1, // SEI_OPT_UPDATE
          seiType: 3, // SEI_VALUE_TYPE.INTEGER
          key: 'push_video_width',
          sei: String(w),
        },
        {
          videoModelId: 0,
          flushImmediately: true,
          seiOpt: 1, // SEI_OPT_UPDATE
          seiType: 3, // SEI_VALUE_TYPE.INTEGER
          key: 'push_video_height',
          sei: String(h),
        },
      ],
    });
    return true;
  } catch {
    return false;
  }
}

function visualTypeForKind(kind) {
  switch (String(kind || 'monitor').trim().toLowerCase()) {
    case 'window':
      return 1; // VISUAL_WINDOW
    case 'game':
      return 2; // VISUAL_GAME
    case 'monitor':
      return 3; // VISUAL_MONITOR
    case 'media':
      return 4; // VISUAL_FAV
    case 'image':
    case 'color':
    case 'text':
    case 'slideshow':
      return 5; // VISUAL_IMAGE
    case 'camera':
      return 6; // VISUAL_CAMERA
    default:
      return 3;
  }
}

function buildVisualUniAttrFromLayer(layer, canvasW, canvasH, fps, overrideType, clientCrop = null) {
  const visualType = Number(overrideType) || visualTypeForKind(layer.kind);
  return composeLayerTransformWithClientCrop(layer, canvasW, canvasH, fps, visualType, clientCrop);
}

function buildVisualUniAttrForEntry(entry, layerOverride, canvasW, canvasH, fps) {
  const effectiveLayer = resolveLayerWithLiveSourceSize(layerOverride || (entry && entry.layer) || {}, entry);
  return buildVisualUniAttrFromLayer(
    effectiveLayer,
    canvasW,
    canvasH,
    fps,
    entry && entry.effectiveType,
    entry && entry.clientCrop
  );
}

function formatUniAttrClipKey(uniAttr) {
  const c = (uniAttr && uniAttr.transform && uniAttr.transform.clip) || {};
  return [
    Math.round((Number(c.x) || 0) * 10),
    Math.round((Number(c.y) || 0) * 10),
    Math.round((Number(c.z) || 0) * 10),
    Math.round((Number(c.w) || 0) * 10),
  ].join(',');
}

function recordAppliedVisualUniAttr(entry, uniAttr) {
  if (!entry) return;
  const rt = entry.visualId ? state.visualRuntimeState.get(entry.visualId) : null;
  entry.customUniAttrApplied = true;
  entry.lastAppliedRawWidth = Math.round(
    Number(uniAttr && uniAttr.size && uniAttr.size.x) || Number(entry.sourceWidth) || 0
  );
  entry.lastAppliedRawHeight = Math.round(
    Number(uniAttr && uniAttr.size && uniAttr.size.y) || Number(entry.sourceHeight) || 0
  );
  entry.lastAppliedClipKey = formatUniAttrClipKey(uniAttr);
  entry.lastAppliedCaptureType =
    rt && rt.captureType !== undefined && rt.captureType !== null ? Number(rt.captureType) : null;
}

function isDynamicResizeVisualEntry(entry) {
  return Boolean(
    entry &&
      entry.visualId &&
      (entry.backend === 'ls_game' ||
        entry.backend === 'ls_game_client_wgc' ||
        entry.backend === 'ls_window')
  );
}

function findVisualEntryByVisualId(visualId) {
  if (!visualId) return null;
  const target = String(visualId);
  for (const pair of state.visualLayerMap.entries()) {
    if (pair[1] && String(pair[1].visualId) === target) {
      return pair;
    }
  }
  return null;
}

function clearVisualResyncTimer(visualId) {
  if (!visualId) return;
  const key = String(visualId);
  const t = state.visualResyncTimers.get(key);
  if (t) {
    clearTimeout(t);
    state.visualResyncTimers.delete(key);
  }
}

function clearAllVisualResyncTimers() {
  for (const t of state.visualResyncTimers.values()) {
    clearTimeout(t);
  }
  state.visualResyncTimers.clear();
  if (state.allVisualSizeCheckTimer) {
    clearTimeout(state.allVisualSizeCheckTimer);
    state.allVisualSizeCheckTimer = null;
  }
}

async function resyncVisualEntryForLiveSize(clientId, entry, { forceNotify = false } = {}) {
  if (!state.mediaSdkReady || !isDynamicResizeVisualEntry(entry)) return false;
  if (entry.resyncInFlight || entry.fallbackInFlight) return false;
  if (state.visualLayerMap.get(clientId) !== entry) return false;

  entry.resyncInFlight = true;
  try {
    const prevSourceW = Math.round(Number(entry.sourceWidth) || 0);
    const prevSourceH = Math.round(Number(entry.sourceHeight) || 0);
    const prevRawW = Number(entry.lastAppliedRawWidth) || 0;
    const prevRawH = Number(entry.lastAppliedRawHeight) || 0;
    const prevClipKey = String(entry.lastAppliedClipKey || '');
    const prevCapType =
      entry.lastAppliedCaptureType === undefined ? null : entry.lastAppliedCaptureType;

    await refreshVisualClientCrop(entry, { waitForFrameMs: 0 }).catch(() => {});
    if (state.visualLayerMap.get(clientId) !== entry) return false;

    const nextUniAttr = buildVisualUniAttrForEntry(
      entry,
      entry.layer,
      state.canvasWidth,
      state.canvasHeight,
      state.canvasFps
    );
    const nextRawW = Math.round(
      Number(nextUniAttr && nextUniAttr.size && nextUniAttr.size.x) || 0
    );
    const nextRawH = Math.round(
      Number(nextUniAttr && nextUniAttr.size && nextUniAttr.size.y) || 0
    );
    const nextClipKey = formatUniAttrClipKey(nextUniAttr);
    const rt = state.visualRuntimeState.get(entry.visualId);
    const curCapType =
      rt && rt.captureType !== undefined && rt.captureType !== null ? Number(rt.captureType) : null;

    const nextSourceW = Math.round(Number(entry.sourceWidth) || 0);
    const nextSourceH = Math.round(Number(entry.sourceHeight) || 0);
    const rawChanged = shouldResyncDynamicVisual({
      liveWidth: nextRawW,
      liveHeight: nextRawH,
      appliedRawWidth: prevRawW,
      appliedRawHeight: prevRawH,
      captureType: curCapType,
      appliedCaptureType: prevCapType,
    });
    const sourceChanged =
      nextSourceW >= 16 &&
      nextSourceH >= 16 &&
      (Math.abs(nextSourceW - prevSourceW) >= 2 || Math.abs(nextSourceH - prevSourceH) >= 2);
    const clipChanged = nextClipKey !== prevClipKey;

    if (!rawChanged && !sourceChanged && !clipChanged) {
      return false;
    }

    await callMediaSdk('ls_visual.SetVisualUniAttr', {
      visualId: entry.visualId,
      visualUniAttr: nextUniAttr,
    });
    recordAppliedVisualUniAttr(entry, nextUniAttr);
    if (entry.layer && nextSourceW >= 16 && nextSourceH >= 16) {
      entry.layer.sourceWidth = nextSourceW;
      entry.layer.sourceHeight = nextSourceH;
    }

    if (sourceChanged || forceNotify) {
      sendEvent('mediasdk.layerUpdated', {
        id: clientId,
        sourceWidth: nextSourceW || state.canvasWidth,
        sourceHeight: nextSourceH || state.canvasHeight,
        method: String(entry.method || entry.backend || entry.kind || 'unknown'),
      });
    }
    return true;
  } catch {
    return false;
  } finally {
    entry.resyncInFlight = false;
  }
}

function scheduleVisualSizeResync(visualId, delayMs = 80) {
  if (!visualId) return;
  const key = String(visualId);
  clearVisualResyncTimer(key);
  const timer = setTimeout(() => {
    state.visualResyncTimers.delete(key);
    const matched = findVisualEntryByVisualId(key);
    if (!matched) return;
    resyncVisualEntryForLiveSize(matched[0], matched[1]).catch(() => {});
  }, Math.max(10, Number(delayMs) || 80));
  if (typeof timer.unref === 'function') timer.unref();
  state.visualResyncTimers.set(key, timer);
}

async function checkAllDynamicVisualsForSizeChanges({ forceRefresh = false } = {}) {
  if (!state.mediaSdkReady || state.visualSizeWatchInflight || state.visualLayerMap.size === 0) {
    return false;
  }
  const dynamicEntries = [];
  for (const [clientId, entry] of state.visualLayerMap.entries()) {
    if (isDynamicResizeVisualEntry(entry) && !entry.resyncInFlight && !entry.fallbackInFlight) {
      dynamicEntries.push([clientId, entry]);
    }
  }
  if (dynamicEntries.length === 0) return false;

  state.visualSizeWatchInflight = true;
  let updatedAny = false;
  try {
    for (const [clientId, entry] of dynamicEntries) {
      if (state.visualLayerMap.get(clientId) !== entry) continue;
      if (forceRefresh) {
        const changed = await resyncVisualEntryForLiveSize(clientId, entry).catch(() => false);
        if (changed) updatedAny = true;
        continue;
      }
      const attrRes = await callMediaSdk(
        'ls_visual.GetVisualUniAttr',
        { visualId: entry.visualId },
        1000
      ).catch(() => null);
      const sz = attrRes && attrRes.visualUniAttr && attrRes.visualUniAttr.size;
      const rt = state.visualRuntimeState.get(entry.visualId);
      const curCapType =
        rt && rt.captureType !== undefined && rt.captureType !== null
          ? Number(rt.captureType)
          : null;
      if (
        shouldResyncDynamicVisual({
          liveWidth: sz ? Number(sz.x) || 0 : 0,
          liveHeight: sz ? Number(sz.y) || 0 : 0,
          appliedRawWidth: entry.lastAppliedRawWidth || 0,
          appliedRawHeight: entry.lastAppliedRawHeight || 0,
          captureType: curCapType,
          appliedCaptureType:
            entry.lastAppliedCaptureType === undefined ? null : entry.lastAppliedCaptureType,
        })
      ) {
        const changed = await resyncVisualEntryForLiveSize(clientId, entry).catch(() => false);
        if (changed) updatedAny = true;
      }
    }
  } finally {
    state.visualSizeWatchInflight = false;
  }
  return updatedAny;
}

function scheduleAllDynamicVisualsSizeCheck(delayMs = 120) {
  if (state.allVisualSizeCheckTimer) {
    clearTimeout(state.allVisualSizeCheckTimer);
  }
  state.allVisualSizeCheckTimer = setTimeout(() => {
    state.allVisualSizeCheckTimer = null;
    checkAllDynamicVisualsForSizeChanges({ forceRefresh: false }).catch(() => {});
  }, Math.max(20, Number(delayMs) || 120));
  if (typeof state.allVisualSizeCheckTimer.unref === 'function') {
    state.allVisualSizeCheckTimer.unref();
  }
}

function isProcessPidAlive(pid) {
  const n = Number(pid);
  if (!Number.isSafeInteger(n) || n <= 0) return false;
  try {
    process.kill(n, 0);
    return true;
  } catch (err) {
    return Boolean(err && err.code === 'EPERM');
  }
}

const win32ClientCropCache = new Map();

function queryWin32WindowClientCrop(hwnd, capturedW = 0, capturedH = 0, bypassCache = false) {
  const hwndStr = String(hwnd || '').trim();
  if (!/^\d+$/.test(hwndStr) || hwndStr === '0') {
    return Promise.resolve(null);
  }
  const cacheKey = `${hwndStr}:${Math.round(Number(capturedW) || 0)}x${Math.round(Number(capturedH) || 0)}`;
  const cached = !bypassCache && win32ClientCropCache.get(cacheKey);
  if (cached && Date.now() - cached.ts < 2000) {
    return Promise.resolve(cached.value);
  }

  const psScript = `
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class TtlWinRect {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool IsWindow(IntPtr hWnd);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT r);
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr hWnd, out RECT r);
  [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr hWnd, ref POINT pt);
  [DllImport("user32.dll", EntryPoint="GetWindowLongPtrW")] public static extern IntPtr GetWindowLongPtr(IntPtr hWnd, int nIndex);
  [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr hWnd, int attr, out RECT r, int size);
}
"@
[TtlWinRect]::SetProcessDPIAware() | Out-Null
$h = [IntPtr]::new([Int64]'${hwndStr}')
if (-not [TtlWinRect]::IsWindow($h)) { exit 0 }
$dwm = New-Object TtlWinRect+RECT
$hr = [TtlWinRect]::DwmGetWindowAttribute($h, 9, [ref]$dwm, [System.Runtime.InteropServices.Marshal]::SizeOf($dwm))
$wr = New-Object TtlWinRect+RECT
$wrOk = [TtlWinRect]::GetWindowRect($h, [ref]$wr)
$cr = New-Object TtlWinRect+RECT
if (-not [TtlWinRect]::GetClientRect($h, [ref]$cr)) { exit 0 }
$p1 = New-Object TtlWinRect+POINT; $p1.X = $cr.Left; $p1.Y = $cr.Top
$p2 = New-Object TtlWinRect+POINT; $p2.X = $cr.Right; $p2.Y = $cr.Bottom
if (-not [TtlWinRect]::ClientToScreen($h, [ref]$p1)) { exit 0 }
if (-not [TtlWinRect]::ClientToScreen($h, [ref]$p2)) { exit 0 }
$ex = [TtlWinRect]::GetWindowLongPtr($h, -20).ToInt64()
$rtl = (($ex -band 0x400000) -ne 0)
$obj = @{
  hasDwm = ($hr -eq 0);
  dwm = @{ left = $dwm.Left; top = $dwm.Top; right = $dwm.Right; bottom = $dwm.Bottom };
  hasWin = $wrOk;
  win = @{ left = $wr.Left; top = $wr.Top; right = $wr.Right; bottom = $wr.Bottom };
  client = @{ left = $p1.X; top = $p1.Y; right = $p2.X; bottom = $p2.Y };
  isRtl = $rtl
}
$obj | ConvertTo-Json -Compress
`;

  return new Promise((resolve) => {
    execFile(
      'powershell.exe',
      ['-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-Command', psScript],
      { timeout: 2200, windowsHide: true },
      (err, stdout) => {
        if (err || !stdout) {
          resolve(null);
          return;
        }
        try {
          const data = JSON.parse(String(stdout).trim());
          const capW = Math.round(Number(capturedW) || 0);
          const capH = Math.round(Number(capturedH) || 0);
          const dwmCrop = data.hasDwm
            ? computeWindowClientCrop(data.dwm, data.client, Boolean(data.isRtl))
            : null;
          const winCrop = data.hasWin
            ? computeWindowClientCrop(data.win, data.client, Boolean(data.isRtl))
            : null;
          const chosen = selectWindowClientCropForCapturedSize(dwmCrop, winCrop, capW, capH);
          win32ClientCropCache.set(cacheKey, { ts: Date.now(), value: chosen });
          resolve(chosen);
        } catch {
          resolve(null);
        }
      }
    );
  });
}

function clearGameFallbackTimer(clientId) {
  const timer = state.gameFallbackTimers.get(clientId);
  if (timer) {
    clearTimeout(timer);
    state.gameFallbackTimers.delete(clientId);
  }
}

function clearAllGameFallbackTimers() {
  for (const timer of state.gameFallbackTimers.values()) {
    clearTimeout(timer);
  }
  state.gameFallbackTimers.clear();
}

function resolveMonitorParamForLayer(rawPayload, liveMonitors) {
  const payload = rawPayload && typeof rawPayload === 'object' ? rawPayload : {};
  const list = Array.isArray(liveMonitors) ? liveMonitors.filter(Boolean) : [];
  if (list.length === 0) {
    return payload;
  }
  const wantDid = String(payload.did || '').trim();
  if (wantDid) {
    const byDid = list.find((m) => String(m.did || '').trim() === wantDid);
    if (byDid) return byDid;
  }
  const wantIdx = Number.isFinite(Number(payload.index)) ? Number(payload.index) : 0;
  const byIdx = list.find((m) => Number(m.index || 0) === wantIdx);
  return byIdx || list[0] || payload;
}

async function createClientAreaWindowVisual(effectiveLayer, rawWindowParam, canvasW, canvasH, fps) {
  const { forceWinrt, windowParam, gameClientWindowParam, windowFallbackParam } =
    buildClientAreaWindowCreateParams(rawWindowParam, {
      showCursor: effectiveLayer.showCursor !== false,
      forceWinrt: effectiveLayer.forceWinrt !== false,
      fps,
    });

  // When WGC is enabled (default), prefer ls_game.Create with forbidGameInject=true (implVersion=2)
  // so MediaSDK_Server.exe uses WGC window capture AND runs native SourceMgr::ApplyGameWindowClientClip.
  if (forceWinrt) {
    const gameClientAttr = buildVisualUniAttrFromLayer(effectiveLayer, canvasW, canvasH, fps, 2);
    try {
      const res = await callMediaSdk('ls_game.Create', {
        visualUniAttr: gameClientAttr,
        createParam: gameClientWindowParam,
      });
      if (res && res.visualId) {
        return {
          visualId: res.visualId,
          effectiveType: 2,
          backend: 'ls_game_client_wgc',
          method: 'window_wgc_client',
          windowParam,
          uniAttr: gameClientAttr,
        };
      }
    } catch {}
  }

  const winUniAttr = buildVisualUniAttrFromLayer(effectiveLayer, canvasW, canvasH, fps, 1);
  const res = await callMediaSdk('ls_window.Create', {
    visualUniAttr: winUniAttr,
    createParam: windowFallbackParam,
  });
  return {
    visualId: (res && res.visualId) || null,
    effectiveType: 1,
    backend: 'ls_window',
    method: forceWinrt ? 'window_wgc_client' : 'window_gdi_client',
    windowParam,
    uniAttr: winUniAttr,
  };
}

async function createVisualForLayer(layer, canvasW, canvasH, fps, liveSources = {}) {
  const kind = String(layer.kind || 'monitor').trim().toLowerCase();
  const payload = layer.payload && typeof layer.payload === 'object' ? layer.payload : {};

  if (kind === 'game') {
    const { windowParam, matchedLive } = resolveLiveWindowParam(payload, liveSources.windows || []);
    windowParam.showCursor = layer.showCursor !== false;

    const effectiveLayer = { ...layer };
    if (
      !Number(effectiveLayer.sourceWidth) &&
      windowParam.windowSize &&
      Number(windowParam.windowSize.x) > 0
    ) {
      effectiveLayer.sourceWidth = Number(windowParam.windowSize.x);
    }
    if (
      !Number(effectiveLayer.sourceHeight) &&
      windowParam.windowSize &&
      Number(windowParam.windowSize.y) > 0
    ) {
      effectiveLayer.sourceHeight = Number(windowParam.windowSize.y);
    }

    const routeToWgc = shouldCaptureGameViaWindowWgc({ ...effectiveLayer, payload: windowParam });
    if (routeToWgc) {
      const created = await createClientAreaWindowVisual(
        effectiveLayer,
        windowParam,
        canvasW,
        canvasH,
        fps
      );
      return {
        ...created,
        matchedLive,
      };
    }

    const gameUniAttr = buildVisualUniAttrFromLayer(effectiveLayer, canvasW, canvasH, fps, 2);
    try {
      const res = await callMediaSdk('ls_game.Create', {
        visualUniAttr: gameUniAttr,
        createParam: {
          gameParam: windowParam,
          limitFps: fps,
          implVersion: 2,
          enableCpu: false,
          enableLimit: true,
          errorReportTime: 5,
          forbidGameInject: false,
        },
      });
      if (res && res.visualId) {
        return {
          visualId: res.visualId,
          effectiveType: 2,
          backend: 'ls_game',
          method: 'game_hook',
          windowParam,
          matchedLive,
          uniAttr: gameUniAttr,
        };
      }
    } catch {}

    const fallbackCreated = await createClientAreaWindowVisual(
      effectiveLayer,
      windowParam,
      canvasW,
      canvasH,
      fps
    );
    return {
      ...fallbackCreated,
      matchedLive,
    };
  }

  if (kind === 'window') {
    const { windowParam, matchedLive } = resolveLiveWindowParam(payload, liveSources.windows || []);
    windowParam.showCursor = layer.showCursor !== false;

    const effectiveLayer = { ...layer };
    if (
      !Number(effectiveLayer.sourceWidth) &&
      windowParam.windowSize &&
      Number(windowParam.windowSize.x) > 0
    ) {
      effectiveLayer.sourceWidth = Number(windowParam.windowSize.x);
    }
    if (
      !Number(effectiveLayer.sourceHeight) &&
      windowParam.windowSize &&
      Number(windowParam.windowSize.y) > 0
    ) {
      effectiveLayer.sourceHeight = Number(windowParam.windowSize.y);
    }

    const created = await createClientAreaWindowVisual(
      effectiveLayer,
      windowParam,
      canvasW,
      canvasH,
      fps
    );
    return {
      ...created,
      matchedLive,
    };
  }

  if (kind === 'camera') {
    const uniAttr = buildVisualUniAttrFromLayer(layer, canvasW, canvasH, fps, 6);
    const res = await callMediaSdk('ls_camera.Create', {
      visualUniAttr: uniAttr,
      createParam: {
        device: payload,
        width: Number(layer.sourceWidth) || 1280,
        height: Number(layer.sourceHeight) || 720,
        fps: Number(layer.cameraFps) || 30,
      },
    });
    return {
      visualId: res.visualId || null,
      effectiveType: 6,
      backend: 'ls_camera',
      method: 'camera',
      windowParam: null,
      matchedLive: true,
      sourceWidth: Number(layer.sourceWidth) || 1280,
      sourceHeight: Number(layer.sourceHeight) || 720,
      uniAttr,
    };
  }

  if (kind === 'media') {
    const createParam = buildFavCreateParam(layer);
    const filePath = createParam.materialParam.path;
    if (!filePath || !fs.existsSync(filePath)) {
      throw new Error(`Media file not found: ${filePath}`);
    }
    const uniAttr = buildVisualUniAttrFromLayer(layer, canvasW, canvasH, fps, 4);
    const res = await callMediaSdk('ls_fav.Create', {
      visualUniAttr: uniAttr,
      createParam,
    });
    if (res && res.visualId) {
      await callMediaSdk('ls_fav.EnableLoop', {
        visualId: res.visualId,
        loop: Boolean(createParam.materialParam.loop),
      }).catch(() => {});
    }
    return {
      visualId: (res && res.visualId) || null,
      effectiveType: 4,
      backend: 'ls_fav',
      method: 'media',
      windowParam: null,
      matchedLive: true,
      sourceWidth: Number(layer.sourceWidth) || 1280,
      sourceHeight: Number(layer.sourceHeight) || 720,
      uniAttr,
    };
  }

  if (kind === 'image' || kind === 'color' || kind === 'text' || kind === 'slideshow') {
    const filePath = String(layer.imagePath || payload.path || '');
    if (!filePath || !fs.existsSync(filePath)) {
      throw new Error(`Image file not found: ${filePath}`);
    }
    const uniAttr = buildVisualUniAttrFromLayer(layer, canvasW, canvasH, fps, 5);
    const res = await callMediaSdk('ls_image.Create', {
      visualUniAttr: uniAttr,
      createParam: {
        materialParam: {
          path: filePath,
          size: {
            x: Number(layer.sourceWidth) || 512,
            y: Number(layer.sourceHeight) || 512,
          },
          loop: true,
        },
      },
    });
    return {
      visualId: res.visualId || null,
      effectiveType: 5,
      backend: 'ls_image',
      method: kind,
      windowParam: null,
      matchedLive: true,
      sourceWidth: Number(layer.sourceWidth) || 512,
      sourceHeight: Number(layer.sourceHeight) || 512,
      uniAttr,
    };
  }

  const monitorParam = resolveMonitorParamForLayer(payload, liveSources.monitors || []);
  const effectiveMonitorLayer = { ...layer };
  if (
    !Number(effectiveMonitorLayer.sourceWidth) &&
    monitorParam.rect &&
    Number(monitorParam.rect.width) > 0
  ) {
    effectiveMonitorLayer.sourceWidth = Number(monitorParam.rect.width);
  }
  if (
    !Number(effectiveMonitorLayer.sourceHeight) &&
    monitorParam.rect &&
    Number(monitorParam.rect.height) > 0
  ) {
    effectiveMonitorLayer.sourceHeight = Number(monitorParam.rect.height);
  }
  const uniAttr = buildVisualUniAttrFromLayer(effectiveMonitorLayer, canvasW, canvasH, fps, 3);
  const preferredMonitorType = process.env.TTL_FORCE_WGC_MONITOR === '1' ? 2 : 1;
  let res = null;
  try {
    res = await callMediaSdk('ls_monitor.Create', {
      visualUniAttr: uniAttr,
      createParam: {
        monitorParam,
        showCursor: layer.showCursor !== false,
        monitorType: preferredMonitorType,
        implVersion: 1,
      },
    });
  } catch {}
  if ((!res || !res.visualId) && preferredMonitorType !== 2) {
    res = await callMediaSdk('ls_monitor.Create', {
      visualUniAttr: uniAttr,
      createParam: {
        monitorParam,
        showCursor: layer.showCursor !== false,
        monitorType: 2,
        implVersion: 1,
      },
    });
  }
  return {
    visualId: res.visualId || null,
    effectiveType: 3,
    backend: 'ls_monitor',
    method: 'monitor',
    windowParam: null,
    matchedLive: true,
    sourceWidth:
      (monitorParam.rect && Number(monitorParam.rect.width)) ||
      Number(effectiveMonitorLayer.sourceWidth) ||
      canvasW,
    sourceHeight:
      (monitorParam.rect && Number(monitorParam.rect.height)) ||
      Number(effectiveMonitorLayer.sourceHeight) ||
      canvasH,
    uniAttr,
  };
}

async function refreshVisualClientCrop(entry, { waitForFrameMs = 0 } = {}) {
  if (!entry || !entry.visualId || !state.mediaSdkReady) return entry;
  const isClientWindowBackend =
    entry.backend === 'ls_game_client_wgc' || entry.backend === 'ls_window';
  const isGameHook = entry.backend === 'ls_game';

  if (!isClientWindowBackend && !isGameHook) {
    return entry;
  }

  let visualAttr = null;
  let isVisualReady = false;
  const deadline = Date.now() + Math.max(0, Number(waitForFrameMs) || 0);
  do {
    const [readyRes, attrRes] = await Promise.all([
      callMediaSdk('ls_visual.VisualIsReady', { visualId: entry.visualId }, 1200).catch(() => null),
      callMediaSdk('ls_visual.GetVisualUniAttr', { visualId: entry.visualId }, 1200).catch(
        () => null
      ),
    ]);
    if (attrRes && attrRes.visualUniAttr) {
      visualAttr = attrRes.visualUniAttr;
    }
    const rt = state.visualRuntimeState.get(entry.visualId);
    const hasReadySize = Boolean(
      visualAttr &&
        visualAttr.size &&
        Number(visualAttr.size.x) >= 16 &&
        Number(visualAttr.size.y) >= 16
    );
    isVisualReady = Boolean((readyRes && readyRes.isReady) || (rt && rt.ready));
    if (isVisualReady && hasReadySize) {
      break;
    }
    if (Date.now() >= deadline) break;
    await new Promise((r) => setTimeout(r, 60));
  } while (Date.now() <= deadline);

  const rt = state.visualRuntimeState.get(entry.visualId);
  const hwnd = String((entry.windowParam && entry.windowParam.hwnd) || '');
  const windowSize = (entry.windowParam && entry.windowParam.windowSize) || null;
  const baseArgs = {
    backend: entry.backend,
    customUniAttrApplied: Boolean(entry.customUniAttrApplied),
    isVisualReady,
    visualAttr,
    eventReadySize: (rt && rt.size) || null,
    eventTransformSize: (rt && rt.visualSize) || null,
    windowSize,
    previousClientCrop: entry.clientCrop || null,
    previousFrameKey: entry.lastCropFrameKey || '',
    hwnd,
    captureType: rt && rt.captureType !== undefined ? rt.captureType : null,
    fallbackSourceWidth: entry.sourceWidth || 0,
    fallbackSourceHeight: entry.sourceHeight || 0,
  };

  let resolved = resolveVisualClientCropState(baseArgs);
  if (resolved.needsWin32Query && hwnd) {
    const bypassCache = Boolean(
      entry.lastCropFrameKey && entry.lastCropFrameKey !== resolved.frameKey
    );
    const win32Crop = await queryWin32WindowClientCrop(
      hwnd,
      resolved.capturedWidth,
      resolved.capturedHeight,
      bypassCache
    );
    resolved = resolveVisualClientCropState({
      ...baseArgs,
      win32Crop,
      win32Queried: true,
    });
  }

  entry.clientCrop = resolved.clientCrop;
  entry.lastCropFrameKey = resolved.frameKey;
  if (resolved.sourceWidth > 0) {
    entry.sourceWidth = resolved.sourceWidth;
  }
  if (resolved.sourceHeight > 0) {
    entry.sourceHeight = resolved.sourceHeight;
  }

  return entry;
}

async function ensureHeadlessSharedTextureSurface(width, height) {
  if (!state.mediaSdkReady) return false;

  await callMediaSdk('ls_layout.SetDisplay', {
    videoModelId: 0,
    showView: true,
  }).catch(() => {});

  const prevResp = await callMediaSdk('ls_layout.GetPreviewIdFromVideoModel', {
    videoModelId: 0,
  }).catch(() => null);

  const previewIdNum =
    prevResp && Array.isArray(prevResp.previewIds) && prevResp.previewIds.length > 0
      ? Number(prevResp.previewIds[0]) || 0
      : state.stPreviewId || 0;

  if (!state.stConnected || previewIdNum <= 0) {
    return false;
  }

  if (
    state.stPreviewId === previewIdNum &&
    state.stTextureWidth === width &&
    state.stTextureHeight === height &&
    state.stTextureId
  ) {
    await callMediaSdk('ls_config.EnablePreview', { enable: true }).catch(() => {});
    return true;
  }

  const rc = loadMediaSdkAddon();
  const textureId = `texture_${process.pid}_${++state.stTextureSeq}`;
  if (stPendingConfirm) {
    clearTimeout(stPendingConfirm.timer);
    stPendingConfirm.resolve({ ok: false, stage: 'superseded' });
    stPendingConfirm = null;
  }

  const confirmPromise = new Promise((resolve) => {
    const timer = setTimeout(() => {
      if (stPendingConfirm && stPendingConfirm.textureId === textureId) {
        stPendingConfirm = null;
      }
      resolve({ ok: false, stage: 'timeout' });
    }, 2500);
    stPendingConfirm = { textureId, resolve, timer };
  });

  try {
    rc.NativeBridgeSendMessage(
      JSON.stringify({
        displayId: 'headless_display_0',
        contentType: 'createTextureReq',
        content: {
          type: 'createTextureReq',
          textureId,
          previewId: previewIdNum,
          width,
          height,
        },
      })
    );
  } catch {
    if (stPendingConfirm && stPendingConfirm.textureId === textureId) {
      clearTimeout(stPendingConfirm.timer);
      stPendingConfirm = null;
    }
    return false;
  }

  const confirmed = await confirmPromise;
  if (confirmed && confirmed.ok) {
    state.stPreviewId = previewIdNum;
    state.stTextureWidth = width;
    state.stTextureHeight = height;
    await callMediaSdk('ls_config.EnablePreview', { enable: true }).catch(() => {});
    return true;
  }
  return false;
}

async function applyLayoutCanvasViewport(width, height) {
  if (!state.activeCanvasId || !state.usingLayoutScene) return;
  const layoutCanvasInfo = {
    sceneInfo: { layoutMode: state.activeLayoutMode, sceneId: state.activeSceneId },
    canvasId: state.activeCanvasId,
  };
  await callMediaSdk('ls_layout.UpdateCanvasLayout', {
    canvasInfo: layoutCanvasInfo,
    viewRect: { left: 0, top: 0, width, height },
    layoutViewRect: { left: 0, top: 0, width, height },
    outputSize: { x: width, y: height },
  });
  await ensureHeadlessSharedTextureSurface(width, height);
  state.lastLayoutWidth = width;
  state.lastLayoutHeight = height;
}

async function ensureCanvasReady(width, height, fps, layoutMode) {
  if (
    !state.mixParamApplied ||
    state.canvasWidth !== width ||
    state.canvasHeight !== height ||
    state.canvasFps !== fps
  ) {
    state.canvasWidth = width;
    state.canvasHeight = height;
    state.canvasFps = fps;
    state.mixParamApplied = true;
    await callMediaSdk('ls_layout.SetMixParameter', {
      videoModelId: 0,
      videoMix: {
        outputSize: { x: width, y: height },
        colorConfig: { colorRange: 1, colorSpace: 1 }, // VIDEO_RANGE_PARTIAL (1), COLOR_SPACE_BT709 (1)
        fps,
        pixelFormat: 3, // PIXEL_FORMAT_NV12
        focusNv12: false,
      },
    }).catch(() => {});
  }

  if (
    state.activeCanvasId &&
    state.usingLayoutScene &&
    state.activeLayoutMode !== layoutMode
  ) {
    await flushAllDeferredTransitionScenes();
    const existingVisuals = Array.from(state.visualLayerMap.values())
      .map((v) => v.visualId)
      .filter(Boolean);
    if (existingVisuals.length > 0) {
      await callMediaSdk('ls_canvas.RemoveLayers', {
        canvasId: state.activeCanvasId,
        layerIds: existingVisuals,
      }).catch(() => {});
      await callMediaSdk('ls_visual.Remove', {
        visualIds: existingVisuals,
      }).catch(() => {});
    }
    state.visualLayerMap.clear();
    state.activeVisualIds = [];
    state.activeCanvasId = null;
    state.activeClientSceneId = '';
    state.lastLayoutWidth = 0;
    state.lastLayoutHeight = 0;
  }

  const canvasInfo = {
    videoModel: 0,
    viewRect: { left: 0, top: 0, width, height },
    layoutViewRect: { left: 0, top: 0, width, height },
    outputSize: { x: width, y: height },
    fps,
    bkColor: 0,
    previewId: 0,
  };

  if (!state.activeCanvasId) {
    const desiredSceneId = layoutMode === 1 ? 'obs_scene_portrait' : 'obs_scene_main';
    state.activeSceneId = desiredSceneId;
    const sceneInfo = { layoutMode, sceneId: desiredSceneId };
    try {
      await callMediaSdk('ls_layout.SwitchMode', { layoutMode }).catch(() => {});
      const sc = await callMediaSdk('ls_layout.CreateScene', { sceneInfo });
      if (sc && Array.isArray(sc.canvasIds) && sc.canvasIds.length > 0) {
        if (sc.sceneId) {
          state.activeSceneId = String(sc.sceneId);
        }
        state.activeCanvasId = sc.canvasIds[0];
        state.activeLayoutMode = layoutMode;
        state.usingLayoutScene = true;
        await callMediaSdk('ls_layout.SwitchScene', {
          sceneInfo: { layoutMode, sceneId: state.activeSceneId },
        }).catch(() => {});
        await applyLayoutCanvasViewport(width, height);
      }
    } catch {}

    if (!state.activeCanvasId) {
      const created = await callMediaSdk('ls_canvas.CreateCanvas', { canvasInfo });
      state.activeCanvasId = created.canvasId || null;
      state.usingLayoutScene = false;
      if (state.activeCanvasId) {
        await callMediaSdk('ls_canvas.Select', {
          canvasId: state.activeCanvasId,
          videoModel: 0,
        }).catch(() => {});
      }
    }
  } else if (state.usingLayoutScene) {
    if (state.lastLayoutWidth !== width || state.lastLayoutHeight !== height) {
      await applyLayoutCanvasViewport(width, height).catch(() => {});
    }
  } else {
    await callMediaSdk('ls_canvas.SetCanvasInfo', {
      canvasId: state.activeCanvasId,
      canvasInfo,
    }).catch(() => {});
  }
}

async function cleanupDeferredTransitionScene(oldCanvasId) {
  const key = String(oldCanvasId || '');
  const entry = state.pendingTransitionCleanups.get(key);
  if (!entry) return;
  state.pendingTransitionCleanups.delete(key);
  if (entry.timer) {
    clearTimeout(entry.timer);
  }
  const visualIds = [];
  for (const [clientId, vEntry] of entry.visualEntries || []) {
    clearGameFallbackTimer(clientId);
    clearVisualResyncTimer(vEntry.visualId);
    await destroyEntryVisualFilters(vEntry).catch(() => {});
    state.visualRuntimeState.delete(vEntry.visualId);
    if (vEntry.visualId) {
      visualIds.push(vEntry.visualId);
    }
  }
  if (visualIds.length > 0 && entry.canvasId) {
    await callMediaSdk('ls_canvas.RemoveLayers', {
      canvasId: entry.canvasId,
      layerIds: visualIds,
    }).catch(() => {});
    await callMediaSdk('ls_visual.Remove', {
      visualIds,
    }).catch(() => {});
  }
  if (entry.filterId && entry.canvasId) {
    await callMediaSdk('ls_canvas.RemoveFilter', {
      canvasId: entry.canvasId,
      filterId: entry.filterId,
    }).catch(() => {});
  }
  if (entry.sceneId) {
    await callMediaSdk('ls_layout.RemoveScene', {
      sceneInfos: [{ layoutMode: entry.layoutMode, sceneId: entry.sceneId }],
    }).catch(() => {});
  }
}

async function flushAllDeferredTransitionScenes() {
  const keys = Array.from(state.pendingTransitionCleanups.keys());
  for (const key of keys) {
    await cleanupDeferredTransitionScene(key).catch(() => {});
  }
}

async function ensureCanvasTransitionFilter(transitionParams, canvasIds = []) {
  const payload = buildCanvasTransitionFilterPayload(transitionParams || {});
  if (!payload) {
    if (state.activeCanvasTransitionFilterId) {
      for (const cid of canvasIds.filter(Boolean)) {
        await callMediaSdk('ls_canvas.RemoveFilter', {
          canvasId: cid,
          filterId: state.activeCanvasTransitionFilterId,
        }).catch(() => {});
      }
      await callMediaSdk('ls_canvasfilter.Remove', {
        filterId: state.activeCanvasTransitionFilterId,
      }).catch(() => {});
      state.activeCanvasTransitionFilterId = null;
      state.activeCanvasTransitionType = 0;
      state.activeCanvasTransitionKey = '';
    }
    return null;
  }

  const nextType = Number(payload.canvasFilter?.transitionFilter?.transitionType) || 0;
  const nextKey = JSON.stringify(payload);
  let filterId = state.activeCanvasTransitionFilterId;

  if (filterId && state.activeCanvasTransitionType === nextType) {
    if (state.activeCanvasTransitionKey !== nextKey) {
      await callMediaSdk('ls_canvasfilter.SetCanvasFilter', {
        filterId,
        canvasFilter: payload.canvasFilter,
      }).catch(() => {});
      state.activeCanvasTransitionKey = nextKey;
    }
  } else {
    if (filterId) {
      if (state.activeCanvasId) {
        await callMediaSdk('ls_canvas.RemoveFilter', {
          canvasId: state.activeCanvasId,
          filterId,
        }).catch(() => {});
      }
      await callMediaSdk('ls_canvasfilter.Remove', { filterId }).catch(() => {});
      state.activeCanvasTransitionFilterId = null;
    }
    const created = await callMediaSdk('ls_canvasfilter.Create', payload).catch(() => null);
    if (created && created.filterId) {
      filterId = String(created.filterId);
      state.activeCanvasTransitionFilterId = filterId;
      state.activeCanvasTransitionType = nextType;
      state.activeCanvasTransitionKey = nextKey;
    } else {
      return null;
    }
  }

  for (const cid of canvasIds.filter(Boolean)) {
    await callMediaSdk('ls_canvas.AddFilter', {
      canvasId: cid,
      filterId,
    }).catch(() => {});
  }
  return filterId;
}

async function takeMediaSdkSnapshot({
  targetType = 2,
  targetId,
  outputFilePath,
  format = 1,
  outputWidth,
  outputHeight,
  jpegQuality = 92,
  timeoutMs = 2500,
}) {
  if (!state.mediaSdkReady || !targetId) {
    return { ok: false, reason: 'no_canvas' };
  }

  const reqId = `snap_${++state.snapshotCounter}_${Date.now()}`;
  const ext = format === 2 ? '.png' : '.jpg';
  const tmpPath = `${outputFilePath}.${reqId}${ext}`;

  try {
    if (fs.existsSync(tmpPath)) fs.unlinkSync(tmpPath);
  } catch {}

  let clearWaitTimer = () => {};
  const completionPromise = new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      pendingSnapshots.delete(reqId);
      reject(new Error(`Snapshot ${reqId} timed out after ${timeoutMs}ms`));
    }, timeoutMs + 800);
    clearWaitTimer = () => clearTimeout(timer);
    pendingSnapshots.set(reqId, { resolve, reject, timer });
  });

  try {
    const createResp = await callMediaSdk(
      'ls_snapshot.CreateSnapshot',
      {
        requestId: reqId,
        targetType,
        targetId: String(targetId),
        filterStage: 2, // FILTER_STAGE_POST_FILTER
        outputFilePath: tmpPath,
        format, // 1 = IMAGE_FORMAT_JPEG, 2 = IMAGE_FORMAT_PNG
        outputWidth: Math.max(16, Math.round(Number(outputWidth) || state.canvasWidth || 1920)),
        outputHeight: Math.max(16, Math.round(Number(outputHeight) || state.canvasHeight || 1080)),
        jpegQuality: Math.max(1, Math.min(100, Math.round(Number(jpegQuality) || 92))),
        timeoutMs,
        notifyFrameCaptured: false,
      },
      timeoutMs + 1000
    );

    if (createResp && createResp.accepted) {
      const doneEvt = await completionPromise;
      if (
        doneEvt &&
        Number(doneEvt.result) === 1 &&
        fs.existsSync(tmpPath) &&
        fs.statSync(tmpPath).size > 128
      ) {
        try {
          fs.renameSync(tmpPath, outputFilePath);
        } catch {
          fs.copyFileSync(tmpPath, outputFilePath);
          try {
            fs.unlinkSync(tmpPath);
          } catch {}
        }
        return {
          ok: true,
          path: outputFilePath,
          width: Number(doneEvt.width) || outputWidth,
          height: Number(doneEvt.height) || outputHeight,
          method: 'CreateSnapshot',
        };
      }
    } else {
      clearWaitTimer();
      pendingSnapshots.delete(reqId);
    }
  } catch {
    clearWaitTimer();
    pendingSnapshots.delete(reqId);
  } finally {
    try {
      if (fs.existsSync(tmpPath)) fs.unlinkSync(tmpPath);
    } catch {}
  }

  // Fallback to ls_layout.CanvasToImage when targeting a full canvas
  if (targetType === 2 && state.activeCanvasId) {
    try {
      if (fs.existsSync(outputFilePath)) fs.unlinkSync(outputFilePath);
    } catch {}
    try {
      await callMediaSdk(
        'ls_layout.CanvasToImage',
        {
          canvasId: String(state.activeCanvasId),
          filePath: outputFilePath,
          fileFormat: format === 2 ? 2 : 1,
        },
        2000
      );
      if (fs.existsSync(outputFilePath) && fs.statSync(outputFilePath).size > 128) {
        const reqW = Math.max(16, Math.round(Number(outputWidth) || state.canvasWidth || 1920));
        const reqH = Math.max(16, Math.round(Number(outputHeight) || state.canvasHeight || 1080));
        let finalW = state.canvasWidth;
        let finalH = state.canvasHeight;
        if (
          (reqW < state.canvasWidth || reqH < state.canvasHeight) &&
          electron.nativeImage &&
          typeof electron.nativeImage.createFromPath === 'function'
        ) {
          try {
            const decoded = electron.nativeImage.createFromPath(outputFilePath);
            const sz = decoded.getSize();
            if (sz && sz.width > 0 && sz.height > 0 && (reqW < sz.width || reqH < sz.height)) {
              const resized = decoded.resize({ width: reqW, height: reqH, quality: 'better' });
              const encodedBuf =
                format === 2
                  ? resized.toPNG()
                  : resized.toJPEG(Math.max(1, Math.min(100, Math.round(Number(jpegQuality) || 92))));
              fs.writeFileSync(outputFilePath, encodedBuf);
              finalW = reqW;
              finalH = reqH;
            } else if (sz && sz.width > 0 && sz.height > 0) {
              finalW = sz.width;
              finalH = sz.height;
            }
          } catch {}
        }
        return {
          ok: true,
          path: outputFilePath,
          width: finalW,
          height: finalH,
          method: 'CanvasToImage',
        };
      }
    } catch {}
  }

  return { ok: false, reason: 'snapshot_unavailable' };
}

async function fallbackSingleGameVisualToWindowClientWgc(clientId, entry) {
  if (
    !state.mediaSdkReady ||
    !state.activeCanvasId ||
    !entry ||
    entry.backend !== 'ls_game' ||
    !entry.matchedLive ||
    !entry.windowParam
  ) {
    return false;
  }

  const current = state.visualLayerMap.get(clientId);
  if (
    !current ||
    current.visualId !== entry.visualId ||
    current.backend !== 'ls_game' ||
    current.fallbackInFlight
  ) {
    return false;
  }

  current.fallbackInFlight = true;
  try {
    const [tex, readyRes] = await Promise.all([
      callMediaSdk('ls_visual.CheckVisualTexture', { visualId: entry.visualId }, 1500).catch(
        () => null
      ),
      callMediaSdk('ls_visual.VisualIsReady', { visualId: entry.visualId }, 1500).catch(() => null),
    ]);
    if ((tex && tex.textureReady) || (readyRes && readyRes.isReady)) {
      return false;
    }

    // Game hook produced no frames for a live window; swap in-place to client-area WGC window capture
    const created = await createClientAreaWindowVisual(
      entry.layer || {},
      entry.windowParam,
      state.canvasWidth,
      state.canvasHeight,
      state.canvasFps
    ).catch(() => null);

    if (!created || !created.visualId) {
      return false;
    }

    const oldVisualId = entry.visualId;
    const newVisualId = created.visualId;
    // Re-verify the layer was not removed or replaced while we were creating the fallback visual
    const latest = state.visualLayerMap.get(clientId);
    if (!latest || latest.visualId !== oldVisualId) {
      await callMediaSdk('ls_visual.Remove', { visualIds: [newVisualId] }).catch(() => {});
      return false;
    }

    const layoutCanvasInfo = {
      sceneInfo: { layoutMode: state.activeLayoutMode, sceneId: state.activeSceneId },
      canvasId: state.activeCanvasId,
    };

    if (state.usingLayoutScene) {
      await callMediaSdk('ls_layout.AddVisuals', {
        canvasInfo: layoutCanvasInfo,
        visualIds: [newVisualId],
      }).catch(async () => {
        await callMediaSdk('ls_canvas.AddLayers', {
          canvasId: state.activeCanvasId,
          layerIds: [newVisualId],
        }).catch(() => {});
      });
    } else {
      await callMediaSdk('ls_canvas.AddLayers', {
        canvasId: state.activeCanvasId,
        layerIds: [newVisualId],
      }).catch(() => {});
    }

    entry.visualId = newVisualId;
    entry.effectiveType = created.effectiveType;
    entry.backend = created.backend;
    entry.method = created.method;
    entry.clientCrop = null;
    entry.lastCropFrameKey = '';
    entry.customUniAttrApplied = false;

    await refreshVisualClientCrop(entry, { waitForFrameMs: 420 }).catch(() => {});

    const finalUniAttr = buildVisualUniAttrForEntry(
      entry,
      entry.layer || {},
      state.canvasWidth,
      state.canvasHeight,
      state.canvasFps
    );

    await callMediaSdk('ls_visual.SetVisualUniAttr', {
      visualId: newVisualId,
      visualUniAttr: finalUniAttr,
    })
      .then(() => {
        recordAppliedVisualUniAttr(entry, finalUniAttr);
      })
      .catch(() => {});

    clearVisualResyncTimer(oldVisualId);

    await callMediaSdk('ls_canvas.RemoveLayers', {
      canvasId: state.activeCanvasId,
      layerIds: [oldVisualId],
    }).catch(() => {});
    await callMediaSdk('ls_visual.Remove', {
      visualIds: [oldVisualId],
    }).catch(() => {});

    clearGameFallbackTimer(clientId);
    state.visualRuntimeState.delete(oldVisualId);
    state.visualLayerMap.set(clientId, entry);
    state.activeVisualIds = state.activeVisualIds.map((id) =>
      id === oldVisualId ? newVisualId : id
    );

    if (state.activeVisualIds.length > 1 && state.usingLayoutScene) {
      await callMediaSdk('ls_layout.ResetOrder', {
        canvasInfo: layoutCanvasInfo,
        visualIds: state.activeVisualIds,
      }).catch(() => {});
    }

    sendEvent('mediasdk.layerUpdated', {
      id: clientId,
      sourceWidth: Number(entry.sourceWidth) || state.canvasWidth,
      sourceHeight: Number(entry.sourceHeight) || state.canvasHeight,
      method: entry.method || 'window_wgc_client',
    });
    return true;
  } finally {
    current.fallbackInFlight = false;
  }
}

async function destroyEntryVisualFilters(entry) {
  if (!entry || !entry.filterMap || entry.filterMap.size === 0) return;
  for (const f of entry.filterMap.values()) {
    if (entry.visualId && f.sdkFilterId) {
      await callMediaSdk('ls_visual.RemoveFilter', {
        visualId: entry.visualId,
        filterId: f.sdkFilterId,
      }).catch(() => {});
    }
    if (f.sdkFilterId) {
      await callMediaSdk('ls_visualfilter.Remove', {
        filterId: f.sdkFilterId,
      }).catch(() => {});
    }
  }
  entry.filterMap.clear();
}

async function syncVisualFiltersForEntry(entry, rawFilters) {
  if (!entry || !entry.visualId || !state.mediaSdkReady) return;
  if (!entry.filterMap) {
    entry.filterMap = new Map();
  }
  const desiredList = Array.isArray(rawFilters) ? rawFilters : [];
  const desiredIds = new Set();

  for (const spec of desiredList) {
    if (!spec || typeof spec !== 'object') continue;
    const fid = String(spec.id || '').trim();
    if (!fid) continue;
    const built = buildVisualFilterPayload(spec);
    if (!built) continue;
    desiredIds.add(fid);
    const payloadSig = JSON.stringify(built);
    const prev = entry.filterMap.get(fid);

    if (prev && prev.filterType !== built.filterType) {
      await callMediaSdk('ls_visual.RemoveFilter', {
        visualId: entry.visualId,
        filterId: prev.sdkFilterId,
      }).catch(() => {});
      await callMediaSdk('ls_visualfilter.Remove', {
        filterId: prev.sdkFilterId,
      }).catch(() => {});
      entry.filterMap.delete(fid);
    }

    const active = entry.filterMap.get(fid);
    if (!active) {
      try {
        const created = await callMediaSdk('ls_visualfilter.Create', {
          filterType: built.filterType,
          visualFilter: built.visualFilter,
        });
        if (created && created.filterId) {
          await callMediaSdk('ls_visual.AddFilter', {
            visualId: entry.visualId,
            filterId: created.filterId,
          }).catch(() => {});
          entry.filterMap.set(fid, {
            sdkFilterId: created.filterId,
            filterType: built.filterType,
            signature: payloadSig,
          });
        }
      } catch {}
    } else if (active.signature !== payloadSig) {
      await callMediaSdk('ls_visualfilter.SetVisualFilter', {
        filterId: active.sdkFilterId,
        visualFilter: built.visualFilter,
      }).catch(() => {});
      active.signature = payloadSig;
    }
  }

  for (const [fid, prev] of Array.from(entry.filterMap.entries())) {
    if (!desiredIds.has(fid)) {
      await callMediaSdk('ls_visual.RemoveFilter', {
        visualId: entry.visualId,
        filterId: prev.sdkFilterId,
      }).catch(() => {});
      await callMediaSdk('ls_visualfilter.Remove', {
        filterId: prev.sdkFilterId,
      }).catch(() => {});
      entry.filterMap.delete(fid);
    }
  }
}

function scheduleGameHookFallback(clientId, visualId) {
  clearGameFallbackTimer(clientId);
  const timer = setTimeout(() => {
    state.gameFallbackTimers.delete(clientId);
    const entry = state.visualLayerMap.get(clientId);
    if (!entry || entry.visualId !== visualId || entry.backend !== 'ls_game') {
      return;
    }
    fallbackSingleGameVisualToWindowClientWgc(clientId, entry).catch(() => {});
  }, GAME_HOOK_FALLBACK_TIMEOUT_MS);
  if (typeof timer.unref === 'function') timer.unref();
  state.gameFallbackTimers.set(clientId, timer);
}

async function fallbackStuckGameVisualsToWindowWgc() {
  if (!state.mediaSdkReady || !state.activeCanvasId) return false;
  let swappedAny = false;

  for (const [clientId, entry] of Array.from(state.visualLayerMap.entries())) {
    if (!entry || entry.backend !== 'ls_game' || !entry.matchedLive || !entry.windowParam) {
      continue;
    }
    const swapped = await fallbackSingleGameVisualToWindowClientWgc(clientId, entry);
    if (swapped) swappedAny = true;
  }

  return swappedAny;
}

async function waitForActiveVisualTextures(minWaitMs = 450, maxWaitMs = 900) {
  const sinceSync = state.lastSceneSyncAt > 0 ? Date.now() - state.lastSceneSyncAt : maxWaitMs;
  if (sinceSync < minWaitMs) {
    await new Promise((r) => setTimeout(r, minWaitMs - sinceSync));
  }
  if (!state.mediaSdkReady || state.activeVisualIds.length === 0) {
    return;
  }

  const deadline = Date.now() + Math.max(100, maxWaitMs - minWaitMs);
  while (Date.now() < deadline) {
    const checks = await Promise.all(
      state.activeVisualIds.map((visualId) =>
        callMediaSdk('ls_visual.CheckVisualTexture', { visualId }, 1000).catch(() => null)
      )
    );
    if (checks.some((c) => c && c.textureReady)) {
      break;
    }
    await new Promise((r) => setTimeout(r, 90));
  }

  const swapped = await fallbackStuckGameVisualsToWindowWgc();
  if (swapped) {
    await new Promise((r) => setTimeout(r, 450));
  }
}

// ---- RPC Method Table --------------------------------------------------------------------------

const rpcHandlers = {
  'bridge.ping': async () => ({
    pong: true,
    version: app.getVersion(),
    aid: TIKTOK_STUDIO_AID,
    ttnetReady: state.ttnetReady,
    metaSecReady: state.metaSecReady,
    mediaSdkReady: state.mediaSdkReady,
    previewEnabled: state.previewEnabled,
    pid: process.pid,
    mediaServerPid: state.mediaServerPid,
  }),

  'auth.getStatus': async () => buildAuthStatus(),

  'auth.logout': async () => {
    const cookies = await session.defaultSession.cookies.get({});
    for (const c of cookies) {
      const host = (c.domain || 'www.tiktok.com').replace(/^\./, '');
      await session.defaultSession.cookies
        .remove(`https://${host}${c.path || '/'}`, c.name)
        .catch(() => {});
    }
    state.recentPassportSetCookies = [];
    await session.defaultSession.cookies.flushStore().catch(() => {});
    return { loggedIn: false };
  },

  'auth.importCookies': async (params) => {
    const list = Array.isArray(params.cookies) ? params.cookies : [];
    let imported = 0;
    for (const c of list) {
      if (!c || !c.name || !c.value) continue;
      const domain = c.domain || '.tiktok.com';
      const cleanHost = domain.startsWith('.') ? domain.slice(1) : domain;
      const url = `https://${cleanHost}${c.path || '/'}`;
      await session.defaultSession.cookies
        .set({
          url,
          name: String(c.name),
          value: String(c.value),
          domain,
          path: c.path || '/',
          secure: c.secure !== false,
          sameSite: 'no_restriction',
          httpOnly: Boolean(c.httpOnly),
        })
        .catch(() => {});
      imported++;
    }
    await syncSessionCookiesAcrossDomains();
    return { imported };
  },

  'auth.getQrCode': async () => {
    state.recentPassportSetCookies = [];
    const clientSecret = generateClientSecret(8);
    const nextParam = encodeURIComponent('https://www.tiktok.com');

    const endpoints = [
      `https://api16-normal-c-alisg.tiktokv.com/passport/web/get_qrcode/?next=${nextParam}&service=${nextParam}`,
      `https://api.tiktokv.com/passport/web/get_qrcode/?next=${nextParam}&service=${nextParam}`,
      `https://www.tiktok.com/passport/web/get_qrcode/?next=${nextParam}`,
    ];

    let lastRes = null;
    for (const ep of endpoints) {
      try {
        const res = await ttFetchJson(ep, { skipDispatch: true });
        lastRes = res;
        const data = res && res.data;
        if (data && data.token && (data.qrcode_index_url || data.qrcode)) {
          const qrUrl = data.qrcode_index_url
            ? injectClientSecretIntoQrUrl(data.qrcode_index_url, clientSecret)
            : '';
          const rawQrcode = String(data.qrcode || '');
          const qrPngBase64 =
            rawQrcode && !rawQrcode.startsWith('http') ? rawQrcode : '';
          return {
            message: res.message || 'success',
            data: {
              ...data,
              token: String(data.token),
              clientSecret,
              qrcode_index_url: qrUrl,
              qrPngBase64,
            },
          };
        }
      } catch {}
    }
    return lastRes || { message: 'error', data: {} };
  },

  'auth.checkQrConnect': async (params) => {
    const token = encodeURIComponent(String(params.token || ''));
    const clientSecret = String(params.clientSecret || '');
    const nextParam = encodeURIComponent('https://www.tiktok.com');

    // Poll all 3 global regional Passport clusters concurrently (matching checkQRCodeStateAcrossDomains in main.041f3e00.js)
    const domainChecks = await Promise.all(
      QR_ASSURANCE_DOMAINS.map(async (domain) => {
        const paths = [
          `/passport/web/check_qrconnect/?token=${token}&next=${nextParam}&service=${nextParam}&multi_login=1`,
          `/passport/mobile/check_qrconnect/?token=${token}&service=${nextParam}&multi_login=1`,
        ];
        let bestForDomain = { domain, status: '', data: {}, setCookies: [] };
        for (const p of paths) {
          try {
            const { json, setCookies } = await ttFetchWithMeta(`https://${domain}${p}`, {
              skipDispatch: true,
            });
            const data = (json && json.data) || {};
            const st = String(data.status || '');
            if (qrStatusPriority(st) > qrStatusPriority(bestForDomain.status)) {
              bestForDomain = { domain, status: st, data, setCookies };
            }
            if (st === 'confirmed' || st === 'scanned') break;
          } catch {}
        }
        return bestForDomain;
      })
    );

    const exactSecretMatch = clientSecret
      ? domainChecks.find(
          (item) =>
            item.data &&
            item.data.client_secret === clientSecret &&
            qrStatusPriority(item.status) >= 4
        )
      : null;

    const winner =
      exactSecretMatch ||
      domainChecks.reduce((acc, cur) =>
        qrStatusPriority(cur.status) > qrStatusPriority(acc.status) ? cur : acc
      );

    if (winner.status === 'confirmed') {
      const extraCookies = [...(winner.setCookies || [])];

      // Follow redirect_url if provided by Passport to collect any additional web session cookies
      if (winner.data && typeof winner.data.redirect_url === 'string' && winner.data.redirect_url.startsWith('http')) {
        try {
          const redir = await ttFetchWithMeta(winner.data.redirect_url, { skipDispatch: true });
          if (Array.isArray(redir.setCookies)) {
            extraCookies.push(...redir.setCookies);
          }
        } catch {}
      }

      await syncSessionCookiesAcrossDomains(extraCookies);
      const auth = await buildAuthStatus();
      return {
        message: 'success',
        data: {
          ...winner.data,
          status: 'confirmed',
          domain: winner.domain,
        },
        auth,
      };
    }

    return {
      message: 'success',
      data: {
        ...(winner.data || {}),
        status: winner.status || 'new',
        domain: winner.domain,
      },
    };
  },

  'auth.openBrowserLogin': async () => {
    return new Promise((resolve) => {
      const win = new BrowserWindow({
        width: 480,
        height: 680,
        title: 'TikTok Account Login - TikTok Studio Lite',
        autoHideMenuBar: true,
        webPreferences: {
          nodeIntegration: false,
          contextIsolation: true,
        },
      });
      let finished = false;
      const checkInterval = setInterval(async () => {
        try {
          const cookies = await session.defaultSession.cookies.get({});
          const ok = cookies.some(
            (c) => c.name === 'sessionid' || c.name === 'sessionid_ss' || c.name === 'sid_tt'
          );
          if (ok && !finished) {
            finished = true;
            clearInterval(checkInterval);
            await syncSessionCookiesAcrossDomains();
            if (!win.isDestroyed()) win.destroy();
            resolve({ loggedIn: true });
          }
        } catch {}
      }, 1000);

      win.on('closed', () => {
        clearInterval(checkInterval);
        if (!finished) {
          finished = true;
          resolve({ loggedIn: false });
        }
      });
      win.loadURL('https://www.tiktok.com/login');
    });
  },

  'webcast.httpDnsSelect': async (params) => {
    const endpoint =
      params.endpointUrl || 'https://live-studio-httpdns.tiktokv.com/v1/select_node';
    return ttFetchJson(endpoint, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: String(params.requestJson || '{}'),
    });
  },

  'webcast.getLiveInfo': async () => {
    return ttFetchJson(`${state.webcastBaseUrl}/webcast/anchor/live_info/get/`);
  },

  'webcast.getCreateInfo': async () => {
    return ttFetchJson(`${state.webcastBaseUrl}/webcast/room/create_info/`);
  },

  // Exact port of module 763030 nv() in static/js/async/30186.09d686bd.js (/webcast/room/hashtag/list/)
  'webcast.getGameTags': async () => {
    await syncSessionCookiesAcrossDomains().catch(() => {});
    const hostCandidates = Array.from(
      new Set([state.webcastBaseUrl, 'https://webcast.tiktokv.com', state.regionalWebcastBaseUrl])
    ).filter(Boolean);

    let lastErr = null;
    for (const host of hostCandidates) {
      try {
        const resp = await ttFetchJson(`${host}/webcast/room/hashtag/list/`);
        if (resp && resp.status_code === 0 && resp.data) {
          state.webcastBaseUrl = host;
          return parseGameTagsResponse(resp);
        }
        if (resp && resp.status_code !== 0) {
          lastErr = new Error(
            (resp.data && (resp.data.prompts || resp.data.message)) ||
              `get hashtag list failed (status_code=${resp.status_code})`
          );
        }
      } catch (err) {
        lastErr = err;
      }
    }
    if (lastErr) {
      throw lastErr;
    }
    return { tags: [] };
  },

  // Exact port of getCreateRoomParams (H in 30186.09d686bd.js) + sr() (/webcast/room/create/ in 8504.a255e9e0.js)
  'webcast.createRoom': async (params) => {
    await syncSessionCookiesAcrossDomains().catch(() => {});

    const hostCandidates = Array.from(
      new Set(['https://webcast.tiktokv.com', state.webcastBaseUrl, state.regionalWebcastBaseUrl])
    );

    let createInfo = null;
    let activeHost = state.webcastBaseUrl || 'https://webcast.tiktokv.com';
    for (const host of hostCandidates) {
      try {
        const ci = await ttFetchJson(`${host}/webcast/room/create_info/`);
        if (ci && ci.status_code === 0 && ci.data) {
          createInfo = ci.data;
          activeHost = host;
          state.webcastBaseUrl = host;
          break;
        }
      } catch {}
    }

    const title = String(
      params.title || (createInfo && createInfo.title) || 'Live Streaming'
    ).trim();
    const coverUri = String(
      params.coverUri ||
        (createInfo && createInfo.cover && createInfo.cover.uri) ||
        ''
    );

    const { hashtagId, gameTagId } = buildCreateRoomTopicParams(params, createInfo);

    const form = new URLSearchParams();
    form.set('title', title || 'Live Streaming');
    form.set('live_studio', '1');
    form.set('gen_replay', 'true');
    form.set('chat_auth', '1');
    form.set('gift_auth', '1');
    form.set('age_restricted', '0');
    form.set('cover_uri', coverUri);
    form.set('close_room_when_close_stream', 'false');
    form.set('hashtag_id', hashtagId);
    form.set('game_tag_id', gameTagId);
    form.set('screenshot_cover_status', '1');
    form.set('multi_stream_scene', '0');
    form.set('chat_l2', '2');
    form.set('star_comment_switch', 'true');
    form.set('multi_stream_source', '1');
    form.set('open_commercial_content_toggle', 'false');
    form.set('commercial_content_promote_myself', 'false');
    form.set('commercial_content_promote_third_party', 'false');
    form.set('rtc_net_enabled', 'false');
    form.set('visible_scope_type', '0');

    const bodyStr = form.toString();
    let lastResp = null;
    for (const host of Array.from(new Set([activeHost, ...hostCandidates]))) {
      try {
        const resp = await ttFetchJson(`${host}/webcast/room/create/`, {
          method: 'POST',
          headers: { 'Content-Type': 'application/x-www-form-urlencoded; charset=UTF-8' },
          body: bodyStr,
        });
        lastResp = resp;
        if (resp && typeof resp.status_code === 'number') {
          state.webcastBaseUrl = host;
          return resp;
        }
      } catch (err) {
        lastResp = { status_code: -1, data: { message: String(err) } };
      }
    }
    return lastResp || { status_code: -1, data: { message: 'No response from Webcast server' } };
  },

  'webcast.pingAnchor': async (params) => {
    const form = new URLSearchParams();
    form.set('room_id', String(params.roomId || ''));
    form.set('status', String(params.status || 2));
    form.set('stream_id', String(params.streamId || ''));
    return ttFetchJson(`${state.webcastBaseUrl}/webcast/room/ping/anchor/`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/x-www-form-urlencoded; charset=UTF-8' },
      body: form.toString(),
    });
  },

  'webcast.finishRoom': async (params) => {
    liveIm.stop();
    const form = new URLSearchParams();
    form.set('room_id', String(params.roomId || ''));
    form.set('status', '4');
    return ttFetchJson(`${state.webcastBaseUrl}/webcast/room/ping/anchor/`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/x-www-form-urlencoded; charset=UTF-8' },
      body: form.toString(),
    });
  },

  'im.start': async (params) => {
    return liveIm.start(params && params.roomId);
  },

  'im.stop': async () => {
    liveIm.stop();
    return { ok: true };
  },

  'im.fetchAvatar': async (params) => {
    const rawPrimary = String((params && params.url) || '').trim();
    const rawFallbacks = Array.isArray(params && params.fallbackUrls) ? params.fallbackUrls : [];
    const candidateUrls = [];
    const seenCandidates = new Set();

    for (const raw of [rawPrimary, ...rawFallbacks]) {
      const u = String(raw || '').trim();
      if (!/^https:\/\//i.test(u) || u.length > 2048 || seenCandidates.has(u)) continue;
      try {
        const parsed = new URL(u);
        const host = parsed.hostname.toLowerCase();
        if (
          !host ||
          host === 'localhost' ||
          host.endsWith('.local') ||
          /^(127\.|10\.|192\.168\.|169\.254\.|0\.|\[::1\])/.test(host)
        ) {
          continue;
        }
        seenCandidates.add(u);
        candidateUrls.push(u);
        if (candidateUrls.length >= 4) break;
      } catch {}
    }

    if (candidateUrls.length === 0) {
      return { ok: false, error: 'invalid url' };
    }

    if (!state.avatarCache) {
      state.avatarCache = new Map();
    }
    for (const u of candidateUrls) {
      const cached = state.avatarCache.get(u);
      if (cached) {
        return { ok: true, pngBase64: cached };
      }
    }

    let lastErr = 'avatar fetch failed';
    for (const candidateUrl of candidateUrls) {
      try {
        let fetched = null;
        try {
          fetched = await fetchRawHttpsBinary(candidateUrl, 6000);
        } catch {
          fetched = null;
        }
        if (!fetched || fetched.status >= 400 || !fetched.bodyBuffer || fetched.bodyBuffer.length === 0) {
          try {
            fetched = await fetchRawCdnBinary(candidateUrl, 6000);
          } catch (netErr) {
            lastErr = netErr instanceof Error ? netErr.message : String(netErr);
            continue;
          }
        }
        const { bodyBuffer, status } = fetched || {};
        if (status >= 400 || !bodyBuffer || bodyBuffer.length === 0 || bodyBuffer.length > 2 * 1024 * 1024) {
          lastErr = `http ${status || 0}`;
          continue;
        }
        // Prefer Electron nativeImage (PNG/JPEG) to downscale to crisp 64x64 square PNG;
        // if CDN returned WebP (unsupported by Windows Electron nativeImage), forward raw bytes
        // so the Rust image crate (webp/jpeg/png) decodes and crops natively.
        let encodedBase64 = '';
        try {
          const img = nativeImage.createFromBuffer(bodyBuffer);
          if (img && !img.isEmpty()) {
            const sz = img.getSize();
            const side = Math.min(sz.width || 0, sz.height || 0);
            const cropped =
              side > 0 && sz.width !== sz.height
                ? img.crop({
                    x: Math.floor(((sz.width || side) - side) / 2),
                    y: Math.floor(((sz.height || side) - side) / 2),
                    width: side,
                    height: side,
                  })
                : img;
            const resized = cropped.resize({ width: 64, height: 64, quality: 'good' });
            const pngBuf = resized.toPNG();
            if (pngBuf && pngBuf.length > 0) {
              encodedBase64 = pngBuf.toString('base64');
            }
          }
        } catch {}

        if (!encodedBase64) {
          if (!isSupportedRawAvatarBuffer(bodyBuffer)) {
            lastErr = 'unsupported image';
            continue;
          }
          encodedBase64 = bodyBuffer.toString('base64');
        }

        if (state.avatarCache.size >= 160) {
          const oldestKey = state.avatarCache.keys().next().value;
          if (oldestKey) state.avatarCache.delete(oldestKey);
        }
        state.avatarCache.set(candidateUrl, encodedBase64);
        if (candidateUrls[0] && candidateUrls[0] !== candidateUrl) {
          state.avatarCache.set(candidateUrls[0], encodedBase64);
        }
        return { ok: true, pngBase64: encodedBase64 };
      } catch (err) {
        lastErr = err instanceof Error ? err.message : String(err);
      }
    }
    return { ok: false, error: lastErr };
  },

  // Exact port of TikTok LIVE Studio 1.41.2 static/js/36399.62a12b47.js (/webcast/room/chat/)
  'im.sendChat': async (params) => {
    const payload = buildRoomChatPayload({
      roomId: params && params.roomId,
      content: params && params.content,
    });
    const host = state.webcastBaseUrl || 'https://webcast.tiktokv.com';
    const resp = await ttFetchJson(`${host}/webcast/room/chat/`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json;charset=UTF-8' },
      body: JSON.stringify(payload),
    });
    const statusCode = Number(resp && resp.status_code);
    const ok = statusCode === 0;
    const msgId = String((resp && resp.data && (resp.data.msg_id || resp.data.id)) || '');
    const errMsg =
      (!ok &&
        String(
          (resp && resp.data && (resp.data.prompts || resp.data.message)) ||
            (resp && resp.message) ||
            `Failed to send chat (code ${Number.isFinite(statusCode) ? statusCode : -1})`
        )) ||
      '';
    return { ok, msgId, statusCode, error: errMsg };
  },

  // Exact port of TikTok LIVE Studio 1.41.2 modal.00e4f184.js & 28455.ec179f97.js
  // GET /webcast/boost/card/list/?ver=2
  'webcast.getBoostCards': async () => {
    await syncSessionCookiesAcrossDomains().catch(() => {});
    const hostCandidates = Array.from(
      new Set([state.webcastBaseUrl, 'https://webcast.tiktokv.com', state.regionalWebcastBaseUrl])
    ).filter(Boolean);
    const query = buildBoostCardListQuery();

    let lastResp = null;
    let lastErr = null;
    for (const host of hostCandidates) {
      try {
        const resp = await ttFetchJson(`${host}/webcast/boost/card/list/?${query}`);
        if (resp && resp.status_code === 0) {
          state.webcastBaseUrl = host;
          return normalizeBoostCardListResponse(resp);
        }
        if (resp && typeof resp.status_code === 'number') {
          lastResp = resp;
        }
      } catch (err) {
        lastErr = err;
      }
    }
    if (lastResp) {
      return normalizeBoostCardListResponse(lastResp);
    }
    return {
      ok: false,
      statusCode: -1,
      message: lastErr ? String(lastErr instanceof Error ? lastErr.message : lastErr) : 'No response from Webcast server',
      cards: [],
      total: 0,
    };
  },

  // Exact port of TikTok LIVE Studio 1.41.2 modal.00e4f184.js
  // POST /webcast/boost/card/consume/ (card_id, room_id; 1.41.2 does not call ack on consume)
  'webcast.consumeBoostCard': async (params = {}) => {
    const built = buildConsumeBoostCardPayload(params);
    if (!built.ok) {
      return {
        ok: false,
        statusCode: -1,
        message: built.error,
        taskId: built.taskId,
        endTime: 0,
      };
    }

    await syncSessionCookiesAcrossDomains().catch(() => {});
    const hostCandidates = Array.from(
      new Set([state.webcastBaseUrl, 'https://webcast.tiktokv.com', state.regionalWebcastBaseUrl])
    ).filter(Boolean);

    let lastErr = null;
    for (const host of hostCandidates) {
      try {
        const resp = await ttFetchJson(`${host}/webcast/boost/card/consume/`, {
          method: 'POST',
          headers: { 'Content-Type': 'application/x-www-form-urlencoded; charset=UTF-8' },
          body: built.body,
        });
        if (resp && typeof resp.status_code === 'number') {
          if (resp.status_code === 0) {
            state.webcastBaseUrl = host;
          }
          return normalizeConsumeBoostCardResponse(resp, built.taskId);
        }
      } catch (err) {
        lastErr = err;
      }
    }

    return {
      ok: false,
      statusCode: -1,
      message: lastErr ? String(lastErr instanceof Error ? lastErr.message : lastErr) : 'No response from Webcast server',
      taskId: built.taskId,
      endTime: 0,
    };
  },

  // Exact port of TikTok LIVE Studio 1.41.2 28455.ec179f97.js (module 615041),
  // liveChatFloat.32bc024a.js (module 615041), and modal.00e4f184.js
  // POST /webcast/boost/card/ack/ (room_id, ack_type)
  'webcast.ackBoostCard': async (params = {}) => {
    const built = buildAckBoostCardPayload(params);
    if (!built.ok) {
      return { ok: false, statusCode: -1 };
    }

    await syncSessionCookiesAcrossDomains().catch(() => {});
    const hostCandidates = Array.from(
      new Set([state.webcastBaseUrl, 'https://webcast.tiktokv.com', state.regionalWebcastBaseUrl])
    ).filter(Boolean);

    for (const host of hostCandidates) {
      try {
        const resp = await ttFetchJson(`${host}/webcast/boost/card/ack/`, {
          method: 'POST',
          headers: { 'Content-Type': 'application/x-www-form-urlencoded; charset=UTF-8' },
          body: built.body,
        });
        if (resp && typeof resp.status_code === 'number') {
          if (resp.status_code === 0) {
            state.webcastBaseUrl = host;
          }
          return normalizeAckBoostCardResponse(resp);
        }
      } catch {}
    }

    return { ok: false, statusCode: -1 };
  },

  // Exact port of TikTok LIVE Studio 1.41.2 28455.ec179f97.js (module 852927)
  // GET /webcast/boost/card/boosted_users/?room_id=<roomId>&need_points=true
  'webcast.getBoostedUsers': async (params = {}) => {
    const built = buildBoostedUsersQuery(params);
    if (!built.ok) {
      return { ok: false, statusCode: -1, boostedUsers: 0 };
    }

    const hostCandidates = Array.from(
      new Set([state.webcastBaseUrl, 'https://webcast.tiktokv.com', state.regionalWebcastBaseUrl])
    ).filter(Boolean);

    let lastResp = null;
    for (const host of hostCandidates) {
      try {
        const resp = await ttFetchJson(`${host}/webcast/boost/card/boosted_users/?${built.query}`);
        if (resp && resp.status_code === 0) {
          state.webcastBaseUrl = host;
          return normalizeBoostedUsersResponse(resp);
        }
        if (resp && typeof resp.status_code === 'number') {
          lastResp = resp;
        }
      } catch {}
    }

    if (lastResp) {
      return normalizeBoostedUsersResponse(lastResp);
    }
    return { ok: false, statusCode: -1, boostedUsers: 0 };
  },

  'mediasdk.init': async (params) => initMediaSdk(params),

  'mediasdk.listSources': async () => {
    await initMediaSdk();
    const [
      monitors,
      games,
      windows,
      cameras,
      encoders,
      mics,
      defIn,
      speakers,
      defOut,
      appAudiosRaw,
      appAudioSupportRes,
    ] = await Promise.all([
      callMediaSdk('ls_monitor.EnumMonitors', {}).catch(() => ({ monitorParam: [] })),
      callMediaSdk('ls_game.EnumGames', { showIcon: false }).catch(() => ({ gameParams: [] })),
      callMediaSdk('ls_window.EnumWindows', {
        includeMinimized: true,
        showIcon: false,
      }).catch(() => ({ windowParams: [] })),
      callMediaSdk('ls_camera.EnumInputs', {}).catch(() => ({ devices: [] })),
      enumerateMediaEncoders(),
      callMediaSdk('ls_audio.EnumCaptureAudio', {}).catch(() => null),
      callMediaSdk('ls_audio.GetDefaultInput', {}).catch(() => null),
      callMediaSdk('ls_audio.EnumRenderAudio', {}).catch(() => null),
      callMediaSdk('ls_audio.GetDefaultOutput', {}).catch(() => null),
      callMediaSdk('ls_audio.EnumAppAudio', {}).catch(() => ({ audioDevices: [] })),
      callMediaSdk('ls_audio.SystemSupportAppAudio', {}).catch(() => ({ support: false })),
    ]);

    const { audioEncoders, videoEncoders } = encoders;
    const defaultMicDevice = (defIn && defIn.audioDevice && defIn.audioDevice.id && defIn.audioDevice) || null;
    const defaultSpeakerDevice =
      (defOut && defOut.audioDevice && defOut.audioDevice.id && defOut.audioDevice) || null;

    let micList =
      mics && Array.isArray(mics.audioDevices) && mics.audioDevices.length > 0
        ? mics.audioDevices
        : defaultMicDevice
          ? [defaultMicDevice]
          : [];

    let speakerList =
      speakers && Array.isArray(speakers.audioDevices) && speakers.audioDevices.length > 0
        ? speakers.audioDevices
        : defaultSpeakerDevice
          ? [defaultSpeakerDevice]
          : [];

    const defaultMicId = defaultMicDevice ? String(defaultMicDevice.id) : '';
    const defaultSpeakerId = defaultSpeakerDevice ? String(defaultSpeakerDevice.id) : '';
    const appAudioSupported = Boolean(appAudioSupportRes && appAudioSupportRes.support);
    const appAudios = filterEnumeratedAppAudios(
      (appAudiosRaw && appAudiosRaw.audioDevices) || []
    );

    // Merge gameParams + windowParams so EVERY open and minimized game/window is detectable
    // in both Game Capture (games prioritized at top) and Window Capture, just like OBS Studio.
    const rawGames = (games && games.gameParams) || [];
    const rawWindows = (windows && windows.windowParams) || [];
    const gameList = mergeCaptureWindows(rawGames, rawWindows);
    const windowList = mergeCaptureWindows(rawWindows, rawGames);

    return {
      monitors: monitors.monitorParam || [],
      games: gameList,
      windows: windowList,
      cameras: cameras.devices || [],
      microphones: micList,
      speakers: speakerList,
      appAudios,
      defaultMicId,
      defaultSpeakerId,
      appAudioSupported,
      videoEncoders,
      audioEncoders,
      bridgePid: process.pid,
      mediaServerPid: state.mediaServerPid,
    };
  },

  // Full OBS Studio multi-layer scene + multi-channel audio mixer synchronizer
  'mediasdk.syncObsScene': async (params) => {
    const width = Number(params.width) || 1920;
    const height = Number(params.height) || 1080;
    const fps = Number(params.fps) || 60;
    const layoutMode = height > width ? 1 : 0;
    const previewEnabled = Boolean(params.previewEnabled);
    const desiredClientSceneId = params.sceneId ? String(params.sceneId) : '';
    if (params.transition && typeof params.transition === 'object') {
      state.activeTransitionConfig = { ...params.transition };
    }

    await initMediaSdk({ width, height, fps });
    elevateMediaProcessPriorities();
    await ensureCanvasReady(width, height, fps, layoutMode);

    state.previewEnabled = previewEnabled;
    await ensureHeadlessSharedTextureSurface(width, height);

    const desiredLayers = Array.isArray(params.layers) ? params.layers : [];
    const desiredIds = new Set(desiredLayers.map((l) => String(l.id)));
    const desiredAudios = Array.isArray(params.audioChannels) ? params.audioChannels : [];

    // Real MediaSDK dual-scene GPU transition when switching to a different scene with a non-Cut transition.
    // Verified against TikTok LIVE Studio 1.41.2 (8504.a255e9e0.js): attach CANVAS_FILTER_TRANSITION
    // to both outgoing & incoming canvases, populate incoming canvas, then call ls_layout.SwitchScene.
    let pendingSceneSwitchTransition = null;
    if (
      shouldUseMediaSdkSceneTransition({
        fromClientSceneId: state.activeClientSceneId,
        toClientSceneId: desiredClientSceneId,
        fromLayoutMode: state.activeLayoutMode,
        toLayoutMode: layoutMode,
        usingLayoutScene: state.usingLayoutScene,
        hasActiveCanvas: Boolean(state.activeCanvasId),
        transition: state.activeTransitionConfig,
      })
    ) {
      await flushAllDeferredTransitionScenes();
      const oldSceneId = state.activeSceneId;
      const oldCanvasId = state.activeCanvasId;
      const oldLayoutMode = state.activeLayoutMode;
      const nextSdkSceneId = `obs_scene_${layoutMode}_${++state.sceneSwitchSeq}`;
      const sc = await callMediaSdk('ls_layout.CreateScene', {
        sceneInfo: { layoutMode, sceneId: nextSdkSceneId },
      }).catch(() => null);
      if (sc && Array.isArray(sc.canvasIds) && sc.canvasIds.length > 0) {
        const newSceneId = sc.sceneId ? String(sc.sceneId) : nextSdkSceneId;
        const newCanvasId = sc.canvasIds[0];
        const filterId = await ensureCanvasTransitionFilter(state.activeTransitionConfig, [
          oldCanvasId,
          newCanvasId,
        ]);

        // Release exclusive hardware camera devices from outgoing scene if also needed in incoming scene
        const incomingCameraKeys = new Set(
          desiredLayers
            .filter((l) => String(l.kind || '').trim().toLowerCase() === 'camera')
            .map((l) => String(l.sourceKey || ''))
        );
        const retainedOldEntries = [];
        const releaseOldCameraIds = [];
        for (const [cid, entry] of state.visualLayerMap.entries()) {
          if (entry.kind === 'camera' && incomingCameraKeys.has(String(entry.layer?.sourceKey || ''))) {
            clearVisualResyncTimer(entry.visualId);
            await destroyEntryVisualFilters(entry).catch(() => {});
            releaseOldCameraIds.push(entry.visualId);
            state.visualRuntimeState.delete(entry.visualId);
          } else {
            retainedOldEntries.push([cid, entry]);
          }
        }
        if (releaseOldCameraIds.length > 0) {
          await callMediaSdk('ls_canvas.RemoveLayers', {
            canvasId: oldCanvasId,
            layerIds: releaseOldCameraIds,
          }).catch(() => {});
          await callMediaSdk('ls_visual.Remove', {
            visualIds: releaseOldCameraIds,
          }).catch(() => {});
        }

        state.activeSceneId = newSceneId;
        state.activeCanvasId = newCanvasId;
        state.activeLayoutMode = layoutMode;
        state.visualLayerMap = new Map();
        await applyLayoutCanvasViewport(width, height).catch(() => {});

        const durMs = Math.max(
          50,
          Math.min(5000, Math.round(Number(state.activeTransitionConfig?.durationMs) || 300))
        );
        pendingSceneSwitchTransition = {
          newSceneId,
          layoutMode,
          durMs,
          outgoing: {
            sceneId: oldSceneId,
            canvasId: oldCanvasId,
            layoutMode: oldLayoutMode,
            visualEntries: retainedOldEntries,
            filterId,
          },
        };
      }
    }

    // 1. Remove layers no longer in the active scene (only when updating the same canvas in-place)
    const toRemoveVisuals = [];
    for (const [clientId, entry] of state.visualLayerMap.entries()) {
      if (!desiredIds.has(clientId)) {
        clearGameFallbackTimer(clientId);
        clearVisualResyncTimer(entry.visualId);
        await destroyEntryVisualFilters(entry);
        toRemoveVisuals.push(entry.visualId);
        state.visualRuntimeState.delete(entry.visualId);
        state.visualLayerMap.delete(clientId);
      }
    }
    if (toRemoveVisuals.length > 0 && state.activeCanvasId) {
      await callMediaSdk('ls_canvas.RemoveLayers', {
        canvasId: state.activeCanvasId,
        layerIds: toRemoveVisuals,
      }).catch(() => {});
      await callMediaSdk('ls_visual.Remove', {
        visualIds: toRemoveVisuals,
      }).catch(() => {});
    }

    const needsMonitors = desiredLayers.some(
      (l) => String(l.kind || 'monitor').trim().toLowerCase() === 'monitor'
    );
    const hasAppAudio = desiredAudios.some(
      (a) => a && String(a.kind || '').trim().toLowerCase() === 'app'
    );
    const needsWindows =
      hasAppAudio ||
      desiredLayers.some((l) => {
        const k = String(l.kind || '').trim().toLowerCase();
        return k === 'window' || k === 'game';
      });
    const needsDefaultMic = desiredAudios.some((a) => {
      if (!a) return false;
      const k = String(a.kind || 'mic').trim().toLowerCase();
      return k !== 'speaker' && k !== 'app' && isDefaultAudioDeviceId(a.device && a.device.id);
    });
    const needsDefaultSpeaker = desiredAudios.some((a) => {
      if (!a) return false;
      const k = String(a.kind || 'mic').trim().toLowerCase();
      return k === 'speaker' && isDefaultAudioDeviceId(a.device && a.device.id);
    });

    const [
      enumMonResp,
      enumWinResp,
      enumGameResp,
      enumAppAudioResp,
      defInResp,
      defOutResp,
    ] = await Promise.all([
      needsMonitors
        ? callMediaSdk('ls_monitor.EnumMonitors', {}).catch(() => ({ monitorParam: [] }))
        : Promise.resolve({ monitorParam: [] }),
      needsWindows
        ? callMediaSdk('ls_window.EnumWindows', {
            includeMinimized: true,
            showIcon: false,
          }).catch(() => ({ windowParams: [] }))
        : Promise.resolve({ windowParams: [] }),
      needsWindows
        ? callMediaSdk('ls_game.EnumGames', { showIcon: false }).catch(() => ({ gameParams: [] }))
        : Promise.resolve({ gameParams: [] }),
      hasAppAudio
        ? callMediaSdk('ls_audio.EnumAppAudio', {}).catch(() => ({ audioDevices: [] }))
        : Promise.resolve({ audioDevices: [] }),
      needsDefaultMic
        ? callMediaSdk('ls_audio.GetDefaultInput', {}).catch(() => null)
        : Promise.resolve(null),
      needsDefaultSpeaker
        ? callMediaSdk('ls_audio.GetDefaultOutput', {}).catch(() => null)
        : Promise.resolve(null),
    ]);

    const liveWindowList =
      enumWinResp && Array.isArray(enumWinResp.windowParams) ? enumWinResp.windowParams : [];
    const liveGameList =
      enumGameResp && Array.isArray(enumGameResp.gameParams) ? enumGameResp.gameParams : [];

    const combinedWindows = [];
    const seenHwnds = new Set();
    for (const w of [...liveWindowList, ...liveGameList]) {
      if (!w) continue;
      const key = String(w.hwnd || '');
      if (key && seenHwnds.has(key)) continue;
      if (key) seenHwnds.add(key);
      combinedWindows.push(w);
    }
    const liveSources = {
      monitors: enumMonResp && Array.isArray(enumMonResp.monitorParam) ? enumMonResp.monitorParam : [],
      windows: combinedWindows,
    };

    // 2. Create or update each layer in Z-order (bottom to top)
    const orderedVisualIds = [];
    const newlyAddedVisuals = [];

    for (const layer of desiredLayers) {
      const clientId = String(layer.id);
      const normKind = String(layer.kind || 'monitor').trim().toLowerCase();
      const sig = JSON.stringify({
        kind: normKind,
        sourceKey: layer.sourceKey || '',
        imagePath: layer.imagePath || '',
        mediaPath: layer.mediaPath || '',
        mediaLoop: layer.mediaLoop !== false,
        mediaHardDecode: layer.mediaHardDecode !== false,
        mediaRestartOnActive: Boolean(layer.mediaRestartOnActive),
        showCursor: layer.showCursor !== false,
        forceWinrt: layer.forceWinrt !== false,
        forbidGameInject: Boolean(layer.forbidGameInject),
      });

      let existing = state.visualLayerMap.get(clientId);
      if (existing && existing.signature !== sig) {
        clearGameFallbackTimer(clientId);
        clearVisualResyncTimer(existing.visualId);
        await destroyEntryVisualFilters(existing);
        await callMediaSdk('ls_canvas.RemoveLayers', {
          canvasId: state.activeCanvasId,
          layerIds: [existing.visualId],
        }).catch(() => {});
        await callMediaSdk('ls_visual.Remove', {
          visualIds: [existing.visualId],
        }).catch(() => {});
        state.visualRuntimeState.delete(existing.visualId);
        state.visualLayerMap.delete(clientId);
        existing = null;
      }

      if (!existing) {
        try {
          const created = await createVisualForLayer(layer, width, height, fps, liveSources);
          if (created && created.visualId) {
            const entry = {
              visualId: created.visualId,
              kind: normKind,
              effectiveType: created.effectiveType,
              backend: created.backend,
              method: created.method || normKind,
              windowParam: created.windowParam,
              matchedLive: created.matchedLive,
              clientCrop: null,
              lastCropFrameKey: '',
              customUniAttrApplied: false,
              filterMap: new Map(),
              sourceWidth:
                Number(created.sourceWidth) ||
                Number(created.windowParam && created.windowParam.windowSize && created.windowParam.windowSize.x) ||
                Number(layer.sourceWidth) ||
                width,
              sourceHeight:
                Number(created.sourceHeight) ||
                Number(created.windowParam && created.windowParam.windowSize && created.windowParam.windowSize.y) ||
                Number(layer.sourceHeight) ||
                height,
              layer: { ...layer },
              signature: sig,
            };
            state.visualLayerMap.set(clientId, entry);
            orderedVisualIds.push(created.visualId);
            newlyAddedVisuals.push({
              clientId,
              entry,
              visualId: created.visualId,
            });
          }
        } catch (err) {
          sendEvent('bridge.warn', {
            stage: 'createVisual',
            layerId: clientId,
            message: String(err),
          });
        }
      } else {
        existing.layer = { ...layer };
        if (
          (existing.backend === 'ls_game_client_wgc' ||
            existing.backend === 'ls_window' ||
            existing.backend === 'ls_game') &&
          existing.matchedLive
        ) {
          const liveRefreshed = resolveLiveWindowParam(
            existing.windowParam || layer.payload || {},
            liveSources.windows || []
          );
          if (liveRefreshed.matchedLive) {
            existing.windowParam = liveRefreshed.windowParam;
          }
          await refreshVisualClientCrop(existing, { waitForFrameMs: 0 }).catch(() => {});
        }
        const uniAttr = buildVisualUniAttrForEntry(existing, layer, width, height, fps);
        orderedVisualIds.push(existing.visualId);
        await callMediaSdk('ls_visual.SetVisualUniAttr', {
          visualId: existing.visualId,
          visualUniAttr: uniAttr,
        })
          .then(() => {
            recordAppliedVisualUniAttr(existing, uniAttr);
          })
          .catch(() => {});
        await syncVisualFiltersForEntry(existing, layer.filters).catch(() => {});
      }
    }

    if (state.activeCanvasId) {
      const layoutCanvasInfo = {
        sceneInfo: { layoutMode: state.activeLayoutMode, sceneId: state.activeSceneId },
        canvasId: state.activeCanvasId,
      };
      if (newlyAddedVisuals.length > 0) {
        const newlyAddedVisualIds = newlyAddedVisuals.map((item) => item.visualId);
        if (state.usingLayoutScene) {
          await callMediaSdk('ls_layout.AddVisuals', {
            canvasInfo: layoutCanvasInfo,
            visualIds: newlyAddedVisualIds,
          }).catch(async () => {
            await callMediaSdk('ls_canvas.AddLayers', {
              canvasId: state.activeCanvasId,
              layerIds: newlyAddedVisualIds,
            }).catch(() => {});
          });
        } else {
          await callMediaSdk('ls_canvas.AddLayers', {
            canvasId: state.activeCanvasId,
            layerIds: newlyAddedVisualIds,
          }).catch(() => {});
        }

        // Wait briefly for newly added window/game sources to deliver their first frame and
        // native ApplyGameWindowClientClip insets BEFORE applying SetVisualUniAttr so we never
        // overwrite client-area clipping and can report exact client sourceWidth/sourceHeight.
        for (const added of newlyAddedVisuals) {
          const isWinOrGame =
            added.entry.backend === 'ls_game_client_wgc' ||
            added.entry.backend === 'ls_window' ||
            added.entry.backend === 'ls_game';
          if (isWinOrGame) {
            await refreshVisualClientCrop(added.entry, { waitForFrameMs: 420 }).catch(() => {});
          }
          const finalUniAttr = buildVisualUniAttrForEntry(
            added.entry,
            added.entry.layer,
            width,
            height,
            fps
          );
          await callMediaSdk('ls_visual.SetVisualUniAttr', {
            visualId: added.visualId,
            visualUniAttr: finalUniAttr,
          })
            .then(() => {
              recordAppliedVisualUniAttr(added.entry, finalUniAttr);
            })
            .catch(() => {});

          await syncVisualFiltersForEntry(added.entry, added.entry.layer.filters).catch(() => {});

          if (added.entry.backend === 'ls_game' && added.entry.matchedLive && added.entry.windowParam) {
            scheduleGameHookFallback(added.clientId, added.visualId);
          }
        }
      }

      if (orderedVisualIds.length > 1 && state.usingLayoutScene) {
        await callMediaSdk('ls_layout.ResetOrder', {
          canvasInfo: layoutCanvasInfo,
          visualIds: orderedVisualIds,
        }).catch(() => {});
      }
    }

    if (pendingSceneSwitchTransition) {
      const { newSceneId, layoutMode: switchMode, durMs, outgoing } = pendingSceneSwitchTransition;
      await callMediaSdk('ls_layout.SwitchScene', {
        sceneInfo: { layoutMode: switchMode, sceneId: newSceneId },
      }).catch(() => {});
      await applyLayoutCanvasViewport(width, height).catch(() => {});
      const oldCidKey = String(outgoing.canvasId || '');
      if (oldCidKey) {
        const timer = setTimeout(() => {
          cleanupDeferredTransitionScene(oldCidKey).catch(() => {});
        }, durMs + 500);
        state.pendingTransitionCleanups.set(oldCidKey, { ...outgoing, timer });
      }
    }
    if (desiredClientSceneId) {
      state.activeClientSceneId = desiredClientSceneId;
    }

    state.activeVisualIds = orderedVisualIds;
    state.lastSceneSyncAt = Date.now();

    const syncedLayers = desiredLayers
      .map((layer) => {
        const clientId = String(layer.id);
        const entry = state.visualLayerMap.get(clientId);
        if (!entry) return null;
        return {
          id: clientId,
          sourceWidth: Math.round(
            Number(entry.sourceWidth) || Number(layer.sourceWidth) || width
          ),
          sourceHeight: Math.round(
            Number(entry.sourceHeight) || Number(layer.sourceHeight) || height
          ),
          method: String(entry.method || entry.backend || entry.kind || 'unknown'),
        };
      })
      .filter(Boolean);

    // 3. Synchronize Audio Mixer channels
    // Matching TikTok LIVE Studio 1.41.2 uot (Lve) & Ove: at most one primary microphone uses
    // Lyrax (isLyrax: true) and receives ANS/AGC options; speaker loopback and app audio use
    // non-Lyrax WASAPI/APP sources without ANS/AGC fields to prevent LyraxEngine errors.
    const desiredAudioIds = new Set(desiredAudios.map((a) => String(a.id)));

    for (const [clientAid, entry] of state.audioChannelMap.entries()) {
      if (!desiredAudioIds.has(clientAid)) {
        await callMediaSdk('ls_audio.StopAudioCapture', { audioId: entry.audioId }).catch(() => {});
        await callMediaSdk('ls_audio.RemoveAudio', { audioId: entry.audioId }).catch(() => {});
        state.rawAudioPeaks.delete(entry.audioId);
        state.audioChannelMap.delete(clientAid);
      }
    }

    let fallbackMics = [];
    let fallbackSpeakers = [];
    if (needsDefaultMic && !(defInResp && defInResp.audioDevice && defInResp.audioDevice.id)) {
      const m = await callMediaSdk('ls_audio.EnumCaptureAudio', {}).catch(() => null);
      fallbackMics = (m && Array.isArray(m.audioDevices) && m.audioDevices) || [];
    }
    if (needsDefaultSpeaker && !(defOutResp && defOutResp.audioDevice && defOutResp.audioDevice.id)) {
      const s = await callMediaSdk('ls_audio.EnumRenderAudio', {}).catch(() => null);
      fallbackSpeakers = (s && Array.isArray(s.audioDevices) && s.audioDevices) || [];
    }

    const liveAudioDevices = {
      defaultInput: (defInResp && defInResp.audioDevice) || null,
      defaultOutput: (defOutResp && defOutResp.audioDevice) || null,
      microphones: fallbackMics,
      speakers: fallbackSpeakers,
    };
    const liveAppAudioList = filterEnumeratedAppAudios(
      (enumAppAudioResp && enumAppAudioResp.audioDevices) || []
    );

    const resolvedChannels = desiredAudios.map((ch) => {
      const clientAid = String(ch.id);
      const normKind = String(ch.kind || 'mic').trim().toLowerCase();
      if (normKind === 'app') {
        const res = resolveAppAudioTarget(ch, {
          appAudios: liveAppAudioList,
          windows: liveWindowList,
          games: liveGameList,
          isPidAlive: isProcessPidAlive,
        });
        return {
          ch,
          clientAid,
          normKind,
          resolved: res.resolved,
          usesDefault: false,
          deviceId: res.deviceId,
          device: res.device,
        };
      }
      const res = resolveAudioDeviceForChannel(ch, liveAudioDevices);
      return {
        ch,
        clientAid,
        normKind,
        resolved: res.resolved,
        usesDefault: res.usesDefault,
        deviceId: res.deviceId,
        device: res.device,
      };
    });

    const channelNeedsLyraxDsp = (ch) => {
      if (!ch || ch.isLyrax === false) return false;
      const { ansOption, agcOption } = normalizeAudioOptions(ch.ansOption, ch.agcOption);
      const aecOption = normalizeAecOption(ch.aecOption);
      return ansOption !== 0 || agcOption !== 1 || aecOption !== 0;
    };

    let lyraxOwnerClientId = null;
    for (const item of resolvedChannels) {
      if (
        !item.resolved ||
        item.normKind === 'speaker' ||
        item.normKind === 'app' ||
        !channelNeedsLyraxDsp(item.ch)
      ) {
        continue;
      }
      const existing = state.audioChannelMap.get(item.clientAid);
      if (
        existing &&
        existing.isLyrax &&
        existing.deviceId === item.deviceId &&
        existing.kind === item.normKind
      ) {
        lyraxOwnerClientId = item.clientAid;
        break;
      }
    }
    if (!lyraxOwnerClientId) {
      for (const item of resolvedChannels) {
        if (
          !item.resolved ||
          item.normKind === 'speaker' ||
          item.normKind === 'app' ||
          !channelNeedsLyraxDsp(item.ch)
        ) {
          continue;
        }
        lyraxOwnerClientId = item.clientAid;
        break;
      }
    }

    for (const item of resolvedChannels) {
      const { ch, clientAid, normKind, resolved, usesDefault, deviceId: devId, device: devObj } = item;

      let existing = state.audioChannelMap.get(clientAid);
      if (!resolved || !devId || !devObj) {
        if (existing) {
          await callMediaSdk('ls_audio.StopAudioCapture', { audioId: existing.audioId }).catch(
            () => {}
          );
          await callMediaSdk('ls_audio.RemoveAudio', { audioId: existing.audioId }).catch(() => {});
          state.rawAudioPeaks.delete(existing.audioId);
          state.audioChannelMap.delete(clientAid);
        }
        continue;
      }

      const wantLyrax = clientAid === lyraxOwnerClientId;

      if (
        existing &&
        (existing.deviceId !== devId ||
          existing.kind !== normKind ||
          Boolean(existing.isLyrax) !== wantLyrax)
      ) {
        await callMediaSdk('ls_audio.StopAudioCapture', { audioId: existing.audioId }).catch(
          () => {}
        );
        await callMediaSdk('ls_audio.RemoveAudio', { audioId: existing.audioId }).catch(() => {});
        state.rawAudioPeaks.delete(existing.audioId);
        state.audioChannelMap.delete(clientAid);
        existing = null;
      }

      const settingParam = buildAudioSettingParam(ch);
      const { ansOption, agcOption } = normalizeAudioOptions(ch.ansOption, ch.agcOption);
      const aecOption = normalizeAecOption(ch.aecOption);

      if (!existing) {
        let createdRes = null;
        let actualIsLyrax = false;
        if (normKind === 'app') {
          createdRes = await callMediaSdk('ls_audio.CreateAPPAudio', {
            audioUniAttr: {
              type: 2, // AUDIO_APP
              audioTrack: 1, // AUDIO_TRACK_0
              device: devObj,
              settingParam,
              captureParam: {},
            },
            excludePid: false,
          }).catch(() => null);
        } else {
          const inputType = normKind === 'speaker' ? 2 : 1;
          const baseWasReq = {
            audioUniAttr: {
              type: 1, // AUDIO_WAS
              audioTrack: 1, // AUDIO_TRACK_0
              device: devObj,
              settingParam,
              captureParam: {},
            },
            audioInputType: inputType,
            isLyrax: wantLyrax,
          };
          createdRes = await callMediaSdk('ls_audio.CreateWASAudio', baseWasReq).catch(() => null);
          if (createdRes && createdRes.audioId) {
            actualIsLyrax = wantLyrax;
          } else if (wantLyrax) {
            createdRes = await callMediaSdk('ls_audio.CreateWASAudio', {
              ...baseWasReq,
              isLyrax: false,
            }).catch(() => null);
            actualIsLyrax = false;
          }
        }

        if (createdRes && createdRes.audioId) {
          state.audioChannelMap.set(clientAid, {
            audioId: createdRes.audioId,
            kind: normKind,
            deviceId: devId,
            usesDefault,
            isLyrax: actualIsLyrax,
            lastChannel: ch,
          });
          await callMediaSdk('ls_audio.StartAudioCapture', {
            audioId: createdRes.audioId,
          }).catch(() => {});
          const uniAttrUpdate = actualIsLyrax
            ? { settingParam, ansOption, agcOption, aecOption }
            : { settingParam };
          await callMediaSdk('ls_audio.SetAudioUniAttr', {
            audioId: createdRes.audioId,
            audioUniAttr: uniAttrUpdate,
          }).catch(() => {});
        }
      } else {
        existing.lastChannel = ch;
        existing.usesDefault = usesDefault;
        const uniAttrUpdate = existing.isLyrax
          ? { settingParam, ansOption, agcOption, aecOption }
          : { settingParam };
        await callMediaSdk('ls_audio.SetAudioUniAttr', {
          audioId: existing.audioId,
          audioUniAttr: uniAttrUpdate,
        }).catch(() => {});
      }
    }

    state.activeAudioIds = Array.from(state.audioChannelMap.values()).map((v) => v.audioId);

    return {
      synced: true,
      canvasId: state.activeCanvasId,
      visualCount: orderedVisualIds.length,
      audioCount: state.activeAudioIds.length,
      layers: syncedLayers,
      bridgePid: process.pid,
      mediaServerPid: state.mediaServerPid,
    };
  },

  // Fast single-layer transform update for smooth OBS canvas drag/resize
  'mediasdk.updateLayerTransform': async (params) => {
    const clientId = String(params.id || '');
    const entry = state.visualLayerMap.get(clientId);
    if (!entry || !state.mediaSdkReady) {
      return { updated: false };
    }
    const nextLayer = params.layer || {};
    entry.layer = { ...(entry.layer || {}), ...nextLayer };
    const uniAttr = buildVisualUniAttrForEntry(
      entry,
      entry.layer,
      state.canvasWidth,
      state.canvasHeight,
      state.canvasFps
    );
    await callMediaSdk('ls_visual.SetVisualUniAttr', {
      visualId: entry.visualId,
      visualUniAttr: uniAttr,
    });
    recordAppliedVisualUniAttr(entry, uniAttr);
    return { updated: true, visualId: entry.visualId };
  },

  // Fast single audio fader / mute / ANS / AEC / balance / monitor update for OBS Audio Mixer
  'mediasdk.updateAudioChannel': async (params) => {
    const clientAid = String(params.id || '');
    const entry = state.audioChannelMap.get(clientAid);
    if (!entry || !state.mediaSdkReady) {
      return { updated: false };
    }
    const settingParam = buildAudioSettingParam(params);
    const { ansOption, agcOption } = normalizeAudioOptions(params.ansOption, params.agcOption);
    const aecOption = normalizeAecOption(params.aecOption);
    const audioUniAttr = entry.isLyrax
      ? { settingParam, ansOption, agcOption, aecOption }
      : { settingParam };

    await callMediaSdk('ls_audio.SetAudioUniAttr', {
      audioId: entry.audioId,
      audioUniAttr,
    });
    return { updated: true, audioId: entry.audioId };
  },

  // Real local file recording via MediaSDK STREAM_RECORD_FFMPEG (2) + START_RECORD (1)
  'mediasdk.startRecording': async (params = {}) => {
    await initMediaSdk();
    if (!state.activeCanvasId) {
      throw new Error('Add at least one visible source before recording');
    }
    if (state.activeRecordStreamId) {
      await callMediaSdk('ls_rtmp.StopStream', {
        streamIds: [String(state.activeRecordStreamId)],
        reason: 2, // STOP_NORMAL
      }).catch(() => {});
      state.activeRecordStreamId = null;
      state.isRecording = false;
    }

    const outDir = String(
      params.outputDir || path.join(os.homedir(), 'Videos', 'TikTok Studio Lite')
    ).trim();
    const rawExt = String(params.format || 'mp4').trim().toLowerCase();
    const ext = ['mp4', 'mkv', 'flv'].includes(rawExt) ? rawExt : 'mp4';
    fs.mkdirSync(outDir, { recursive: true });

    const now = new Date();
    const pad = (n) => String(n).padStart(2, '0');
    const stamp = `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}_${pad(
      now.getHours()
    )}-${pad(now.getMinutes())}-${pad(now.getSeconds())}`;
    const outputPath = String(params.outputPath || path.join(outDir, `recording_${stamp}.${ext}`));
    fs.mkdirSync(path.dirname(outputPath), { recursive: true });

    const [vEncResp, aEncResp] = await Promise.all([
      callMediaSdk('ls_layout.EnumVideoENC', {}).catch(() => ({ videoENCs: [] })),
      callMediaSdk('ls_layout.EnumAudioENC', {}).catch(() => ({ codecNames: [] })),
    ]);
    const availVideo = (vEncResp && Array.isArray(vEncResp.videoENCs) && vEncResp.videoENCs) || [];
    const availAudio = normalizeEnumeratedAudioEncoders(
      (aEncResp && Array.isArray(aEncResp.codecNames) && aEncResp.codecNames) || []
    );

    const built = buildRecordStreamConfig({
      streamId: `rec_${Date.now()}`,
      outputPath,
      width: Number(params.width) || state.canvasWidth || 1920,
      height: Number(params.height) || state.canvasHeight || 1080,
      bitrateKbps: Number(params.bitrateKbps) || 8000,
      audioBitrateKbps: Number(params.audioBitrateKbps) || 160,
      preferredVideoCodec: params.videoCodec || '',
      preferredAudioCodec: params.audioCodec || 'FDK_AAC',
      availableVideoEncoders: availVideo,
      availableAudioEncoders: availAudio,
    });

    await waitForActiveVisualTextures(300, 700).catch(() => {});
    await checkAllDynamicVisualsForSizeChanges({ forceRefresh: true }).catch(() => {});
    await callMediaSdk('ls_rtmp.StartStream', {
      streams: [built.streamConfig],
      reason: 1, // START_RECORD
    });

    state.activeRecordStreamId = built.streamConfig.streamId;
    state.activeRecordOutputPath = outputPath;
    state.isRecording = true;
    state.recordStartedAtMs = Date.now();

    return {
      started: true,
      streamId: built.streamConfig.streamId,
      outputPath,
      videoEncoder: built.resolvedVideo.codecName,
      audioEncoder: built.resolvedAudio.codecName,
    };
  },

  'mediasdk.stopRecording': async () => {
    const sid = String(state.activeRecordStreamId || '');
    const outputPath = state.activeRecordOutputPath || '';
    state.activeRecordStreamId = null;
    state.isRecording = false;
    state.recordStartedAtMs = 0;
    if (state.mediaSdkReady && sid) {
      await callMediaSdk('ls_rtmp.StopStream', {
        streamIds: [sid],
        reason: 2, // STOP_NORMAL
      }).catch(() => {});
    }
    return { stopped: true, outputPath };
  },

  'mediasdk.applySceneTransition': async (params = {}) => {
    state.activeTransitionConfig = { ...params };
    if (!state.mediaSdkReady || !state.activeCanvasId) {
      return { applied: false };
    }
    try {
      const filterId = await ensureCanvasTransitionFilter(params, [state.activeCanvasId]);
      if (!filterId) {
        return { applied: true, kind: 'cut' };
      }
      return { applied: true, filterId };
    } catch {}
    return { applied: false };
  },

  // Poll real-time dB-normalized audio VU meter levels per client channel
  'mediasdk.getAudioPeaks': async () => {
    const now = Date.now();
    const peaks = {};
    for (const [clientAid, entry] of state.audioChannelMap.entries()) {
      const p = state.rawAudioPeaks.get(entry.audioId);
      if (p && now - p.updatedAt < 1200) {
        peaks[clientAid] = [p.left, p.right];
      } else {
        peaks[clientAid] = [0, 0];
      }
    }
    return { peaks };
  },

  // Capture real composited canvas frame for OBS Display Stage preview
  'mediasdk.capturePreviewFrame': async (params = {}) => {
    if (!state.mediaSdkReady || !state.activeCanvasId) {
      return { ok: false, reason: 'no_canvas' };
    }
    state.previewEnabled = true;

    const previewPath = path.join(userDataDir, 'obs_preview_frame.jpg');
    const maxW = Math.max(64, Number(params.maxWidth) || 1920);
    const maxH = Math.max(64, Number(params.maxHeight) || 1080);
    const jpegQuality = Math.max(1, Math.min(100, Math.round(Number(params.jpegQuality) || 80)));

    const canvasW = Math.max(1, Number(state.canvasWidth) || 1920);
    const canvasH = Math.max(1, Number(state.canvasHeight) || 1080);
    const fitScale = Math.min(1, maxW / canvasW, maxH / canvasH);
    const outW = Math.max(16, Math.round(canvasW * fitScale));
    const outH = Math.max(16, Math.round(canvasH * fitScale));

    const snap = await takeMediaSdkSnapshot({
      targetType: 2, // TARGET_CANVAS
      targetId: String(state.activeCanvasId),
      outputFilePath: previewPath,
      format: 1, // IMAGE_FORMAT_JPEG
      outputWidth: outW,
      outputHeight: outH,
      jpegQuality,
      timeoutMs: 1800,
    });

    if (snap && snap.ok) {
      return {
        ok: true,
        path: snap.path,
        width: snap.width || outW,
        height: snap.height || outH,
        method: snap.method,
      };
    }

    return { ok: false, reason: (snap && snap.reason) || 'snapshot_unavailable' };
  },

  // Verify that MediaSDK_Server.exe compositor renders real non-black pixels on the active canvas
  'mediasdk.verifyCanvasPixels': async (params = {}) => {
    if (!state.mediaSdkReady || !state.activeCanvasId) {
      return {
        ok: false,
        width: 0,
        height: 0,
        nonBlackRatio: 0,
        meanLuma: 0,
        method: 'no_canvas',
      };
    }

    const settleMs = Math.max(400, Math.min(2000, Number(params.settleMs) || 550));
    await waitForActiveVisualTextures(settleMs, settleMs + 450);

    const snapPath = path.join(userDataDir, 'canvas_verify_snapshot.png');
    const outW = Math.max(16, Number(state.canvasWidth) || 1920);
    const outH = Math.max(16, Number(state.canvasHeight) || 1080);

    let lastResult = {
      ok: false,
      width: 0,
      height: 0,
      nonBlackRatio: 0,
      meanLuma: 0,
      method: 'snapshot_unavailable',
    };

    for (let attempt = 0; attempt < 2; attempt++) {
      const snap = await takeMediaSdkSnapshot({
        targetType: 2, // TARGET_CANVAS
        targetId: String(state.activeCanvasId),
        outputFilePath: snapPath,
        format: 2, // IMAGE_FORMAT_PNG
        outputWidth: outW,
        outputHeight: outH,
        jpegQuality: 95,
        timeoutMs: 2800,
      });

      if (snap && snap.ok && fs.existsSync(snap.path)) {
        const img = electron.nativeImage.createFromPath(snap.path);
        const size = img.getSize();
        const bmp = img.toBitmap();
        const stats = analyzeBitmapPixels(bmp, size.width, size.height);
        lastResult = {
          ok: stats.ok,
          width: stats.width,
          height: stats.height,
          nonBlackRatio: stats.nonBlackRatio,
          meanLuma: stats.meanLuma,
          method: snap.method,
        };
        if (lastResult.ok) {
          return lastResult;
        }
      }

      if (attempt === 0) {
        await fallbackStuckGameVisualsToWindowWgc();
        await new Promise((r) => setTimeout(r, 500));
      }
    }

    return lastResult;
  },

  'mediasdk.setPreviewEnabled': async (params) => {
    state.previewEnabled = Boolean(params.enabled);
    if (state.mediaSdkReady) {
      await ensureHeadlessSharedTextureSurface(state.canvasWidth, state.canvasHeight).catch(
        () => {}
      );
    }
    return { previewEnabled: state.previewEnabled };
  },

  // Backward-compatible single-source configureScene
  'mediasdk.configureScene': async (params) => {
    const width = Number(params.width) || 1920;
    const height = Number(params.height) || 1080;
    const fps = Number(params.fps) || 60;
    const layers = [];
    if (params.sourcePayload) {
      layers.push({
        id: 'legacy_layer_1',
        kind: params.sourceKind || 'monitor',
        payload: params.sourcePayload,
        x: 0,
        y: 0,
        width,
        height,
        sourceWidth: width,
        sourceHeight: height,
        visible: true,
      });
    }
    const audioChannels = [];
    if (params.micDevice) {
      audioChannels.push({
        id: 'legacy_mic',
        kind: 'mic',
        device: params.micDevice,
        volume: 1.0,
        muted: false,
      });
    }
    if (params.speakerDevice) {
      audioChannels.push({
        id: 'legacy_spk',
        kind: 'speaker',
        device: params.speakerDevice,
        volume: 1.0,
        muted: false,
      });
    }
    return rpcHandlers['mediasdk.syncObsScene']({
      width,
      height,
      fps,
      previewEnabled: Boolean(params.previewEnabled),
      layers,
      audioChannels,
    });
  },

  'mediasdk.selfCheckEncoders': async (params = {}) => {
    await initMediaSdk({
      width: Number(params.width) || state.canvasWidth || 1920,
      height: Number(params.height) || state.canvasHeight || 1080,
      fps: Number(params.fps) || state.canvasFps || 60,
    });
    const { audioEncoders, videoEncoders } = await enumerateMediaEncoders();
    if (audioEncoders.length === 0 || videoEncoders.length === 0) {
      throw new Error(
        `MediaSDK encoder plugins missing (audioEncoders=${audioEncoders.length}, videoEncoders=${videoEncoders.length})`
      );
    }
    const resolvedAudioCodec = resolveAudioEncoder(
      audioEncoders,
      params.audioCodecName,
      params.audioBitrateKbps || 160
    );
    const resolvedVideoCodec = resolveVideoEncoder(
      videoEncoders,
      params.videoCodecName,
      params.bitrateKbps || 6000
    );
    return {
      audioEncoders,
      videoEncoders,
      resolvedAudioCodec,
      resolvedVideoCodec,
    };
  },

  'mediasdk.startBwProbe': async (params) => {
    await initMediaSdk();
    const rawStream =
      typeof params.streamConfigJson === 'string'
        ? JSON.parse(params.streamConfigJson)
        : params.stream;
    const streamObj = JSON.parse(JSON.stringify(rawStream || {}));
    if (!Number(streamObj.audioTrack)) {
      streamObj.audioTrack = 1;
    }
    if (streamObj.fallbackStreamInfo == null) delete streamObj.fallbackStreamInfo;
    if (streamObj.audioCodec == null) delete streamObj.audioCodec;
    if (streamObj.strategy == null) delete streamObj.strategy;
    return callMediaSdk('ls_rtmp.StartBwProbeStream', { stream: streamObj });
  },

  'mediasdk.stopBwProbe': async (params) => {
    if (!state.mediaSdkReady) return { stopped: true };
    return callMediaSdk('ls_rtmp.StopBwProbeStream', { streamId: String(params.streamId || '') });
  },

  'mediasdk.startStream': async (params = {}) => {
    const width = Number(params.width) || state.canvasWidth || 1920;
    const height = Number(params.height) || state.canvasHeight || 1080;
    const fps = Number(params.fps) || state.canvasFps || 60;
    const isPortrait =
      typeof params.isPortrait === 'boolean' ? params.isPortrait : height > width;
    const layoutMode = isPortrait ? 1 : 0;

    await initMediaSdk({ width, height, fps });
    elevateMediaProcessPriorities();
    await ensureCanvasReady(width, height, fps, layoutMode);
    await ensureHeadlessSharedTextureSurface(width, height);

    // av_startup_filter.cc in mediasdk.dll waits for at least 1 audio packet on track_id 1 before
    // flushing WriteVideoFirstPacket. If the scene mixer has 0 audio channels, attach a muted
    // fallback WASAPI source on track 1 so video-only streams never stall at startup.
    if (state.audioChannelMap.size === 0) {
      try {
        let fallbackDev = null;
        let inputType = 2; // render loopback
        const defOut = await callMediaSdk('ls_audio.GetDefaultOutput', {}).catch(() => null);
        if (defOut && defOut.audioDevice && defOut.audioDevice.id) {
          fallbackDev = defOut.audioDevice;
          inputType = 2;
        } else {
          const defIn = await callMediaSdk('ls_audio.GetDefaultInput', {}).catch(() => null);
          if (defIn && defIn.audioDevice && defIn.audioDevice.id) {
            fallbackDev = defIn.audioDevice;
            inputType = 1;
          }
        }
        if (fallbackDev && fallbackDev.id) {
          const silentSetting = { volume: 0, mute: true, syncOffset: 0, downMixMono: false };
          const createdSilent = await callMediaSdk('ls_audio.CreateWASAudio', {
            audioUniAttr: {
              type: 1, // AUDIO_WAS
              audioTrack: 1, // AUDIO_TRACK_0
              device: fallbackDev,
              settingParam: silentSetting,
              captureParam: {},
            },
            audioInputType: inputType,
            isLyrax: false,
          }).catch(() => null);
          if (createdSilent && createdSilent.audioId) {
            state.audioChannelMap.set('__auto_silent_track1__', {
              audioId: createdSilent.audioId,
              kind: inputType === 2 ? 'speaker' : 'mic',
              deviceId: String(fallbackDev.id),
              isLyrax: false,
            });
            state.activeAudioIds = Array.from(state.audioChannelMap.values()).map((v) => v.audioId);
            await callMediaSdk('ls_audio.StartAudioCapture', {
              audioId: createdSilent.audioId,
            }).catch(() => {});
          }
        }
      } catch {}
    }

    await callMediaSdk('ls_layout.SetMixParameter', {
      videoModelId: 0,
      videoMix: {
        outputSize: { x: width, y: height },
        colorConfig: { colorRange: 1, colorSpace: 1 }, // VIDEO_RANGE_PARTIAL (1), COLOR_SPACE_BT709 (1)
        fps,
        pixelFormat: 3, // PIXEL_FORMAT_NV12
        focusNv12: false,
      },
    }).catch(() => {});

    const { audioEncoders, videoEncoders } = await enumerateMediaEncoders();
    if (audioEncoders.length === 0 || videoEncoders.length === 0) {
      throw new Error(
        `MediaSDK encoder plugins unavailable (audio=${audioEncoders.length}, video=${videoEncoders.length})`
      );
    }

    const rawCfg =
      typeof params.streamConfigJson === 'string'
        ? JSON.parse(params.streamConfigJson)
        : params.streamConfig || {};

    const requestedVideoName =
      params.videoCodecName || (rawCfg.videoCodec && rawCfg.videoCodec.codecName) || '';
    const requestedAudioName =
      params.audioCodecName || (rawCfg.audioCodec && rawCfg.audioCodec.codecName) || '';
    const requestedVideoBitrate =
      Number(params.bitrateKbps) || Number(rawCfg.videoCodec && rawCfg.videoCodec.bitrate) || 6000;
    const requestedAudioBitrate =
      Number(params.audioBitrateKbps) ||
      Number(rawCfg.audioCodec && rawCfg.audioCodec.bitrate) ||
      160;

    const resolvedAudio = resolveAudioEncoder(
      audioEncoders,
      requestedAudioName,
      requestedAudioBitrate
    );
    const resolvedVideo = resolveVideoEncoder(
      videoEncoders,
      requestedVideoName,
      requestedVideoBitrate
    );

    const streamCfg = normalizeStartStreamConfig(
      {
        ...params,
        width,
        height,
        fps,
        isPortrait,
        streamConfig: rawCfg,
      },
      resolvedVideo,
      resolvedAudio
    );

    const streamId = String(streamCfg.streamId || '').trim();
    if (!streamId || !streamCfg.streamInfo || !streamCfg.streamInfo.url) {
      throw new Error('StartStream requires a valid streamId and ingest streamInfo.url');
    }

    if (state.activeStreamId) {
      await callMediaSdk('ls_rtmp.StopStream', {
        streamIds: [String(state.activeStreamId)],
        reason: 2, // STOP_NORMAL
      }).catch(() => {});
    }

    const roomId = String(
      params.roomId || (streamCfg.streamInfo && streamCfg.streamInfo.cipher) || ''
    ).trim();
    if (roomId) {
      await callMediaSdk('ls_rtmp.SetStreamRoomID', { roomId }).catch(() => {});
    }

    state.activeStreamId = streamId;
    state.isStreaming = false;
    state.lastStreamError = null;
    state.lastStreamEvent = null;
    state.seiSentForStreamId = null;
    state.activeVideoEncoder = resolvedVideo.codecName;
    state.activeAudioEncoder = resolvedAudio.codecName;

    const waitTimeoutMs = Math.max(3000, Number(params.confirmTimeoutMs) || 12000);

    let cleanupWait = () => {};
    let startPollLoop = () => {};
    const confirmationPromise = new Promise((resolve, reject) => {
      let settled = false;
      let notStreamingPolls = 0;
      let pollTimer = null;

      const finishOk = (reason) => {
        if (settled) return;
        settled = true;
        cleanupWait();
        resolve(reason);
      };

      const finishErr = (err) => {
        if (settled) return;
        settled = true;
        cleanupWait();
        reject(err instanceof Error ? err : new Error(String(err)));
      };

      const timeoutTimer = setTimeout(() => {
        finishErr(
          new Error(
            state.lastStreamError ||
              `Timed out waiting ${waitTimeoutMs}ms for MediaSDK RTMP/RTMPQ stream confirmation`
          )
        );
      }, waitTimeoutMs);

      const onStreamEvt = (evt, classified) => {
        if (evt && evt.streamId && String(evt.streamId) !== streamId) return;
        if (classified.status === 'connected') {
          finishOk(classified.actionName);
        } else if (classified.status === 'error') {
          finishErr(new Error(classified.errorMessage || 'MediaSDK stream start failed'));
        }
      };

      streamEventListeners.add(onStreamEvt);

      startPollLoop = () => {
        if (settled) return;
        let pollInFlight = false;
        pollTimer = setInterval(async () => {
          if (settled || pollInFlight) return;
          pollInFlight = true;
          try {
            const inProc = await callMediaSdk(
              'ls_rtmp.IsStreamInProcess',
              { streamId },
              2000
            ).catch(() => null);
            if (settled) return;

            if (state.lastStreamError) {
              finishErr(new Error(state.lastStreamError));
              return;
            }

            if (inProc && inProc.isStreaming === false) {
              notStreamingPolls += 1;
              if (notStreamingPolls >= 2) {
                finishErr(
                  new Error(
                    state.lastStreamError ||
                      `MediaSDK stream ${streamId} exited before connection completed`
                  )
                );
              }
              return;
            }

            if (inProc && inProc.isStreaming === true) {
              notStreamingPolls = 0;

              const stat = await callMediaSdk(
                'ls_rtmp.GetActiveStatistic',
                { streamId },
                2000
              ).catch(() => null);
              if (settled) return;

              const hasSentPackets =
                stat &&
                (Number(stat.totalVideoPackets) > 0 ||
                  Number(stat.sendBitrate) > 0 ||
                  Number(stat.videoSendBitrate) > 0 ||
                  Number(stat.audioSendBitrate) > 0);

              if (hasSentPackets) {
                state.isStreaming = true;
                finishOk('GetActiveStatistic');
              }
            }
          } finally {
            pollInFlight = false;
          }
        }, 250);
      };

      cleanupWait = () => {
        clearTimeout(timeoutTimer);
        if (pollTimer) {
          clearInterval(pollTimer);
          pollTimer = null;
        }
        streamEventListeners.delete(onStreamEvt);
      };
    });

    try {
      await waitForActiveVisualTextures(250, 650).catch(() => {});
      await checkAllDynamicVisualsForSizeChanges({ forceRefresh: true }).catch(() => {});
      await callMediaSdk('ls_rtmp.StartStream', {
        streams: [streamCfg],
        reason: 0, // START_STREAM
      });
      startPollLoop();
      await confirmationPromise;

      state.isStreaming = true;
      if (state.seiSentForStreamId !== streamId) {
        state.seiSentForStreamId = streamId;
        await pushLiveStudioSei(width, height);
      }

      return {
        started: true,
        streamId,
        videoEncoder: resolvedVideo.codecName,
        audioEncoder: resolvedAudio.codecName,
        bridgePid: process.pid,
        mediaServerPid: state.mediaServerPid,
      };
    } catch (err) {
      cleanupWait();
      const errMsg = err instanceof Error ? err.message : String(err);
      state.isStreaming = false;
      state.lastStreamError = errMsg;
      state.activeStreamId = null;
      await callMediaSdk('ls_rtmp.StopStream', {
        streamIds: [streamId],
        reason: 2, // STOP_NORMAL
      }).catch(() => {});
      if (roomId) {
        await callMediaSdk('ls_rtmp.SetStreamRoomID', { roomId: '' }).catch(() => {});
      }
      throw err instanceof Error ? err : new Error(errMsg);
    }
  },

  'mediasdk.stopStream': async (params = {}) => {
    const sid = String(params.streamId || state.activeStreamId || '');
    state.isStreaming = false;
    state.activeStreamId = null;
    state.seiSentForStreamId = null;
    if (!state.mediaSdkReady || !sid) return { stopped: true };
    const res = await callMediaSdk('ls_rtmp.StopStream', {
      streamIds: [sid],
      reason: 2, // STOP_NORMAL
    });
    await callMediaSdk('ls_rtmp.SetStreamRoomID', { roomId: '' }).catch(() => {});
    return { stopped: true, sdkResult: res };
  },

  'mediasdk.setAbrConfig': async (params) => {
    return callMediaSdk('ls_rtmp.ABRConfig', {
      streamId: String(params.streamId || state.activeStreamId || ''),
      offset: Number(params.offset) || 0,
    });
  },

  'mediasdk.reconfigVideo': async (params) => {
    return callMediaSdk('ls_videoqualitymanager.ReconfigVideoOutput', {
      streamId: String(params.streamId || state.activeStreamId || ''),
      width: Number(params.width) || 1280,
      height: Number(params.height) || 720,
      fps: Number(params.fps) || 30,
      reason: String(params.reason || 'perf'),
      abrStrategy: String(params.abrStrategy || '{}'),
    });
  },

  'mediasdk.getStats': async (params = {}) => {
    if (!state.mediaSdkReady) {
      return {
        ready: false,
        isStreaming: false,
        lastStreamError: state.lastStreamError || null,
        perf: {},
        rtmp: {},
      };
    }
    const sid = String(params.streamId || state.activeStreamId || '');
    const [perf, rtmp, inProc] = await Promise.all([
      callMediaSdk('ls_config.GetPerformance', {}).catch(() => ({})),
      sid ? callMediaSdk('ls_rtmp.GetActiveStatistic', { streamId: sid }).catch(() => ({})) : {},
      sid ? callMediaSdk('ls_rtmp.IsStreamInProcess', { streamId: sid }).catch(() => null) : null,
    ]);
    let isStreaming = false;
    if (sid) {
      if (inProc && typeof inProc.isStreaming === 'boolean') {
        isStreaming = inProc.isStreaming;
        state.isStreaming = isStreaming;
      } else {
        isStreaming = Boolean(state.isStreaming);
      }
    }
    return {
      ready: true,
      isStreaming,
      lastStreamError: state.lastStreamError || null,
      videoEncoder: state.activeVideoEncoder || null,
      audioEncoder: state.activeAudioEncoder || null,
      perf,
      rtmp,
    };
  },

  'bridge.shutdown': async () => {
    await gracefulShutdown();
    return { shuttingDown: true };
  },
};

let shuttingDown = false;
async function gracefulShutdown() {
  if (shuttingDown) return;
  shuttingDown = true;
  liveIm.stop();
  clearAllGameFallbackTimers();
  clearAllVisualResyncTimers();
  try {
    if (state.mediaSdkReady && state.activeRecordStreamId) {
      await callMediaSdk('ls_rtmp.StopStream', {
        streamIds: [state.activeRecordStreamId],
        reason: 2,
      }).catch(() => {});
      state.activeRecordStreamId = null;
      state.isRecording = false;
    }
    if (state.mediaSdkReady && state.activeStreamId) {
      await callMediaSdk('ls_rtmp.StopStream', {
        streamIds: [state.activeStreamId],
        reason: 2,
      }).catch(() => {});
    }
    if (mediaClient && state.mediaSdkReady) {
      try {
        if (typeof mediaClient.NativeBridgeDisconnect === 'function') {
          mediaClient.NativeBridgeDisconnect();
        }
      } catch {}
      try {
        mediaClient.MS_API_PreUninitialize(`pre_${Date.now()}`);
        mediaClient.MS_API_Uninitialize(0, `uninit_${Date.now()}`);
      } catch {}
    }
  } finally {
    setTimeout(() => app.exit(0), 100);
  }
}

initTtnetBeforeReady();

app.whenReady().then(async () => {
  session.defaultSession.clearCache().catch(() => {});
  await initTtnetAndMetaSec();

  // One-shot read-only Webcast precheck diagnostic mode (verifies 1.41.2 version_code/sdk headers without going live)
  if (process.argv.includes('--ttl-webcast-precheck')) {
    const outFile = process.env.TTL_PRECHECK_OUT;
    await syncSessionCookiesAcrossDomains().catch(() => {});
    const auth = await buildAuthStatus().catch((e) => ({ error: String(e) }));
    const createInfo = await ttFetchJson(
      'https://webcast.tiktokv.com/webcast/room/create_info/'
    ).catch((e) => ({ error: String(e) }));
    const podcastInfo = await ttFetchJson(
      'https://webcast.tiktokv.com/webcast/room/live_podcast/'
    ).catch((e) => ({ error: String(e) }));
    const report = {
      version: app.getVersion(),
      ttnetReady: state.ttnetReady,
      metaSecReady: state.metaSecReady,
      userRegion: state.userRegion,
      webcastBaseUrl: state.webcastBaseUrl,
      auth,
      createInfoStatus: createInfo && createInfo.status_code,
      createInfoPrompts: createInfo && createInfo.data && createInfo.data.prompts,
      hasCoverUri: Boolean(
        createInfo && createInfo.data && createInfo.data.cover && createInfo.data.cover.uri
      ),
      podcastStatus: podcastInfo && podcastInfo.status_code,
      canBeLivePodcast: Boolean(
        podcastInfo && podcastInfo.data && podcastInfo.data.can_be_live_podcast
      ),
    };
    if (outFile) {
      fs.writeFileSync(outFile, JSON.stringify(report, null, 2), 'utf8');
    } else {
      process.stdout.write('@@TTL_PRECHECK@@' + JSON.stringify(report) + '\n');
    }
    app.exit(0);
    return;
  }
  if (process.argv.includes('--ttl-smoke-check')) {
    const outFile = process.env.TTL_SMOKE_OUT;
    let mediaAddonLoaded = false;
    let mediaAddonError = null;
    try {
      const addon = loadMediaSdkAddon();
      mediaAddonLoaded = typeof addon.MS_API_Initialize === 'function';
    } catch (err) {
      mediaAddonError = String(err);
    }
    const report = {
      ok: true,
      version: app.getVersion(),
      aid: TIKTOK_STUDIO_AID,
      ttnetReady: state.ttnetReady,
      metaSecReady: state.metaSecReady,
      mediaAddonLoaded,
      mediaAddonError,
      browserWindowCount: BrowserWindow.getAllWindows().length,
    };
    if (outFile) {
      fs.writeFileSync(outFile, JSON.stringify(report, null, 2), 'utf8');
    } else {
      process.stdout.write('@@TTL_SMOKE@@' + JSON.stringify(report) + '\n');
    }
    app.exit(0);
    return;
  }

  const reqPipe = process.env.TTL_REQ_PIPE;
  const resPipe = process.env.TTL_RES_PIPE;
  if (!reqPipe || !resPipe) {
    app.exit(2);
    return;
  }

  const parentPid = Number(process.env.TTL_PARENT_PID) || 0;
  if (parentPid > 0) {
    setInterval(() => {
      try {
        process.kill(parentPid, 0);
      } catch {
        gracefulShutdown();
      }
    }, 2000).unref();
  }

  // Lightweight 1s dynamic visual size watcher so games/windows that resize after launch
  // (e.g. Minecraft 854x480 -> 1920x1009 maximize or F11 fullscreen) immediately recalculate
  // MediaSDK SetVisualUniAttr scale & client clip instead of zooming into the top-left corner.
  setInterval(() => {
    checkAllDynamicVisualsForSizeChanges({ forceRefresh: false }).catch(() => {});
  }, 1000).unref();

  // Lightweight auto-detection for Windows default input/output audio hot-swaps (headsets/mics)
  let defaultAudioCheckInflight = false;
  setInterval(async () => {
    if (defaultAudioCheckInflight || !state.mediaSdkReady || state.audioChannelMap.size === 0) {
      return;
    }
    let hasDefaultChannel = false;
    for (const entry of state.audioChannelMap.values()) {
      if (entry && entry.usesDefault) {
        hasDefaultChannel = true;
        break;
      }
    }
    if (!hasDefaultChannel) return;
    defaultAudioCheckInflight = true;
    try {
      const [defIn, defOut] = await Promise.all([
        callMediaSdk('ls_audio.GetDefaultInput', {}).catch(() => null),
        callMediaSdk('ls_audio.GetDefaultOutput', {}).catch(() => null),
      ]);
      const defaultMicDevice =
        (defIn && defIn.audioDevice && defIn.audioDevice.id && defIn.audioDevice) || null;
      const defaultSpeakerDevice =
        (defOut && defOut.audioDevice && defOut.audioDevice.id && defOut.audioDevice) || null;
      const changes = detectDefaultAudioChanges(
        Array.from(state.audioChannelMap.entries()),
        defaultMicDevice,
        defaultSpeakerDevice
      );
      if (changes.length === 0) return;

      for (const chg of changes) {
        const existing = state.audioChannelMap.get(chg.clientAid);
        if (!existing || !existing.usesDefault) continue;
        const ch = existing.lastChannel || {};
        const settingParam = buildAudioSettingParam(ch);
        const { ansOption, agcOption } = normalizeAudioOptions(ch.ansOption, ch.agcOption);
        const aecOption = normalizeAecOption(ch.aecOption);
        const wantLyrax = Boolean(existing.isLyrax);
        const inputType = chg.kind === 'speaker' ? 2 : 1;

        await callMediaSdk('ls_audio.StopAudioCapture', { audioId: existing.audioId }).catch(
          () => {}
        );
        await callMediaSdk('ls_audio.RemoveAudio', { audioId: existing.audioId }).catch(() => {});
        state.rawAudioPeaks.delete(existing.audioId);

        const baseWasReq = {
          audioUniAttr: {
            type: 1, // AUDIO_WAS
            audioTrack: 1, // AUDIO_TRACK_0
            device: chg.newDevice,
            settingParam,
            captureParam: {},
          },
          audioInputType: inputType,
          isLyrax: wantLyrax,
        };
        let createdRes = await callMediaSdk('ls_audio.CreateWASAudio', baseWasReq).catch(
          () => null
        );
        let actualIsLyrax = wantLyrax;
        if ((!createdRes || !createdRes.audioId) && wantLyrax) {
          createdRes = await callMediaSdk('ls_audio.CreateWASAudio', {
            ...baseWasReq,
            isLyrax: false,
          }).catch(() => null);
          actualIsLyrax = false;
        }
        if (createdRes && createdRes.audioId) {
          state.audioChannelMap.set(chg.clientAid, {
            audioId: createdRes.audioId,
            kind: chg.kind,
            deviceId: chg.newDeviceId,
            usesDefault: true,
            isLyrax: actualIsLyrax,
            lastChannel: ch,
          });
          await callMediaSdk('ls_audio.StartAudioCapture', {
            audioId: createdRes.audioId,
          }).catch(() => {});
          const uniAttrUpdate = actualIsLyrax
            ? { settingParam, ansOption, agcOption, aecOption }
            : { settingParam };
          await callMediaSdk('ls_audio.SetAudioUniAttr', {
            audioId: createdRes.audioId,
            audioUniAttr: uniAttrUpdate,
          }).catch(() => {});
        } else {
          state.audioChannelMap.delete(chg.clientAid);
        }
      }
      state.activeAudioIds = Array.from(state.audioChannelMap.values()).map((v) => v.audioId);
      sendEvent('audio.defaultDeviceChanged', {
        defaultMicId: defaultMicDevice ? String(defaultMicDevice.id) : '',
        defaultMicName: defaultMicDevice ? String(defaultMicDevice.name || '') : '',
        defaultSpeakerId: defaultSpeakerDevice ? String(defaultSpeakerDevice.id) : '',
        defaultSpeakerName: defaultSpeakerDevice ? String(defaultSpeakerDevice.name || '') : '',
      });
    } catch {
      // Non-fatal; retry on next poll tick
    } finally {
      defaultAudioCheckInflight = false;
    }
  }, 4000).unref();

  const resServer = net.createServer((sock) => {
    state.resSocket = sock;
    sendEvent('bridge.ready', {
      version: app.getVersion(),
      ttnetReady: state.ttnetReady,
      metaSecReady: state.metaSecReady,
    });
  });

  const reqServer = net.createServer((sock) => {
    let buf = '';
    sock.setEncoding('utf8');
    sock.on('data', (chunk) => {
      buf += chunk;
      let nl;
      while ((nl = buf.indexOf('\n')) >= 0) {
        const line = buf.slice(0, nl).trim();
        buf = buf.slice(nl + 1);
        if (!line) continue;
        dispatchRpcLine(line, rpcHandlers).then((respLine) => {
          if (state.resSocket && !state.resSocket.destroyed) {
            state.resSocket.write(respLine + '\n');
          }
        });
      }
    });
    sock.on('close', () => {
      gracefulShutdown();
    });
    sock.on('error', () => {
      gracefulShutdown();
    });
  });

  resServer.listen(resPipe);
  reqServer.listen(reqPipe);
});
