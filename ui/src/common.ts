// Shared runtime for RotMaxxing website adapters (top frame only).
// Imported by site-specific entrypoints (ui/src/tiktok.ts, ui/src/instagram.ts)
// and bundled into standalone IIFEs via esbuild.

import { matchesMutedKeyword, parseMutedKeywords } from './helpers';
import type { ActionKind, AllowedKey, Filters, SiteAdapter, SiteMsg } from './types';

const HIDDEN_ATTR = 'data-rotmaxxing-hidden';
const STORE_KEY = 'rotmaxxing.filters';

const DL_CSS = `.rm-dl{all:unset;box-sizing:border-box;display:flex;align-items:center;justify-content:center;cursor:pointer;
color:#fff;border-radius:50%;transition:transform .15s,background .15s,opacity .15s}
.rm-dl:hover{transform:scale(1.06);background:rgba(255,255,255,.22)!important;opacity:1!important}
.rm-dl.rm-busy{animation:rm-pulse .7s ease-in-out infinite;background:rgba(255,255,255,.28)!important}
@keyframes rm-pulse{50%{opacity:.45}}
.rm-dl-ig{position:absolute;top:10px;right:10px;z-index:30;width:34px;height:34px;background:rgba(0,0,0,.55);opacity:.85}
.rm-dl-tt{width:48px;height:48px;margin:6px auto 10px;background:rgba(84,84,84,.5);flex:none}
.rm-dl-tt svg{width:22px;height:22px}
.rm-dl-row{width:32px;height:32px;margin-left:4px;background:rgba(84,84,84,.5);flex:none}
.rm-dl-row svg{width:18px;height:18px}`;

export const SPONSORED: ReadonlySet<string> = new Set([
  'Sponsored', 'Ad', 'Promoted', 'Patrocinado', 'Publicidad', 'Sponsorisé', 'Gesponsert', 'Sponsorizzato',
  'Bersponsor', 'Sponsorlu', 'Gesponsord', 'Sponsorowane', 'Реклама', '広告', '광고', '赞助', '贊助',
  'ได้รับการสนับสนุน', 'Được tài trợ',
]);

const SUGGESTED: readonly string[] = [
  'suggested for you', 'suggested posts', 'suggested reels',
];

const ICON =
  '<svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="2.4" ' +
  'stroke-linecap="round" stroke-linejoin="round"><path d="M12 4v11"/><path d="m7 10 5 5 5-5"/><path d="M5 20h14"/></svg>';

let filters: Filters = { ...(window.__RD_DEFAULT_FILTERS ?? {}) };
try {
  // Remove legacy localStorage key so host settings / backups are never clobbered across restarts.
  localStorage.removeItem(STORE_KEY);
  const raw = sessionStorage.getItem(STORE_KEY);
  if (raw) {
    const parsed: unknown = JSON.parse(raw);
    if (parsed && typeof parsed === 'object' && !Array.isArray(parsed)) {
      filters = { ...filters, ...(parsed as Filters) };
    }
  }
} catch {
  /* keep defaults */
}

/** Single typed IPC bridge to the Rust WebView2 host (`src/ipc.rs`). */
export function sendIpc(msg: SiteMsg): void {
  try {
    if (window.ipc) {
      window.ipc.postMessage(JSON.stringify(msg));
    } else if (window.chrome?.webview) {
      window.chrome.webview.postMessage(JSON.stringify(msg));
    }
  } catch {
    /* host gone */
  }
}

export function getFilters(): Filters {
  return filters;
}

export function mutedWords(): string[] {
  return parseMutedKeywords(filters.mutedKeywords);
}

export function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => window.setTimeout(resolve, ms));
}

export function box(el: Element): DOMRect {
  return el.getBoundingClientRect();
}

export function onScreen(el: Element): number {
  const r = box(el);
  return (
    Math.max(0, Math.min(r.right, innerWidth) - Math.max(r.left, 0)) *
    Math.max(0, Math.min(r.bottom, innerHeight) - Math.max(r.top, 0))
  );
}

export function largest(img: HTMLImageElement): string {
  let best = img.currentSrc || img.src;
  let bw = 0;
  for (const part of (img.srcset || '').split(/,\s+/)) {
    const [u, w] = part.trim().split(/\s+/);
    const n = w ? parseInt(w, 10) || 0 : 0;
    if (u && n > bw) {
      bw = n;
      best = u;
    }
  }
  try {
    return new URL(best, location.href).href;
  } catch {
    return '';
  }
}

export function pathKey(u: string): string {
  try {
    return new URL(u).pathname;
  } catch {
    return u;
  }
}

export function parseRgb(s: string | null | undefined): [number, number, number] | null {
  const m = s ? s.match(/rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)/) : null;
  if (!m || m[1] === undefined || m[2] === undefined || m[3] === undefined) return null;
  return [+m[1], +m[2], +m[3]];
}

