'use strict';

module.exports = function createFeedRpcHandlers(ctx) {
  const {
    buildRoomChatPayload,
    fetchRawCdnBinary,
    fetchRawHttpsBinary,
    http,
    https,
    isSupportedRawAvatarBuffer,
    liveIm,
    nativeImage,
    state,
    ttFetchJson,
  } = ctx;

  return {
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

  };
};
