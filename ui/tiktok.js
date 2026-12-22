// TikTok website adapter: feed ad stripping, sponsored/keyword skip, download
// buttons, Like/Save detection, and 60 fps canvas PiP mirror (video + photo).
(() => {
  const RD = window.__RD;
  if (!RD || !/(^|\.)tiktok\.com$/.test(location.hostname)) return;
  const { post, box, onScreen, largest, pathKey, parseRgb, closestVisible, shortTexts, makeButton, SPONSORED, getFilters, mutedWords } = RD;

  // ---- Strip sponsored items from TikTok feed JSON before they load ---------
  const isTikTokAd = (it) => !!it && typeof it === 'object' && !!(
    it.isAd || it.is_ad || it.isAdVirtual || it.adAuthorization || it.ad_info || it.adInfo ||
    it.brandOrganicType || it.commerceInfo?.adSource || it.adLabelVersion);
  const FEED_API = /\/api\/(recommend|preload|following|repost|related|explore)\/item_list|\/api\/(foryou|feed)\b/;
  window.__rdAds = { dropped: 0, seen: 0, sample: [] };
  function cleanFeed(text) {
    if (!getFilters().hideSponsored || typeof text !== 'string' || text.indexOf('itemList') < 0) return text;
    try {
      const data = JSON.parse(text);
      const list = data.itemList || data.item_list;
      if (!Array.isArray(list)) return text;
      const kept = list.filter((it) => !isTikTokAd(it));
      window.__rdAds.seen += list.length;
      const n = list.length - kept.length;
      if (!n) return text;
      window.__rdAds.dropped += n;
      if (window.__rdAds.sample.length < 10) {
        list.filter(isTikTokAd).slice(0, 3).forEach((it) => window.__rdAds.sample.push(Object.keys(it).filter((k) => /ad|brand|commerce/i.test(k))));
      }
      if (data.itemList) data.itemList = kept; else data.item_list = kept;
      post({ t: 'hidden', n });
      return JSON.stringify(data);
    } catch (e) { return text; }
  }
  const origFetch = window.fetch;
  window.fetch = async function (input, init) {
    const res = await origFetch.apply(this, arguments);
    const url = typeof input === 'string' ? input : input && input.url || '';
    if (!FEED_API.test(url) || !res.ok) return res;
    try {
      const text = cleanFeed(await res.clone().text());
      return new Response(text, { status: res.status, statusText: res.statusText, headers: res.headers });
    } catch (e) { return res; }
  };
  const XHR = XMLHttpRequest.prototype;
  const origOpen = XHR.open;
  XHR.open = function (method, url) { this.__rdFeed = FEED_API.test(String(url)); return origOpen.apply(this, arguments); };
  for (const prop of ['responseText', 'response']) {
    const d = Object.getOwnPropertyDescriptor(XHR, prop);
    Object.defineProperty(XHR, prop, { configurable: true, get() {
      const v = d.get.call(this);
      if (!this.__rdFeed || this.readyState !== 4) return v;
      if (this.__rdClean === undefined) {
        const raw = typeof v === 'string' ? v : this.responseType === 'json' && v ? JSON.stringify(v) : null;
        this.__rdClean = raw == null ? null : cleanFeed(raw);
      }
      if (this.__rdClean == null) return v;
      return prop === 'response' && this.responseType === 'json' ? JSON.parse(this.__rdClean) : this.__rdClean;
    } });
  }

  // ---- Skip sponsored / muted-keyword overlay posts -------------------------
  let scrollDir = 1, lastSkip = 0;
  function trackDirection() {
    addEventListener('keydown', (e) => { if (e.key === 'ArrowUp') scrollDir = -1; else if (e.key === 'ArrowDown') scrollDir = 1; }, true);
    addEventListener('wheel', (e) => { if (e.deltaY) scrollDir = e.deltaY < 0 ? -1 : 1; }, { capture: true, passive: true });
    addEventListener('click', (e) => {
      const b = e.isTrusted && e.target.closest && e.target.closest('[data-e2e^="feed-navigation-"]');
      if (b) scrollDir = b.getAttribute('data-e2e').endsWith('prev') ? -1 : 1;
    }, true);
  }
  function skipTikTokAd() {
    const f = getFilters();
    const kw = mutedWords();
    if ((!f.hideSponsored && !kw.length) || document.hidden) return;
    const layer = document.querySelector('[data-e2e="anchoring-description-layer"]');
    if (!layer) return;
    let skipIt = false;
    shortTexts(layer, kw.length ? 200 : 30, (n, t) => {
      if (f.hideSponsored && SPONSORED.has(t)) skipIt = true;
      else if (kw.length) { const low = t.toLowerCase(); if (kw.some((w) => low.includes(w))) skipIt = true; }
    });
    if (!skipIt || Date.now() - lastSkip < 900) return;
    const btn = (scrollDir < 0 && document.querySelector('[data-e2e="feed-navigation-prev"]:not([disabled])')) ||
      document.querySelector('[data-e2e="feed-navigation-next"]:not([disabled])');
    if (!btn) return;
    lastSkip = Date.now();
    btn.click();
    post({ t: 'hidden', n: 1 });
  }

  // ---- Downloads ------------------------------------------------------------
  function ttCurrent() {
    const fromUrl = location.pathname.match(/^\/@([^/]+)\/(video|photo|story)\/(\d+)/);
    const author = fromUrl ? fromUrl[1] :
      (document.querySelector('[data-e2e="anchoring-description-layer"] a[href^="/@"], [data-e2e="browse-username"], a[data-e2e="video-author-avatar"], [data-e2e="user-title"]')
        ?.getAttribute('href') || document.querySelector('[data-e2e="user-title"]')?.textContent || '').trim().replace(/^@|^\/@/, '').split(/[/?]/)[0];
    const idEl = document.querySelector('[data-e2e="anchoring-player-column"] [id^="xgwrapper-"]') || document.querySelector('[data-more-menu-item-id]');
    const id = fromUrl ? fromUrl[3] : (idEl && (idEl.getAttribute('data-more-menu-item-id') || idEl.id.split('-').pop()));
    const kind = fromUrl ? fromUrl[2] : 'video';
    const photoBox = [...document.querySelectorAll('[class*="DivPhotoPlayerContainer"], [class*="DivPhotoVideoContainer"]')]
      .sort((a, b) => box(b).height - box(a).height)[0];
    return { author, id, kind, photoBox: photoBox && box(photoBox).height > 100 ? photoBox : null };
  }
  async function ttDownload() {
    const { author, id, kind, photoBox } = ttCurrent();
    if (!id) { post({ t: 'dl', url: '', images: [] }); return; }
    const name = (author || 'tiktok') + ' - ' + id;
    if (photoBox) {
      const slides = [...photoBox.querySelectorAll('.swiper-slide:not(.swiper-slide-duplicate)')]
        .sort((a, b) => (+a.dataset.swiperSlideIndex || 0) - (+b.dataset.swiperSlideIndex || 0));
      const images = new Map();
      for (const s of slides.length ? slides : [photoBox]) {
        for (const img of s.querySelectorAll('img')) { const u = largest(img); if (u.startsWith('https://')) images.set(pathKey(u), u); }
      }
      post({ t: 'dl', url: `https://www.tiktok.com/@${author}/photo/${id}`, images: [...images.values()], name });
    } else {
      const seg = kind === 'story' ? 'story' : 'video';
      post({ t: 'dl', url: `https://www.tiktok.com/@${author || 'tiktok'}/${seg}/${id}`, video: true, images: [], name });
    }
  }
  function ttDownloadStory(root) {
    const { author, id } = ttCurrent();
    const user = author || (location.pathname.match(/^\/@([^/]+)/)?.[1]) || 'tiktok';
    const v = root.querySelector('video');
    if (v && id) {
      post({ t: 'dl', url: `https://www.tiktok.com/@${user}/video/${id}`, video: true, images: [], name: `${user} - story-${id}` });
      return;
    }
    const imgs = [...root.querySelectorAll('img')]
      .filter((i) => box(i).width > 160 && box(i).height > 160)
      .map(largest)
      .filter((u) => u.startsWith('https://'));
    if (imgs.length) {
      post({ t: 'dl', url: location.href.split('?')[0], images: [imgs[0]], name: `${user} - story-${id || Date.now()}` });
    } else if (id) {
      post({ t: 'dl', url: `https://www.tiktok.com/@${user}/video/${id}`, video: true, images: [], name: `${user} - story-${id}` });
    } else {
      post({ t: 'dl', url: '', images: [] });
    }
  }
  function ttDownloadAvatar(avatarEl) {
    const img = avatarEl.querySelector('img') || (avatarEl.tagName === 'IMG' ? avatarEl : null);
    const u = img ? largest(img) : '';
    const user = (location.pathname.match(/^\/@([^/]+)/)?.[1]) || 'tiktok';
    if (u.startsWith('https://')) {
      post({ t: 'dl', url: location.href.split('?')[0], images: [u], name: `${user} - profile` });
    } else {
      post({ t: 'dl', url: '', images: [] });
    }
  }
  function ttScan() {
    for (const like of document.querySelectorAll('[data-e2e="browse-like-icon"]')) {
      const slot = like.closest('button') || like.parentElement;
      const row = slot && slot.parentElement;
      if (!row || !box(like).width || row.querySelector('.rm-dl')) continue;
      const last = [...row.children].filter((c) => c.querySelector('[data-e2e^="browse-"]')).pop() || slot;
      last.after(makeButton('rm-dl-row', ttDownload));
    }
    for (const share of document.querySelectorAll('[data-e2e="share-icon"]')) {
      if (!box(share).width) continue;
      let slot = share;
      while (slot.parentElement && !slot.parentElement.querySelector('[data-e2e="like-icon"], [data-e2e="comment-icon"]')) slot = slot.parentElement;
      const column = slot.parentElement;
      if (!column || column.querySelector(':scope > .rm-dl')) continue;
      slot.after(makeButton('rm-dl-tt', ttDownload));
    }
    // TikTok Profile avatar download button.
    for (const av of document.querySelectorAll('[data-e2e="user-avatar"]')) {
      const r = box(av);
      if (r.width < 60 || r.height < 60) continue;
      const host = av.parentElement || av;
      if (host.querySelector(':scope > .rm-dl')) continue;
      if (getComputedStyle(host).position === 'static') host.style.position = 'relative';
      const b = makeButton('rm-dl-ig', () => ttDownloadAvatar(av));
      b.style.top = 'auto'; b.style.bottom = '2px'; b.style.right = '2px';
      b.style.width = '28px'; b.style.height = '28px';
      host.appendChild(b);
    }
    // TikTok Story viewer download button.
    const isStory = /\/story\/|\/stories\//i.test(location.pathname);
    for (const st of document.querySelectorAll('[class*="StoryPlayer"], [class*="StoryContainer"], [data-e2e*="story-player"]')) {
      const r = box(st);
      if (r.width < 200 || r.height < 260 || st.querySelector(':scope > .rm-dl')) continue;
      if (getComputedStyle(st).position === 'static') st.style.position = 'relative';
      st.appendChild(makeButton('rm-dl-ig', () => ttDownloadStory(st)));
    }
    if (isStory) {
      const v = [...document.querySelectorAll('video')].find((x) => !x.__rdMirror && box(x).width > 200 && box(x).height > 260);
      const root = v && v.parentElement;
      if (root && !root.querySelector(':scope > .rm-dl')) {
        if (getComputedStyle(root).position === 'static') root.style.position = 'relative';
        root.appendChild(makeButton('rm-dl-ig', () => ttDownloadStory(root)));
      }
    }
  }

  // ---- Like / Save ----------------------------------------------------------
  function ttAction(kind) {
    const sel = kind === 'like'
      ? '[data-e2e="like-icon"], [data-e2e="browse-like-icon"]'
      : '[data-e2e="favorite-icon"], [data-e2e="browse-collect-icon"], [data-e2e="collect-icon"], [data-e2e="undefined-icon"]';
    const icon = closestVisible(document.querySelectorAll(sel), innerHeight / 2);
    if (!icon) return null;
    const btn = icon.closest('button, [role="button"]') || icon;
    const aria = btn.getAttribute('aria-label') || '';
    const pressed = btn.getAttribute('aria-pressed') === 'true';
    const svg = icon.querySelector('svg') || btn.querySelector('svg');
    const target = (svg && svg.querySelector('path, polygon')) || svg || icon;
    const rgb = parseRgb(getComputedStyle(target).fill) || parseRgb(getComputedStyle(target).color);
    const active = kind === 'like'
      ? pressed || /unlike|remove like/i.test(aria) || !!(rgb && rgb[0] > 200 && rgb[1] < 100 && rgb[2] < 120)
      : pressed || /remove from fav|unsave/i.test(aria) || !!(rgb && rgb[0] > 210 && rgb[1] > 150 && rgb[2] < 90);
    return { btn, active };
  }

  // ---- 60 fps animated canvas PiP mirror ------------------------------------
  function currentMedia(skipEl) {
    const photos = [...document.querySelectorAll('[class*="DivPhotoPlayerContainer"], [class*="DivPhotoVideoContainer"]')];
    const videos = [...document.querySelectorAll('video')].filter((v) => v.readyState > 0 && v !== skipEl);
    const shown = (el) => !el.checkVisibility || el.checkVisibility({ visibilityProperty: true });
    const best = [...photos, ...videos].filter(shown).map((el) => [el, onScreen(el)]).filter(([, a]) => a > 20000).sort((a, b) => b[1] - a[1])[0];
    if (best) {
      const el = best[0];
      if (el.tagName === 'VIDEO') return { video: el };
      const img = el.querySelector('.swiper-slide-active img') ||
        [...el.querySelectorAll('img')].sort((a, b) => onScreen(b) - onScreen(a))[0];
      return img ? { photo: img } : null;
    }
    // Fallback when main window is minimized/shrunk: keep tracking the active playing or ready video.
    const playing = videos.find((v) => !v.paused && v.readyState >= 2 && v.videoWidth > 0)
      || videos.find((v) => v.readyState >= 2 && v.videoWidth > 0);
    return playing ? { video: playing } : null;
  }
  window.__rdPhotoPipMirror = null;
  window.__rdMirrorVideo = null;
  window.__rdPhotoPip = async (from) => {
    const first = currentMedia();
    if (!first) return 'none';
    const MAX = 960;
    const FADE_MS = 220;
    const ease = (ms) => { const t = Math.max(0, Math.min(1, ms / FADE_MS)); return t * t * (3 - 2 * t); };
    const sizeFor = (w, h) => {
      if (!w || !h || !isFinite(w) || !isFinite(h)) return [W || 720, H || 1280];
      // Clamp extreme aspect ratios (9:16 to 16:10) so PiP never stretches too wide or skinny.
      const ratio = Math.max(0.5625, Math.min(1.6, w / h));
      const cw = ratio >= 1 ? MAX : Math.round(MAX * ratio);
      const ch = ratio >= 1 ? Math.round(MAX / ratio) : MAX;
      return [Math.max(2, Math.round(cw / 2) * 2), Math.max(2, Math.round(ch / 2) * 2)];
    };
    const images = new Map();
    const loadImage = (src) => {
      let im = images.get(src);
      if (!im) {
        im = new Image();
        im.crossOrigin = 'anonymous';
        im.onerror = () => {
          if (!im.__retried) {
            im.__retried = true;
            im.src = src + (src.includes('?') ? '&' : '?') + '_rd=1';
          }
        };
        im.src = src;
        images.set(src, im);
        if (images.size > 8) images.delete(images.keys().next().value);
      }
      return im;
    };
    const photoOf = (m) => loadImage(largest(m.photo) || m.photo.currentSrc || m.photo.src);
    const dims = (el) => (el.tagName === 'VIDEO' ? [el.videoWidth, el.videoHeight] : el.tagName === 'CANVAS' ? [el.width, el.height] : [el.naturalWidth, el.naturalHeight]);
    const ready = (el) => el && (el.tagName === 'VIDEO' ? el.videoWidth > 0 && el.readyState >= 2 : el.complete && el.naturalWidth > 0);

    let [W, H] = from && from.videoWidth ? sizeFor(from.videoWidth, from.videoHeight) : [720, 1280];
    if (!from) {
      const el = first.video || photoOf(first);
      if (ready(el)) [W, H] = sizeFor(...dims(el));
    }
    const canvas = document.createElement('canvas');
    canvas.width = W; canvas.height = H;
    const ctx = canvas.getContext('2d');
    ctx.imageSmoothingQuality = 'high';
    const prev = document.createElement('canvas');
    let hasPrev = false;
    if (from && from.videoWidth) { prev.width = W; prev.height = H; prev.getContext('2d').drawImage(from, 0, 0, W, H); hasPrev = true; }
    const snapshot = () => { prev.width = W; prev.height = H; prev.getContext('2d').drawImage(canvas, 0, 0); hasPrev = true; };

    let target = [W, H], src = null, fadeFrom = hasPrev ? performance.now() : -1e9, settled = false;
    let raf = 0, timer = 0, stopped = false;
    const cover = (w, h) => { const k = Math.max(W / w, H / h); return [(W - w * k) / 2, (H - h * k) / 2, w * k, h * k]; };
    const contain = (w, h) => { const k = Math.min(W / w, H / h); return [(W - w * k) / 2, (H - h * k) / 2, w * k, h * k]; };

    const v = document.createElement('video');
    v.muted = true; v.playsInline = true; v.__rdMirror = true; v.dataset.rdMirror = '';
    v.style.cssText = 'position:fixed;left:-10px;top:-10px;width:2px;height:2px;opacity:0;pointer-events:none';
    document.documentElement.appendChild(v);
    window.__rdMirrorVideo = v;

    // Finding the current post walks the page and measures layout, so reuse the
    // answer briefly. Kicks (skip, play, seek) look again straight away.
    const MEDIA_MS = 200;
    let media = null, mediaAt = -1e9;
    const findMedia = (now) => {
      const el = media && (media.video || media.photo);
      const gone = el && (!el.isConnected || (media.video && el.readyState === 0));
      if (!el || gone || now - mediaAt >= MEDIA_MS) { media = currentMedia(v); mediaAt = now; }
      return media;
    };
    // Redraw only when the video shows a new frame. Chromium can stop reporting
    // frames (e.g. while minimized), so after VFC_MS of silence draw every tick.
    const VFC_MS = 100;
    let vfcEl = null, vfcGen = 0, vfcAt = -1e9, fresh = false;
    const watchFrames = (el) => {
      if (el === vfcEl) return;
      vfcEl = el; vfcAt = -1e9; fresh = false;
      const gen = ++vfcGen;
      if (!el || !el.requestVideoFrameCallback) return;
      const onFrame = () => {
        if (stopped || gen !== vfcGen) return;
        vfcAt = performance.now(); fresh = true;
        el.requestVideoFrameCallback(onFrame);
      };
      el.requestVideoFrameCallback(onFrame);
    };

    const frame = () => {
      if (stopped) return;
      v.__rdLastFrame = performance.now();
      try { drawFrame(); } catch (e) { schedule(100); }
    };
    const drawFrame = () => {
      const now = performance.now();
      const m = findMedia(now);
      let el = null;
      if (m && m.video) {
        window.__rdPhotoPipMirror = m.video;
        if (m.video.paused && !window.__rdUserPaused && !m.video.__rdAutoPlayed) {
          m.video.__rdAutoPlayed = true;
          m.video.play().catch(() => {});
        }
        if (ready(m.video)) el = m.video;
      } else if (m && m.photo) {
        window.__rdPhotoPipMirror = null;
        const im = photoOf(m);
        if (ready(im)) el = im;
      }
      if (src && src.tagName === 'VIDEO' && (!src.isConnected || !ready(src))) {
        if (!hasPrev && W > 0 && H > 0) snapshot();
        src = null;
      }
      if (el && el !== src) { if (src) { snapshot(); fadeFrom = now; } src = el; settled = false; }
      watchFrames(src && src.tagName === 'VIDEO' ? src : null);
      const locked = !!getFilters().lockPipSize;
      if (!locked && src && ready(src)) {
        const [dw, dh] = dims(src);
        if (dw > 0 && dh > 0) {
          const [tw, th] = sizeFor(dw, dh);
          const curRatio = W / Math.max(1, H);
          const newRatio = tw / Math.max(1, th);
          // Only resize the PiP window when aspect ratio shifts meaningfully (>= 10%),
          // and snap canvas size in one clean step so Chromium never blows up 3x mid-morph.
          if (Math.abs(newRatio / curRatio - 1) >= 0.10 && (tw !== target[0] || th !== target[1])) {
            if (performance.now() - fadeFrom > 50) { snapshot(); fadeFrom = now; }
            target = [tw, th];
            W = canvas.width = tw;
            H = canvas.height = th;
            ctx.imageSmoothingQuality = 'high';
            settled = false;
            post({ t: 'pipsettled' });
          }
        }
      }
      if (v.paused && !window.__rdUserPaused && document.pictureInPictureElement === v) {
        v.__rdSyncingPlay = true;
        v.play().catch(() => {});
        setTimeout(() => { v.__rdSyncingPlay = false; }, 0);
      }
      const fade = ease(now - fadeFrom);
      const moving = fade < 1;
      const srcReady = !!(src && ready(src));
      const live = srcReady && src.tagName === 'VIDEO' && !src.paused;
      const hasPrevFrame = hasPrev && prev.width > 0 && prev.height > 0;
      const fit = locked ? contain : cover;
      const newFrame = srcReady && (fresh || (live && now - vfcAt > VFC_MS));
      if ((moving || newFrame || !settled) && (srcReady || hasPrevFrame)) {
        fresh = false;
        ctx.globalAlpha = 1;
        ctx.fillStyle = '#000'; ctx.fillRect(0, 0, W, H);
        if (hasPrevFrame && (fade < 1 || !srcReady)) {
          try { ctx.drawImage(prev, ...fit(prev.width, prev.height)); } catch (e) {}
        }
        if (srcReady) {
          const [dw, dh] = dims(src);
          if (dw > 0 && dh > 0) {
            ctx.globalAlpha = hasPrevFrame && fade < 1 ? fade : 1;
            try { ctx.drawImage(src, ...fit(dw, dh)); } catch (e) {}
            ctx.globalAlpha = 1;
          }
        }
        settled = !moving && srcReady;
      }
      schedule(moving || live || !srcReady ? 0 : 250);
    };
    const schedule = (wait) => {
      if (!wait && !document.hidden) raf = requestAnimationFrame(frame);
      else timer = setTimeout(frame, wait || 16);
    };
    v.__rdKick = () => { settled = false; mediaAt = -1e9; cancelAnimationFrame(raf); clearTimeout(timer); frame(); };
    frame();
    v.srcObject = canvas.captureStream(60);

    let sound = null;
    const postSound = () => [...document.querySelectorAll('audio, video')].filter((m) => m !== v && !m.paused)[0] || null;
    v.addEventListener('pause', () => {
      if (v.__rdSyncingPlay || !document.pictureInPictureElement) return;
      sound = postSound();
      if (sound) sound.pause();
    });
    v.addEventListener('play', () => {
      if (v.__rdSyncingPlay) return;
      if (sound) sound.play().catch(() => {});
      sound = null;
    });
    v.addEventListener('volumechange', () => {
      if (v.__rdSyncing) { v.__rdSyncing = false; return; }
      if (!document.pictureInPictureElement) return;
      if (window.__rdSetPipMuted) window.__rdSetPipMuted(v.muted);
      const m = window.__rdPipMedia && window.__rdPipMedia();
      if (m) m.muted = v.muted;
    });
    const cleanup = () => {
      stopped = true;
      watchFrames(null);
      cancelAnimationFrame(raf); clearTimeout(timer);
      if (v.srcObject) v.srcObject.getTracks().forEach((t) => t.stop());
      v.srcObject = null;
      v.remove();
      images.clear();
      canvas.width = canvas.height = prev.width = prev.height = 0;
      if (window.__rdMirrorVideo === v) { window.__rdMirrorVideo = null; window.__rdPhotoPipMirror = null; window.__rdPipWindow = null; }
    };
    v.addEventListener('leavepictureinpicture', cleanup, { once: true });
    try {
      await v.play();
      window.__rdPipWindow = await v.requestPictureInPicture();
    } catch (e) { cleanup(); throw e; }
    if (window.__rdBindPipButtons) window.__rdBindPipButtons();
    return 'ok';
  };

  // Keep TikTok's own player from stealing the PiP window away from our mirror.
  const nativePip = HTMLVideoElement.prototype.requestPictureInPicture;
  HTMLVideoElement.prototype.requestPictureInPicture = function () {
    const p = document.pictureInPictureElement;
    if (p && p.__rdMirror && this !== p && window.__rdPipWindow) return Promise.resolve(window.__rdPipWindow);
    return nativePip.call(this);
  };
  let switching = false, failures = 0;
  setInterval(() => {
    const p = document.pictureInPictureElement;
    if (!p || switching) return;
    if (p.__rdMirror) {
      if (performance.now() - (p.__rdLastFrame || 0) > 1500 && p.__rdKick) p.__rdKick();
      return;
    }
    const m = currentMedia();
    if (!m) return;
    if (failures >= 3) { if (m.video && m.video !== p) nativePip.call(m.video).catch(() => {}); return; }
    switching = true;
    window.__rdPhotoPip(p).then(() => { failures = 0; }).catch(() => { failures++; }).finally(() => { switching = false; });
  }, 250);
  document.addEventListener('enterpictureinpicture', (e) => { if (e.target.__rdMirror) failures = 0; }, true);

  RD.register({
    id: 'tiktok',
    cssRules(f, hide) {
      if (f.hideLive) hide('a[href^="/live"], [data-e2e="nav-live"], [data-e2e="live-side-nav-item"]');
      if (f.hideShop) hide('a[href*="/shop"], [data-e2e="nav-shop"]');
      if (f.hideCounts) {
        hide('[data-e2e="like-count"], [data-e2e="comment-count"], [data-e2e="share-count"], ' +
          '[data-e2e="undefined-count"], [data-e2e="video-views"], [data-e2e="browse-like-count"], ' +
          '[data-e2e="browse-comment-count"], [data-e2e="followers-count"]');
      }
    },
    feedItem: (el) => el && el.closest('[data-e2e="recommend-list-item-container"], article, [class*="DivItemContainer"]'),
    scanDownloads: ttScan,
    downloadCurrent: ttDownload,
    action: ttAction,
    skip(dir) {
      const btn = document.querySelector(`[data-e2e="feed-navigation-${dir < 0 ? 'prev' : 'next'}"]:not([disabled])`);
      if (btn) btn.click();
      else {
        const key = dir < 0 ? 'ArrowUp' : 'ArrowDown';
        for (const type of ['keydown', 'keyup']) {
          document.body.dispatchEvent(new KeyboardEvent(type, { key, code: key, keyCode: dir < 0 ? 38 : 40, bubbles: true }));
        }
      }
    },
    onStart() {
      trackDirection();
      setInterval(skipTikTokAd, 400);
    },
  });
})();