export function closestVisible<T extends Element>(els: Iterable<T>, refY: number): T | null {
  let best: T | null = null;
  let bestD = Infinity;
  for (const el of els) {
    const r = box(el);
    if (r.width < 8 || r.height < 8) continue;
    if (el.checkVisibility && !el.checkVisibility({ opacityProperty: true, visibilityProperty: true })) continue;
    const d = Math.abs((r.top + r.bottom) / 2 - refY);
    if (d < bestD) {
      bestD = d;
      best = el;
    }
  }
  return best;
}

export function shortTexts(root: Node, maxLen: number, fn: (node: Text, text: string) => void): void {
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  for (let n = walker.nextNode(); n; n = walker.nextNode()) {
    const textNode = n as Text;
    const tag = textNode.parentElement?.tagName;
    if (tag === 'SCRIPT' || tag === 'STYLE' || tag === 'NOSCRIPT') continue;
    const t = (textNode.nodeValue || '').trim();
    if (t && t.length <= maxLen) fn(textNode, t);
  }
}

export function makeButton(cls: string, onClick: () => void | Promise<void>): HTMLButtonElement {
  const b = document.createElement('button');
  b.type = 'button';
  b.className = 'rm-dl ' + cls;
  b.title = 'Download';
  b.setAttribute('aria-label', 'Download');
  b.innerHTML = ICON;
  for (const t of ['pointerdown', 'pointerup', 'mousedown', 'mouseup', 'dblclick', 'touchstart'] as const) {
    b.addEventListener(t, (e) => e.stopPropagation(), true);
  }
  b.addEventListener(
    'click',
    async (e) => {
      e.preventDefault();
      e.stopPropagation();
      if (b.classList.contains('rm-busy')) return;
      b.classList.add('rm-busy');
      try {
        await onClick();
      } catch {
        sendIpc({ t: 'dl', url: '', images: [] });
      }
      window.setTimeout(() => b.classList.remove('rm-busy'), 1500);
    },
    true,
  );
  return b;
}

export function getPipVideo(): HTMLVideoElement | null {
  const p = document.pictureInPictureElement;
  return p instanceof HTMLVideoElement ? p : null;
}

