const {
  app, BrowserWindow, WebContentsView, ipcMain, session, shell, Menu, Tray,
  nativeImage, dialog, net,
} = require('electron');
const path = require('path');
const { PLATFORMS, safeUrl, platformForUrl, isAuthUrl, hostMatches } = require('./platforms');
const { createStores } = require('./store');
const { shouldBlock } = require('./blocklist');
const { Downloader } = require('./downloader');
const { appIcon } = require('./icon');

if (!app.requestSingleInstanceLock()) app.quit();

let store;
let win = null;
let tray = null;
let downloader;
let quitting = false;
const views = {}; // platform id -> WebContentsView
let page = 'tiktok'; // tiktok | instagram | downloads | settings
let contentRect = { x: 0, y: 0, width: 800, height: 600 };
let htmlFullscreen = false;
let blockedCount = 0;
let limitShown = false;
let snoozeUntil = 0;

const isPlatform = (p) => p in PLATFORMS;
const activeView = () => (isPlatform(page) ? views[page] : null);
const today = () => new Date().toISOString().slice(0, 10);

// ---- Sessions ---------------------------------------------------------------

function cleanUserAgent(ua) {
  return ua.replace(/\sElectron\/\S+/, '').replace(new RegExp(`\\s${app.getName()}/\\S+`, 'i'), '');
}

function setupSession(p) {
  const ses = session.fromPartition(p.partition);
  ses.setUserAgent(cleanUserAgent(ses.getUserAgent()));

  ses.webRequest.onBeforeRequest({ urls: ['*://*/*'] }, (details, cb) => {
    if (store.settings.data.blockTrackers && shouldBlock(details.url)) {
      blockedCount++;
      sendState();
      return cb({ cancel: true });
    }
    cb({});
  });

  const allowed = new Set(['fullscreen', 'clipboard-sanitized-write', 'notifications']);
  ses.setPermissionRequestHandler((_wc, perm, cb) => cb(allowed.has(perm)));
  ses.setPermissionCheckHandler((_wc, perm) => allowed.has(perm));

  // Downloads a site starts itself (e.g. "Save video") go to the download folder.
  ses.on('will-download', (_e, item) => {
    item.setSavePath(path.join(downloader.downloadDir(), item.getFilename()));
  });
  return ses;
}

// ---- Site views -------------------------------------------------------------

function startUrl(id) {
  const p = PLATFORMS[id];
  return store.settings.data.startPage[id] === 'following' ? p.following : p.home;
}

function createView(id) {
  const p = PLATFORMS[id];
  const ses = setupSession(p);
  const view = new WebContentsView({
    webPreferences: {
      session: ses,
      preload: path.join(__dirname, 'preload-site.js'),
      contextIsolation: true,
      sandbox: true,
      backgroundThrottling: true,
    },
  });
  view.setBackgroundColor('#000000');
  const wc = view.webContents;

  wc.setWindowOpenHandler(({ url }) => {
    if (isAuthUrl(url)) {
      return {
        action: 'allow',
        overrideBrowserWindowOptions: {
          width: 520, height: 720, autoHideMenuBar: true, parent: win,
          webPreferences: { session: ses, contextIsolation: true, sandbox: true },
        },
      };
    }
    const target = platformForUrl(url);
    if (target) navigate(target, url);
    else openExternal(url);
    return { action: 'deny' };
  });

  // Links to other websites open in the user's browser, not inside the app.
  const guard = (e, url) => {
    const u = safeUrl(url);
    if (!u) return;
    if (hostMatches(u.hostname, p.hosts) || isAuthUrl(url)) return;
    e.preventDefault();
    const target = platformForUrl(url);
    if (target) navigate(target, url);
    else openExternal(url);
  };
  wc.on('will-navigate', guard);
  wc.on('will-redirect', (e, url, _inPlace, isMainFrame) => { if (isMainFrame) guard(e, url); });

  for (const ev of ['did-navigate', 'did-navigate-in-page', 'page-title-updated', 'did-start-loading', 'did-stop-loading']) {
    wc.on(ev, () => { if (page === id) sendState(); });
  }
  wc.on('did-finish-load', () => {
    const z = store.settings.data.zoom[id] || 0;
    wc.setZoomLevel(z);
  });

  wc.on('enter-html-full-screen', () => { htmlFullscreen = true; win.setFullScreen(true); layout(); });
  wc.on('leave-html-full-screen', () => { htmlFullscreen = false; win.setFullScreen(false); layout(); });

  wc.on('render-process-gone', (_e, d) => {
    if (d.reason !== 'clean-exit') wc.reload();
  });

  view.setVisible(false);
  win.contentView.addChildView(view);
  wc.loadURL(startUrl(id));
  views[id] = view;
  return view;
}

