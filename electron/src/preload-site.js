// Runs in an isolated world inside the TikTok and Instagram pages. Hides
// sponsored posts and the parts of each site the user turned off in Settings.
const { ipcRenderer } = require('electron');

const HIDDEN_ATTR = 'data-rotmaxxing-hidden';
const host = location.hostname;
const site = /(^|\.)tiktok\.com$/.test(host) ? 'tiktok' : /(^|\.)instagram\.com$/.test(host) ? 'instagram' : null;

let filters = {};
try { filters = ipcRenderer.sendSync('site:get-filters') || {}; } catch { /* keep defaults */ }

// ---- CSS-only filters -------------------------------------------------------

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

// ---- Content filters that need to read the page -----------------------------

const SPONSORED_LABELS = new Set(['Sponsored', 'Ad', 'Promoted', 'Patrocinado', 'Publicidad', 'Sponsorisé', 'Gesponsert', 'Sponsorizzato']);
const SUGGESTED_LABELS = ['Suggested for you', 'Suggested posts', 'Suggested reels', 'Suggested for You'];

function shortTextNodes(root, maxLen) {
  const out = [];
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  for (let n = walker.nextNode(); n; n = walker.nextNode()) {
    const t = n.nodeValue.trim();
    if (t && t.length <= maxLen) out.push({ node: n, text: t });
  }
  return out;
}

function feedItem(el) {
  if (site === 'instagram') return el.closest('article');
  return el.closest('[data-e2e="recommend-list-item-container"], article, [class*="DivItemContainer"]');
}

let hiddenThisPage = 0;
function hide(el) {
  if (!el || el.hasAttribute(HIDDEN_ATTR)) return;
  el.setAttribute(HIDDEN_ATTR, '');
  hiddenThisPage++;
  ipcRenderer.send('site:hidden', 1);
}

function scan() {
  if (!document.body) return;
  if (filters.hideSponsored) {
    for (const { node, text } of shortTextNodes(document.body, 20)) {
      if (SPONSORED_LABELS.has(text)) hide(feedItem(node.parentElement));
    }
  }
  if (filters.hideSuggested && site === 'instagram') {
    for (const { node, text } of shortTextNodes(document.body, 30)) {
      if (SUGGESTED_LABELS.includes(text)) {
        const art = node.parentElement && node.parentElement.closest('article');
        // Only feed items; leave the sidebar's own "Suggested for you" list alone
        // unless there's nothing else to hide.
        if (art) hide(art);
      }
    }
  }
}

function unhideAll() {
  document.querySelectorAll(`[${HIDDEN_ATTR}]`).forEach((el) => el.removeAttribute(HIDDEN_ATTR));
}

let pending = false;
function scheduleScan() {
  if (pending) return;
  pending = true;
  setTimeout(() => { pending = false; scan(); }, 250);
}

function start() {
  applyCss();
  scan();
  new MutationObserver(() => {
    if (!styleEl || !styleEl.isConnected) applyCss();
    scheduleScan();
  }).observe(document.documentElement, { childList: true, subtree: true });
}

if (site) {
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', start, { once: true });
  else start();

  ipcRenderer.on('site:filters', (_e, f) => {
    filters = f || {};
    unhideAll();
    applyCss();
    scan();
  });
}
