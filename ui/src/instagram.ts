// Instagram website adapter: download buttons (posts & carousels), Like/Save
// detection, reel/post skipping, and auto-unmute.

import {
  box,
  closestVisible,
  getFilters,
  getPipVideo,
  largest,
  makeButton,
  onScreen,
  parseRgb,
  pathKey,
  registerAdapter,
  sendIpc,
  sleep,
} from './common';
import {
  extractInstagramAuthor,
  isIgDmsPathAllowed,
  isRecord,
  matchIgAudioAria,
  matchIgLikeAria,
  matchIgSaveAria,
  parseInstagramPayloadLines,
} from './helpers';
import type { ActionKind, ActionTarget } from './types';

interface StoryRecord {
  id: string;
  video: string;
  image: string;
  user: string;
}

(() => {
  if (window.__rotmaxxing || !/(^|\.)instagram\.com$/.test(location.hostname)) return;

  function frameOf(media: HTMLElement): HTMLElement {
    const r0 = box(media);
    let f: HTMLElement = media;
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
  const storyMedia = new Map<string, StoryRecord>(); // storyId -> { id, video, image, user }
  const storyLatestByUser = new Map<string, StoryRecord>(); // username -> { id, video, image, user }

  function harvestStories(obj: unknown, userHint: string, inStory: boolean, depth = 0): void {
    if (!obj || typeof obj !== 'object' || depth > 12) return;
    if (Array.isArray(obj)) {
      for (let i = 0; i < obj.length && i < 80; i++) harvestStories(obj[i], userHint, inStory, depth + 1);
      return;
    }
    if (!isRecord(obj)) return;

    const userObj = obj['user'];
    const ownerObj = obj['owner'];
    const u =
      (isRecord(userObj) && typeof userObj['username'] === 'string' && userObj['username']) ||
      (isRecord(ownerObj) && typeof ownerObj['username'] === 'string' && ownerObj['username']) ||
      userHint;

    const pk = obj['pk'] ?? obj['id'];
    const videoVersions = obj['video_versions'];
    const firstVid = Array.isArray(videoVersions) ? videoVersions[0] : undefined;
    const vid = isRecord(firstVid) ? firstVid['url'] : undefined;

    const imageVersions2 = obj['image_versions2'];
    const candidates = isRecord(imageVersions2) ? imageVersions2['candidates'] : undefined;
    const firstCand = Array.isArray(candidates) ? candidates[0] : undefined;
    const img = isRecord(firstCand) ? firstCand['url'] : undefined;

    const isStoryItem = inStory || 'expiring_at' in obj || obj['product_type'] === 'story';
    if (pk && (vid || img)) {
      const key = String(pk).split('_')[0] || String(pk);
      const rec: StoryRecord = {
        id: key,
        video: typeof vid === 'string' ? vid : '',
        image: typeof img === 'string' ? img : '',
        user: u || '',
      };
      storyMedia.set(key, rec);
      if (storyMedia.size > 200) {
        const oldest = storyMedia.keys().next();
        if (!oldest.done) storyMedia.delete(oldest.value);
      }
      if (u && isStoryItem) {
        storyLatestByUser.set(u.toLowerCase(), rec);
        if (storyLatestByUser.size > 100) {
          const oldest = storyLatestByUser.keys().next();
          if (!oldest.done) storyLatestByUser.delete(oldest.value);
        }
      }
    }

    for (const k of Object.keys(obj)) {
      if (k === 'video_versions' || k === 'image_versions2') continue;
      const val = obj[k];
      if (val && typeof val === 'object') {
        const childStory = inStory || /reels_media|story|stories/i.test(k);
        harvestStories(val, u, childStory, depth + 1);
      }
    }
  }

  function harvestTextPayload(raw: string, fromStoryEndpoint: boolean): void {
    for (const parsed of parseInstagramPayloadLines(raw)) {
      harvestStories(parsed, '', fromStoryEndpoint);
    }
  }

  const STORY_API = /\/graphql|\/api\/v1\/feed\/reels_media|\/api\/v1\/stories\//;
  const STORY_ONLY_API = /\/api\/v1\/feed\/reels_media|\/api\/v1\/stories\//;
  const origFetch = window.fetch;
  window.fetch = async function (input: RequestInfo | URL, init?: RequestInit): Promise<Response> {
    const res = await origFetch.call(this, input, init);
    const url = typeof input === 'string' ? input : input instanceof URL ? input.href : input.url;
    if (STORY_API.test(url) && res.ok) {
      const storyEp = STORY_ONLY_API.test(url);
      res
        .clone()
        .text()
        .then((t: string) => harvestTextPayload(t, storyEp))
        .catch(() => {});
    }
    return res;
  };

  const XHR = XMLHttpRequest.prototype;
  const origOpen = XHR.open;
  XHR.open = function (
    this: XMLHttpRequest,
    ...args: [method: string, url: string | URL, async?: boolean, username?: string | null, password?: string | null]
  ): void {
    this.__rdIgUrl = String(args[1] ?? '');
    Reflect.apply(origOpen, this, args);
  } as typeof origOpen;

  const origSend = XHR.send;
  XHR.send = function (this: XMLHttpRequest, body?: Document | XMLHttpRequestBodyInit | null): void {
    const reqUrl = this.__rdIgUrl || '';
    if (STORY_API.test(reqUrl)) {
      const storyEp = STORY_ONLY_API.test(reqUrl);
      this.addEventListener(
        'load',
        () => {
          try {
            if (this.responseType === 'json') {
              if (this.response) harvestStories(this.response as unknown, '', storyEp);
            } else if ((this.responseType === '' || this.responseType === 'text') && this.responseText) {
              harvestTextPayload(this.responseText, storyEp);
            }
          } catch {
            /* ignore non-JSON responses */
          }
        },
        { once: true },
      );
    }
    origSend.call(this, body);
  };

  function igPostUrl(frame: Element): string {
    if (IG_STORY.test(location.pathname)) return location.href.split('?')[0] ?? location.href;
    const art = frame.closest('article');
    if (art) {
      const a = art.querySelector('a[href*="/p/"] time, a[href*="/reel/"] time');
      const link = (a && a.closest('a')) || art.querySelector('a[href*="/p/"], a[href*="/reel/"]');
      const href = link?.getAttribute('href');
      if (href) return new URL(href, location.href).href.split('?')[0] ?? '';
    }
    return IG_POST.test(location.pathname) ? (location.href.split('?')[0] ?? location.href) : '';
  }

  function igName(url: string, frame: Element): string {
    const sm = location.pathname.match(IG_STORY);
    if (sm && sm[1]) return `${sm[1]} - story-${sm[2] || Date.now()}`;
    const m = url.match(/instagram\.com\/(?:([\w.]+)\/)?(?:p|reel|reels|tv)\/([\w-]+)/);
    let author = m?.[1] || '';
    if (!author) {
      const container = frame.closest('article') || frame.closest('[role="dialog"]');
      const scopes: ParentNode[] = container
        ? [...container.querySelectorAll('header'), container]
        : [...document.querySelectorAll('main header'), document];
      for (const scope of scopes) {
        const hrefs = [...scope.querySelectorAll('a[href]')].map((x) => x.getAttribute('href') || '');
        const found = extractInstagramAuthor(hrefs);
        if (found) {
          author = found;
          break;
        }
      }
    }
    return (author ? author + ' - ' : 'instagram - ') + (m?.[2] ?? Date.now());
  }

  function carouselArrow(frame: Element, side: 'next' | 'prev'): HTMLButtonElement | undefined {
    const f = box(frame);
    const scope = frame.parentElement || frame;
    return [...scope.querySelectorAll<HTMLButtonElement>('button')].find((b) => {
      if (b.classList.contains('rm-dl')) return false;
      const r = box(b);
      if (!r.width || r.width > 64 || r.height > 64) return false;
      const cy = r.top + r.height / 2;
      if (cy < f.top + f.height * 0.3 || cy > f.top + f.height * 0.7) return false;
      return side === 'next' ? r.right > f.right - 80 && r.right <= f.right + 4 : r.left < f.left + 80 && r.left >= f.left - 4;
    });
  }

  async function igDownload(frame: Element): Promise<void> {
    const url = igPostUrl(frame);
    const sm = location.pathname.match(IG_STORY);
    if (sm && sm[1]) {
      const user = sm[1].toLowerCase();
      const sid = sm[2] || '';
      const rec = (sid ? storyMedia.get(sid) : undefined) || storyLatestByUser.get(user);
      const v = frame.querySelector('video');
      const name = igName(url, frame);
      if (v) {
        const direct =
          (v.currentSrc && v.currentSrc.startsWith('https://') ? v.currentSrc : '') ||
          (rec && rec.video && rec.video.startsWith('https://') ? rec.video : '');
        if (direct) {
          sendIpc({ t: 'dl', url, video: false, images: [direct], name });
          return;
        }
        // Video story using MSE blob: URL with no harvested direct stream — hand off to yt-dlp.
        sendIpc({ t: 'dl', url, video: true, images: [], name });
        return;
      }
      const imgs = [...frame.querySelectorAll<HTMLImageElement>('img')]
        .filter((img) => box(img).width >= 150)
        .map(largest)
        .filter((u) => u.startsWith('https://'));
      const photo = imgs[0] || (rec && rec.image && rec.image.startsWith('https://') ? rec.image : '');
      if (photo) {
        sendIpc({ t: 'dl', url, video: false, images: [photo], name });
        return;
      }
      if (rec && rec.video && rec.video.startsWith('https://')) {
        sendIpc({ t: 'dl', url, video: false, images: [rec.video], name });
        return;
      }
    }

    const images = new Map<string, string>();
    let video = false;
    const collect = (): void => {
      const slides = frame.querySelectorAll('li');
      for (const slide of slides.length ? [...slides] : [frame]) {
        const v = slide.querySelector('video');
        if (v && box(v).width > 150) {
          video = true;
          continue;
        }
        for (const img of slide.querySelectorAll<HTMLImageElement>('img')) {
          if (box(img).width < 150 || img.closest('a[href*="/p/"], a[href*="/reel/"]')) continue;
          const u = largest(img);
          if (u.startsWith('https://')) images.set(pathKey(u), u);
        }
      }
    };
    collect();
    let steps = 0;
    for (let next: HTMLButtonElement | undefined; steps < 20 && (next = carouselArrow(frame, 'next')); steps++) {
      next.click();
      await sleep(450);
      collect();
    }
    for (let i = 0, prev: HTMLButtonElement | undefined; i < steps && (prev = carouselArrow(frame, 'prev')); i++) {
      prev.click();
      await sleep(150);
    }
    sendIpc({ t: 'dl', url, video: video && Boolean(url), images: [...images.values()], name: igName(url, frame) });
  }

  function igDownloadProfile(img: HTMLImageElement): void {
    const u = largest(img);
    const user = location.pathname.match(/^\/([^/]+)\//)?.[1] || 'instagram';
    if (u.startsWith('https://')) {
      sendIpc({ t: 'dl', url: location.href.split('?')[0] ?? location.href, images: [u], name: `${user} - profile` });
    } else {
      sendIpc({ t: 'dl', url: '', images: [] });
    }
  }

  // Measuring media forces a page layout, so remember what was already handled:
  // the button serving it, or a loaded image that needs none (avatars, icons).
  // Page changes and the periodic full scan look at everything again.
  let seen = new WeakMap<Element, Element | 'none'>();
  let seenPath = '';
  const isLoaded = (m: HTMLElement): boolean =>
    m instanceof HTMLImageElement
      ? m.complete && m.naturalWidth > 0
      : m instanceof HTMLVideoElement && m.readyState >= 1;

  function igScan(full?: boolean): void {
    const isStory = IG_STORY.test(location.pathname);
    if (full || seenPath !== location.pathname) {
      seen = new WeakMap();
      seenPath = location.pathname;
    }
    for (const m of document.querySelectorAll<HTMLElement>('img, video')) {
      const known = seen.get(m);
      if (known && (known === 'none' || (known.isConnected && Boolean(known.parentElement?.contains(m))))) continue;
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
      if (old) {
        seen.set(m, old);
        continue;
      }
      if (getComputedStyle(frame).position === 'static') frame.style.position = 'relative';
      frame.classList.add('rm-dl-frame');
      const b = makeButton('rm-dl-ig', () => igDownload(frame));
      if (isStory) {
        b.style.top = '58px';
        b.style.right = '12px';
      }
      frame.appendChild(b);
      seen.set(m, b);
    }
    // Instagram Profile picture download button.
    if (!isStory) {
      const hdr = document.querySelector('main header');
      if (hdr && (full || !hdr.querySelector('.rm-dl'))) {
        const av = [...hdr.querySelectorAll<HTMLImageElement>('img')].find((img) => {
          const r = box(img);
          return r.width >= 70 && r.height >= 70 && r.width <= 260 && Math.abs(r.width - r.height) < 12;
        });
        const host = av && (av.closest<HTMLElement>('span, div, button') || av.parentElement);
        if (av && host && !host.querySelector(':scope > .rm-dl')) {
          if (getComputedStyle(host).position === 'static') host.style.position = 'relative';
          const b = makeButton('rm-dl-ig', () => igDownloadProfile(av));
          b.style.top = 'auto';
          b.style.bottom = '2px';
          b.style.right = '2px';
          b.style.width = '28px';
          b.style.height = '28px';
          host.appendChild(b);
        }
      }
    }
  }

  function findLikeSvgs(root: ParentNode): SVGSVGElement[] {
    return [...root.querySelectorAll<SVGSVGElement>('svg[aria-label]')].filter(
      (s) => matchIgLikeAria(s.getAttribute('aria-label') || '') !== null,
    );
  }

  // Only treat a Save/Remove SVG as a post bookmark if it shares an action-bar
  // container (section or tight ancestor with <= 2 Like buttons) with a Like SVG.
  // Prevents matching unrelated "Remove" / "Delete" buttons in modals or drawers.
  function sharesPostActionBar(svg: SVGSVGElement, likes: readonly SVGSVGElement[]): boolean {
    const sec = svg.closest('section');
    if (sec && likes.some((l) => sec.contains(l))) return true;
    for (let p = svg.parentElement, depth = 0; p && depth < 7; p = p.parentElement, depth++) {
      if (p === document.body || p === document.documentElement || p.tagName === 'MAIN') break;
      const contained = likes.filter((l) => p.contains(l)).length;
      if (contained > 0) return contained <= 2;
    }
    return false;
  }

  function findSaveSvgs(root: ParentNode): SVGSVGElement[] {
    const likes = findLikeSvgs(root);
    if (!likes.length) return [];
    return [...root.querySelectorAll<SVGSVGElement>('svg[aria-label]')].filter(
      (s) =>
        matchIgSaveAria(s.getAttribute('aria-label') || '') !== null &&
        Boolean(s.closest('button, [role="button"]')) &&
        Boolean(s.querySelector('polygon, path')) &&
        sharesPostActionBar(s, likes),
    );
  }

  function findAudioSvg(root: ParentNode): { svg: SVGSVGElement; state: 'muted' | 'playing' } | null {
    for (const s of root.querySelectorAll<SVGSVGElement>('svg[aria-label]')) {
      const st = matchIgAudioAria(s.getAttribute('aria-label') || '');
      if (st) return { svg: s, state: st };
    }
    return null;
  }

  function igScope(): { scope: ParentNode; refY: number } {
    const p = getPipVideo();
    const v =
      (p && !p.__rdMirror && p.isConnected ? p : null) ||
      [...document.querySelectorAll<HTMLVideoElement>('video')]
        .filter((x) => x.readyState > 0)
        .sort((a, b) => onScreen(b) - onScreen(a))[0];
    if (v) {
      const art = v.closest('article, [role="dialog"]');
      if (art) return { scope: art, refY: (box(v).top + box(v).bottom) / 2 };
      for (let e = v.parentElement; e && e !== document.body && e.tagName !== 'MAIN'; e = e.parentElement) {
        if (findLikeSvgs(e).length > 0) {
          return { scope: e, refY: (box(v).top + box(v).bottom) / 2 };
        }
      }
    }
    return { scope: document, refY: innerHeight / 2 };
  }

  function igAction(kind: ActionKind): ActionTarget | null {
    const { scope, refY } = igScope();
    const svgs = kind === 'like' ? findLikeSvgs(scope) : findSaveSvgs(scope);
    const svg = closestVisible(svgs, refY);
    if (!svg) return null;
    const btn = svg.closest<HTMLElement>('button, [role="button"]') || svg.parentElement;
    if (!btn) return null;
    const aria = svg.getAttribute('aria-label') || '';
    const rgb = parseRgb(getComputedStyle(svg).fill) || parseRgb(getComputedStyle(svg).color);
    const active =
      kind === 'like'
        ? matchIgLikeAria(aria) === 'unlike' || Boolean(rgb && rgb[0] > 200 && rgb[1] < 90 && rgb[2] < 100)
        : matchIgSaveAria(aria) === 'remove';
    return { btn, active };
  }

  // ---- Auto-unmute Instagram reels/videos -----------------------------------
  const MUTE_KEY = 'rotmaxxing.igMuted';
  const switchOf = (v: HTMLVideoElement): HTMLElement | null => {
    for (let a = v.parentElement, i = 0; a && i < 14; a = a.parentElement, i++) {
      const hit = findAudioSvg(a);
      if (hit) {
        return a.querySelectorAll('video').length === 1 ? hit.svg.closest<HTMLElement>('[role="button"], button') : null;
      }
    }
    return null;
  };
  document.addEventListener(
    'click',
    (e) => {
      if (!e.isTrusted || !(e.target instanceof Element)) return;
      const sw = e.target.closest('[role="button"], button');
      if (!sw || !findAudioSvg(sw)) return;
      window.setTimeout(() => {
        const hit = findAudioSvg(sw);
        const muted = hit?.state === 'muted';
        try {
          if (muted) sessionStorage.setItem(MUTE_KEY, '1');
          else sessionStorage.removeItem(MUTE_KEY);
        } catch {
          /* ignore */
        }
      }, 0);
    },
    true,
  );
  const unmute = (v: EventTarget | null): void => {
    if (!(v instanceof HTMLVideoElement) || v.__rdMirror || !v.muted || v.__rdBlurMuted || document.hidden || window.__rdUserPaused) {
      return;
    }
    try {
      if (sessionStorage.getItem(MUTE_KEY)) return;
    } catch {
      /* ignore */
    }
    const sw = switchOf(v);
    if (!sw || findAudioSvg(sw)?.state !== 'muted') return;
    sw.click();
    let userPaused = false;
    const onPause = (): void => {
      userPaused = true;
    };
    v.addEventListener('pause', onPause, { once: true });
    for (const wait of [150, 500, 1000, 1600]) {
      window.setTimeout(() => {
        if (userPaused || window.__rdUserPaused || document.hidden || v.__rdBlurMuted) return;
        if (v.paused && v.isConnected && !v.ended) v.play().catch(() => {});
      }, wait);
    }
    window.setTimeout(() => v.removeEventListener('pause', onPause), 1700);
  };
  document.addEventListener('playing', (e) => window.setTimeout(() => unmute(e.target), 120), true);

  let dmsRedirCount = 0;
  let dmsRedirWindow = 0;
  function enforceDmsOnly(): void {
    if (!getFilters().dmsOnlyInstagram) return;
    if (isIgDmsPathAllowed(location.pathname)) return;
    const now = Date.now();
    if (now - dmsRedirWindow > 4000) {
      dmsRedirWindow = now;
      dmsRedirCount = 0;
    }
    if (dmsRedirCount >= 3) return;
    dmsRedirCount++;
    location.replace('/direct/inbox/');
  }

  registerAdapter({
    id: 'instagram',
    cssRules(f, hide) {
      if (f.dmsOnlyInstagram) {
        hide('a[href="/"], a[href="/reels/"], a[href="/explore/"]');
        enforceDmsOnly();
      }
      if (f.hideReelsTab) hide('a[href="/reels/"]');
      if (f.hideExplore) hide('a[href="/explore/"]');
      if (f.hideCounts) hide('a[href$="/liked_by/"], section a[href*="/liked_by"]');
    },
    onStart: enforceDmsOnly,
    onUrlChange: enforceDmsOnly,
    feedItem: (el) => (el ? el.closest('article') : null),
    scanDownloads: igScan,
    downloadCurrent() {
      const bestFrame = [...document.querySelectorAll<HTMLElement>('.rm-dl-frame')]
        .filter((f) => onScreen(f) > 20000)
        .sort((a, b) => onScreen(b) - onScreen(a))[0];
      if (bestFrame) {
        void igDownload(bestFrame);
        return;
      }
      const { scope } = igScope();
      const v = scope.querySelector<HTMLVideoElement>('video');
      if (v) void igDownload(frameOf(v));
      else sendIpc({ t: 'key', k: 'download' });
    },
    action: igAction,
    skip(dir) {
      let items: HTMLElement[] = [...document.querySelectorAll<HTMLElement>('article')].filter((a) => box(a).height > 200);
      const reels = !items.length;
      if (reels) {
        items = [...document.querySelectorAll<HTMLVideoElement>('video')]
          .filter((v) => box(v).height > 300)
          .map(frameOf);
      }
      items.sort((a, b) => box(a).top - box(b).top);
      if (!items.length) return;
      const midY = innerHeight / 2;
      let curIdx = 0;
      let bestDist = Infinity;
      for (let i = 0; i < items.length; i++) {
        const el = items[i];
        if (!el) continue;
        const r = box(el);
        const d = Math.abs((r.top + r.bottom) / 2 - midY);
        if (d < bestDist) {
          bestDist = d;
          curIdx = i;
        }
      }
      const nextIdx = curIdx + (dir > 0 ? 1 : -1);
      const pick = items[nextIdx];
      if (pick) pick.scrollIntoView({ block: reels ? 'center' : 'start', behavior: 'smooth' });
    },
  });
})();