function layout() {
  if (!win) return;
  for (const [id, view] of Object.entries(views)) {
    const visible = page === id && !limitShown;
    view.setVisible(visible);
    if (!visible) continue;
    if (htmlFullscreen) {
      const [w, h] = win.getContentSize();
      view.setBounds({ x: 0, y: 0, width: w, height: h });
    } else {
      view.setBounds(contentRect);
    }
  }
}

function pauseMedia(view) {
  view?.webContents.executeJavaScript('document.querySelectorAll("video,audio").forEach(m=>{try{m.pause()}catch{}})').catch(() => {});
}

function showPage(next) {
  if (next === page && (!isPlatform(next) || views[next])) return sendState();
  const prev = activeView();
  page = next;
  if (isPlatform(next) && !views[next]) createView(next);
  if (prev && prev !== activeView() && store.settings.data.pauseOnSwitch) pauseMedia(prev);
  layout();
  activeView()?.webContents.focus();
  sendState();
}

function navigate(id, url) {
  if (!views[id]) createView(id);
  views[id].webContents.loadURL(url);
  showPage(id);
}

function openExternal(url) {
  const u = safeUrl(url);
  if (u) shell.openExternal(u.href);
}

// Address bar: a link, an @handle, or a search on the current site.
function go(text) {
  text = (text || '').trim();
  if (!text) return;
  const asUrl = /^https?:\/\//i.test(text) ? text : /^(www\.)?(tiktok|instagram)\.com\//i.test(text) ? 'https://' + text : null;
  if (asUrl) {
    const target = platformForUrl(asUrl);
    if (target) return navigate(target, asUrl);
    return openExternal(asUrl);
  }
  const id = isPlatform(page) ? page : store.settings.data.startPlatform;
  const p = PLATFORMS[id];
  if (/^@[\w.]+$/.test(text)) return navigate(id, p.profile(text.slice(1)));
  navigate(id, p.search(text));
}

// The post or video currently on screen, as a link yt-dlp can download.
const MEDIA_URL_JS = `(() => {
  const href = location.href;
  if (/tiktok\\.com\\/@[^/]+\\/(video|photo)\\/\\d+/.test(href) ||
      /instagram\\.com\\/(?:[^/]+\\/)?(p|reel|reels|tv)\\/[^/?#]+/.test(href)) return href.split('?')[0];
  const visible = (el) => { const r = el.getBoundingClientRect();
    const w = Math.max(0, Math.min(r.right, innerWidth) - Math.max(r.left, 0));
    const h = Math.max(0, Math.min(r.bottom, innerHeight) - Math.max(r.top, 0)); return w * h; };
  const cands = [...document.querySelectorAll('video, article')].filter(e => !e.closest('[data-rotmaxxing-hidden]'));
  let best = null, area = 0;
  for (const el of cands) { const a = visible(el); if (a > area) { area = a; best = el; } }
  if (!best) return null;
  const re = /\\/(video|photo)\\/\\d+|\\/(p|reel|reels|tv)\\/[\\w-]+/;
  for (let el = best, i = 0; el && i < 25; el = el.parentElement, i++) {
    const a = [...el.querySelectorAll('a[href]')].find(a => re.test(a.getAttribute('href')));
    if (a) return new URL(a.getAttribute('href'), location.href).href.split('?')[0];
    const m = (el.id || '').match(/(\\d{15,})/);
    const author = el.querySelector && el.querySelector('a[href^="/@"]');
    if (m && author && location.hostname.endsWith('tiktok.com'))
      return 'https://www.tiktok.com' + author.getAttribute('href').split('?')[0] + '/video/' + m[1];
  }
  return null;
})()`;

