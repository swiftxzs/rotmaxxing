// Instagram website adapter: download buttons (posts & carousels), Like/Save
// detection, reel/post skipping, and auto-unmute.
(() => {
  const RD = window.__RD;
  if (!RD || !/(^|\.)instagram\.com$/.test(location.hostname)) return;
  const { post, sleep, box, onScreen, largest, pathKey, parseRgb, closestVisible, makeButton } = RD;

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

  const IG_POST = /\/(p|reel|reels|tv|stories)\/[\w.-]+/;
  const IG_STORY = /^\/stories\/([^/]+)(?:\/(\d+))?/;

  // Passively capture direct CDN video/image URLs from Instagram's own story API responses.
  const storyMedia = new Map(); // storyId -> { video, image, user }
  const storyLatestByUser = new Map(); // username -> { id, video, image }
  function harvestStories(obj, userHint, depth = 0) {
    if (!obj || typeof obj !== 'object' || depth > 12) return;
    if (Array.isArray(obj)) {
      for (let i = 0; i < obj.length && i < 80; i++) harvestStories(obj[i], userHint, depth + 1);
      return;
    }
    const u = (obj.user && typeof obj.user.username === 'string' && obj.user.username)
      || (obj.owner && typeof obj.owner.username === 'string' && obj.owner.username)
      || userHint;
    const pk = obj.pk || obj.id;
    const vid = Array.isArray(obj.video_versions) && obj.video_versions[0] && obj.video_versions[0].url;
    const img = obj.image_versions2 && Array.isArray(obj.image_versions2.candidates) && obj.image_versions2.candidates[0] && obj.image_versions2.candidates[0].url;
    if (pk && (vid || img)) {
      const key = String(pk).split('_')[0];
      const rec = { id: key, video: typeof vid === 'string' ? vid : '', image: typeof img === 'string' ? img : '', user: u || '' };
      storyMedia.set(key, rec);
      if (storyMedia.size > 200) storyMedia.delete(storyMedia.keys().next().value);
      if (u) storyLatestByUser.set(u.toLowerCase(), rec);
    }
    for (const k of Object.keys(obj)) {
      if (k === 'video_versions' || k === 'image_versions2') continue;
      const val = obj[k];
      if (val && typeof val === 'object') harvestStories(val, u, depth + 1);
    }
  }
  const STORY_API = /\/graphql|\/api\/v1\/feed\/reels_media|\/api\/v1\/stories\//;
  const origFetch = window.fetch;
  window.fetch = async function (input, init) {
    const res = await origFetch.apply(this, arguments);
    const url = typeof input === 'string' ? input : input && input.url || '';
    if (STORY_API.test(url) && res.ok) {
      res.clone().json().then((d) => harvestStories(d, '')).catch(() => {});
    }
    return res;
  };
  const XHR = XMLHttpRequest.prototype;
  const origOpen = XHR.open;
  XHR.open = function (m, url) { this.__rdIgUrl = String(url || ''); return origOpen.apply(this, arguments); };
  const origSend = XHR.send;
  XHR.send = function () {
    if (STORY_API.test(this.__rdIgUrl || '')) {
      this.addEventListener('load', () => {
        try { if (this.responseText) harvestStories(JSON.parse(this.responseText), ''); } catch (e) {}
      }, { once: true });
    }
    return origSend.apply(this, arguments);
  };
  function igPostUrl(frame) {
    if (IG_STORY.test(location.pathname)) return location.href.split('?')[0];
    const art = frame.closest('article');
    if (art) {
      const a = art.querySelector('a[href*="/p/"] time, a[href*="/reel/"] time');
      const link = (a && a.closest('a')) || art.querySelector('a[href*="/p/"], a[href*="/reel/"]');
      if (link) return new URL(link.getAttribute('href'), location.href).href.split('?')[0];
    }
    return IG_POST.test(location.pathname) ? location.href.split('?')[0] : '';
  }
  function igName(url, frame) {
    const sm = location.pathname.match(IG_STORY);
    if (sm) return `${sm[1]} - story-${sm[2] || Date.now()}`;
    const m = url.match(/instagram\.com\/(?:([\w.]+)\/)?(?:p|reel|reels|tv)\/([\w-]+)/);
    let author = m && m[1];
    if (!author) {
      const scope = frame.closest('article') || frame.closest('[role="dialog"]') || document;
      const a = [...scope.querySelectorAll('a[href]')].find((x) => /^\/[\w.]+\/$/.test(x.getAttribute('href')));
      author = a && a.getAttribute('href').replace(/\//g, '');
    }
    return (author ? author + ' - ' : 'instagram - ') + (m ? m[2] : Date.now());
  }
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
    const sm = location.pathname.match(IG_STORY);
    if (sm) {
      const user = sm[1].toLowerCase();
      const sid = sm[2] || '';
      const rec = (sid && storyMedia.get(sid)) || storyLatestByUser.get(user);
      const v = frame.querySelector('video') || document.querySelector('video');
      const name = igName(url, frame);
      if (v) {
        const direct = (v.currentSrc && v.currentSrc.startsWith('https://') ? v.currentSrc : '')
          || (rec && rec.video && rec.video.startsWith('https://') ? rec.video : '');
        if (direct) {
          post({ t: 'dl', url, video: false, images: [direct], name });
          return;
        }
      }
      const imgs = [...frame.querySelectorAll('img')]
        .filter((img) => box(img).width >= 150)
        .map(largest)
        .filter((u) => u.startsWith('https://'));
      const photo = imgs[0] || (rec && rec.image && rec.image.startsWith('https://') ? rec.image : '');
      if (photo && !v) {
        post({ t: 'dl', url, video: false, images: [photo], name });
        return;
      }
      if (rec && rec.video && rec.video.startsWith('https://')) {
        post({ t: 'dl', url, video: false, images: [rec.video], name });
        return;
      }
      if (photo) {
        post({ t: 'dl', url, video: false, images: [photo], name });
        return;
      }
    }
    const images = new Map();
    let video = false;
    const collect = () => {
      const slides = frame.querySelectorAll('li');
      for (const slide of slides.length ? slides : [frame]) {
        const v = slide.querySelector('video');
        if (v && box(v).width > 150) { video = true; continue; }
        for (const img of slide.querySelectorAll('img')) {
          if (box(img).width < 150 || img.closest('a[href*="/p/"], a[href*="/reel/"]')) continue;
          const u = largest(img);
          if (u.startsWith('https://')) images.set(pathKey(u), u);
        }
      }
    };
    collect();
    let steps = 0;
    for (let next; steps < 20 && (next = carouselArrow(frame, 'next')); steps++) { next.click(); await sleep(450); collect(); }
    for (let i = 0, prev; i < steps && (prev = carouselArrow(frame, 'prev')); i++) { prev.click(); await sleep(150); }
    post({ t: 'dl', url, video: video && !!url, images: [...images.values()], name: igName(url, frame) });
  }
  function igDownloadProfile(img) {
    const u = largest(img);
    const user = (location.pathname.match(/^\/([^/]+)\//)?.[1]) || 'instagram';
    if (u.startsWith('https://')) {
      post({ t: 'dl', url: location.href.split('?')[0], images: [u], name: `${user} - profile` });
    } else {
      post({ t: 'dl', url: '', images: [] });
    }
  }
  // Measuring media forces a page layout, so remember what was already handled:
  // the button serving it, or a loaded image that needs none (avatars, icons).
  // Page changes and the periodic full scan look at everything again.
  let seen = new WeakMap(), seenPath = '';
  const isLoaded = (m) => (m.tagName === 'IMG' ? m.complete && m.naturalWidth > 0 : m.readyState >= 1);
  function igScan(full) {
    const isStory = IG_STORY.test(location.pathname);
    if (full || seenPath !== location.pathname) { seen = new WeakMap(); seenPath = location.pathname; }
    for (const m of document.querySelectorAll('img, video')) {
      const known = seen.get(m);
      if (known && (known === 'none' || (known.isConnected && known.parentElement.contains(m)))) continue;
      seen.delete(m);
      const r = box(m);
      if (r.width > 0 && r.width < 240 && isLoaded(m)) seen.set(m, 'none');
      if (r.width < 240 || r.height < 200 || m.closest('a[href*="/p/"], a[href*="/reel/"], header, nav')) continue;
      if (!isStory) {
        if (!m.closest('article, [role="dialog"], main')) continue;
        if (m.closest('main') && !m.closest('article, [role="dialog"]') && !IG_POST.test(location.pathname)) continue;
      } else if (r.height < 300) {
        continue;
      }
      const frame = frameOf(m);
      const old = frame.querySelector(':scope > .rm-dl') || frame.closest('.rm-dl-frame')?.querySelector('.rm-dl');
      if (old) { seen.set(m, old); continue; }
      if (getComputedStyle(frame).position === 'static') frame.style.position = 'relative';
      frame.classList.add('rm-dl-frame');
      const b = makeButton('rm-dl-ig', () => igDownload(frame));
      if (isStory) { b.style.top = '58px'; b.style.right = '12px'; }
      frame.appendChild(b);
      seen.set(m, b);
    }
    // Instagram Profile picture download button.
    if (!isStory) {
      const hdr = document.querySelector('main header');
      if (hdr && (full || !hdr.querySelector('.rm-dl'))) {
        const av = [...hdr.querySelectorAll('img')].find((img) => {
          const r = box(img);
          return r.width >= 70 && r.height >= 70 && r.width <= 260 && Math.abs(r.width - r.height) < 12;
        });
        const host = av && (av.closest('span, div, button') || av.parentElement);
        if (av && host && !host.querySelector(':scope > .rm-dl')) {
          if (getComputedStyle(host).position === 'static') host.style.position = 'relative';
          const b = makeButton('rm-dl-ig', () => igDownloadProfile(av));
          b.style.top = 'auto'; b.style.bottom = '2px'; b.style.right = '2px';
          b.style.width = '28px'; b.style.height = '28px';
          host.appendChild(b);
        }
      }
    }
  }

  function igScope() {
    const p = document.pictureInPictureElement;
    const v = (p && !p.__rdMirror && p.isConnected ? p : null)
      || [...document.querySelectorAll('video')].filter((x) => x.readyState > 0).sort((a, b) => onScreen(b) - onScreen(a))[0];
    if (v) {
      const art = v.closest('article, [role="dialog"]');
      if (art) return { scope: art, refY: (box(v).top + box(v).bottom) / 2 };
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
    if (kind === 'save') svgs = svgs.filter((s) => s.closest('button, [role="button"]') && s.querySelector('polygon, path'));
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

  // ---- Auto-unmute Instagram reels/videos -----------------------------------
  const MUTE_KEY = 'rotmaxxing.igMuted';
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
    setTimeout(() => {
      const muted = !!sw.querySelector('svg[aria-label="Audio is muted"]');
      try { if (muted) sessionStorage.setItem(MUTE_KEY, '1'); else sessionStorage.removeItem(MUTE_KEY); } catch (err) {}
    }, 0);
  }, true);
  const unmute = (v) => {
    if (!(v instanceof HTMLVideoElement) || v.__rdMirror || !v.muted) return;
    try { if (sessionStorage.getItem(MUTE_KEY)) return; } catch (err) {}
    const sw = switchOf(v);
    if (!sw || !sw.querySelector('svg[aria-label="Audio is muted"]')) return;
    sw.click();
    for (const wait of [150, 500, 1000, 1600]) setTimeout(() => { if (v.paused && v.isConnected && !v.ended) v.play().catch(() => {}); }, wait);
  };
  document.addEventListener('playing', (e) => setTimeout(() => unmute(e.target), 120), true);

  RD.register({
    id: 'instagram',
    cssRules(f, hide) {
      if (f.hideReelsTab) hide('a[href="/reels/"]');
      if (f.hideExplore) hide('a[href="/explore/"]');
      if (f.hideCounts) hide('a[href$="/liked_by/"], section a[href*="/liked_by"]');
    },
    feedItem: (el) => el && el.closest('article'),
    scanDownloads: igScan,
    downloadCurrent() {
      const { scope } = igScope();
      const v = scope.querySelector('video') || document.querySelector('video');
      if (v) igDownload(frameOf(v));
      else post({ t: 'key', k: 'download' });
    },
    action: igAction,
    skip(dir) {
      let items = [...document.querySelectorAll('article')].filter((a) => box(a).height > 200);
      const reels = !items.length;
      if (reels) items = [...document.querySelectorAll('video')].filter((v) => box(v).height > 300).map(frameOf);
      items.sort((a, b) => box(a).top - box(b).top);
      const pick = dir > 0 ? items.find((el) => box(el).top > 60) : items.filter((el) => box(el).top < -60).pop();
      if (pick) pick.scrollIntoView({ block: reels ? 'center' : 'start', behavior: 'smooth' });
    },
  });
})();
