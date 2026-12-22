// Shared runtime for RotMaxxing website adapters (top frame only).
// Loaded before the site-specific adapter (ui/tiktok.js or ui/instagram.js),
// which registers `window.__RD.register(adapter)`.
(() => {
  if (window.__rotmaxxing) return;
  window.__rotmaxxing = true;

  const HIDDEN_ATTR = 'data-rotmaxxing-hidden';
  const STORE_KEY = 'rotmaxxing.filters';
  const post = (msg) => { try { window.ipc.postMessage(JSON.stringify(msg)); } catch (e) { /* host gone */ } };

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

  const SPONSORED = new Set(['Sponsored', 'Ad', 'Promoted', 'Patrocinado', 'Publicidad', 'Sponsorisé', 'Gesponsert', 'Sponsorizzato',
    'Bersponsor', 'Sponsorlu', 'Gesponsord', 'Sponsorowane', 'Реклама', '広告', '광고', '赞助', '贊助', 'ได้รับการสนับสนุน', 'Được tài trợ']);
  const SUGGESTED = ['Suggested for you', 'Suggested posts', 'Suggested reels', 'Suggested for You'];

  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  const box = (el) => el.getBoundingClientRect();
  const onScreen = (el) => {
    const r = box(el);
    return Math.max(0, Math.min(r.right, innerWidth) - Math.max(r.left, 0)) *
      Math.max(0, Math.min(r.bottom, innerHeight) - Math.max(r.top, 0));
  };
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
  function shortTexts(root, maxLen, fn) {
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    for (let n = walker.nextNode(); n; n = walker.nextNode()) {
      const t = n.nodeValue.trim();
      if (t && t.length <= maxLen) fn(n, t);
    }
  }
  const ICON = '<svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="2.4" ' +
    'stroke-linecap="round" stroke-linejoin="round"><path d="M12 4v11"/><path d="m7 10 5 5 5-5"/><path d="M5 20h14"/></svg>';
  function makeButton(cls, onClick) {
    const b = document.createElement('button');
    b.type = 'button';
    b.className = 'rm-dl ' + cls;
    b.title = 'Download';
    b.setAttribute('aria-label', 'Download');
    b.innerHTML = ICON;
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

  const mutedWords = () => String(filters.mutedKeywords || '')
    .split(/[\n,]+/).map((s) => s.trim().toLowerCase()).filter(Boolean);

  let adapter = null;

  function boot(ad) {
    adapter = ad;

    // ---- CSS filters --------------------------------------------------------
    let styleEl = null;
    function buildCss() {
      const r = [];
      const hide = (sel) => r.push(`${sel}{display:none!important}`);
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
    function applyCss() {
      if (!document.documentElement) return;
      if (!styleEl || !styleEl.isConnected) {
        styleEl = document.createElement('style');
        styleEl.id = 'rotmaxxing-filters';
        (document.head || document.documentElement).appendChild(styleEl);
      }
      styleEl.textContent = buildCss();
    }

    // ---- DOM scanner --------------------------------------------------------
    let newlyHidden = 0;
    function hideEl(el) {
      if (!el || el.hasAttribute(HIDDEN_ATTR)) return;
      el.setAttribute(HIDDEN_ATTR, '');
      newlyHidden++;
    }
    const needsScan = () => filters.hideSponsored || (filters.hideSuggested && adapter.id === 'instagram') || mutedWords().length > 0;
    function scanRoot(root) {
      const kw = mutedWords();
      shortTexts(root, kw.length ? 200 : 30, (node, text) => {
        if (filters.hideSponsored && SPONSORED.has(text)) hideEl(adapter.feedItem(node.parentElement));
        else if (filters.hideSuggested && adapter.id === 'instagram' && SUGGESTED.includes(text)) {
          hideEl(node.parentElement && node.parentElement.closest('article'));
        } else if (kw.length) {
          const low = text.toLowerCase();
          if (kw.some((w) => low.includes(w))) hideEl(adapter.feedItem(node.parentElement));
        }
      });
    }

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
      if (!document.hidden && adapter.scanDownloads) adapter.scanDownloads();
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
      if (adapter.onStart) adapter.onStart();
    }
    if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', start, { once: true });
    else start();
    setInterval(() => { if (!document.hidden && document.body && adapter.scanDownloads) adapter.scanDownloads(true); }, 5000);

    window.__rdSetFilters = (f) => {
      filters = f || {};
      try { localStorage.setItem(STORE_KEY, JSON.stringify(filters)); } catch (e) {}
      document.querySelectorAll(`[${HIDDEN_ATTR}]`).forEach((el) => el.removeAttribute(HIDDEN_ATTR));
      applyCss();
      fullScan = true;
      flush();
    };

    // ---- Skip & PiP follow --------------------------------------------------
    let followGen = 0;
    function followInPip() {
      const gen = ++followGen;
      const orig = document.pictureInPictureElement;
      if (!orig || orig.__rdMirror) return;
      for (const delay of [450, 1000, 1800]) {
        setTimeout(() => {
          if (gen !== followGen) return;
          const current = document.pictureInPictureElement;
          if (!current || current.__rdMirror || current !== orig) return;
          const v = [...document.querySelectorAll('video')].filter((x) => !x.__rdMirror && x.readyState > 0).sort((a, b) => onScreen(b) - onScreen(a))[0];
          if (!v || v === current || onScreen(v) < onScreen(current)) return;
          v.disablePictureInPicture = false;
          v.removeAttribute('disablepictureinpicture');
          v.play().catch(() => {});
          v.requestPictureInPicture().catch(() => {});
        }, delay);
      }
    }
    function skip(dir) {
      adapter.skip(dir);
      if (document.pictureInPictureElement) followInPip();
    }
    window.__rdSkip = (dir) => (document.pictureInPictureElement ? skipFromPip(dir) : skip(dir));

    // ---- MediaSession & PiP controls ----------------------------------------
    const setHandler = navigator.mediaSession ? navigator.mediaSession.setActionHandler.bind(navigator.mediaSession) : null;
    const mirrorOpen = () => { const p = document.pictureInPictureElement; return !!(p && p.__rdMirror); };
    const getMirror = () => window.__rdMirrorVideo || null;
    const postSound = () => [...document.querySelectorAll('audio, video')].filter((m) => m !== getMirror() && !m.paused)[0] || null;
    let pipPaused = null;
    let pipMuted = null;
    window.__rdSetPipMuted = (v) => { pipMuted = v; };
    const pipMedia = () => window.__rdPhotoPipMirror || postSound() || pipPaused;
    window.__rdPipMedia = pipMedia;

    function syncPipPosition() {
      if (!mirrorOpen() || !navigator.mediaSession) return;
      const m = pipMedia();
      const mv = getMirror();
      if (m && mv) {
        if (m.paused !== mv.paused) {
          mv.__rdSyncingPlay = true;
          if (m.paused) mv.pause(); else mv.play().catch(() => {});
          setTimeout(() => { mv.__rdSyncingPlay = false; }, 0);
        }
        if (pipMuted != null && m.muted !== pipMuted) m.muted = pipMuted;
        else if (pipMuted == null && mv.muted !== m.muted) { mv.__rdSyncing = true; mv.muted = m.muted; }
      }
      try {
        if (m && isFinite(m.duration) && m.duration > 0 && navigator.mediaSession.setPositionState) {
          navigator.mediaSession.setPositionState({ duration: m.duration, position: Math.min(m.currentTime, m.duration), playbackRate: m.playbackRate || 1 });
        }
        navigator.mediaSession.playbackState = m && !m.paused ? 'playing' : 'paused';
      } catch (e) {}
    }
    function skipFromPip(dir) {
      pipPaused = null;
      window.__rdUserPaused = false;
      const mv = getMirror();
      if (mv) {
        if (mv.paused) mv.play().catch(() => {});
        if (mv.__rdKick) mv.__rdKick();
      }
      skip(dir);
      for (const wait of [350, 900]) {
        setTimeout(() => {
          const m = getMirror();
          if (m && m.__rdKick) m.__rdKick();
          const active = window.__rdPhotoPipMirror;
          if (active && active.paused && !window.__rdUserPaused) active.play().catch(() => {});
          pushPipState(true);
        }, wait);
      }
    }
    const PIP_ACTIONS = ['nexttrack', 'previoustrack', 'play', 'pause', 'seekto'];
    function bindPipButtons() {
      if (!setHandler) return;
      try {
        setHandler('nexttrack', () => skipFromPip(1));
        setHandler('previoustrack', () => skipFromPip(-1));
        if (mirrorOpen()) {
          setHandler('pause', () => { window.__rdUserPaused = true; const m = pipMedia(); if (m) { m.pause(); pipPaused = m; } const mv = getMirror(); if (mv) mv.pause(); syncPipPosition(); });
          setHandler('play', () => {
            window.__rdUserPaused = false;
            const v = window.__rdPhotoPipMirror;
            const m = (v && v.paused ? v : null) || pipPaused || pipMedia();
            if (m) m.play().catch(() => {});
            const mv = getMirror();
            if (mv) mv.play().catch(() => {});
            pipPaused = null;
            syncPipPosition();
          });
          setHandler('seekto', (d) => { const m = pipMedia(); if (m && d.seekTime != null) m.currentTime = d.seekTime; syncPipPosition(); });
          syncPipPosition();
        }
      } catch (e) {}
    }
    window.__rdBindPipButtons = bindPipButtons;
    if (setHandler) {
      navigator.mediaSession.setActionHandler = (action, handler) => {
        if (document.pictureInPictureElement && PIP_ACTIONS.includes(action)) return;
        return setHandler(action, handler);
      };
    }
    document.addEventListener('enterpictureinpicture', bindPipButtons, true);
    for (const ev of ['timeupdate', 'play', 'pause', 'durationchange', 'loadedmetadata', 'seeked']) {
      document.addEventListener(ev, (e) => {
        const mv = getMirror();
        if (e.target === mv) return;
        if ((ev === 'play' || ev === 'seeked') && mv && mv.__rdKick) mv.__rdKick();
        syncPipPosition();
      }, true);
    }
    document.addEventListener('leavepictureinpicture', (e) => {
      if (!e.target.__rdMirror || !setHandler) return;
      pipPaused = null; pipMuted = null;
      setTimeout(() => {
        if (document.pictureInPictureElement) return;
        for (const a of ['play', 'pause', 'seekto']) { try { setHandler(a, null); } catch (err) {} }
        try { navigator.mediaSession.setPositionState(); navigator.mediaSession.playbackState = 'none'; } catch (err) {}
      }, 0);
    }, true);

    // ---- Hide video in main window while PiP is open ------------------------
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
    pipLabel.innerHTML = '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="2" y="4" width="20" height="16" rx="2"/><rect x="11" y="11" width="9" height="7" rx="1" fill="currentColor"/></svg>Playing in picture in picture';
    const syncPipView = () => setTimeout(() => {
      const on = !!document.pictureInPictureElement;
      document.documentElement.toggleAttribute('data-rd-pip', on);
      if (on && !pipLabel.isConnected) document.documentElement.append(pipStyle, pipLabel);
    }, 0);
    document.addEventListener('enterpictureinpicture', syncPipView, true);
    document.addEventListener('leavepictureinpicture', syncPipView, true);

    // ---- PiP Like / Save / Download / Volume / PlayPause --------------------
    let lastPipState = '';
    function activePipMedia() {
      const p = document.pictureInPictureElement;
      if (p && !p.__rdMirror) return p;
      return pipMedia() || [...document.querySelectorAll('video, audio')].find((v) => !v.__rdMirror && v.readyState > 0) || null;
    }
    function pushPipState(force) {
      const open = !!document.pictureInPictureElement;
      const like = open ? adapter.action('like') : null;
      const save = open ? adapter.action('save') : null;
      const m = open ? activePipMedia() : null;
      const volume = m ? Math.round(Math.max(0, Math.min(1, m.volume)) * 100) : 100;
      const muted = m ? !!m.muted : false;
      const state = {
        t: 'pipstate', open,
        liked: !!(like && like.active), saved: !!(save && save.active),
        canLike: !!like, canSave: !!save,
        volume, muted,
      };
      const key = JSON.stringify(state);
      if (!force && key === lastPipState) return;
      lastPipState = key;
      post(state);
    }
    window.__rdPipAction = (kind) => {
      if (kind === 'next') { skipFromPip(1); return 'ok'; }
      if (kind === 'prev') { skipFromPip(-1); return 'ok'; }
      if (kind === 'download') { adapter.downloadCurrent(); return 'ok'; }
      if (kind === 'mute_toggle') {
        const m = activePipMedia();
        if (!m) return 'none';
        m.muted = !m.muted;
        if (window.__rdSetPipMuted) window.__rdSetPipMuted(m.muted);
        const mv = getMirror();
        if (mv) { mv.__rdSyncing = true; mv.muted = m.muted; }
        pushPipState(true);
        return 'ok';
      }
      if (typeof kind === 'string' && kind.startsWith('vol:')) {
        const pct = Math.max(0, Math.min(100, parseInt(kind.slice(4), 10) || 0));
        const m = activePipMedia();
        if (!m) return 'none';
        const cap = Math.max(0, Math.min(100, Number(filters.volumeCap ?? 100))) / 100;
        const vol = Math.min(cap, pct / 100);
        m.muted = pct === 0;
        m.volume = vol;
        if (window.__rdSetPipMuted) window.__rdSetPipMuted(m.muted);
        const mv = getMirror();
        if (mv) { mv.__rdSyncing = true; mv.muted = m.muted; }
        try { localStorage.setItem('rotmaxxing.vol', String(vol)); } catch (e) {}
        pushPipState(true);
        return 'ok';
      }
      if (kind === 'vol_up' || kind === 'vol_down') {
        const m = activePipMedia();
        if (!m) return 'none';
        const cap = Math.max(0, Math.min(100, Number(filters.volumeCap ?? 100))) / 100;
        m.muted = false;
        m.volume = Math.max(0, Math.min(cap, +(m.volume + (kind === 'vol_up' ? 0.05 : -0.05)).toFixed(2)));
        if (window.__rdSetPipMuted) window.__rdSetPipMuted(false);
        const mv = getMirror();
        if (mv) { mv.__rdSyncing = true; mv.muted = false; }
        try { localStorage.setItem('rotmaxxing.vol', String(m.volume)); } catch (e) {}
        pushPipState(true);
        return 'ok';
      }
      if (kind === 'playpause') {
        const m = pipMedia() || [...document.querySelectorAll('video')].find((v) => !v.__rdMirror && v.readyState > 0);
        if (!m) return 'none';
        if (m.paused) m.play().catch(() => {}); else m.pause();
        return 'ok';
      }
      const a = adapter.action(kind);
      if (!a) return 'none';
      a.btn.click();
      setTimeout(() => pushPipState(true), 120);
      setTimeout(() => pushPipState(true), 500);
      return 'ok';
    };
    document.addEventListener('enterpictureinpicture', () => setTimeout(() => pushPipState(true), 150), true);
    document.addEventListener('leavepictureinpicture', () => setTimeout(() => pushPipState(true), 50), true);
    setInterval(() => { if (document.pictureInPictureElement) pushPipState(false); }, 400);

    // ---- Auto next ----------------------------------------------------------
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
      const userSeek = v.__rdSeek && Date.now() - v.__rdSeek < 1500 && !(d && last > d - 1.2);
      if (d > 3 && isFinite(d) && last > d - 1.2 && t < 1 && !userSeek) videoEnded(v);
    }, true);
    document.addEventListener('playing', () => { if (document.pictureInPictureElement) bindPipButtons(); }, true);

    // ---- Bottom bar colour --------------------------------------------------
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
      const sendColour = () => { const c = pageColour(); if (c && c !== sent) { sent = c; post({ t: 'theme', bg: c }); } };
      const watch = () => {
        const mo = new MutationObserver(() => setTimeout(sendColour, 50));
        for (const e of [document.documentElement, document.body]) if (e) mo.observe(e, { attributes: true, attributeFilter: ['class', 'style', 'data-theme'] });
        sendColour();
      };
      if (document.body) watch(); else addEventListener('DOMContentLoaded', watch, { once: true });
      setInterval(() => { if (!document.hidden) sendColour(); }, 8000);
      addEventListener('pageshow', () => { sent = ''; sendColour(); });
    }

    // ---- Speed, hold-Space 2x, volume memory, clean view, frame grab --------
    let playSpeed = 1.0, boostActive = false, boostTimer = 0;
    const applyVideoPrefs = (v) => {
      if (!(v instanceof HTMLVideoElement) || v.__rdMirror) return;
      try { v.disableRemotePlayback = true; } catch (e) {}
      const rate = boostActive ? 2.0 : playSpeed;
      if (Math.abs(v.playbackRate - rate) > 0.01) { try { v.playbackRate = rate; } catch (e) {} }
      const cap = Math.max(0, Math.min(100, Number(filters.volumeCap ?? 100))) / 100;
      let saved = null;
      try { const s = localStorage.getItem('rotmaxxing.vol'); if (s != null) saved = parseFloat(s); } catch (e) {}
      const targetVol = Math.min(cap, saved != null && isFinite(saved) ? saved : v.volume);
      if (Math.abs(v.volume - targetVol) > 0.02) { try { v.volume = targetVol; } catch (e) {} }
    };
    window.__rdSetSpeed = (rate) => { playSpeed = Math.max(0.5, Math.min(3.0, Number(rate) || 1.0)); document.querySelectorAll('video').forEach(applyVideoPrefs); };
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
      } catch (e) { post({ t: 'toast', msg: 'Could not capture frame (CORS restricted)' }); }
    };
    for (const ev of ['play', 'loadedmetadata']) document.addEventListener(ev, (e) => applyVideoPrefs(e.target), true);
    document.addEventListener('volumechange', (e) => {
      const v = e.target;
      if (!(v instanceof HTMLVideoElement) || v.__rdMirror) return;
      const cap = Math.max(0, Math.min(100, Number(filters.volumeCap ?? 100))) / 100;
      if (v.volume > cap) { v.volume = cap; return; }
      try { localStorage.setItem('rotmaxxing.vol', String(v.volume)); } catch (err) {}
      if (document.pictureInPictureElement) pushPipState(false);
    }, true);
    const isTyping = (el) => el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.isContentEditable);
    addEventListener('keydown', (e) => {
      if (e.code === 'Space' && !e.repeat && !e.ctrlKey && !e.altKey && !e.metaKey && !isTyping(e.target)) {
        boostTimer = setTimeout(() => { boostActive = true; document.querySelectorAll('video').forEach(applyVideoPrefs); }, 260);
      }
    }, true);
    addEventListener('keyup', (e) => {
      if (e.code === 'Space') {
        clearTimeout(boostTimer);
        if (boostActive) { boostActive = false; e.preventDefault(); e.stopImmediatePropagation(); document.querySelectorAll('video').forEach(applyVideoPrefs); }
      }
    }, true);

    // ---- In-page navigation & shortcuts -------------------------------------
    let lastUrl = '';
    const reportUrl = () => { if (location.href !== lastUrl) { lastUrl = location.href; post({ t: 'url', u: lastUrl }); } };
    for (const m of ['pushState', 'replaceState']) {
      const orig = history[m];
      history[m] = function (...args) { const r = orig.apply(this, args); setTimeout(reportUrl, 0); return r; };
    }
    addEventListener('popstate', reportUrl);
    addEventListener('hashchange', reportUrl);

    const KEYS = {
      'Ctrl+1': 'tiktok', 'Ctrl+2': 'instagram', 'Ctrl+3': 'downloads', 'Ctrl+,': 'settings',
      'Ctrl+L': 'address', 'Ctrl+D': 'download', 'Ctrl+Shift+P': 'pip', 'F11': 'fullscreen',
      'Ctrl+Shift+T': 'topmost', 'Ctrl+Shift+C': 'cleanlink', 'Ctrl+Shift+S': 'framegrab',
      'Ctrl+Shift+H': 'cleanview', 'Ctrl+Shift+V': 'splitview',
    };
    async function pip() {
      if (document.pictureInPictureElement) return document.exitPictureInPicture();
      if (adapter.id === 'tiktok' && window.__rdPhotoPip) {
        const r = await window.__rdPhotoPip();
        if (r !== 'none') return;
      }
      const v = [...document.querySelectorAll('video')].filter((x) => x.readyState > 0).sort((a, b) => onScreen(b) - onScreen(a))[0];
      if (!v) return;
      v.disablePictureInPicture = false;
      v.removeAttribute('disablepictureinpicture');
      try { await v.requestPictureInPicture(); } catch (e) {}
    }
    addEventListener('keydown', (e) => {
      const k = (e.ctrlKey ? 'Ctrl+' : '') + (e.altKey ? 'Alt+' : '') + (e.shiftKey ? 'Shift+' : '') +
        (e.key.length === 1 ? e.key.toUpperCase() : e.key);
      const action = KEYS[k];
      if (!action) return;
      e.preventDefault();
      e.stopImmediatePropagation();
      if (action === 'pip') pip();
      else post({ t: 'key', k: action });
    }, true);
  }

  window.__RD = {
    post, sleep, box, onScreen, largest, pathKey, parseRgb, closestVisible, shortTexts, makeButton,
    SPONSORED,
    getFilters: () => filters,
    mutedWords,
    register: boot,
  };
})();