const PIP_JS = `(async () => {
  if (document.pictureInPictureElement) { await document.exitPictureInPicture(); return 'exit'; }
  const vis = (v) => { const r = v.getBoundingClientRect();
    return Math.max(0, Math.min(r.right, innerWidth) - Math.max(r.left, 0)) * Math.max(0, Math.min(r.bottom, innerHeight) - Math.max(r.top, 0)); };
  const v = [...document.querySelectorAll('video')].filter(v => v.readyState > 0).sort((a, b) => vis(b) - vis(a))[0];
  if (!v) return 'none';
  v.disablePictureInPicture = false;
  v.removeAttribute('disablepictureinpicture');
  await v.requestPictureInPicture();
  return 'ok';
})()`;

async function downloadCurrent() {
  const view = activeView();
  if (!view) return { ok: false, error: 'Open TikTok or Instagram first.' };
  const url = await view.webContents.executeJavaScript(MEDIA_URL_JS).catch(() => null);
  if (!url) return { ok: false, error: 'No post found on screen. Open a post, or paste its link in Downloads.' };
  downloader.add(url, page);
  return { ok: true, url };
}

// ---- Shell state ------------------------------------------------------------

function usageToday() {
  return store.usage.data.days[today()] || { tiktok: 0, instagram: 0 };
}

function sendState() {
  if (!win || win.isDestroyed()) return;
  const view = activeView();
  const wc = view?.webContents;
  win.webContents.send('state', {
    page,
    url: wc ? wc.getURL() : '',
    title: wc ? wc.getTitle() : '',
    loading: wc ? wc.isLoading() : false,
    canGoBack: wc ? wc.navigationHistory.canGoBack() : false,
    canGoForward: wc ? wc.navigationHistory.canGoForward() : false,
    blockedCount,
    usage: usageToday(),
    limitMinutes: store.settings.data.dailyLimitMinutes,
  });
}

function sendDownloads() {
  if (win && !win.isDestroyed()) win.webContents.send('downloads', downloader.items);
}

function broadcastFilters() {
  for (const v of Object.values(views)) v.webContents.send('site:filters', store.settings.data.filters);
}

// ---- Usage tracking and daily limit -----------------------------------------

const TICK = 5;
setInterval(() => {
  if (!win || !store || !isPlatform(page) || limitShown) return;
  if (!win.isFocused() || win.isMinimized() || !win.isVisible()) return;
  const d = today();
  const days = store.usage.data.days;
  days[d] = days[d] || { tiktok: 0, instagram: 0 };
  days[d][page] = (days[d][page] || 0) + TICK;
  // Keep two months of history.
  const keys = Object.keys(days).sort();
  while (keys.length > 60) delete days[keys.shift()];
  store.usage.saveSoon();

  const limit = store.settings.data.dailyLimitMinutes;
  const total = (days[d].tiktok || 0) + (days[d].instagram || 0);
  if (limit > 0 && total >= limit * 60 && Date.now() > snoozeUntil) {
    limitShown = true;
    pauseMedia(activeView());
    layout();
    win.webContents.send('limit-reached', { minutes: Math.round(total / 60) });
  }
  sendState();
}, TICK * 1000);

// ---- Window, menu and tray --------------------------------------------------

