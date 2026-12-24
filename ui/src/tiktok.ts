// TikTok website adapter: feed ad stripping, sponsored/keyword skip, download
// buttons, Like/Save detection, and 60 fps canvas PiP mirror (video + photo).

import {
  SPONSORED,
  box,
  closestVisible,
  getFilters,
  getPipVideo,
  largest,
  makeButton,
  mutedWords,
  onScreen,
  parseRgb,
  pathKey,
  registerAdapter,
  sendIpc,
  shortTexts,
} from './common';
import type { ActionKind, ActionTarget, TikTokAdStats } from './types';

function isRecord(v: unknown): v is Record<string, unknown> {
  return Boolean(v) && typeof v === 'object' && !Array.isArray(v);
}

type CurrentMedia = { video: HTMLVideoElement } | { photo: HTMLImageElement };
type DrawableSource = HTMLVideoElement | HTMLImageElement | HTMLCanvasElement;

interface TikTokPostInfo {
  author: string;
  id: string;
  kind: string;
  photoBox: Element | null;
}

(() => {
  if (window.__rotmaxxing || !/(^|\.)tiktok\.com$/.test(location.hostname)) return;

  // ---- Strip sponsored items from TikTok feed JSON before they load ---------
  const isTikTokAd = (it: unknown): boolean => {
    if (!isRecord(it)) return false;
    const commerce = it['commerceInfo'];
    return Boolean(
      it['isAd'] ||
        it['is_ad'] ||
        it['isAdVirtual'] ||
        it['adAuthorization'] ||
        it['ad_info'] ||
        it['adInfo'] ||
        it['brandOrganicType'] ||
        (isRecord(commerce) && commerce['adSource']) ||
        it['adLabelVersion'],
    );
  };

  const FEED_API = /\/api\/(recommend|preload|following|repost|related|explore)\/item_list|\/api\/(foryou|feed)\b/;
  const adStats: TikTokAdStats = { dropped: 0, seen: 0, sample: [] };
  window.__rdAds = adStats;

  function cleanFeed(text: string): string {
    if (!getFilters().hideSponsored || (!text.includes('itemList') && !text.includes('item_list'))) return text;
    try {
      const parsed: unknown = JSON.parse(text);
      if (!isRecord(parsed)) return text;
      const rawList = parsed['itemList'] ?? parsed['item_list'];
      if (!Array.isArray(rawList)) return text;
      const kept = rawList.filter((it) => !isTikTokAd(it));
      adStats.seen += rawList.length;
      const n = rawList.length - kept.length;
      if (!n) return text;
      adStats.dropped += n;
      if (adStats.sample.length < 10) {
        rawList
          .filter(isTikTokAd)
          .slice(0, 3)
          .forEach((it) => {
            if (isRecord(it)) {
              adStats.sample.push(Object.keys(it).filter((k) => /ad|brand|commerce/i.test(k)));
            }
          });
      }
      if ('itemList' in parsed && parsed['itemList']) parsed['itemList'] = kept;
      else parsed['item_list'] = kept;
      sendIpc({ t: 'hidden', n });
      return JSON.stringify(parsed);
    } catch {
      return text;
    }
  }

  const origFetch = window.fetch;
  window.fetch = async function (input: RequestInfo | URL, init?: RequestInit): Promise<Response> {
    const res = await origFetch.call(this, input, init);
    const url = typeof input === 'string' ? input : input instanceof URL ? input.href : input.url;
    if (!FEED_API.test(url) || !res.ok) return res;
    try {
      const origText = await res.clone().text();
      const cleaned = cleanFeed(origText);
      if (cleaned === origText) return res;
      const headers = new Headers(res.headers);
      headers.delete('content-length');
      headers.delete('content-encoding');
      return new Response(cleaned, { status: res.status, statusText: res.statusText, headers });
    } catch {
      return res;
    }
  };

  const XHR = XMLHttpRequest.prototype;
  const origOpen = XHR.open;
  XHR.open = function (
    this: XMLHttpRequest,
    ...args: [method: string, url: string | URL, async?: boolean, username?: string | null, password?: string | null]
  ): void {
    this.__rdFeed = FEED_API.test(String(args[1]));
    this.__rdClean = undefined;
    this.__rdCleanJson = undefined;
    Reflect.apply(origOpen, this, args);
  } as typeof origOpen;

  for (const prop of ['responseText', 'response'] as const) {
    const d = Object.getOwnPropertyDescriptor(XHR, prop);
    if (!d?.get) continue;
    const origGet = d.get;
    Object.defineProperty(XHR, prop, {
      configurable: true,
      get(this: XMLHttpRequest): unknown {
        const v: unknown = origGet.call(this);
        if (!this.__rdFeed || this.readyState !== 4) return v;
        if (this.__rdClean === undefined) {
          const raw = typeof v === 'string' ? v : this.responseType === 'json' && v ? JSON.stringify(v) : null;
          this.__rdClean = raw == null ? null : cleanFeed(raw);
          this.__rdCleanJson = undefined;
        }
        if (this.__rdClean == null) return v;
        if (prop === 'response' && this.responseType === 'json') {
          if (this.__rdCleanJson === undefined) {
            try {
              this.__rdCleanJson = JSON.parse(this.__rdClean) as unknown;
            } catch {
              return v;
            }
          }
          return this.__rdCleanJson;
        }
        return this.__rdClean;
      },
    });
  }

  // ---- Skip sponsored / muted-keyword overlay posts -------------------------
  let scrollDir = 1;
  let lastSkip = 0;
  let lastSkippedFingerprint = '';

  function trackDirection(): void {
    addEventListener(
      'keydown',
      (e) => {
        if (e.key === 'ArrowUp') scrollDir = -1;
        else if (e.key === 'ArrowDown') scrollDir = 1;
      },
      true,
    );
    addEventListener(
      'wheel',
      (e) => {
        if (e.deltaY) scrollDir = e.deltaY < 0 ? -1 : 1;
      },
      { capture: true, passive: true },
    );
    addEventListener(
      'click',
      (e) => {
        const b = e.isTrusted && e.target instanceof Element ? e.target.closest('[data-e2e^="feed-navigation-"]') : null;
        if (b) {
          const attr = b.getAttribute('data-e2e') || '';
          scrollDir = attr.endsWith('prev') ? -1 : 1;
        }
      },
      true,
    );
  }

  function skipTikTokAd(): void {
    const f = getFilters();
    const kw = mutedWords();
    if ((!f.hideSponsored && !kw.length) || document.hidden) return;
    const layer = document.querySelector('[data-e2e="anchoring-description-layer"]');
    if (!layer) return;
    let skipIt = false;
    shortTexts(layer, kw.length ? 2000 : 40, (_n, t) => {
      if (f.hideSponsored && SPONSORED.has(t)) skipIt = true;
      else if (kw.length) {
        const low = t.toLowerCase();
        if (kw.some((w) => low.includes(w))) skipIt = true;
      }
    });
    if (!skipIt || Date.now() - lastSkip < 900) return;
    const fp = (ttCurrent().id || '') + '|' + (layer.textContent || '').trim().slice(0, 120);
    if (fp === lastSkippedFingerprint) return;
    const btn =
      (scrollDir < 0 ? document.querySelector<HTMLElement>('[data-e2e="feed-navigation-prev"]:not([disabled])') : null) ||
      document.querySelector<HTMLElement>('[data-e2e="feed-navigation-next"]:not([disabled])');
    if (!btn) return;
    lastSkip = Date.now();
    lastSkippedFingerprint = fp;
    btn.click();
    sendIpc({ t: 'hidden', n: 1 });
  }

  // ---- Downloads ------------------------------------------------------------
  function ttCurrent(): TikTokPostInfo {
    const fromUrl = location.pathname.match(/^\/@([^/]+)\/(video|photo|story)\/(\d+)/);
    const authorFromDom = (
      document
        .querySelector(
          '[data-e2e="anchoring-description-layer"] a[href^="/@"], [data-e2e="browse-username"], a[data-e2e="video-author-avatar"], [data-e2e="user-title"]',
        )
        ?.getAttribute('href') ||
      document.querySelector('[data-e2e="user-title"]')?.textContent ||
      ''
    )
      .trim()
      .replace(/^@|^\/@/, '')
      .split(/[/?]/)[0] || '';
    const author = fromUrl?.[1] ?? authorFromDom;
    const idEl =
      document.querySelector('[data-e2e="anchoring-player-column"] [id^="xgwrapper-"]') ||
      document.querySelector('[data-more-menu-item-id]');
    const idFromDom = idEl ? idEl.getAttribute('data-more-menu-item-id') || idEl.id.split('-').pop() || '' : '';
    const id = fromUrl?.[3] ?? idFromDom;
    const kind = fromUrl?.[2] ?? 'video';
    const bestPhoto = [
      ...document.querySelectorAll('[class*="DivPhotoPlayerContainer"], [class*="DivPhotoVideoContainer"]'),
    ]
      .map((el): [Element, number] => [el, onScreen(el)])
      .filter(([, area]) => area > 20000)
      .sort((a, b) => b[1] - a[1])[0];
    const bestVideoArea = [...document.querySelectorAll<HTMLVideoElement>('video')]
      .filter((v) => !v.__rdMirror && v.readyState > 0)
      .reduce((max, v) => Math.max(max, onScreen(v)), 0);
    const photoBox = bestPhoto && bestPhoto[1] >= bestVideoArea ? bestPhoto[0] : null;
    return { author, id, kind, photoBox };
  }

  async function ttDownload(): Promise<void> {
    const { author, id, kind, photoBox } = ttCurrent();
    if (!id) {
      sendIpc({ t: 'dl', url: '', images: [] });
      return;
    }
    const safeAuthor = author || 'tiktok';
    const name = safeAuthor + ' - ' + id;
    if (photoBox) {
      const slides = [...photoBox.querySelectorAll<HTMLElement>('.swiper-slide:not(.swiper-slide-duplicate)')].sort(
        (a, b) => (+(a.dataset['swiperSlideIndex'] || 0) || 0) - (+(b.dataset['swiperSlideIndex'] || 0) || 0),
      );
      const images = new Map<string, string>();
      for (const s of slides.length ? slides : [photoBox]) {
        for (const img of s.querySelectorAll<HTMLImageElement>('img')) {
          const u = largest(img);
          if (u.startsWith('https://')) images.set(pathKey(u), u);
        }
      }
      sendIpc({ t: 'dl', url: `https://www.tiktok.com/@${safeAuthor}/photo/${id}`, images: [...images.values()], name });
    } else {
      const seg = kind === 'story' ? 'story' : 'video';
      sendIpc({ t: 'dl', url: `https://www.tiktok.com/@${safeAuthor}/${seg}/${id}`, video: true, images: [], name });
    }
  }

  function ttDownloadStory(root: Element): void {
    const { author, id } = ttCurrent();
    const user = author || location.pathname.match(/^\/@([^/]+)/)?.[1] || 'tiktok';
    const v = root.querySelector('video');
    if (v && id) {
      sendIpc({ t: 'dl', url: `https://www.tiktok.com/@${user}/video/${id}`, video: true, images: [], name: `${user} - story-${id}` });
      return;
    }
    const imgs = [...root.querySelectorAll<HTMLImageElement>('img')]
      .filter((i) => box(i).width > 160 && box(i).height > 160)
      .map(largest)
      .filter((u) => u.startsWith('https://'));
    const firstImg = imgs[0];
    if (firstImg) {
      sendIpc({ t: 'dl', url: location.href.split('?')[0] ?? location.href, images: [firstImg], name: `${user} - story-${id || Date.now()}` });
    } else if (id) {
      sendIpc({ t: 'dl', url: `https://www.tiktok.com/@${user}/video/${id}`, video: true, images: [], name: `${user} - story-${id}` });
    } else {
      sendIpc({ t: 'dl', url: '', images: [] });
    }
  }

  function ttDownloadAvatar(avatarEl: Element): void {
    const img =
      avatarEl.querySelector<HTMLImageElement>('img') || (avatarEl instanceof HTMLImageElement ? avatarEl : null);
    const u = img ? largest(img) : '';
    const user = location.pathname.match(/^\/@([^/]+)/)?.[1] || 'tiktok';
    if (u.startsWith('https://')) {
      sendIpc({ t: 'dl', url: location.href.split('?')[0] ?? location.href, images: [u], name: `${user} - profile` });
    } else {
      sendIpc({ t: 'dl', url: '', images: [] });
    }
  }

  function ttScan(): void {
    for (const like of document.querySelectorAll('[data-e2e="browse-like-icon"]')) {
      const slot = like.closest('button') || like.parentElement;
      const row = slot && slot.parentElement;
      if (!row || !box(like).width || row.querySelector('.rm-dl')) continue;
      const last = [...row.children].filter((c) => c.querySelector('[data-e2e^="browse-"]')).pop() || slot;
      if (last) last.after(makeButton('rm-dl-row', ttDownload));
    }
    for (const share of document.querySelectorAll('[data-e2e="share-icon"]')) {
      if (!box(share).width) continue;
      let slot: Element = share;
      let depth = 0;
      while (
        depth < 6 &&
        slot.parentElement &&
        !slot.parentElement.querySelector('[data-e2e="like-icon"], [data-e2e="comment-icon"]')
      ) {
        slot = slot.parentElement;
        depth++;
      }
      const column = slot.parentElement;
      if (
        !column ||
        !column.querySelector('[data-e2e="like-icon"], [data-e2e="comment-icon"]') ||
        column.querySelector(':scope > .rm-dl')
      ) {
        continue;
      }
      slot.after(makeButton('rm-dl-tt', ttDownload));
    }
    // TikTok Profile avatar download button.
    for (const av of document.querySelectorAll('[data-e2e="user-avatar"]')) {
      const r = box(av);
      if (r.width < 60 || r.height < 60) continue;
      const host = av.parentElement || av;
      if (!(host instanceof HTMLElement) || host.querySelector(':scope > .rm-dl')) continue;
      if (getComputedStyle(host).position === 'static') host.style.position = 'relative';
      const b = makeButton('rm-dl-ig', () => ttDownloadAvatar(av));
      b.style.top = 'auto';
      b.style.bottom = '2px';
      b.style.right = '2px';
      b.style.width = '28px';
      b.style.height = '28px';
      host.appendChild(b);
    }
    // TikTok Story viewer download button.
    const isStory = /\/story\/|\/stories\//i.test(location.pathname);
    for (const st of document.querySelectorAll<HTMLElement>(
      '[class*="StoryPlayer"], [class*="StoryContainer"], [data-e2e*="story-player"]',
    )) {
      const r = box(st);
      if (r.width < 200 || r.height < 260 || st.querySelector(':scope > .rm-dl')) continue;
      if (getComputedStyle(st).position === 'static') st.style.position = 'relative';
      st.appendChild(makeButton('rm-dl-ig', () => ttDownloadStory(st)));
    }
    if (isStory) {
      const v = [...document.querySelectorAll<HTMLVideoElement>('video')].find(
        (x) => !x.__rdMirror && box(x).width > 200 && box(x).height > 260,
      );
      const root = v && v.parentElement;
      if (root && !root.querySelector(':scope > .rm-dl')) {
        if (getComputedStyle(root).position === 'static') root.style.position = 'relative';
        root.appendChild(makeButton('rm-dl-ig', () => ttDownloadStory(root)));
      }
    }
  }

  // ---- Like / Save ----------------------------------------------------------
  function ttAction(kind: ActionKind): ActionTarget | null {
    const sel =
      kind === 'like'
        ? '[data-e2e="like-icon"], [data-e2e="browse-like-icon"]'
        : '[data-e2e="favorite-icon"], [data-e2e="browse-collect-icon"], [data-e2e="collect-icon"], [data-e2e="undefined-icon"]';
    const icon = closestVisible(document.querySelectorAll(sel), innerHeight / 2);
    if (!icon) return null;
    const btnEl = icon.closest<HTMLElement>('button, [role="button"]') || (icon instanceof HTMLElement ? icon : null);
    if (!btnEl) return null;
    const aria = btnEl.getAttribute('aria-label') || '';
    const pressed = btnEl.getAttribute('aria-pressed') === 'true';
    const svg = icon.querySelector('svg') || btnEl.querySelector('svg');
    const target = (svg && svg.querySelector('path, polygon')) || svg || icon;
    const rgb = parseRgb(getComputedStyle(target).fill) || parseRgb(getComputedStyle(target).color);
    const active =
      kind === 'like'
        ? pressed || /unlike|remove like/i.test(aria) || Boolean(rgb && rgb[0] > 200 && rgb[1] < 100 && rgb[2] < 120)
        : pressed || /remove from fav|unsave/i.test(aria) || Boolean(rgb && rgb[0] > 210 && rgb[1] > 150 && rgb[2] < 90);
    return { btn: btnEl, active };
  }

  // ---- 60 fps animated canvas PiP mirror ------------------------------------
  function currentMedia(skipEl?: HTMLVideoElement): CurrentMedia | null {
    const photos = [...document.querySelectorAll('[class*="DivPhotoPlayerContainer"], [class*="DivPhotoVideoContainer"]')];
    const videos = [...document.querySelectorAll<HTMLVideoElement>('video')].filter(
      (v) => !v.__rdMirror && v.readyState > 0 && v !== skipEl,
    );
    const shown = (el: Element): boolean => !el.checkVisibility || el.checkVisibility({ visibilityProperty: true });
    const scored: Array<[Element, number]> = [...photos, ...videos]
      .filter(shown)
      .map((el): [Element, number] => [el, onScreen(el)])
      .filter(([, a]) => a > 20000)
      .sort((a, b) => b[1] - a[1]);
    const best = scored[0];
    if (best) {
      const el = best[0];
      if (el instanceof HTMLVideoElement) return { video: el };
      const img =
        el.querySelector<HTMLImageElement>('.swiper-slide-active img') ||
        [...el.querySelectorAll<HTMLImageElement>('img')].sort((a, b) => onScreen(b) - onScreen(a))[0];
      return img ? { photo: img } : null;
    }
    // Fallback when main window is minimized/shrunk: keep tracking active playing video or slideshow photo.
    const playing =
      videos.find((v) => !v.paused && v.readyState >= 2 && v.videoWidth > 0) ||
      videos.find((v) => v.readyState >= 2 && v.videoWidth > 0);
    if (playing) return { video: playing };
    for (const ph of photos) {
      const img = ph.querySelector<HTMLImageElement>('.swiper-slide-active img, img');
      if (img && img.naturalWidth > 0) return { photo: img };
    }
    return null;
  }

  let activeCleanup: (() => void) | null = null;
  let photoPipOpening = false;
  window.__rdPhotoPipMirror = null;
  window.__rdMirrorVideo = null;
  window.__rdPhotoPip = async (from?: HTMLVideoElement): Promise<'ok' | 'none'> => {
    if (photoPipOpening) return 'ok';
    const first = currentMedia();
    if (!first) return 'none';
    photoPipOpening = true;
    if (activeCleanup) {
      activeCleanup();
      activeCleanup = null;
    }
    const MAX = 960;
    const FADE_MS = 220;
    const ease = (ms: number): number => {
      const t = Math.max(0, Math.min(1, ms / FADE_MS));
      return t * t * (3 - 2 * t);
    };
    let W = 720;
    let H = 1280;
    const sizeFor = (w: number, h: number): [number, number] => {
      if (!w || !h || !isFinite(w) || !isFinite(h)) return [W || 720, H || 1280];
      // Clamp extreme aspect ratios (9:16 to 16:10) so PiP never stretches too wide or skinny.
      const ratio = Math.max(0.5625, Math.min(1.6, w / h));
      const cw = ratio >= 1 ? MAX : Math.round(MAX * ratio);
      const ch = ratio >= 1 ? Math.round(MAX / ratio) : MAX;
      return [Math.max(2, Math.round(cw / 2) * 2), Math.max(2, Math.round(ch / 2) * 2)];
    };

    const images = new Map<string, HTMLImageElement>();
    const loadImage = (srcUrl: string): HTMLImageElement | null => {
      if (!srcUrl || !srcUrl.startsWith('http')) return null;
      let im = images.get(srcUrl);
      if (!im) {
        im = new Image();
        im.crossOrigin = 'anonymous';
        const imgRef = im;
        imgRef.onerror = () => {
          // Evict failed entries without mutating signed CDN query strings.
          if (images.get(srcUrl) === imgRef) images.delete(srcUrl);
        };
        imgRef.src = srcUrl;
        images.set(srcUrl, imgRef);
        if (images.size > 8) {
          const oldest = images.keys().next();
          if (!oldest.done) images.delete(oldest.value);
        }
      }
      return im;
    };
    const photoOf = (m: { photo: HTMLImageElement }): HTMLImageElement | null =>
      loadImage(largest(m.photo) || m.photo.currentSrc || m.photo.src);
    const dims = (el: DrawableSource): [number, number] =>
      el instanceof HTMLVideoElement
        ? [el.videoWidth, el.videoHeight]
        : el instanceof HTMLCanvasElement
          ? [el.width, el.height]
          : [el.naturalWidth, el.naturalHeight];
    const ready = (el: DrawableSource | null): el is DrawableSource =>
      Boolean(
        el &&
          (el instanceof HTMLVideoElement
            ? el.videoWidth > 0 && el.readyState >= 2
            : el instanceof HTMLCanvasElement
              ? el.width > 0 && el.height > 0
              : el.complete && el.naturalWidth > 0),
      );

    if (from && from.videoWidth) {
      [W, H] = sizeFor(from.videoWidth, from.videoHeight);
    } else if ('video' in first) {
      if (ready(first.video)) {
        const [dw, dh] = dims(first.video);
        [W, H] = sizeFor(dw, dh);
      }
    } else if (first.photo.naturalWidth > 0 && first.photo.naturalHeight > 0) {
      [W, H] = sizeFor(first.photo.naturalWidth, first.photo.naturalHeight);
    }

    const canvas = document.createElement('canvas');
    canvas.width = W;
    canvas.height = H;
    const ctx = canvas.getContext('2d');
    if (!ctx) {
      photoPipOpening = false;
      return 'none';
    }
    ctx.imageSmoothingQuality = 'high';

    const prev = document.createElement('canvas');
    const prevCtx = prev.getContext('2d');
    let hasPrev = false;
    if (from && from.videoWidth && prevCtx) {
      prev.width = W;
      prev.height = H;
      prevCtx.drawImage(from, 0, 0, W, H);
      hasPrev = true;
    }
    const snapshot = (): void => {
      if (!prevCtx) return;
      prev.width = W;
      prev.height = H;
      prevCtx.drawImage(canvas, 0, 0);
      hasPrev = true;
    };

    let target: [number, number] = [W, H];
    let src: DrawableSource | null = null;
    let fadeFrom = hasPrev ? performance.now() : -1e9;
    let settled = false;
    let raf = 0;
    let timer = 0;
    let settleTimer = 0;
    let stopped = false;

    const cover = (w: number, h: number): [number, number, number, number] => {
      const k = Math.max(W / w, H / h);
      return [(W - w * k) / 2, (H - h * k) / 2, w * k, h * k];
    };
    const contain = (w: number, h: number): [number, number, number, number] => {
      const k = Math.min(W / w, H / h);
      return [(W - w * k) / 2, (H - h * k) / 2, w * k, h * k];
    };

    const v = document.createElement('video');
    v.muted = true;
    v.playsInline = true;
    v.__rdMirror = true;
    v.dataset['rdMirror'] = '';
    v.style.cssText = 'position:fixed;left:-10px;top:-10px;width:2px;height:2px;opacity:0;pointer-events:none';
    document.documentElement.appendChild(v);
    window.__rdMirrorVideo = v;

    // Finding the current post walks the page and measures layout, so reuse the
    // answer briefly. Kicks (skip, play, seek) look again straight away.
    const MEDIA_MS = 200;
    let media: CurrentMedia | null = null;
    let mediaAt = -1e9;
    const findMedia = (now: number): CurrentMedia | null => {
      const el = media ? ('video' in media ? media.video : media.photo) : null;
      const gone = Boolean(el && (!el.isConnected || (media && 'video' in media && media.video.readyState === 0)));
      if (!el || gone || now - mediaAt >= MEDIA_MS) {
        media = currentMedia(v);
        mediaAt = now;
      }
      return media;
    };
    // Redraw only when the video shows a new frame. Chromium can stop reporting
    // frames (e.g. while minimized), so after VFC_MS of silence draw every tick.
    const VFC_MS = 100;
    let vfcEl: HTMLVideoElement | null = null;
    let vfcGen = 0;
    let vfcAt = -1e9;
    let fresh = false;
    const watchFrames = (el: HTMLVideoElement | null): void => {
      if (el === vfcEl) return;
      vfcEl = el;
      vfcAt = -1e9;
      fresh = false;
      const gen = ++vfcGen;
      if (!el || typeof el.requestVideoFrameCallback !== 'function') return;
      const onFrame = (): void => {
        if (stopped || gen !== vfcGen) return;
        vfcAt = performance.now();
        fresh = true;
        el.requestVideoFrameCallback(onFrame);
      };
      el.requestVideoFrameCallback(onFrame);
    };

    const schedule = (wait: number): void => {
      if (!wait && !document.hidden) raf = requestAnimationFrame(frame);
      else timer = window.setTimeout(frame, wait || 16);
    };
    const frame = (): void => {
      if (stopped) return;
      v.__rdLastFrame = performance.now();
      try {
        drawFrame();
      } catch {
        schedule(100);
      }
    };
    const drawFrame = (): void => {
      const now = performance.now();
      const m = findMedia(now);
      let el: DrawableSource | null = null;
      if (m && 'video' in m) {
        window.__rdPhotoPipMirror = m.video;
        if (m.video.paused && !window.__rdUserPaused && !m.video.__rdAutoPlayed) {
          m.video.__rdAutoPlayed = true;
          m.video.play().catch(() => {});
        }
        if (ready(m.video)) el = m.video;
      } else if (m && 'photo' in m) {
        window.__rdPhotoPipMirror = null;
        const im = photoOf(m);
        if (ready(im)) el = im;
      }
      if (src instanceof HTMLVideoElement && (!src.isConnected || !ready(src))) {
        if (!hasPrev && W > 0 && H > 0) snapshot();
        src = null;
      }
      if (el && el !== src) {
        if (src) {
          snapshot();
          fadeFrom = now;
        }
        src = el;
        settled = false;
      }
      watchFrames(src instanceof HTMLVideoElement ? src : null);
      const locked = Boolean(getFilters().lockPipSize);
      if (!locked && ready(src)) {
        const [dw, dh] = dims(src);
        if (dw > 0 && dh > 0) {
          const [tw, th] = sizeFor(dw, dh);
          const curRatio = W / Math.max(1, H);
          const newRatio = tw / Math.max(1, th);
          // Only resize the PiP window when aspect ratio shifts meaningfully (>= 10%),
          // and snap canvas size in one clean step so Chromium never blows up 3x mid-morph.
          if (Math.abs(newRatio / curRatio - 1) >= 0.10 && (tw !== target[0] || th !== target[1])) {
            if (performance.now() - fadeFrom > 50) {
              snapshot();
              fadeFrom = now;
            }
            sendIpc({ t: 'pipbusy' });
            target = [tw, th];
            W = canvas.width = tw;
            H = canvas.height = th;
            ctx.imageSmoothingQuality = 'high';
            settled = false;
            window.clearTimeout(settleTimer);
            const emitSettled = (): void => {
              if (stopped) return;
              window.clearTimeout(settleTimer);
              settleTimer = 0;
              sendIpc({ t: 'pipsettled' });
            };
            v.addEventListener('resize', emitSettled, { once: true });
            settleTimer = window.setTimeout(() => {
              v.removeEventListener('resize', emitSettled);
              emitSettled();
            }, 150);
          }
        }
      }
      if (v.paused && !window.__rdUserPaused && document.pictureInPictureElement === v) {
        v.__rdSyncingPlay = true;
        v.play().catch(() => {});
        window.setTimeout(() => {
          v.__rdSyncingPlay = false;
        }, 0);
      }
      const fade = ease(now - fadeFrom);
      const moving = fade < 1;
      const srcReady = ready(src);
      const live = srcReady && src instanceof HTMLVideoElement && !src.paused;
      const hasPrevFrame = hasPrev && prev.width > 0 && prev.height > 0;
      const fit = locked ? contain : cover;
      const newFrame = srcReady && (fresh || (live && now - vfcAt > VFC_MS));
      if ((moving || newFrame || !settled) && (srcReady || hasPrevFrame)) {
        fresh = false;
        ctx.globalAlpha = 1;
        ctx.fillStyle = '#000';
        ctx.fillRect(0, 0, W, H);
        if (hasPrevFrame && (fade < 1 || !srcReady)) {
          try {
            ctx.drawImage(prev, ...fit(prev.width, prev.height));
          } catch {
            /* ignore */
          }
        }
        if (srcReady && src) {
          const [dw, dh] = dims(src);
          if (dw > 0 && dh > 0) {
            ctx.globalAlpha = hasPrevFrame && fade < 1 ? fade : 1;
            try {
              ctx.drawImage(src, ...fit(dw, dh));
            } catch {
              /* ignore */
            }
            ctx.globalAlpha = 1;
          }
        }
        settled = !moving && srcReady;
      }
      schedule(moving || live || !srcReady ? 0 : 250);
    };

    v.__rdKick = () => {
      settled = false;
      mediaAt = -1e9;
      cancelAnimationFrame(raf);
      window.clearTimeout(timer);
      frame();
    };
    frame();
    v.srcObject = canvas.captureStream(60);

    let sound: HTMLMediaElement | null = null;
    const postSound = (): HTMLMediaElement | null =>
      [...document.querySelectorAll<HTMLMediaElement>('audio, video')].filter((m) => m !== v && !m.paused)[0] ?? null;

    v.addEventListener('pause', () => {
      if (v.__rdSyncingPlay || !document.pictureInPictureElement) return;
      window.__rdUserPaused = true;
      sound = postSound();
      if (sound) sound.pause();
    });
    v.addEventListener('play', () => {
      if (v.__rdSyncingPlay) return;
      window.__rdUserPaused = false;
      if (sound) sound.play().catch(() => {});
      sound = null;
    });
    v.addEventListener('volumechange', () => {
      if (v.__rdSyncing) {
        v.__rdSyncing = false;
        return;
      }
      if (!document.pictureInPictureElement) return;
      if (window.__rdSetPipMuted) window.__rdSetPipMuted(v.muted);
      const m = window.__rdPipMedia && window.__rdPipMedia();
      if (m) m.muted = v.muted;
    });

    const cleanup = (): void => {
      if (stopped) return;
      stopped = true;
      sound = null;
      watchFrames(null);
      cancelAnimationFrame(raf);
      window.clearTimeout(timer);
      window.clearTimeout(settleTimer);
      if (v.srcObject instanceof MediaStream) {
        v.srcObject.getTracks().forEach((t) => t.stop());
      }
      v.srcObject = null;
      v.remove();
      images.clear();
      canvas.width = canvas.height = prev.width = prev.height = 0;
      if (window.__rdMirrorVideo === v) {
        window.__rdMirrorVideo = null;
        window.__rdPhotoPipMirror = null;
        window.__rdPipWindow = null;
      }
      if (activeCleanup === cleanup) activeCleanup = null;
    };
    activeCleanup = cleanup;
    v.addEventListener('leavepictureinpicture', cleanup, { once: true });
    try {
      await v.play();
      window.__rdPipWindow = await v.requestPictureInPicture();
    } catch (e) {
      cleanup();
      throw e;
    } finally {
      photoPipOpening = false;
    }
    if (window.__rdBindPipButtons) window.__rdBindPipButtons();
    return 'ok';
  };

  // Keep TikTok's own player from stealing the PiP window away from our mirror.
  const nativePip = HTMLVideoElement.prototype.requestPictureInPicture;
  HTMLVideoElement.prototype.requestPictureInPicture = function (this: HTMLVideoElement): Promise<PictureInPictureWindow> {
    const p = getPipVideo();
    if (p && p.__rdMirror && this !== p && window.__rdPipWindow) {
      return Promise.resolve(window.__rdPipWindow);
    }
    return nativePip.call(this);
  };

  let switching = false;
  let failures = 0;
  let pipWatchTimer = 0;
  const checkPipWatchdog = (): void => {
    const p = getPipVideo();
    if (!p) {
      if (pipWatchTimer) {
        window.clearInterval(pipWatchTimer);
        pipWatchTimer = 0;
      }
      return;
    }
    if (switching) return;
    if (p.__rdMirror) {
      if (performance.now() - (p.__rdLastFrame || 0) > 1500 && p.__rdKick) p.__rdKick();
      return;
    }
    const m = currentMedia();
    if (!m) return;
    if (failures >= 3) {
      if ('video' in m && m.video !== p) nativePip.call(m.video).catch(() => {});
      return;
    }
    switching = true;
    const photoPip = window.__rdPhotoPip;
    if (!photoPip) {
      switching = false;
      return;
    }
    photoPip(p)
      .then(() => {
        failures = 0;
      })
      .catch(() => {
        failures++;
      })
      .finally(() => {
        switching = false;
      });
  };
  document.addEventListener(
    'enterpictureinpicture',
    (e) => {
      if (e.target instanceof HTMLVideoElement && e.target.__rdMirror) failures = 0;
      if (!pipWatchTimer) pipWatchTimer = window.setInterval(checkPipWatchdog, 250);
    },
    true,
  );
  document.addEventListener(
    'leavepictureinpicture',
    () => {
      window.setTimeout(() => {
        if (!document.pictureInPictureElement) {
          failures = 0;
          if (pipWatchTimer) {
            window.clearInterval(pipWatchTimer);
            pipWatchTimer = 0;
          }
        }
      }, 0);
    },
    true,
  );

  registerAdapter({
    id: 'tiktok',
    cssRules(f, hide) {
      if (f.hideLive) hide('a[href^="/live"], [data-e2e="nav-live"], [data-e2e="live-side-nav-item"]');
      if (f.hideShop) hide('a[href*="/shop"], [data-e2e="nav-shop"]');
      if (f.hideCounts) {
        hide(
          '[data-e2e="like-count"], [data-e2e="comment-count"], [data-e2e="share-count"], ' +
            '[data-e2e="undefined-count"], [data-e2e="video-views"], [data-e2e="browse-like-count"], ' +
            '[data-e2e="browse-comment-count"], [data-e2e="followers-count"]',
        );
      }
    },
    feedItem: (el) => (el ? el.closest('[data-e2e="recommend-list-item-container"], article, [class*="DivItemContainer"]') : null),
    scanDownloads: ttScan,
    downloadCurrent: ttDownload,
    action: ttAction,
    skip(dir) {
      const btn = document.querySelector<HTMLElement>(
        `[data-e2e="feed-navigation-${dir < 0 ? 'prev' : 'next'}"]:not([disabled])`,
      );
      if (btn) btn.click();
      else {
        const key = dir < 0 ? 'ArrowUp' : 'ArrowDown';
        for (const type of ['keydown', 'keyup'] as const) {
          document.body.dispatchEvent(new KeyboardEvent(type, { key, code: key, keyCode: dir < 0 ? 38 : 40, bubbles: true }));
        }
      }
    },
    onStart() {
      trackDirection();
      let adTimer = 0;
      const scheduleSkip = (): void => {
        if (adTimer) return;
        adTimer = window.setTimeout(() => {
          adTimer = 0;
          skipTikTokAd();
        }, 180);
      };
      new MutationObserver(scheduleSkip).observe(document.documentElement, {
        childList: true,
        subtree: true,
        characterData: true,
      });
      window.setInterval(skipTikTokAd, 1500);
    },
  });
})();