export function registerAdapter(adapter: SiteAdapter): void {
  if (window.__rotmaxxing) return;
  window.__rotmaxxing = true;

  // ---- CSS filters ----------------------------------------------------------
  let styleEl: HTMLStyleElement | null = null;
  function buildCss(): string {
    const r: string[] = [];
    const hide = (sel: string): void => {
      r.push(`${sel}{display:none!important}`);
    };
    if (filters.grayscale) r.push('html{filter:grayscale(1)!important}');
    if (adapter.cssRules) adapter.cssRules(filters, hide, r);
    r.push(`[${HIDDEN_ATTR}]{display:none!important}`);
    r.push('video::-internal-media-controls-overlay-cast-button,video::-webkit-media-controls-overlay-cast-button{display:none!important}');
    r.push(`html[data-rd-clean] [data-e2e="anchoring-description-layer"],
        html[data-rd-clean] [class*="DivActionItemContainer"],
        html[data-rd-clean] [class*="DivVideoInfoContainer"],
        html[data-rd-clean] article section,
        html[data-rd-clean] article header{opacity:0!important;pointer-events:none!important;transition:opacity .15s}`);
    r.push(DL_CSS);
    if (window.__RD_CUSTOM_CSS) r.push(String(window.__RD_CUSTOM_CSS));
    return r.join('\n');
  }
  function applyCss(): void {
    if (!document.documentElement) return;
    if (!styleEl || !styleEl.isConnected) {
      styleEl = document.createElement('style');
      styleEl.id = 'rotmaxxing-filters';
      (document.head || document.documentElement).appendChild(styleEl);
    }
    styleEl.textContent = buildCss();
  }

  // ---- DOM scanner ----------------------------------------------------------
  let newlyHidden = 0;
  function hideEl(el: Element | null): void {
    if (!el || el.hasAttribute(HIDDEN_ATTR)) return;
    el.setAttribute(HIDDEN_ATTR, '');
    newlyHidden++;
  }
  const needsScan = (): boolean =>
    Boolean(filters.hideSponsored) ||
    (Boolean(filters.hideSuggested) && adapter.id === 'instagram') ||
    mutedWords().length > 0;

  function scanRoot(root: Node): void {
    const kw = mutedWords();
    shortTexts(root, kw.length ? 2000 : 40, (node, text) => {
      if (filters.hideSponsored && SPONSORED.has(text)) {
        hideEl(adapter.feedItem(node.parentElement));
      } else if (filters.hideSuggested && adapter.id === 'instagram' && SUGGESTED.includes(text.toLowerCase())) {
        hideEl(node.parentElement ? node.parentElement.closest('article') : null);
      } else if (matchesMutedKeyword(text, kw)) {
        hideEl(adapter.feedItem(node.parentElement));
      }
    });
  }

  const queue = new Set<Element>();
  let fullScan = true;
  let pending = false;
  // ---- RAM Saver: strip speculative prefetches & off-screen video preloads --
  let ramSaverOn = Boolean(window.__RD_RAM_SAVER);
  function trimPreloads(): void {
    if (!ramSaverOn || !document.documentElement) return;
    for (const lnk of document.querySelectorAll('link[rel="prefetch"], link[rel="prerender"], link[rel="preload"][as="font"], link[rel="preload"][as="video"]')) {
      lnk.remove();
    }
    const pip = getPipVideo();
    const pipSrc = window.__rdPipMedia ? window.__rdPipMedia() : null;
    for (const v of document.querySelectorAll<HTMLVideoElement>('video')) {
      if (v.__rdMirror || v === pip || v === pipSrc) continue;
      if (onScreen(v) === 0 && v.paused && v.preload !== 'none') {
        v.preload = 'none';
      }
    }
  }
  window.__rdSetRamSaver = (on) => {
    ramSaverOn = Boolean(on);
    if (ramSaverOn) trimPreloads();
  };

  function flush(): void {
    pending = false;
    if (!document.body) {
      queue.clear();
      return;
    }
    if (ramSaverOn) trimPreloads();
    if (needsScan()) {
      if (fullScan || queue.size > 400) {
        fullScan = false;
        queue.clear();
        scanRoot(document.body);
      } else {
        for (const n of queue) {
          if (n.isConnected && !n.closest(`[${HIDDEN_ATTR}]`)) scanRoot(n);
        }
        queue.clear();
      }
      if (newlyHidden) {
        sendIpc({ t: 'hidden', n: newlyHidden });
        newlyHidden = 0;
      }
    } else {
      queue.clear();
    }
    if (!document.hidden && adapter.scanDownloads) adapter.scanDownloads();
  }
  function schedule(): void {
    if (pending) return;
    pending = true;
    window.setTimeout(flush, 300);
  }
  function start(): void {
    applyCss();
    flush();
    new MutationObserver((records) => {
      if (!styleEl || !styleEl.isConnected) applyCss();
      let added = false;
      const scan = needsScan();
      for (const r of records) {
        if (r.type === 'characterData') {
          if (scan && r.target.parentElement) {
            added = true;
            queue.add(r.target.parentElement);
          }
          continue;
        }
        for (const n of r.addedNodes) {
          if (n instanceof Element) {
            added = true;
            if (scan) queue.add(n);
          } else if (scan && n.nodeType === Node.TEXT_NODE && n.parentElement) {
            added = true;
            queue.add(n.parentElement);
          }
        }
      }
      if (added) schedule();
    }).observe(document.documentElement, { childList: true, subtree: true, characterData: true });
    if (adapter.onStart) adapter.onStart();
  }
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', start, { once: true });
  } else {
    start();
  }
  window.setInterval(() => {
    if (!document.hidden && document.body) {
      if (ramSaverOn) trimPreloads();
      if (adapter.scanDownloads) adapter.scanDownloads(true);
    }
  }, 5000);

  window.__rdSetFilters = (f) => {
    filters = f || {};
    try {
      sessionStorage.setItem(STORE_KEY, JSON.stringify(filters));
    } catch {
      /* ignore storage errors */
    }
    document.querySelectorAll(`[${HIDDEN_ATTR}]`).forEach((el) => el.removeAttribute(HIDDEN_ATTR));
    applyCss();
    document.querySelectorAll('video, audio').forEach(applyVideoPrefs);
    fullScan = true;
    flush();
  };

  // ---- Skip & PiP follow ----------------------------------------------------
  let followGen = 0;
  function followInPip(): void {
    const gen = ++followGen;
    const orig = getPipVideo();
    if (!orig || orig.__rdMirror) return;
    for (const delay of [450, 1000, 1800]) {
      window.setTimeout(() => {
        if (gen !== followGen) return;
        const current = getPipVideo();
        if (!current || current.__rdMirror || current !== orig) return;
        const cands = [...document.querySelectorAll<HTMLVideoElement>('video')].filter(
          (x) => !x.__rdMirror && x.readyState > 0,
        );
        const curArea = onScreen(current);
        const v = cands.sort((a, b) => {
          const diff = onScreen(b) - onScreen(a);
          if (diff !== 0) return diff;
          return Number(!b.paused) - Number(!a.paused);
        })[0];
        if (!v || v === current) return;
        const vArea = onScreen(v);
        if (vArea === 0 && v.paused) return;
        if (vArea < curArea) return;
        v.disablePictureInPicture = false;
        v.removeAttribute('disablepictureinpicture');
        v.play().catch(() => {});
        v.requestPictureInPicture().catch(() => {});
      }, delay);
    }
  }
  function skip(dir: number): void {
    adapter.skip(dir);
    if (document.pictureInPictureElement) followInPip();
  }
  window.__rdSkip = (dir) => {
    if (document.pictureInPictureElement) skipFromPip(dir);
    else skip(dir);
  };

  // ---- MediaSession & PiP controls ------------------------------------------
  const setHandler: MediaSession['setActionHandler'] | null = navigator.mediaSession
    ? navigator.mediaSession.setActionHandler.bind(navigator.mediaSession)
    : null;
  const mirrorOpen = (): boolean => {
    const p = getPipVideo();
    return Boolean(p && p.__rdMirror);
  };
  const getMirror = (): HTMLVideoElement | null => window.__rdMirrorVideo ?? null;
  const postSound = (): HTMLMediaElement | null =>
    [...document.querySelectorAll<HTMLMediaElement>('audio, video')].filter((m) => m !== getMirror() && !m.paused)[0] ?? null;

  let pipPaused: HTMLMediaElement | null = null;
  let pipMuted: boolean | null = null;
  window.__rdSetPipMuted = (v) => {
    pipMuted = v;
  };
  const pipMedia = (): HTMLMediaElement | null => window.__rdPhotoPipMirror || postSound() || pipPaused;
  window.__rdPipMedia = pipMedia;

  function syncMirrorMuted(mv: HTMLVideoElement | null, muted: boolean): void {
    if (!mv || mv.muted === muted) return;
    mv.__rdSyncing = true;
    mv.muted = muted;
    window.setTimeout(() => {
      mv.__rdSyncing = false;
    }, 0);
  }

  function syncSiteMutePref(muted: boolean): void {
    if (adapter.id !== 'instagram') return;
    try {
      if (muted) sessionStorage.setItem('rotmaxxing.igMuted', '1');
      else sessionStorage.removeItem('rotmaxxing.igMuted');
    } catch {
      /* ignore */
    }
  }

  function syncPipPosition(): void {
    if (!mirrorOpen() || !navigator.mediaSession) return;
    const m = pipMedia();
    const mv = getMirror();
    if (m && mv) {
      if (m.paused !== mv.paused) {
        mv.__rdSyncingPlay = true;
        if (m.paused) mv.pause();
        else mv.play().catch(() => {});
        window.setTimeout(() => {
          mv.__rdSyncingPlay = false;
        }, 0);
      }
      if (pipMuted != null && m.muted !== pipMuted) {
        m.muted = pipMuted;
      } else if (pipMuted == null) {
        syncMirrorMuted(mv, m.muted);
      }
    }
    try {
      if (m && isFinite(m.duration) && m.duration > 0 && navigator.mediaSession.setPositionState) {
        navigator.mediaSession.setPositionState({
          duration: m.duration,
          position: Math.min(m.currentTime, m.duration),
          playbackRate: m.playbackRate || 1,
        });
      }
      navigator.mediaSession.playbackState = m && !m.paused ? 'playing' : 'paused';
    } catch {
      /* ignore MediaSession errors */
    }
  }

  function pausePipMedia(): 'ok' | 'none' {
    window.__rdUserPaused = true;
    const m = pipMedia() || activePipMedia();
    if (!m) return 'none';
    m.pause();
    pipPaused = m;
    const mv = getMirror();
    if (mv) {
      mv.__rdSyncingPlay = true;
      mv.pause();
      window.setTimeout(() => {
        mv.__rdSyncingPlay = false;
      }, 0);
    }
    syncPipPosition();
    return 'ok';
  }

  function playPipMedia(): 'ok' | 'none' {
    window.__rdUserPaused = false;
    const v = window.__rdPhotoPipMirror;
    const m = (v && v.paused ? v : null) || pipPaused || pipMedia() || activePipMedia();
    if (!m) return 'none';
    m.play().catch(() => {});
    const mv = getMirror();
    if (mv) {
      mv.__rdSyncingPlay = true;
      mv.play().catch(() => {});
      window.setTimeout(() => {
        mv.__rdSyncingPlay = false;
      }, 0);
    }
    pipPaused = null;
    syncPipPosition();
    return 'ok';
  }

  function skipFromPip(dir: number): void {
    pipPaused = null;
    window.__rdUserPaused = false;
    const mv = getMirror();
    if (mv) {
      if (mv.paused) mv.play().catch(() => {});
      if (mv.__rdKick) mv.__rdKick();
    }
    skip(dir);
    for (const wait of [350, 900]) {
      window.setTimeout(() => {
        const m = getMirror();
        if (m && m.__rdKick) m.__rdKick();
        const active = window.__rdPhotoPipMirror;
        if (active && active.paused && !window.__rdUserPaused) active.play().catch(() => {});
        pushPipState(true);
      }, wait);
    }
  }

  const PIP_ACTIONS: readonly MediaSessionAction[] = ['nexttrack', 'previoustrack', 'play', 'pause', 'seekto'];
  function bindPipButtons(): void {
    if (!setHandler) return;
    try {
      setHandler('nexttrack', () => skipFromPip(1));
      setHandler('previoustrack', () => skipFromPip(-1));
      if (mirrorOpen()) {
        setHandler('pause', () => {
          pausePipMedia();
        });
        setHandler('play', () => {
          playPipMedia();
        });
        setHandler('seekto', (d) => {
          const m = pipMedia();
          if (m && d.seekTime != null) m.currentTime = d.seekTime;
          syncPipPosition();
        });
        syncPipPosition();
      }
    } catch {
      /* ignore MediaSession binding errors */
    }
  }
  window.__rdBindPipButtons = bindPipButtons;
  if (setHandler && navigator.mediaSession) {
    navigator.mediaSession.setActionHandler = (action: MediaSessionAction, handler: MediaSessionActionHandler | null) => {
      if (document.pictureInPictureElement && PIP_ACTIONS.includes(action)) return;
      setHandler(action, handler);
    };
  }
  document.addEventListener('enterpictureinpicture', bindPipButtons, true);
  for (const ev of ['timeupdate', 'play', 'pause', 'durationchange', 'loadedmetadata', 'seeked'] as const) {
    document.addEventListener(
      ev,
      (e) => {
        const mv = getMirror();
        if (e.target === mv) return;
        if ((ev === 'play' || ev === 'seeked') && mv && mv.__rdKick) mv.__rdKick();
        syncPipPosition();
      },
      true,
    );
  }
  document.addEventListener(
    'leavepictureinpicture',
    () => {
      window.setTimeout(() => {
        if (document.pictureInPictureElement) return;
        pipPaused = null;
        pipMuted = null;
        window.__rdUserPaused = false;
        if (!setHandler) return;
        for (const a of PIP_ACTIONS) {
          try {
            setHandler(a, null);
          } catch {
            /* ignore */
          }
        }
        try {
          navigator.mediaSession.setPositionState();
          navigator.mediaSession.playbackState = 'none';
        } catch {
          /* ignore */
        }
      }, 0);
    },
    true,
  );

  // ---- Hide video in main window while PiP is open --------------------------
  const pipStyle = document.createElement('style');
  pipStyle.textContent = `
      html[data-rd-pip] video:not([data-rd-mirror]),
      html[data-rd-pip] [class*="DivPhotoPlayerContainer"] img,
      html[data-rd-pip] [class*="DivPhotoVideoContainer"] img { opacity: 0.01 !important; }
      #rd-pip-label { position: fixed; left: 50%; top: 50%; transform: translate(-50%, -50%); z-index: 2147483646;
        display: none; align-items: center; gap: 10px; padding: 12px 18px; border-radius: 999px; pointer-events: none;
        background: rgba(20, 20, 24, .82); color: #fff; font: 600 14px/1 system-ui, 'Segoe UI', sans-serif; }
      html[data-rd-pip] #rd-pip-label { display: flex; }`;
  const pipLabel = document.createElement('div');
  pipLabel.id = 'rd-pip-label';
  pipLabel.innerHTML =
    '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="2" y="4" width="20" height="16" rx="2"/><rect x="11" y="11" width="9" height="7" rx="1" fill="currentColor"/></svg>Playing in picture in picture';
  const syncPipView = (): void => {
    window.setTimeout(() => {
      const on = Boolean(document.pictureInPictureElement);
      document.documentElement.toggleAttribute('data-rd-pip', on);
      if (on && !pipLabel.isConnected) document.documentElement.append(pipStyle, pipLabel);
    }, 0);
  };
  document.addEventListener('enterpictureinpicture', syncPipView, true);
  document.addEventListener('leavepictureinpicture', syncPipView, true);

  // ---- PiP Like / Save / Download / Volume / PlayPause ----------------------
  let lastPipState = '';
  function activePipMedia(): HTMLMediaElement | null {
    const p = getPipVideo();
    if (p && !p.__rdMirror) return p;
    return (
      pipMedia() ||
      [...document.querySelectorAll<HTMLMediaElement>('video, audio')].find((v) => !v.__rdMirror && v.readyState > 0) ||
      null
    );
  }
  function pushPipState(force: boolean): void {
    const open = Boolean(document.pictureInPictureElement);
    const like = open ? adapter.action('like') : null;
    const save = open ? adapter.action('save') : null;
    const m = open ? activePipMedia() : null;
    const volume = m ? Math.round(Math.max(0, Math.min(1, m.volume)) * 100) : 100;
    const muted = m ? Boolean(m.muted) : false;
    const state: SiteMsg = {
      t: 'pipstate',
      open,
      liked: Boolean(like && like.active),
      saved: Boolean(save && save.active),
      canLike: Boolean(like),
      canSave: Boolean(save),
      volume,
      muted,
    };
    const key = JSON.stringify(state);
    if (!force && key === lastPipState) return;
    lastPipState = key;
    sendIpc(state);
  }
  window.__rdPipAction = (kind: string): 'ok' | 'none' => {
    if (kind === 'next') {
      skipFromPip(1);
      return 'ok';
    }
    if (kind === 'prev') {
      skipFromPip(-1);
      return 'ok';
    }
    if (kind === 'download') {
      void adapter.downloadCurrent();
      return 'ok';
    }
    if (kind === 'mute_toggle') {
      const m = activePipMedia();
      if (!m) return 'none';
      m.muted = !m.muted;
      syncSiteMutePref(m.muted);
      if (window.__rdSetPipMuted) window.__rdSetPipMuted(m.muted);
      syncMirrorMuted(getMirror(), m.muted);
      pushPipState(true);
      return 'ok';
    }
    if (kind.startsWith('vol:')) {
      const pct = Math.max(0, Math.min(100, parseInt(kind.slice(4), 10) || 0));
      const m = activePipMedia();
      if (!m) return 'none';
      const cap = Math.max(0, Math.min(100, Number(filters.volumeCap ?? 100))) / 100;
      const vol = Math.min(cap, pct / 100);
      m.muted = pct === 0;
      m.volume = vol;
      syncSiteMutePref(m.muted);
      if (window.__rdSetPipMuted) window.__rdSetPipMuted(m.muted);
      syncMirrorMuted(getMirror(), m.muted);
      try {
        localStorage.setItem('rotmaxxing.vol', String(vol));
      } catch {
        /* ignore */
      }
      pushPipState(true);
      return 'ok';
    }
    if (kind === 'vol_up' || kind === 'vol_down') {
      const m = activePipMedia();
      if (!m) return 'none';
      const cap = Math.max(0, Math.min(100, Number(filters.volumeCap ?? 100))) / 100;
      m.muted = false;
      m.volume = Math.max(0, Math.min(cap, +(m.volume + (kind === 'vol_up' ? 0.05 : -0.05)).toFixed(2)));
      syncSiteMutePref(false);
      if (window.__rdSetPipMuted) window.__rdSetPipMuted(false);
      syncMirrorMuted(getMirror(), false);
      try {
        localStorage.setItem('rotmaxxing.vol', String(m.volume));
      } catch {
        /* ignore */
      }
      pushPipState(true);
      return 'ok';
    }
    if (kind === 'playpause') {
      const m = pipMedia() || activePipMedia();
      if (!m) return 'none';
      return m.paused ? playPipMedia() : pausePipMedia();
    }
    if (kind !== 'like' && kind !== 'save') return 'none';
    const actionKind: ActionKind = kind;
    const a = adapter.action(actionKind);
    if (!a) return 'none';
    a.btn.click();
    window.setTimeout(() => pushPipState(true), 120);
    window.setTimeout(() => pushPipState(true), 500);
    return 'ok';
  };
  document.addEventListener('enterpictureinpicture', () => window.setTimeout(() => pushPipState(true), 150), true);
  document.addEventListener('leavepictureinpicture', () => window.setTimeout(() => pushPipState(true), 50), true);
  window.setInterval(() => {
    if (document.pictureInPictureElement) pushPipState(false);
  }, 400);

  // ---- Auto next ------------------------------------------------------------
  const watched = (v: HTMLVideoElement): boolean => {
    if (v === document.pictureInPictureElement || v === window.__rdPhotoPipMirror) return true;
    if (v.paused || document.hidden) return false;
    const r = box(v);
    const h = Math.max(0, Math.min(r.bottom, innerHeight) - Math.max(r.top, 0));
    return r.height > 200 && h > r.height * 0.6;
  };
  let lastAuto = 0;
  function videoEnded(v: HTMLVideoElement): void {
    if (!filters.autoAdvance || !watched(v) || Date.now() - lastAuto < 2500) return;
    lastAuto = Date.now();
    if (document.pictureInPictureElement) skipFromPip(1);
    else skip(1);
  }
  document.addEventListener(
    'seeking',
    (e) => {
      if (e.target instanceof HTMLVideoElement) e.target.__rdSeek = Date.now();
    },
    true,
  );
  document.addEventListener(
    'ended',
    (e) => {
      if (e.target instanceof HTMLVideoElement) videoEnded(e.target);
    },
    true,
  );
  document.addEventListener(
    'timeupdate',
    (e) => {
      const v = e.target;
      if (!(v instanceof HTMLVideoElement)) return;
      const t = v.currentTime;
      const last = v.__rdLast || 0;
      const d = v.duration;
      v.__rdLast = t;
      const userSeek = Boolean(v.__rdSeek && Date.now() - v.__rdSeek < 1500 && !(d && last > d - 1.2));
      if (d > 3 && isFinite(d) && last > d - 1.2 && t < 1 && !userSeek) videoEnded(v);
    },
    true,
  );
  document.addEventListener(
    'playing',
    () => {
      if (document.pictureInPictureElement) bindPipButtons();
    },
    true,
  );

  // ---- Bottom bar colour ----------------------------------------------------
  {
    const clear = (c: string | null | undefined): boolean =>
      !c || c === 'transparent' || /rgba\([^)]*,\s*0\)$/.test(c);
    const pageColour = (): string | null => {
      for (const e of [document.body, document.documentElement]) {
        const c = e ? getComputedStyle(e).backgroundColor : '';
        if (!clear(c)) return c;
      }
      for (let e: Element | null = document.elementFromPoint(innerWidth / 2, innerHeight - 2); e; e = e.parentElement) {
        const c = getComputedStyle(e).backgroundColor;
        if (!clear(c)) return c;
      }
      return null;
    };
    let sent = '';
    const sendColour = (): void => {
      const c = pageColour();
      if (c && c !== sent) {
        sent = c;
        sendIpc({ t: 'theme', bg: c });
      }
    };
    const watch = (): void => {
      let colorTimer = 0;
      const scheduleColour = (): void => {
        if (colorTimer) return;
        colorTimer = window.setTimeout(() => {
          colorTimer = 0;
          sendColour();
        }, 80);
      };
      const mo = new MutationObserver(scheduleColour);
      for (const e of [document.documentElement, document.body]) {
        if (e) mo.observe(e, { attributes: true, attributeFilter: ['class', 'style', 'data-theme'] });
      }
      sendColour();
    };
    if (document.body) watch();
    else addEventListener('DOMContentLoaded', watch, { once: true });
    window.setInterval(() => {
      if (!document.hidden) sendColour();
    }, 8000);
    addEventListener('pageshow', () => {
      sent = '';
      sendColour();
    });
  }

  // ---- Speed, hold-Space 2x, volume memory, clean view, frame grab ----------
  let playSpeed = 1.0;
  let boostActive = false;
  let boostTimer = 0;

  const applyVideoPrefs = (v: EventTarget | null): void => {
    if (!(v instanceof HTMLMediaElement) || v.__rdMirror) return;
    if (v instanceof HTMLVideoElement) {
      try {
        v.disableRemotePlayback = true;
      } catch {
        /* ignore */
      }
    }
    const rate = boostActive ? 2.0 : playSpeed;
    if (Math.abs(v.playbackRate - rate) > 0.01) {
      try {
        v.playbackRate = rate;
      } catch {
        /* ignore */
      }
    }
    const cap = Math.max(0, Math.min(100, Number(filters.volumeCap ?? 100))) / 100;
    let saved: number | null = null;
    try {
      const s = localStorage.getItem('rotmaxxing.vol');
      if (s != null) {
        const parsed = parseFloat(s);
        if (isFinite(parsed)) saved = Math.max(0, Math.min(1, parsed));
      }
    } catch {
      /* ignore */
    }
    const targetVol = Math.min(cap, saved != null ? saved : v.volume);
    if (Math.abs(v.volume - targetVol) > 0.02) {
      try {
        v.volume = targetVol;
      } catch {
        /* ignore */
      }
    }
  };

  window.__rdSetSpeed = (rate) => {
    playSpeed = Math.max(0.5, Math.min(3.0, Number(rate) || 1.0));
    document.querySelectorAll('video, audio').forEach(applyVideoPrefs);
  };
  window.__rdToggleClean = () => {
    const on = document.documentElement.toggleAttribute('data-rd-clean');
    sendIpc({ t: 'toast', msg: on ? 'Clean view on (Ctrl+Shift+H to exit)' : 'Clean view off' });
  };
  window.__rdGrabFrame = () => {
    const p = getPipVideo();
    const fromPip = p && p.__rdMirror ? window.__rdPhotoPipMirror || (p.videoWidth > 0 ? p : null) : p;
    const v =
      fromPip ||
      [...document.querySelectorAll<HTMLVideoElement>('video')]
        .filter((x) => !x.__rdMirror && x.videoWidth > 0)
        .sort((a, b) => onScreen(b) - onScreen(a))[0];
    if (!v || !v.videoWidth) {
      sendIpc({ t: 'toast', msg: 'No video frame available' });
      return;
    }
    try {
      const c = document.createElement('canvas');
      c.width = v.videoWidth;
      c.height = v.videoHeight;
      const ctx = c.getContext('2d');
      if (!ctx) {
        sendIpc({ t: 'toast', msg: 'Could not capture frame (CORS restricted)' });
        return;
      }
      ctx.drawImage(v, 0, 0);
      const data = c.toDataURL('image/png').replace(/^data:image\/png;base64,/, '');
      c.width = c.height = 0;
      sendIpc({ t: 'frame', data });
    } catch {
      sendIpc({ t: 'toast', msg: 'Could not capture frame (CORS restricted)' });
    }
  };

  for (const ev of ['play', 'loadedmetadata'] as const) {
    document.addEventListener(ev, (e) => applyVideoPrefs(e.target), true);
  }
  document.addEventListener(
    'volumechange',
    (e) => {
      const v = e.target;
      if (!(v instanceof HTMLMediaElement) || v.__rdMirror) return;
      const cap = Math.max(0, Math.min(100, Number(filters.volumeCap ?? 100))) / 100;
      if (v.volume > cap) {
        v.volume = cap;
        return;
      }
      try {
        localStorage.setItem('rotmaxxing.vol', String(v.volume));
      } catch {
        /* ignore */
      }
      if (document.pictureInPictureElement) pushPipState(false);
    },
    true,
  );

  const isTyping = (el: EventTarget | null): boolean =>
    el instanceof HTMLElement && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.isContentEditable);

  const cancelBoost = (): void => {
    window.clearTimeout(boostTimer);
    boostTimer = 0;
    if (boostActive) {
      boostActive = false;
      document.querySelectorAll('video, audio').forEach(applyVideoPrefs);
    }
  };

  addEventListener(
    'keydown',
    (e) => {
      if (e.code === 'Space' && !e.repeat && !e.ctrlKey && !e.altKey && !e.shiftKey && !e.metaKey && !isTyping(e.target)) {
        boostTimer = window.setTimeout(() => {
          boostActive = true;
          document.querySelectorAll('video, audio').forEach(applyVideoPrefs);
        }, 260);
      }
    },
    true,
  );
  addEventListener(
    'keyup',
    (e) => {
      if (e.code === 'Space') {
        window.clearTimeout(boostTimer);
        boostTimer = 0;
        if (boostActive) {
          boostActive = false;
          e.preventDefault();
          e.stopImmediatePropagation();
          document.querySelectorAll('video, audio').forEach(applyVideoPrefs);
        }
      }
    },
    true,
  );
  addEventListener('blur', cancelBoost);
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) cancelBoost();
  });

  // ---- In-page navigation & shortcuts ---------------------------------------
  let lastUrl = '';
  const reportUrl = (): void => {
    if (location.href !== lastUrl) {
      lastUrl = location.href;
      sendIpc({ t: 'url', u: lastUrl });
      if (adapter.onUrlChange) adapter.onUrlChange();
    }
  };
  const origPushState = history.pushState.bind(history);
  history.pushState = (...args: Parameters<History['pushState']>): void => {
    origPushState(...args);
    window.setTimeout(reportUrl, 0);
  };
  const origReplaceState = history.replaceState.bind(history);
  history.replaceState = (...args: Parameters<History['replaceState']>): void => {
    origReplaceState(...args);
    window.setTimeout(reportUrl, 0);
  };
  addEventListener('popstate', reportUrl);
  addEventListener('hashchange', reportUrl);

  const KEYS: Record<string, AllowedKey> = {
    'Ctrl+1': 'tiktok',
    'Ctrl+2': 'instagram',
    'Ctrl+3': 'downloads',
    'Ctrl+,': 'settings',
    'Ctrl+L': 'address',
    'Ctrl+D': 'download',
    'Ctrl+Shift+D': 'download_clipboard',
    'Ctrl+R': 'reload',
    'F5': 'reload',
    'Alt+ArrowLeft': 'back',
    'Alt+ArrowRight': 'forward',
    'Ctrl+Shift+P': 'pip',
    'F11': 'fullscreen',
    'Ctrl+Shift+T': 'topmost',
    'Ctrl+Shift+C': 'cleanlink',
    'Ctrl+Shift+S': 'framegrab',
    'Ctrl+Shift+H': 'cleanview',
    'Ctrl+Shift+V': 'splitview',
  };

  async function pip(): Promise<void> {
    if (document.pictureInPictureElement) {
      try {
        await document.exitPictureInPicture();
      } catch {
        /* ignore */
      }
      return;
    }
    if (adapter.id === 'tiktok' && window.__rdPhotoPip) {
      try {
        const r = await window.__rdPhotoPip();
        if (r !== 'none') return;
      } catch {
        /* fall back to standard video PiP */
      }
    }
    const v = [...document.querySelectorAll<HTMLVideoElement>('video')]
      .filter((x) => !x.__rdMirror && x.readyState > 0)
      .sort((a, b) => onScreen(b) - onScreen(a))[0];
    if (!v) return;
    v.disablePictureInPicture = false;
    v.removeAttribute('disablepictureinpicture');
    try {
      await v.requestPictureInPicture();
    } catch {
      /* ignore */
    }
  }

  addEventListener(
    'keydown',
    (e) => {
      const k =
        (e.ctrlKey ? 'Ctrl+' : '') +
        (e.altKey ? 'Alt+' : '') +
        (e.shiftKey ? 'Shift+' : '') +
        (e.key.length === 1 ? e.key.toUpperCase() : e.key);
      const action = KEYS[k];
      if (!action) return;
      e.preventDefault();
      e.stopImmediatePropagation();
      if (action === 'pip') void pip();
      else sendIpc({ t: 'key', k: action });
    },
    true,
  );
}