function buildMenu() {
  const act = (fn) => () => fn();
  const wcAct = (fn) => () => { const wc = activeView()?.webContents; if (wc) fn(wc); };
  const zoom = (delta) => wcAct((wc) => {
    const z = delta === 0 ? 0 : Math.max(-3, Math.min(3, wc.getZoomLevel() + delta));
    wc.setZoomLevel(z);
    store.update({ zoom: { [page]: z } });
  });
  const template = [
    {
      label: 'RotMaxxing',
      submenu: [
        { label: 'TikTok', accelerator: 'CmdOrCtrl+1', click: act(() => showPage('tiktok')) },
        { label: 'Instagram', accelerator: 'CmdOrCtrl+2', click: act(() => showPage('instagram')) },
        { label: 'Downloads', accelerator: 'CmdOrCtrl+3', click: act(() => showPage('downloads')) },
        { label: 'Settings', accelerator: 'CmdOrCtrl+,', click: act(() => showPage('settings')) },
        { type: 'separator' },
        { label: 'Quit', accelerator: 'CmdOrCtrl+Q', click: act(() => { quitting = true; app.quit(); }) },
      ],
    },
    {
      label: 'Navigate',
      submenu: [
        { label: 'Back', accelerator: 'Alt+Left', click: wcAct((wc) => wc.navigationHistory.goBack()) },
        { label: 'Forward', accelerator: 'Alt+Right', click: wcAct((wc) => wc.navigationHistory.goForward()) },
        { label: 'Reload', accelerator: 'CmdOrCtrl+R', click: wcAct((wc) => wc.reload()) },
        { label: 'Reload', accelerator: 'F5', visible: false, click: wcAct((wc) => wc.reload()) },
        { label: 'Home', accelerator: 'Alt+Home', click: act(() => isPlatform(page) && navigate(page, startUrl(page))) },
        { label: 'Address bar', accelerator: 'CmdOrCtrl+L', click: act(() => { win.webContents.focus(); win.webContents.send('focus-address'); }) },
      ],
    },
    {
      label: 'Media',
      submenu: [
        { label: 'Download this post', accelerator: 'CmdOrCtrl+D', click: act(async () => {
          const r = await downloadCurrent();
          win.webContents.send('toast', r.ok ? 'Added to downloads' : r.error);
        }) },
        { label: 'Picture in picture', accelerator: 'CmdOrCtrl+Shift+P', click: wcAct((wc) => wc.executeJavaScript(PIP_JS, true).catch(() => {})) },
      ],
    },
    {
      label: 'View',
      submenu: [
        { label: 'Zoom in', accelerator: 'CmdOrCtrl+=', click: zoom(0.5) },
        { label: 'Zoom out', accelerator: 'CmdOrCtrl+-', click: zoom(-0.5) },
        { label: 'Actual size', accelerator: 'CmdOrCtrl+0', click: zoom(0) },
        { label: 'Full screen', accelerator: 'F11', click: act(() => win.setFullScreen(!win.isFullScreen())) },
        { type: 'separator' },
        { label: 'Developer tools (page)', accelerator: 'CmdOrCtrl+Shift+I', click: wcAct((wc) => wc.openDevTools({ mode: 'detach' })) },
      ],
    },
  ];
  Menu.setApplicationMenu(Menu.buildFromTemplate(template));
}

function createTray() {
  if (tray) return;
  tray = new Tray(appIcon(32));
  tray.setToolTip('RotMaxxing');
  tray.setContextMenu(Menu.buildFromTemplate([
    { label: 'Open RotMaxxing', click: () => { win.show(); win.focus(); } },
    { type: 'separator' },
    { label: 'Quit', click: () => { quitting = true; app.quit(); } },
  ]));
  tray.on('click', () => { win.show(); win.focus(); });
}

