// Runs inside the TikTok and Instagram pages (top frame only). Hides
// sponsored posts and the parts of each site turned off in Settings, reports
// in-page navigation, and forwards RotMaxxing's keyboard shortcuts.
(() => {
  if (window.__rotmaxxing) return;
  window.__rotmaxxing = true;

  const HIDDEN_ATTR = 'data-rotmaxxing-hidden';
  const STORE_KEY = 'rotmaxxing.filters';
  const host = location.hostname;
  const site = /(^|\.)tiktok\.com$/.test(host) ? 'tiktok' : /(^|\.)instagram\.com$/.test(host) ? 'instagram' : null;
  if (!site) return;
  const post = (msg) => { try { window.ipc.postMessage(JSON.stringify(msg)); } catch (e) { /* host gone */ } };

  let filters = window.__RD_DEFAULT_FILTERS || {};
  try { filters = JSON.parse(localStorage.getItem(STORE_KEY)) || filters; } catch (e) { /* keep defaults */ }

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

  const needsScan = () => filters.hideSponsored || (filters.hideSuggested && site === 'instagram');

  function scanRoot(root) {
    shortTexts(root, 30, (node, text) => {
      if (filters.hideSponsored && SPONSORED.has(text)) hide(feedItem(node.parentElement));
      else if (filters.hideSuggested && site === 'instagram' && SUGGESTED.includes(text)) {
        hide(node.parentElement && node.parentElement.closest('article'));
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
    if (!filters.hideSponsored || document.hidden) return;
    const layer = document.querySelector('[data-e2e="anchoring-description-layer"]');
    if (!layer) return;
    let sponsored = false;
    shortTexts(layer, 30, (n, t) => { if (SPONSORED.has(t)) sponsored = true; });
    if (!sponsored || Date.now() - lastSkip < 900) return;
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
    if (!document.body || !needsScan()) { queue.clear(); return; }
    if (fullScan || queue.size > 400) {
      fullScan = false;
      queue.clear();
      scanRoot(document.body);
    } else {
      for (const n of queue) if (n.isConnected && !n.closest(`[${HIDDEN_ATTR}]`)) scanRoot(n);
      queue.clear();
    }
    if (newlyHidden) { post({ t: 'hidden', n: newlyHidden }); newlyHidden = 0; }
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
      if (!needsScan()) return;
      for (const r of records) {
        for (const n of r.addedNodes) {
          if (n.nodeType === 1) queue.add(n);
          else if (n.nodeType === 3 && n.parentElement) queue.add(n.parentElement);
        }
      }
      if (queue.size) schedule();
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

  // ---- In-page navigation (both sites are single-page apps) -------------------
  let lastUrl = '';
  const reportUrl = () => { if (location.href !== lastUrl) { lastUrl = location.href; post({ t: 'url', u: lastUrl }); } };
  for (const m of ['pushState', 'replaceState']) {
    const orig = history[m];
    history[m] = function (...args) { const r = orig.apply(this, args); setTimeout(reportUrl, 0); return r; };
  }
  addEventListener('popstate', reportUrl);
  addEventListener('hashchange', reportUrl);

  // ---- Shortcuts ---------------------------------------------------------------
  const KEYS = {
    'Ctrl+1': 'tiktok', 'Ctrl+2': 'instagram', 'Ctrl+3': 'downloads', 'Ctrl+,': 'settings',
    'Ctrl+L': 'address', 'Ctrl+D': 'download', 'Ctrl+Shift+P': 'pip', 'F11': 'fullscreen',
  };
  async function pip() {
    if (document.pictureInPictureElement) return document.exitPictureInPicture();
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
