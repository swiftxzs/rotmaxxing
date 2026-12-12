// Runs inside the TikTok and Instagram pages (top frame only). Hides
// sponsored posts and the parts of each site turned off in Settings, adds a
// download button to posts and videos, reports in-page navigation, and
// forwards RotMaxxing's keyboard shortcuts.
(() => {
  if (window.__rotmaxxing) return;
  window.__rotmaxxing = true;

  const HIDDEN_ATTR = 'data-rotmaxxing-hidden';
  const STORE_KEY = 'rotmaxxing.filters';
  const host = location.hostname;
  const site = /(^|\.)tiktok\.com$/.test(host) ? 'tiktok' : /(^|\.)instagram\.com$/.test(host) ? 'instagram' : null;
  if (!site) return;
  const post = (msg) => { try { window.ipc.postMessage(JSON.stringify(msg)); } catch (e) { /* host gone */ } };

  // Styles for the download buttons (see Download buttons below).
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

  let filters = window.__RD_DEFAULT_FILTERS || {};
  try { filters = JSON.parse(localStorage.getItem(STORE_KEY)) || filters; } catch (e) { /* keep defaults */ }

  // ---- Sponsored TikTok videos never reach the player -----------------------
  // The feed arrives in batches from item_list endpoints. Ads are taken out of
  // each batch before TikTok's own code reads it, so they never load or play.
  // (The skip further down still catches anything marked only on screen.)
  const isTikTokAd = (it) => !!it && typeof it === 'object' && !!(
    it.isAd || it.is_ad || it.isAdVirtual || it.adAuthorization || it.ad_info || it.adInfo ||
    it.brandOrganicType || it.commerceInfo?.adSource || it.adLabelVersion);
  const FEED_API = /\/api\/(recommend|preload|following|repost|related|explore)\/item_list|\/api\/(foryou|feed)\b/;
  window.__rdAds = { dropped: 0, seen: 0, sample: [] };
  function cleanFeed(text) {
    if (!filters.hideSponsored || typeof text !== 'string' || text.indexOf('itemList') < 0) return text;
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
  if (site === 'tiktok') {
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
    const open = XHR.open;
    XHR.open = function (method, url) { this.__rdFeed = FEED_API.test(String(url)); return open.apply(this, arguments); };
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
  }

  // ---- CSS-only filters -----------------------------------------------------
  function buildCss() {
    const r = [];
    const hide = (sel) => r.push(`${sel}{display:none!important}`);
    if (filters.grayscale) r.push('html{filter:grayscale(1)!important}');
    if (site === 'instagram') {
      if (filters.hideReelsTab) hide('a[href="/reels/"]');
      if (filters.hideExplore) hide('a[href="/explore/"]');
      if (filters.hideCounts) hide('a[href$="/liked_by/"], section a[href*="/liked_by"]');
    }
    if (site === 'tiktok') {
      if (filters.hideLive) hide('a[href^="/live"], [data-e2e="nav-live"], [data-e2e="live-side-nav-item"]');
      if (filters.hideShop) hide('a[href*="/shop"], [data-e2e="nav-shop"]');
      if (filters.hideCounts) {
        hide('[data-e2e="like-count"], [data-e2e="comment-count"], [data-e2e="share-count"], ' +
             '[data-e2e="undefined-count"], [data-e2e="video-views"], [data-e2e="browse-like-count"], ' +
             '[data-e2e="browse-comment-count"], [data-e2e="followers-count"]');
      }
    }
    r.push(`[${HIDDEN_ATTR}]{display:none!important}`);
    r.push(`html[data-rd-clean] [data-e2e="anchoring-description-layer"],
      html[data-rd-clean] [class*="DivActionItemContainer"],
      html[data-rd-clean] [class*="DivVideoInfoContainer"],
      html[data-rd-clean] article section,
      html[data-rd-clean] article header{opacity:0!important;pointer-events:none!important;transition:opacity .15s}`);
    r.push(DL_CSS);
    if (window.__RD_CUSTOM_CSS) r.push(String(window.__RD_CUSTOM_CSS));
    return r.join('\n');
  }

  let styleEl = null;
  function applyCss() {
    if (!document.documentElement) return;
    if (!styleEl || !styleEl.isConnected) {
      styleEl = document.createElement('style');
      styleEl.id = 'rotmaxxing-filters';
      (document.head || document.documentElement).appendChild(styleEl);
    }
    styleEl.textContent = buildCss();
  }

  // ---- Filters that read the page ---------------------------------------------
  const SPONSORED = new Set(['Sponsored', 'Ad', 'Promoted', 'Patrocinado', 'Publicidad', 'Sponsorisé', 'Gesponsert', 'Sponsorizzato',
    'Bersponsor', 'Sponsorlu', 'Gesponsord', 'Sponsorowane', 'Реклама', '広告', '광고', '赞助', '贊助', 'ได้รับการสนับสนุน', 'Được tài trợ']);
  const SUGGESTED = ['Suggested for you', 'Suggested posts', 'Suggested reels', 'Suggested for You'];

  function shortTexts(root, maxLen, fn) {
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    for (let n = walker.nextNode(); n; n = walker.nextNode()) {
      const t = n.nodeValue.trim();
      if (t && t.length <= maxLen) fn(n, t);
    }
  }

  function feedItem(el) {
    if (!el) return null;
    if (site === 'instagram') return el.closest('article');
    return el.closest('[data-e2e="recommend-list-item-container"], article, [class*="DivItemContainer"]');
  }

  let newlyHidden = 0;
  function hide(el) {
    if (!el || el.hasAttribute(HIDDEN_ATTR)) return;
    el.setAttribute(HIDDEN_ATTR, '');
    newlyHidden++;
  }

  const mutedWords = () => String(filters.mutedKeywords || '')
    .split(/[\n,]+/).map((s) => s.trim().toLowerCase()).filter(Boolean);
  const needsScan = () => filters.hideSponsored || (filters.hideSuggested && site === 'instagram') || mutedWords().length > 0;

  function scanRoot(root) {
    const kw = mutedWords();
    shortTexts(root, kw.length ? 200 : 30, (node, text) => {
      if (filters.hideSponsored && SPONSORED.has(text)) hide(feedItem(node.parentElement));
      else if (filters.hideSuggested && site === 'instagram' && SUGGESTED.includes(text)) {
        hide(node.parentElement && node.parentElement.closest('article'));
      } else if (kw.length) {
        const low = text.toLowerCase();
        if (kw.some((w) => low.includes(w))) hide(feedItem(node.parentElement));
      }
    });
  }

  // TikTok's newer feed shows the current video's details (caption, "Sponsored"
  // label, Learn More) in one overlay shared by every video, outside the list
  // items, so there's no post to hide. Skip the ad instead, in the direction
  // you were scrolling.
  let scrollDir = 1;
  let lastSkip = 0;
  function trackDirection() {
    addEventListener('keydown', (e) => {
      if (e.key === 'ArrowUp') scrollDir = -1; else if (e.key === 'ArrowDown') scrollDir = 1;
    }, true);
    addEventListener('wheel', (e) => { if (e.deltaY) scrollDir = e.deltaY < 0 ? -1 : 1; }, { capture: true, passive: true });
    addEventListener('click', (e) => {
      const b = e.isTrusted && e.target.closest && e.target.closest('[data-e2e^="feed-navigation-"]');
      if (b) scrollDir = b.getAttribute('data-e2e').endsWith('prev') ? -1 : 1;
    }, true);
  }
  function skipTikTokAd() {
    const kw = mutedWords();
    if ((!filters.hideSponsored && !kw.length) || document.hidden) return;
    const layer = document.querySelector('[data-e2e="anchoring-description-layer"]');
    if (!layer) return;
    let skipIt = false;
    shortTexts(layer, kw.length ? 200 : 30, (n, t) => {
      if (filters.hideSponsored && SPONSORED.has(t)) skipIt = true;
      else if (kw.length) {
        const low = t.toLowerCase();
        if (kw.some((w) => low.includes(w))) skipIt = true;
      }
    });
    if (!skipIt || Date.now() - lastSkip < 900) return;
    const btn = (scrollDir < 0 && document.querySelector('[data-e2e="feed-navigation-prev"]:not([disabled])')) ||
      document.querySelector('[data-e2e="feed-navigation-next"]:not([disabled])');
    if (!btn) return;
    lastSkip = Date.now();
    btn.click();
    post({ t: 'hidden', n: 1 });
  }

  // Only content added since the last pass is read, not the whole page:
  // TikTok's feed changes many times a second.
  const queue = new Set();
  let fullScan = true;
  let pending = false;

  function flush() {
    pending = false;
    if (!document.body) { queue.clear(); return; }
    if (needsScan()) {
      if (fullScan || queue.size > 400) {
        fullScan = false;
        queue.clear();
        scanRoot(document.body);
      } else {
        for (const n of queue) if (n.isConnected && !n.closest(`[${HIDDEN_ATTR}]`)) scanRoot(n);
        queue.clear();
      }
      if (newlyHidden) { post({ t: 'hidden', n: newlyHidden }); newlyHidden = 0; }
    } else {
      queue.clear();
    }
    if (!document.hidden) { if (site === 'instagram') igScan(); else ttScan(); }
  }

  function schedule() {
    if (pending) return;
    pending = true;
    setTimeout(flush, 300);
  }

  function start() {
    applyCss();
    flush();
    new MutationObserver((records) => {
      if (!styleEl || !styleEl.isConnected) applyCss();
      let added = false;
      const scan = needsScan();
      for (const r of records) {
        for (const n of r.addedNodes) {
          if (n.nodeType === 1) { added = true; if (scan) queue.add(n); }
          else if (scan && n.nodeType === 3 && n.parentElement) { added = true; queue.add(n.parentElement); }
        }
      }
      if (added) schedule();
    }).observe(document.documentElement, { childList: true, subtree: true });
    if (site === 'tiktok') {
      trackDirection();
      // The overlay's text is swapped in place as videos change, which the
      // observer above doesn't watch (it would fire on every playback tick).
      setInterval(skipTikTokAd, 400);
    }
  }
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', start, { once: true });
  else start();

  // Called by RotMaxxing when filters change in Settings.
  window.__rdSetFilters = (f) => {
    filters = f || {};
    try { localStorage.setItem(STORE_KEY, JSON.stringify(filters)); } catch (e) { /* private mode */ }
    document.querySelectorAll(`[${HIDDEN_ATTR}]`).forEach((el) => el.removeAttribute(HIDDEN_ATTR));
    applyCss();
    fullScan = true;
    flush();
  };

  // ---- Download buttons ---------------------------------------------------------
  // Videos are handed to yt-dlp by their post link. Pictures are taken from the
  // full-size images the page already shows (yt-dlp can't download pictures).
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  const ICON = '<svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="2.4" ' +
    'stroke-linecap="round" stroke-linejoin="round"><path d="M12 4v11"/><path d="m7 10 5 5 5-5"/><path d="M5 20h14"/></svg>';

  function makeButton(cls, onClick) {
    const b = document.createElement('button');
    b.type = 'button';
    b.className = 'rm-dl ' + cls;
    b.title = 'Download';
    b.setAttribute('aria-label', 'Download');
    b.innerHTML = ICON;
    // Keep the sites' own handlers (double-tap to like, tap to pause) out of it.
    for (const t of ['pointerdown', 'pointerup', 'mousedown', 'mouseup', 'dblclick', 'touchstart']) {
      b.addEventListener(t, (e) => e.stopPropagation(), true);
    }
    b.addEventListener('click', async (e) => {
      e.preventDefault();
      e.stopPropagation();
      if (b.classList.contains('rm-busy')) return;
      b.classList.add('rm-busy');
      try { await onClick(); } catch (err) { post({ t: 'dl', url: '', images: [] }); }
      setTimeout(() => b.classList.remove('rm-busy'), 1500);
    }, true);
    return b;
  }

  const largest = (img) => {
    let best = img.currentSrc || img.src;
    let bw = 0;
    for (const part of (img.srcset || '').split(/,\s+/)) {
      const [u, w] = part.trim().split(/\s+/);
      const n = parseInt(w, 10) || 0;
      if (u && n > bw) { bw = n; best = u; }
    }
    try { return new URL(best, location.href).href; } catch (e) { return ''; }
  };
  const pathKey = (u) => { try { return new URL(u).pathname; } catch (e) { return u; } };
  const box = (el) => el.getBoundingClientRect();

  // -- Instagram: a button on the top-right of each post's picture or video.
  // The highest ancestor with the same box as the media is the post's frame.
  // Carousel slides sit in a narrow strip (the list is 1px wide), so narrower
  // wrappers of the same height are climbed past to reach the carousel's window.
  function frameOf(media) {
    const r0 = box(media);
    let f = media;
    for (let e = media.parentElement; e && e !== document.body; e = e.parentElement) {
      const r = box(e);
      if (Math.abs(r.height - r0.height) > 3 || r.width > r0.width + 3) break;
      if (Math.abs(r.width - r0.width) <= 3) f = e;
    }
    return f;
  }

  const IG_POST = /\/(p|reel|reels|tv)\/[\w-]+/;
  function igPostUrl(frame) {
    const art = frame.closest('article');
    if (art) {
      const a = art.querySelector('a[href*="/p/"] time, a[href*="/reel/"] time');
      const link = (a && a.closest('a')) || art.querySelector('a[href*="/p/"], a[href*="/reel/"]');
      if (link) return new URL(link.getAttribute('href'), location.href).href.split('?')[0];
    }
    return IG_POST.test(location.pathname) ? location.href.split('?')[0] : '';
  }
  function igName(url, frame) {
    const m = url.match(/instagram\.com\/(?:([\w.]+)\/)?(?:p|reel|reels|tv)\/([\w-]+)/);
    let author = m && m[1];
    if (!author) {
      const scope = frame.closest('article') || frame.closest('[role="dialog"]') || document;
      const a = [...scope.querySelectorAll('a[href]')].find((x) => /^\/[\w.]+\/$/.test(x.getAttribute('href')));
      author = a && a.getAttribute('href').replace(/\//g, '');
    }
    return (author ? author + ' - ' : 'instagram - ') + (m ? m[2] : Date.now());
  }
  // The carousel's own arrow buttons: small, vertically centred, at an edge.
  function carouselArrow(frame, side) {
    const f = box(frame);
    const scope = frame.parentElement || frame;
    return [...scope.querySelectorAll('button')].find((b) => {
      if (b.classList.contains('rm-dl')) return false;
      const r = box(b);
      if (!r.width || r.width > 64 || r.height > 64) return false;
      const cy = r.top + r.height / 2;
      if (cy < f.top + f.height * 0.3 || cy > f.top + f.height * 0.7) return false;
      return side === 'next' ? r.right > f.right - 80 && r.right <= f.right + 4 : r.left < f.left + 80 && r.left >= f.left - 4;
    });
  }
  async function igDownload(frame) {
    const url = igPostUrl(frame);
    const images = new Map();
    let video = false;
    const collect = () => {
      const slides = frame.querySelectorAll('li');
      for (const slide of slides.length ? slides : [frame]) {
        const v = slide.querySelector('video');
        if (v && box(v).width > 150) { video = true; continue; } // its picture is just the video's cover
        for (const img of slide.querySelectorAll('img')) {
          if (box(img).width < 150 || img.closest('a[href*="/p/"], a[href*="/reel/"]')) continue;
          const u = largest(img);
          if (u.startsWith('https://')) images.set(pathKey(u), u);
        }
      }
    };
    collect();
    // Instagram loads carousel slides as you reach them: step through, then back.
    let steps = 0;
    for (let next; steps < 20 && (next = carouselArrow(frame, 'next')); steps++) { next.click(); await sleep(450); collect(); }
    for (let i = 0, prev; i < steps && (prev = carouselArrow(frame, 'prev')); i++) { prev.click(); await sleep(150); }
    post({ t: 'dl', url, video: video && !!url, images: [...images.values()], name: igName(url, frame) });
  }
  function igScan() {
    for (const m of document.querySelectorAll('img, video')) {
      const r = box(m);
      if (r.width < 280 || r.height < 200 || m.closest('a[href*="/p/"], a[href*="/reel/"], header, nav')) continue;
      if (!m.closest('article, [role="dialog"], main')) continue;
      if (m.closest('main') && !m.closest('article, [role="dialog"]') && !IG_POST.test(location.pathname)) continue;
      const frame = frameOf(m);
      if (frame.querySelector(':scope > .rm-dl') || frame.closest('.rm-dl-frame')?.querySelector('.rm-dl')) continue;
      if (getComputedStyle(frame).position === 'static') frame.style.position = 'relative';
      frame.classList.add('rm-dl-frame');
      frame.appendChild(makeButton('rm-dl-ig', () => igDownload(frame)));
    }
  }

  // -- TikTok: a button under Share, for whichever video or photo post is playing.
  function ttCurrent() {
    const fromUrl = location.pathname.match(/^\/@([^/]+)\/(video|photo)\/(\d+)/);
    const author = fromUrl ? fromUrl[1] :
      (document.querySelector('[data-e2e="anchoring-description-layer"] a[href^="/@"], [data-e2e="browse-username"], a[data-e2e="video-author-avatar"]')
        ?.getAttribute('href') || '').replace(/^\/@/, '').split(/[/?]/)[0];
    const idEl = document.querySelector('[data-e2e="anchoring-player-column"] [id^="xgwrapper-"]') || document.querySelector('[data-more-menu-item-id]');
    const id = fromUrl ? fromUrl[3] : (idEl && (idEl.getAttribute('data-more-menu-item-id') || idEl.id.split('-').pop()));
    // Feed and video page: DivPhotoPlayerContainer; full-screen viewer: DivPhotoVideoContainer.
    const photoBox = [...document.querySelectorAll('[class*="DivPhotoPlayerContainer"], [class*="DivPhotoVideoContainer"]')]
      .sort((a, b) => box(b).height - box(a).height)[0];
    return { author, id, photoBox: photoBox && box(photoBox).height > 100 ? photoBox : null };
  }
  async function ttDownload() {
    const { author, id, photoBox } = ttCurrent();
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
      post({ t: 'dl', url: `https://www.tiktok.com/@${author || 'tiktok'}/video/${id}`, video: true, images: [], name });
    }
  }
  function ttScan() {
    // Full-screen viewer (opened from a profile or search): like/comment/save
    // sit in a row under the author, so the button goes at the end of that row.
    // Found through Like: Save is wrapped differently and would give the wrong row.
    for (const like of document.querySelectorAll('[data-e2e="browse-like-icon"]')) {
      const slot = like.closest('button') || like.parentElement;
      const row = slot && slot.parentElement;
      if (!row || !box(like).width || row.querySelector('.rm-dl')) continue;
      const last = [...row.children].filter((c) => c.querySelector('[data-e2e^="browse-"]')).pop() || slot;
      last.after(makeButton('rm-dl-row', ttDownload));
    }
    // Feed and video page: a column of like/comment/save/share.
    for (const share of document.querySelectorAll('[data-e2e="share-icon"]')) {
      if (!box(share).width) continue;
      // Climb to the share button's own slot in the like/comment/share column.
      let slot = share;
      while (slot.parentElement && !slot.parentElement.querySelector('[data-e2e="like-icon"], [data-e2e="comment-icon"]')) slot = slot.parentElement;
      const column = slot.parentElement;
      if (!column || column.querySelector(':scope > .rm-dl')) continue;
      slot.after(makeButton('rm-dl-tt', ttDownload));
    }
  }


  setInterval(() => {
    if (document.hidden || !document.body) return;
    if (site === 'instagram') igScan(); else ttScan();
  }, 5000);

  // ---- Skip to the next or previous post ----------------------------------------
  // Shown as next/previous buttons in the picture-in-picture window.
  function skip(dir) {
    if (site === 'tiktok') {
      const btn = document.querySelector(`[data-e2e="feed-navigation-${dir < 0 ? 'prev' : 'next'}"]:not([disabled])`);
      if (btn) btn.click();
      else {
        // Full-screen viewer and video pages follow the arrow keys.
        const key = dir < 0 ? 'ArrowUp' : 'ArrowDown';
        for (const type of ['keydown', 'keyup']) {
          document.body.dispatchEvent(new KeyboardEvent(type, { key, code: key, keyCode: dir < 0 ? 38 : 40, bubbles: true }));
        }
      }
    } else {
      // Feed posts, or reels (each its own video) when there are no posts.
      let items = [...document.querySelectorAll('article')].filter((a) => box(a).height > 200);
      const reels = !items.length;
      if (reels) items = [...document.querySelectorAll('video')].filter((v) => box(v).height > 300).map(frameOf);
      items.sort((a, b) => box(a).top - box(b).top);
      const pick = dir > 0 ? items.find((el) => box(el).top > 60) : items.filter((el) => box(el).top < -60).pop();
      if (pick) pick.scrollIntoView({ block: reels ? 'center' : 'start', behavior: 'smooth' });
    }
    if (document.pictureInPictureElement) followInPip();
  }
  // Instagram gives each reel its own video, so picture in picture moves to the
  // one now on screen. (TikTok's feed reuses one player, which stays in it.)
  function followInPip() {
    setTimeout(() => {
      const current = document.pictureInPictureElement;
      if (!current || current.__rdMirror) return; // the photo mirror follows the page by itself
      const vis = (v) => { const r = box(v);
        return Math.max(0, Math.min(r.right, innerWidth) - Math.max(r.left, 0)) * Math.max(0, Math.min(r.bottom, innerHeight) - Math.max(r.top, 0)); };
      const v = [...document.querySelectorAll('video')].filter((x) => x.readyState > 0).sort((a, b) => vis(b) - vis(a))[0];
      if (!v || v === current || vis(v) < vis(current)) return;
      v.disablePictureInPicture = false;
      v.removeAttribute('disablepictureinpicture');
      v.play().catch(() => {});
      v.requestPictureInPicture().catch(() => {});
    }, 900);
  }
  window.__rdSkip = skip;

  // ---- Picture in picture for TikTok photo posts --------------------------------
  // Photo posts have no video, so picture in picture has nothing to show. A
  // canvas mirrors the post on screen (the photo TikTok's slideshow is showing,
  // or a video's frames once the viewer skips on to one), and plays as a video
  // stream in the normal picture-in-picture window, next/previous buttons included.
  // The photos are loaded without cookies (TikTok's image servers allow it), so
  // the canvas stays readable and can be streamed.
  const onScreen = (el) => { const r = box(el);
    return Math.max(0, Math.min(r.right, innerWidth) - Math.max(r.left, 0)) * Math.max(0, Math.min(r.bottom, innerHeight) - Math.max(r.top, 0)); };
  // The post mostly on screen: { photo: <img> } or { video: <video> }.
  function currentMedia(skipEl) {
    const photos = [...document.querySelectorAll('[class*="DivPhotoPlayerContainer"], [class*="DivPhotoVideoContainer"]')];
    const videos = [...document.querySelectorAll('video')].filter((v) => v.readyState > 0 && v !== skipEl);
    // Leftovers TikTok hid (invisible but still laid out) don't count.
    const shown = (el) => !el.checkVisibility || el.checkVisibility({ opacityProperty: true, visibilityProperty: true });
    const best = [...photos, ...videos].filter(shown).map((el) => [el, onScreen(el)]).filter(([, a]) => a > 20000).sort((a, b) => b[1] - a[1])[0];
    if (!best) return null;
    const el = best[0];
    if (el.tagName === 'VIDEO') return { video: el };
    const img = el.querySelector('.swiper-slide-active img') ||
      [...el.querySelectorAll('img')].sort((a, b) => onScreen(b) - onScreen(a))[0];
    return img ? { photo: img } : null;
  }
  // The sound of the post on screen: a photo post's music or the video itself.
  const postSound = () => [...document.querySelectorAll('audio, video')].filter((m) => m !== mirrorVideo && !m.paused)[0] || null;
  let mirrorVideo = null;
  window.__rdPhotoPipMirror = null;
  // On TikTok, picture in picture always shows this mirror: a canvas that draws
  // the post on screen (a slideshow photo or a video's frames) and plays as a
  // stream. Because the app owns the stream, every change of post can be animated:
  // the window reshapes with a spring and the pictures cross-fade, the way macOS
  // animates windows. `from` is a video picture in picture shows now, if any: the
  // mirror starts in its shape and fades from its last frame.
  window.__rdPhotoPip = async (from) => {
    const first = currentMedia();
    if (!first) return 'none';
    const MAX = 960;
    // A critically damped spring (no overshoot), settled after SETTLE ms.
    const SPRING = 2 * Math.PI / 0.42, SETTLE = 560;
    const spring = (ms) => { if (ms >= SETTLE) return 1; const t = ms / 1000; return 1 - (1 + SPRING * t) * Math.exp(-SPRING * t); };
    const sizeFor = (w, h) => { const k = MAX / Math.max(w, h); return [Math.round(w * k / 2) * 2, Math.round(h * k / 2) * 2]; };
    const images = new Map();
    const loadImage = (src) => {
      let im = images.get(src);
      if (!im) {
        im = new Image(); im.crossOrigin = 'anonymous'; im.src = src;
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
    // The picture being faded out, kept at its own shape.
    const prev = document.createElement('canvas');
    let hasPrev = false;
    if (from && from.videoWidth) { prev.width = W; prev.height = H; prev.getContext('2d').drawImage(from, 0, 0, W, H); hasPrev = true; }
    const snapshot = () => { prev.width = W; prev.height = H; prev.getContext('2d').drawImage(canvas, 0, 0); hasPrev = true; };

    let target = [W, H], morph = null, src = null, fadeFrom = hasPrev ? performance.now() : -1e9, settled = false;
    let raf = 0, timer = 0, stopped = false;
    // Fills the frame, cropping what doesn't fit: while the shape changes the
    // picture reshapes with the window instead of showing bars. Once settled the
    // frame has the picture's own shape, so nothing is cropped.
    const cover = (w, h) => { const k = Math.max(W / w, H / h); return [(W - w * k) / 2, (H - h * k) / 2, w * k, h * k]; };

    const v = document.createElement('video');
    v.muted = true; v.playsInline = true; v.__rdMirror = true; v.dataset.rdMirror = '';
    v.style.cssText = 'position:fixed;left:-10px;top:-10px;width:2px;height:2px;opacity:0;pointer-events:none';
    document.documentElement.appendChild(v);
    mirrorVideo = v;

    // A frame that fails (a picture in a bad state, say) must not stop the loop:
    // the window would freeze on the last picture until the page reloads.
    const frame = () => {
      if (stopped) return;
      v.__rdLastFrame = performance.now();
      try { drawFrame(); } catch (e) { if (morph) { morph = null; post({ t: 'pipsettled' }); } schedule(100); }
    };
    const drawFrame = () => {
      const now = performance.now();
      const m = currentMedia(v);
      let el = null;
      if (m && m.video) { window.__rdPhotoPipMirror = m.video; if (ready(m.video)) el = m.video; }
      else if (m && m.photo) { window.__rdPhotoPipMirror = null; const im = photoOf(m); if (ready(im)) el = im; }
      if (el && el !== src) {
        if (src) { snapshot(); fadeFrom = now; }
        src = el; settled = false;
      }
      if (src) {
        const [tw, th] = sizeFor(...dims(src));
        if (tw !== target[0] || th !== target[1]) {
          if (!morph && performance.now() - fadeFrom > 50) { snapshot(); fadeFrom = now; }
          target = [tw, th]; morph = { w: W, h: H, t: now }; settled = false;
          // The browser resizes the window to follow; the app waits, then fits it back to the user's size.
          post({ t: 'pipbusy' });
        }
      }
      if (morph) {
        const e = spring(now - morph.t);
        const nw = Math.round((morph.w + (target[0] - morph.w) * e) / 2) * 2;
        const nh = Math.round((morph.h + (target[1] - morph.h) * e) / 2) * 2;
        if (nw !== W || nh !== H) { W = canvas.width = nw; H = canvas.height = nh; ctx.imageSmoothingQuality = 'high'; }
        if (e >= 1) { morph = null; post({ t: 'pipsettled' }); }
      }
      const fade = spring(now - fadeFrom);
      const moving = !!morph || fade < 1;
      const live = src && src.tagName === 'VIDEO' && !src.paused;
      if (moving || live || !settled) {
        ctx.globalAlpha = 1;
        ctx.fillStyle = '#000'; ctx.fillRect(0, 0, W, H);
        if (hasPrev && fade < 1) ctx.drawImage(prev, ...cover(prev.width, prev.height));
        if (src) {
          ctx.globalAlpha = hasPrev && fade < 1 ? fade : 1;
          ctx.drawImage(src, ...cover(...dims(src)));
          ctx.globalAlpha = 1;
        }
        settled = !moving && !!src;
      }
      schedule(moving || live ? 0 : 250);
    };
    // Every display frame while something moves or a video plays (in step with
    // the screen); a timer when the page is hidden or nothing changes.
    const schedule = (wait) => {
      if (!wait && !document.hidden) raf = requestAnimationFrame(frame);
      else timer = setTimeout(frame, wait || 16);
    };
    v.__rdKick = () => { settled = false; cancelAnimationFrame(raf); clearTimeout(timer); frame(); };
    frame();
    v.srcObject = canvas.captureStream(60);
    // The window's play/pause button controls the post's sound.
    let sound = null;
    v.addEventListener('pause', () => { if (!document.pictureInPictureElement) return; sound = postSound(); if (sound) sound.pause(); });
    v.addEventListener('play', () => { if (sound) sound.play().catch(() => {}); sound = null; });
    // The window's mute button mutes the post (the mirror itself has no sound).
    v.addEventListener('volumechange', () => {
      if (v.__rdSyncing) { v.__rdSyncing = false; return; }
      if (!document.pictureInPictureElement) return;
      pipMuted = v.muted;
      const m = pipMedia();
      if (m) m.muted = v.muted;
    });
    const cleanup = () => {
      stopped = true;
      cancelAnimationFrame(raf); clearTimeout(timer);
      if (v.srcObject) v.srcObject.getTracks().forEach((t) => t.stop());
      v.srcObject = null;
      v.remove();
      images.clear();
      canvas.width = canvas.height = prev.width = prev.height = 0;
      if (mirrorVideo === v) { mirrorVideo = null; window.__rdPhotoPipMirror = null; window.__rdPipWindow = null; }
    };
    v.addEventListener('leavepictureinpicture', cleanup, { once: true });
    try {
      await v.play();
      window.__rdPipWindow = await v.requestPictureInPicture();
    } catch (e) {
      cleanup();
      throw e;
    }
    bindPipButtons();
    return 'ok';
  };
  if (site === 'tiktok') {
    // While the mirror is in picture in picture, TikTok's player may not take the
    // window over for its next video (that would swap it in without animation).
    const nativePip = HTMLVideoElement.prototype.requestPictureInPicture;
    HTMLVideoElement.prototype.requestPictureInPicture = function () {
      const p = document.pictureInPictureElement;
      if (p && p.__rdMirror && this !== p && window.__rdPipWindow) return Promise.resolve(window.__rdPipWindow);
      return nativePip.call(this);
    };
    // If a video got into picture in picture anyway, the mirror takes over from
    // it. If that fails, picture in picture at least follows to the post on
    // screen. And a mirror whose drawing stopped is started again.
    let switching = false, failures = 0;
    setInterval(() => {
      const p = document.pictureInPictureElement;
      if (!p || switching) return;
      if (p.__rdMirror) {
        if (!document.hidden && performance.now() - (p.__rdLastFrame || 0) > 1500 && p.__rdKick) p.__rdKick();
        return;
      }
      const m = currentMedia();
      if (!m) return;
      if (failures >= 3) {
        if (m.video && m.video !== p) nativePip.call(m.video).catch(() => {});
        return;
      }
      switching = true;
      window.__rdPhotoPip(p)
        .then(() => { failures = 0; })
        .catch(() => { failures++; })
        .finally(() => { switching = false; });
    }, 250);
    // A new picture in picture (the viewer opened it) starts with a clean slate.
    document.addEventListener('enterpictureinpicture', (e) => { if (e.target.__rdMirror) failures = 0; }, true);
  }
  // The sites set their own media handlers as videos change, so ours are put
  // back whenever a video starts while picture in picture is open.
  const setHandler = navigator.mediaSession ? navigator.mediaSession.setActionHandler.bind(navigator.mediaSession) : null;
  // The mirror is a stream, which the browser would show as LIVE with no pause
  // button. Giving it play, pause and seek handlers and the post's position makes
  // the window show a pause button and a progress bar for the post instead.
  const mirrorOpen = () => { const p = document.pictureInPictureElement; return !!(p && p.__rdMirror); };
  let pipPaused = null; // what the window's pause button paused
  const pipMedia = () => window.__rdPhotoPipMirror || postSound() || pipPaused;
  let pipMuted = null; // set by the window's mute button
  function syncPipPosition() {
    if (!mirrorOpen() || !navigator.mediaSession) return;
    const m = pipMedia();
    // The window's play/pause and mute icons follow the mirror, so it mirrors the post.
    const mv = mirrorVideo;
    if (m && mv) {
      if (m.paused !== mv.paused) { if (m.paused) mv.pause(); else mv.play().catch(() => {}); }
      if (pipMuted != null && m.muted !== pipMuted) m.muted = pipMuted;
      else if (pipMuted == null && mv.muted !== m.muted) { mv.__rdSyncing = true; mv.muted = m.muted; }
    }
    try {
      if (m && isFinite(m.duration) && m.duration > 0 && navigator.mediaSession.setPositionState) {
        navigator.mediaSession.setPositionState({ duration: m.duration, position: Math.min(m.currentTime, m.duration), playbackRate: m.playbackRate || 1 });
      }
      navigator.mediaSession.playbackState = m && !m.paused ? 'playing' : 'paused';
    } catch (e) { /* bad numbers mid-load */ }
  }
  const PIP_ACTIONS = ['nexttrack', 'previoustrack', 'play', 'pause', 'seekto'];
  function bindPipButtons() {
    if (!setHandler) return;
    try {
      setHandler('nexttrack', () => { pipPaused = null; if (mirrorVideo && mirrorVideo.paused) mirrorVideo.play().catch(() => {}); skip(1); });
      setHandler('previoustrack', () => { pipPaused = null; if (mirrorVideo && mirrorVideo.paused) mirrorVideo.play().catch(() => {}); skip(-1); });
      if (mirrorOpen()) {
        setHandler('pause', () => { const m = pipMedia(); if (m) { m.pause(); pipPaused = m; } if (mirrorVideo) mirrorVideo.pause(); syncPipPosition(); });
        setHandler('play', () => {
          const v = window.__rdPhotoPipMirror;
          const m = (v && v.paused ? v : null) || pipPaused || pipMedia();
          if (m) m.play().catch(() => {});
          if (mirrorVideo) mirrorVideo.play().catch(() => {});
          pipPaused = null;
          syncPipPosition();
        });
        setHandler('seekto', (d) => { const m = pipMedia(); if (m && d.seekTime != null) m.currentTime = d.seekTime; syncPipPosition(); });
        syncPipPosition();
      }
    } catch (e) { /* not supported */ }
  }
  // While picture in picture is open the site can't take these buttons over.
  if (setHandler) {
    navigator.mediaSession.setActionHandler = (action, handler) => {
      if (document.pictureInPictureElement && PIP_ACTIONS.includes(action)) return;
      return setHandler(action, handler);
    };
  }
  document.addEventListener('enterpictureinpicture', bindPipButtons, true);
  for (const ev of ['timeupdate', 'play', 'pause', 'durationchange', 'loadedmetadata', 'seeked']) {
    document.addEventListener(ev, (e) => {
      if (e.target === mirrorVideo) return;
      if ((ev === 'play' || ev === 'seeked') && mirrorVideo && mirrorVideo.__rdKick) mirrorVideo.__rdKick();
      syncPipPosition();
    }, true);
  }
  // Closed: give the buttons back to the site.
  document.addEventListener('leavepictureinpicture', (e) => {
    if (!e.target.__rdMirror || !setHandler) return;
    pipPaused = null; pipMuted = null;
    setTimeout(() => {
      if (document.pictureInPictureElement) return;
      for (const a of ['play', 'pause', 'seekto']) { try { setHandler(a, null); } catch (err) { /* fine */ } }
      try { navigator.mediaSession.setPositionState(); navigator.mediaSession.playbackState = 'none'; } catch (err) { /* fine */ }
    }, 0);
  }, true);

  // ---- While picture in picture is open, the window doesn't show the video too ----
  // The post's video keeps playing (picture in picture copies its frames, and
  // its sound plays), but it isn't drawn in the window: a label takes its place.
  // Clipped rather than made transparent, so the page still counts it as shown.
  const pipStyle = document.createElement('style');
  pipStyle.textContent = `
    html[data-rd-pip] video:not([data-rd-mirror]),
    html[data-rd-pip] [class*="DivPhotoPlayerContainer"] img,
    html[data-rd-pip] [class*="DivPhotoVideoContainer"] img { clip-path: inset(0 0 100% 0) !important; }
    #rd-pip-label { position: fixed; left: 50%; top: 50%; transform: translate(-50%, -50%); z-index: 2147483646;
      display: none; align-items: center; gap: 10px; padding: 12px 18px; border-radius: 999px; pointer-events: none;
      background: rgba(20, 20, 24, .82); color: #fff; font: 600 14px/1 system-ui, 'Segoe UI', sans-serif; }
    html[data-rd-pip] #rd-pip-label { display: flex; }`;
  const pipLabel = document.createElement('div');
  pipLabel.id = 'rd-pip-label';
  pipLabel.innerHTML = '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="2" y="4" width="20" height="16" rx="2"/><rect x="11" y="11" width="9" height="7" rx="1" fill="currentColor"/></svg>Playing in picture in picture';
  const syncPipView = () => setTimeout(() => {
    const on = !!document.pictureInPictureElement;
    document.documentElement.toggleAttribute('data-rd-pip', on);
    if (on && !pipLabel.isConnected) document.documentElement.append(pipStyle, pipLabel);
  }, 0);
  document.addEventListener('enterpictureinpicture', syncPipView, true);
  document.addEventListener('leavepictureinpicture', syncPipView, true);

  // ---- Like and Save from the picture-in-picture overlay ----------------------
  // Finds the active post's Like and Save buttons on TikTok or Instagram,
  // reports their state to the app's overlay bar, and clicks them on request.
  const parseRgb = (s) => {
    const m = s && s.match(/rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)/);
    return m ? [+m[1], +m[2], +m[3]] : null;
  };
  const closestVisible = (els, refY) => {
    let best = null, bestD = Infinity;
    for (const el of els) {
      const r = box(el);
      if (r.width < 8 || r.height < 8) continue;
      if (el.checkVisibility && !el.checkVisibility({ opacityProperty: true, visibilityProperty: true })) continue;
      const d = Math.abs((r.top + r.bottom) / 2 - refY);
      if (d < bestD) { bestD = d; best = el; }
    }
    return best;
  };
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
  function igScope() {
    const p = document.pictureInPictureElement;
    const v = (p && !p.__rdMirror && p.isConnected ? p : null)
      || [...document.querySelectorAll('video')].filter((x) => x.readyState > 0).sort((a, b) => onScreen(b) - onScreen(a))[0];
    if (v) {
      const art = v.closest('article, [role="dialog"]');
      if (art) return { scope: art, refY: (box(v).top + box(v).bottom) / 2 };
      // Reels have no <article>: climb from the video until the post's Like icon is inside.
      for (let e = v.parentElement; e && e !== document.body && e.tagName !== 'MAIN'; e = e.parentElement) {
        if (e.querySelector('svg[aria-label="Like"], svg[aria-label="Unlike"]')) {
          return { scope: e, refY: (box(v).top + box(v).bottom) / 2 };
        }
      }
    }
    return { scope: document, refY: innerHeight / 2 };
  }
  function igAction(kind) {
    const { scope, refY } = igScope();
    const sel = kind === 'like'
      ? 'svg[aria-label="Like"], svg[aria-label="Unlike"]'
      : 'svg[aria-label="Save"], svg[aria-label="Remove"]';
    let svgs = [...scope.querySelectorAll(sel)];
    if (kind === 'save') {
      // Only bookmark icons (Instagram uses "Remove" when a post is saved).
      svgs = svgs.filter((s) => s.closest('button, [role="button"]') && s.querySelector('polygon, path'));
    }
    const svg = closestVisible(svgs, refY);
    if (!svg) return null;
    const btn = svg.closest('button, [role="button"]') || svg.parentElement;
    const aria = svg.getAttribute('aria-label') || '';
    const rgb = parseRgb(getComputedStyle(svg).fill) || parseRgb(getComputedStyle(svg).color);
    const active = kind === 'like'
      ? /^unlike$/i.test(aria) || !!(rgb && rgb[0] > 200 && rgb[1] < 90 && rgb[2] < 100)
      : /^remove$/i.test(aria);
    return { btn, active };
  }
  const getAction = (kind) => (site === 'tiktok' ? ttAction(kind) : igAction(kind));
  let lastPipState = '';
  function pushPipState(force) {
    const open = !!document.pictureInPictureElement;
    const like = open ? getAction('like') : null;
    const save = open ? getAction('save') : null;
    const state = {
      t: 'pipstate',
      open,
      liked: !!(like && like.active),
      saved: !!(save && save.active),
      canLike: !!like,
      canSave: !!save,
    };
    const key = JSON.stringify(state);
    if (!force && key === lastPipState) return;
    lastPipState = key;
    post(state);
  }
  window.__rdPipAction = (kind) => {
    if (kind === 'download') {
      if (site === 'tiktok') ttDownload();
      else {
        const { scope } = igScope();
        const v = scope.querySelector('video') || document.querySelector('video');
        if (v) igDownload(frameOf(v));
        else post({ t: 'key', k: 'download' });
      }
      return 'ok';
    }
    if (kind === 'vol_up' || kind === 'vol_down') {
      const m = pipMedia() || [...document.querySelectorAll('video')].find((v) => !v.__rdMirror && !v.paused);
      if (!m) return 'none';
      const delta = kind === 'vol_up' ? 0.1 : -0.1;
      m.muted = false;
      m.volume = Math.max(0, Math.min(1, +(m.volume + delta).toFixed(2)));
      try { localStorage.setItem('rotmaxxing.vol', String(m.volume)); } catch (e) {}
      return 'ok';
    }
    if (kind === 'playpause') {
      const m = pipMedia() || [...document.querySelectorAll('video')].find((v) => !v.__rdMirror && v.readyState > 0);
      if (!m) return 'none';
      if (m.paused) m.play().catch(() => {}); else m.pause();
      return 'ok';
    }
    const a = getAction(kind);
    if (!a) return 'none';
    a.btn.click();
    setTimeout(() => pushPipState(true), 120);
    setTimeout(() => pushPipState(true), 500);
    return 'ok';
  };
  document.addEventListener('enterpictureinpicture', () => { setTimeout(() => pushPipState(true), 150); }, true);
  document.addEventListener('leavepictureinpicture', () => { setTimeout(() => pushPipState(true), 50); }, true);
  setInterval(() => { if (document.pictureInPictureElement) pushPipState(false); }, 400);

  // ---- Auto next: go on to the next post when a video ends -------------------
  // Both sites loop their videos, so "ended" rarely fires: a jump from the last
  // moment back to the start counts as an end too, unless the viewer seeked.
  // Only the video being watched (playing, mostly on screen, or in picture in
  // picture) counts. Off by default; switched on in Settings.
  const watched = (v) => {
    if (v === document.pictureInPictureElement || v === window.__rdPhotoPipMirror) return true;
    if (v.paused || document.hidden) return false;
    const r = box(v);
    const h = Math.max(0, Math.min(r.bottom, innerHeight) - Math.max(r.top, 0));
    return r.height > 200 && h > r.height * 0.6;
  };
  let lastAuto = 0;
  function videoEnded(v) {
    if (!filters.autoAdvance || !watched(v) || Date.now() - lastAuto < 2500) return;
    lastAuto = Date.now();
    skip(1);
  }
  document.addEventListener('seeking', (e) => { if (e.target.tagName === 'VIDEO') e.target.__rdSeek = Date.now(); }, true);
  document.addEventListener('ended', (e) => { if (e.target.tagName === 'VIDEO') videoEnded(e.target); }, true);
  document.addEventListener('timeupdate', (e) => {
    const v = e.target;
    if (v.tagName !== 'VIDEO') return;
    const t = v.currentTime, last = v.__rdLast || 0, d = v.duration;
    v.__rdLast = t;
    // Ignore loops caused by a seek the viewer made; a loop's own seek is
    // fired in the same instant, so only older seeks count.
    const userSeek = v.__rdSeek && Date.now() - v.__rdSeek < 1500 && !(d && last > d - 1.2);
    if (d > 3 && isFinite(d) && last > d - 1.2 && t < 1 && !userSeek) videoEnded(v);
  }, true);
  document.addEventListener('playing', () => { if (document.pictureInPictureElement) bindPipButtons(); }, true);

  // ---- Bottom bar colour ---------------------------------------------------------
  // Tell the app the page's background colour, so the bottom bar matches it.
  {
    const clear = (c) => !c || c === 'transparent' || /rgba\([^)]*,\s*0\)$/.test(c);
    const pageColour = () => {
      for (const e of [document.body, document.documentElement]) {
        const c = e && getComputedStyle(e).backgroundColor;
        if (!clear(c)) return c;
      }
      for (let e = document.elementFromPoint(innerWidth / 2, innerHeight - 2); e; e = e.parentElement) {
        const c = getComputedStyle(e).backgroundColor;
        if (!clear(c)) return c;
      }
      return null;
    };
    let sent = '';
    const sendColour = () => {
      const c = pageColour();
      if (c && c !== sent) { sent = c; post({ t: 'theme', bg: c }); }
    };
    // Again whenever the site switches theme (a class or style change on <html> or <body>) and now and then.
    const watch = () => {
      const mo = new MutationObserver(() => setTimeout(sendColour, 50));
      for (const e of [document.documentElement, document.body]) if (e) mo.observe(e, { attributes: true, attributeFilter: ['class', 'style', 'data-theme'] });
      sendColour();
    };
    if (document.body) watch(); else addEventListener('DOMContentLoaded', watch, { once: true });
    setInterval(() => { if (!document.hidden) sendColour(); }, 8000);
    addEventListener('pageshow', () => { sent = ''; sendColour(); });
  }

  // ---- Instagram sound -----------------------------------------------------------
  // Instagram starts every reel and video muted. Turn its own sound switch on
  // when a video starts, unless the user muted it themselves (kept for the session).
  if (site === 'instagram') {
    const MUTE_KEY = 'rotmaxxing.igMuted';
    // The switch sits beside the video, a few levels up: the nearest ancestor holding one, and no other video.
    const SOUND = 'svg[aria-label="Audio is muted"], svg[aria-label="Audio is playing"]';
    const switchOf = (v) => {
      for (let a = v.parentElement, i = 0; a && i < 14; a = a.parentElement, i++) {
        const svg = a.querySelector(SOUND);
        if (svg) return a.querySelectorAll('video').length === 1 ? svg.closest('[role="button"], button') : null;
      }
      return null;
    };
    document.addEventListener('click', (e) => {
      if (!e.isTrusted) return;
      const sw = e.target.closest?.('[role="button"], button');
      if (!sw || !sw.querySelector(SOUND)) return;
      // Instagram flips the icon after the click; read it once it has.
      setTimeout(() => {
        const muted = !!sw.querySelector('svg[aria-label="Audio is muted"]');
        try { if (muted) sessionStorage.setItem(MUTE_KEY, '1'); else sessionStorage.removeItem(MUTE_KEY); } catch (err) { /* private */ }
      }, 0);
    }, true);
    const unmute = (v) => {
      if (!(v instanceof HTMLVideoElement) || v.__rdMirror || !v.muted) return;
      try { if (sessionStorage.getItem(MUTE_KEY)) return; } catch (err) { /* private */ }
      const sw = switchOf(v);
      if (!sw || !sw.querySelector('svg[aria-label="Audio is muted"]')) return;
      sw.click();
      // Without a click from the user Instagram pauses the video as it unmutes; carry on playing.
      for (const wait of [150, 500, 1000, 1600]) setTimeout(() => { if (v.paused && v.isConnected && !v.ended) v.play().catch(() => {}); }, wait);
    };
    document.addEventListener('playing', (e) => setTimeout(() => unmute(e.target), 120), true);
  }

  // ---- In-page navigation (both sites are single-page apps) -------------------
  let lastUrl = '';
  const reportUrl = () => { if (location.href !== lastUrl) { lastUrl = location.href; post({ t: 'url', u: lastUrl }); } };
  for (const m of ['pushState', 'replaceState']) {
    const orig = history[m];
    history[m] = function (...args) { const r = orig.apply(this, args); setTimeout(reportUrl, 0); return r; };
  }
  addEventListener('popstate', reportUrl);
  addEventListener('hashchange', reportUrl);

  // ---- Playback speed, hold-Space 2x, volume memory, clean view, frame grab ---
  let playSpeed = 1.0;
  let boostActive = false;
  let boostTimer = 0;
  const applyVideoPrefs = (v) => {
    if (!(v instanceof HTMLVideoElement) || v.__rdMirror) return;
    const rate = boostActive ? 2.0 : playSpeed;
    if (Math.abs(v.playbackRate - rate) > 0.01) { try { v.playbackRate = rate; } catch (e) {} }
    const cap = Math.max(0, Math.min(100, Number(filters.volumeCap ?? 100))) / 100;
    let saved = null;
    try { const s = localStorage.getItem('rotmaxxing.vol'); if (s != null) saved = parseFloat(s); } catch (e) {}
    const targetVol = Math.min(cap, saved != null && isFinite(saved) ? saved : v.volume);
    if (Math.abs(v.volume - targetVol) > 0.02) { try { v.volume = targetVol; } catch (e) {} }
  };
  window.__rdSetSpeed = (rate) => {
    playSpeed = Math.max(0.5, Math.min(3.0, Number(rate) || 1.0));
    document.querySelectorAll('video').forEach(applyVideoPrefs);
  };
  window.__rdToggleClean = () => {
    const on = document.documentElement.toggleAttribute('data-rd-clean');
    post({ t: 'toast', msg: on ? 'Clean view on (Ctrl+Shift+H to exit)' : 'Clean view off' });
  };
  window.__rdGrabFrame = () => {
    const p = document.pictureInPictureElement;
    const v = (p && p.__rdMirror ? window.__rdPhotoPipMirror : p)
      || [...document.querySelectorAll('video')].filter((x) => !x.__rdMirror && x.videoWidth > 0).sort((a, b) => onScreen(b) - onScreen(a))[0];
    if (!v || !v.videoWidth) { post({ t: 'toast', msg: 'No video frame available' }); return; }
    try {
      const c = document.createElement('canvas');
      c.width = v.videoWidth; c.height = v.videoHeight;
      c.getContext('2d').drawImage(v, 0, 0);
      const data = c.toDataURL('image/png').replace(/^data:image\/png;base64,/, '');
      c.width = c.height = 0;
      post({ t: 'frame', data });
    } catch (e) {
      post({ t: 'toast', msg: 'Could not capture frame (CORS restricted)' });
    }
  };
  for (const ev of ['play', 'loadedmetadata']) {
    document.addEventListener(ev, (e) => applyVideoPrefs(e.target), true);
  }
  document.addEventListener('volumechange', (e) => {
    const v = e.target;
    if (!(v instanceof HTMLVideoElement) || v.__rdMirror) return;
    const cap = Math.max(0, Math.min(100, Number(filters.volumeCap ?? 100))) / 100;
    if (v.volume > cap) { v.volume = cap; return; }
    try { localStorage.setItem('rotmaxxing.vol', String(v.volume)); } catch (err) {}
  }, true);
  const isTyping = (el) => el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.isContentEditable);
  addEventListener('keydown', (e) => {
    if (e.code === 'Space' && !e.repeat && !e.ctrlKey && !e.altKey && !e.metaKey && !isTyping(e.target)) {
      boostTimer = setTimeout(() => {
        boostActive = true;
        document.querySelectorAll('video').forEach(applyVideoPrefs);
      }, 260);
    }
  }, true);
  addEventListener('keyup', (e) => {
    if (e.code === 'Space') {
      clearTimeout(boostTimer);
      if (boostActive) {
        boostActive = false;
        e.preventDefault();
        e.stopImmediatePropagation();
        document.querySelectorAll('video').forEach(applyVideoPrefs);
      }
    }
  }, true);

  // ---- Shortcuts ---------------------------------------------------------------
  const KEYS = {
    'Ctrl+1': 'tiktok', 'Ctrl+2': 'instagram', 'Ctrl+3': 'downloads', 'Ctrl+,': 'settings',
    'Ctrl+L': 'address', 'Ctrl+D': 'download', 'Ctrl+Shift+P': 'pip', 'F11': 'fullscreen',
    'Ctrl+Shift+T': 'topmost', 'Ctrl+Shift+C': 'cleanlink', 'Ctrl+Shift+S': 'framegrab',
    'Ctrl+Shift+H': 'cleanview', 'Ctrl+Shift+V': 'splitview',
  };
  async function pip() {
    if (document.pictureInPictureElement) return document.exitPictureInPicture();
    if (site === 'tiktok' && window.__rdPhotoPip) {
      const r = await window.__rdPhotoPip();
      if (r !== 'none') return;
    }
    const vis = (v) => { const r = v.getBoundingClientRect();
      return Math.max(0, Math.min(r.right, innerWidth) - Math.max(r.left, 0)) * Math.max(0, Math.min(r.bottom, innerHeight) - Math.max(r.top, 0)); };
    const v = [...document.querySelectorAll('video')].filter((x) => x.readyState > 0).sort((a, b) => vis(b) - vis(a))[0];
    if (!v) return;
    v.disablePictureInPicture = false;
    v.removeAttribute('disablepictureinpicture');
    try { await v.requestPictureInPicture(); } catch (e) { /* not allowed for this video */ }
  }
  addEventListener('keydown', (e) => {
    const k = (e.ctrlKey ? 'Ctrl+' : '') + (e.altKey ? 'Alt+' : '') + (e.shiftKey ? 'Shift+' : '') +
      (e.key.length === 1 ? e.key.toUpperCase() : e.key);
    const action = KEYS[k];
    if (!action) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    if (action === 'pip') pip(); // the key press itself allows picture in picture
    else post({ t: 'key', k: action });
  }, true);
})();