function createWindow() {
  const b = store.settings.data.windowBounds || {};
  win = new BrowserWindow({
    width: b.width || 1280,
    height: b.height || 820,
    x: b.x, y: b.y,
    minWidth: 720,
    minHeight: 500,
    backgroundColor: '#0f0f12',
    title: 'RotMaxxing',
    icon: appIcon(256),
    autoHideMenuBar: true,
    webPreferences: {
      preload: path.join(__dirname, 'preload-shell.js'),
      contextIsolation: true,
      sandbox: true,
    },
  });
  if (b.maximized) win.maximize();
  win.loadFile(path.join(__dirname, 'ui', 'index.html'));

  const saveBounds = () => {
    if (win.isFullScreen()) return;
    store.update({ windowBounds: { ...win.getNormalBounds(), maximized: win.isMaximized() } });
  };
  win.on('resize', () => { saveBounds(); layout(); });
  win.on('move', saveBounds);
  win.on('enter-full-screen', layout);
  win.on('leave-full-screen', () => { htmlFullscreen = false; layout(); });

  const toTray = (e) => {
    if (quitting || !store.settings.data.minimizeToTray) return false;
    e?.preventDefault();
    createTray();
    win.hide();
    return true;
  };
  win.on('close', (e) => { toTray(e); });
  win.on('minimize', (e) => { if (store.settings.data.minimizeToTray) toTray(e); });
  win.on('closed', () => { win = null; });

  win.webContents.on('did-finish-load', () => {
    showPage(store.settings.data.startPlatform);
    sendDownloads();
  });
  // The shell UI is local: never let it navigate anywhere.
  win.webContents.on('will-navigate', (e) => e.preventDefault());
  win.webContents.setWindowOpenHandler(() => ({ action: 'deny' }));
}

// ---- IPC --------------------------------------------------------------------

