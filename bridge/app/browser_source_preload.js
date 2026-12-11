'use strict';

// Preload for offscreen Browser Source windows (contextIsolation: true, nodeIntegration: false).
// Forces document.visibilityState='visible', document.hidden=false, and document.hasFocus()=true
// in the page's MAIN WORLD before overlay scripts (e.g. SociaBuzz) inspect page visibility.

const { webFrame } = require('electron');

const VISIBILITY_OVERRIDE_JS = `(() => {
  try {
    const defineVisible = (target) => {
      if (!target) return;
      try {
        Object.defineProperty(target, 'visibilityState', {
          configurable: true,
          get: () => 'visible',
        });
      } catch {}
      try {
        Object.defineProperty(target, 'hidden', {
          configurable: true,
          get: () => false,
        });
      } catch {}
      try {
        Object.defineProperty(target, 'webkitVisibilityState', {
          configurable: true,
          get: () => 'visible',
        });
      } catch {}
      try {
        Object.defineProperty(target, 'webkitHidden', {
          configurable: true,
          get: () => false,
        });
      } catch {}
      try {
        Object.defineProperty(target, 'hasFocus', {
          configurable: true,
          value: () => true,
        });
      } catch {}
    };
    defineVisible(typeof Document !== 'undefined' ? Document.prototype : null);
    defineVisible(typeof document !== 'undefined' ? document : null);
    if (typeof document !== 'undefined' && typeof Event === 'function') {
      try {
        document.dispatchEvent(new Event('visibilitychange'));
      } catch {}
    }
  } catch {}
})();`;

try {
  const res = webFrame.executeJavaScript(VISIBILITY_OVERRIDE_JS);
  if (res && typeof res.catch === 'function') {
    res.catch(() => {});
  }
} catch {}