function registerIpc() {
  ipcMain.on('site:get-filters', (e) => { e.returnValue = store.settings.data.filters; });
  ipcMain.on('site:hidden', (_e, n) => { blockedCount += Number(n) || 0; sendState(); });

  ipcMain.handle('shell:get-init', async () => ({
    settings: store.settings.data,
    platforms: Object.values(PLATFORMS).map(({ id, name }) => ({ id, name })),
    downloads: downloader.items,
    downloadDir: downloader.downloadDir(),
    usageDays: store.usage.data.days,
  }));
  ipcMain.on('shell:content-rect', (_e, r) => {
    contentRect = {
      x: Math.round(r.x), y: Math.round(r.y),
      width: Math.max(0, Math.round(r.width)), height: Math.max(0, Math.round(r.height)),
    };
    layout();
  });
  ipcMain.on('shell:show', (_e, p) => {
    if (isPlatform(p) || p === 'downloads' || p === 'settings') showPage(p);
  });
  ipcMain.on('shell:nav', (_e, action) => {
    const wc = activeView()?.webContents;
    if (!wc) return;
    if (action === 'back') wc.navigationHistory.goBack();
    else if (action === 'forward') wc.navigationHistory.goForward();
    else if (action === 'reload') wc.reload();
    else if (action === 'stop') wc.stop();
    else if (action === 'home') wc.loadURL(startUrl(page));
    else if (action === 'following') wc.loadURL(PLATFORMS[page].following);
  });
  ipcMain.on('shell:go', (_e, text) => go(String(text || '')));
  ipcMain.handle('shell:download-current', () => downloadCurrent());
  ipcMain.handle('shell:download-url', (_e, url) => {
    const u = safeUrl(String(url || '').trim());
    if (!u) return { ok: false, error: 'That is not a valid link.' };
    downloader.add(u.href, platformForUrl(u.href));
    return { ok: true };
  });
  ipcMain.on('shell:download-cancel', (_e, id) => downloader.cancel(id));
  ipcMain.on('shell:download-retry', (_e, id) => downloader.retry(id));
  ipcMain.on('shell:download-clear', () => downloader.clearFinished());
  ipcMain.on('shell:show-file', (_e, id) => {
    const it = downloader.items.find((i) => i.id === id);
    if (it?.files?.[0]) shell.showItemInFolder(it.files[0]);
    else shell.openPath(downloader.downloadDir());
  });
  ipcMain.on('shell:open-download-dir', () => shell.openPath(downloader.downloadDir()));
  ipcMain.handle('shell:pip', async () => {
    const wc = activeView()?.webContents;
    if (!wc) return 'none';
    return wc.executeJavaScript(PIP_JS, true).catch((e) => 'error: ' + e.message);
  });
  ipcMain.on('shell:open-external', () => {
    const wc = activeView()?.webContents;
    if (wc) openExternal(wc.getURL());
  });

  ipcMain.handle('shell:set-settings', (_e, partial) => {
    const before = JSON.stringify(store.settings.data.filters);
    const s = store.update(partial || {});
    if (JSON.stringify(s.filters) !== before) broadcastFilters();
    sendState();
    return s;
  });
  ipcMain.handle('shell:choose-download-dir', async () => {
    const r = await dialog.showOpenDialog(win, { properties: ['openDirectory', 'createDirectory'], defaultPath: downloader.downloadDir() });
    if (r.canceled || !r.filePaths[0]) return null;
    store.update({ downloadDir: r.filePaths[0] });
    return r.filePaths[0];
  });
  ipcMain.handle('shell:ytdlp-status', () => downloader.findYtdlp());
  ipcMain.handle('shell:ytdlp-fetch', async () => {
    try {
      const r = await downloader.fetchYtdlp((f) => win?.webContents.send('ytdlp-progress', f));
      return { ok: true, ...r };
    } catch (e) {
      return { ok: false, error: e.message };
    }
  });
  ipcMain.handle('shell:sign-out', async (_e, id) => {
    if (!isPlatform(id)) return false;
    const r = await dialog.showMessageBox(win, {
      type: 'warning',
      buttons: ['Sign out and clear', 'Cancel'],
      defaultId: 1,
      cancelId: 1,
      message: `Sign out of ${PLATFORMS[id].name}?`,
      detail: 'This removes the cookies, cache and site data RotMaxxing keeps for it.',
    });
    if (r.response !== 0) return false;
    const ses = session.fromPartition(PLATFORMS[id].partition);
    await ses.clearStorageData();
    await ses.clearCache();
    views[id]?.webContents.loadURL(startUrl(id));
    return true;
  });
  ipcMain.on('shell:limit-snooze', (_e, minutes) => {
    snoozeUntil = Date.now() + (Number(minutes) || 5) * 60 * 1000;
    limitShown = false;
    layout();
    sendState();
  });
  ipcMain.on('shell:limit-close', () => {
    limitShown = false;
    snoozeUntil = Date.now() + 60 * 1000;
    for (const v of Object.values(views)) pauseMedia(v);
    showPage('downloads');
  });
}

// ---- Startup ----------------------------------------------------------------

app.setAppUserModelId('app.rotmaxxing.desktop');
app.userAgentFallback = cleanUserAgent(app.userAgentFallback);

app.on('second-instance', () => {
  if (!win) return;
  if (win.isMinimized()) win.restore();
  win.show();
  win.focus();
});

app.whenReady().then(() => {
  store = createStores(app.getPath('userData'));
  downloader = new Downloader({
    store,
    binDir: path.join(app.getPath('userData'), 'bin'),
    getSession: (id) => (isPlatform(id) ? session.fromPartition(PLATFORMS[id].partition) : null),
    net,
  });
  let dlTimer = null;
  downloader.on('change', () => {
    if (dlTimer) return;
    dlTimer = setTimeout(() => { dlTimer = null; sendDownloads(); }, 150);
  });
  registerIpc();
  buildMenu();
  createWindow();
  if (store.settings.data.minimizeToTray) createTray();
});

app.on('before-quit', () => {
  quitting = true;
  store?.settings.saveNow();
  store?.usage.saveNow();
  store?.downloads.saveNow();
});

app.on('window-all-closed', () => {
  if (process.platform !== 'darwin') app.quit();
});
