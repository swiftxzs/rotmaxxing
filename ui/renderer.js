/* global rotmaxxing */
'use strict';

const $ = (s) => document.querySelector(s);
const $$ = (s) => [...document.querySelectorAll(s)];

const ICONS = {
  note: '<path d="M9 18V5l10-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="16" cy="16" r="3"/>',
  camera: '<rect x="3" y="3" width="18" height="18" rx="5"/><circle cx="12" cy="12" r="4"/><circle cx="17.5" cy="6.5" r=".6" fill="currentColor"/>',
  download: '<path d="M12 4v11"/><path d="m7 10 5 5 5-5"/><path d="M5 20h14"/>',
  gear: '<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z"/>',
  back: '<path d="M15 18l-6-6 6-6"/>',
  forward: '<path d="M9 18l6-6-6-6"/>',
  reload: '<path d="M21 12a9 9 0 1 1-2.6-6.4"/><path d="M21 3v6h-6"/>',
  stop: '<path d="M18 6 6 18M6 6l12 12"/>',
  search: '<circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/>',
  pip: '<rect x="2" y="4" width="20" height="16" rx="2"/><rect x="12" y="11" width="8" height="7" rx="1" fill="currentColor" stroke="none"/>',
  external: '<path d="M14 4h6v6"/><path d="M20 4 10 14"/><path d="M19 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1h5"/>',
  shield: '<path d="M12 3 4 6v6c0 5 3.5 8 8 9 4.5-1 8-4 8-9V6z"/><path d="m9 12 2 2 4-4"/>',
  clock: '<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>',
};
const svg = (name) => `<svg viewBox="0 0 24 24" aria-hidden="true">${ICONS[name] || ''}</svg>`;
$$('[data-icon]').forEach((el) => { el.innerHTML = svg(el.dataset.icon); });

let settings = {};
let state = { page: 'tiktok' };
let downloads = [];
let ytdlpOk = null;

// ---- Toast ------------------------------------------------------------------

let toastTimer;
function toast(msg) {
  const t = $('#toast');
  t.textContent = msg;
  t.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { t.hidden = true; }, 3500);
}

// ---- Content area: tell main where to draw the site -------------------------

function reportRect() {
  const r = $('#content').getBoundingClientRect();
  rotmaxxing.setContentRect({ x: r.left, y: r.top, width: r.width, height: r.height });
}
new ResizeObserver(reportRect).observe($('#content'));
window.addEventListener('resize', reportRect);

// ---- Navigation -------------------------------------------------------------

$$('.side').forEach((b) => b.addEventListener('click', () => rotmaxxing.show(b.dataset.page)));
$('#btn-back').addEventListener('click', () => rotmaxxing.nav('back'));
$('#btn-forward').addEventListener('click', () => rotmaxxing.nav('forward'));
$('#btn-reload').addEventListener('click', () => rotmaxxing.nav(state.loading ? 'stop' : 'reload'));
$$('#feed-switch button').forEach((b) => b.addEventListener('click', () => rotmaxxing.nav(b.dataset.feed)));
$('#btn-external').addEventListener('click', () => rotmaxxing.openExternal());
$('#btn-pip').addEventListener('click', async () => {
  const r = await rotmaxxing.pip();
  if (r === 'none') toast('No video playing on screen');
  else if (String(r).startsWith('error')) toast('Picture in picture is not available for this video');
});
$('#btn-download').addEventListener('click', async () => {
  const r = await rotmaxxing.downloadCurrent();
  toast(r.ok ? 'Added to downloads' : r.error);
});

const address = $('#address');
let addressEditing = false;
address.addEventListener('focus', () => { addressEditing = true; address.select(); });
address.addEventListener('blur', () => { addressEditing = false; renderState(); });
address.addEventListener('keydown', (e) => { if (e.key === 'Escape') address.blur(); });
$('#address-form').addEventListener('submit', (e) => {
  e.preventDefault();
  rotmaxxing.go(address.value);
  address.blur();
});
rotmaxxing.onFocusAddress(() => { address.focus(); address.select(); });

function feedOf(url) {
  try {
    const u = new URL(url);
    if (u.hostname.endsWith('tiktok.com')) {
      if (u.pathname.startsWith('/following')) return 'following';
      if (u.pathname === '/' || u.pathname.startsWith('/foryou')) return 'home';
    }
    if (u.hostname.endsWith('instagram.com') && u.pathname === '/') {
      return u.searchParams.get('variant') === 'following' ? 'following' : 'home';
    }
  } catch { /* no url yet */ }
  return null;
}

function renderState() {
  const p = state.page;
  const site = p === 'tiktok' || p === 'instagram';
  $$('.side').forEach((b) => b.classList.toggle('active', b.dataset.page === p));
  $('#site-placeholder').hidden = !site;
  $('#page-downloads').hidden = p !== 'downloads';
  $('#page-settings').hidden = p !== 'settings';

  for (const id of ['#btn-back', '#btn-forward', '#btn-reload', '#btn-download', '#btn-pip', '#btn-external']) $(id).disabled = !site;
  $('#btn-back').disabled = !site || !state.canGoBack;
  $('#btn-forward').disabled = !site || !state.canGoForward;
  const reload = $('#btn-reload');
  reload.innerHTML = svg(state.loading ? 'stop' : 'reload');
  reload.title = state.loading ? 'Stop' : 'Reload (Ctrl+R)';

  const feedSwitch = $('#feed-switch');
  feedSwitch.style.visibility = site ? 'visible' : 'hidden';
  feedSwitch.querySelector('[data-feed="home"]').textContent = p === 'instagram' ? 'Home' : 'For you';
  const feed = site ? feedOf(state.url) : null;
  feedSwitch.querySelectorAll('button').forEach((b) => b.classList.toggle('active', b.dataset.feed === feed));

  if (!addressEditing) address.value = site ? state.url || '' : '';
  address.placeholder = site ? `Search ${p === 'tiktok' ? 'TikTok' : 'Instagram'}, @username, or paste a link` : 'Search, @username, or paste a link';
  $('#blocked').textContent = (state.blockedCount || 0).toLocaleString();

  const u = state.usage || {};
  const total = (u.tiktok || 0) + (u.instagram || 0);
  const lim = state.limitMinutes || 0;
  const su = $('#status-usage');
  su.textContent = `${fmtDur(total)}${lim ? ` / ${lim}m` : ''} today`;
  su.title = `Time today: ${fmtDur(total)}${lim ? ` of your ${lim} min limit` : ''}\nTikTok ${fmtDur(u.tiktok || 0)} · Instagram ${fmtDur(u.instagram || 0)}`;
  su.classList.toggle('over', lim > 0 && total >= lim * 60);
  document.title = site && state.title ? `${state.title} — RotMaxxing` : 'RotMaxxing';

  // The bar takes the colour of the site on screen; dark text on a light site.
  const dock = $('#dock');
  const c = site && state.barColor;
  dock.classList.toggle('themed', !!c);
  if (c) {
    dock.style.setProperty('--dock-bg', c);
    const [r, g, b] = (c.match(/[\d.]+/g) || [0, 0, 0]).map(Number);
    dock.classList.toggle('light', 0.2126 * r + 0.7152 * g + 0.0722 * b > 140);
  } else {
    dock.style.removeProperty('--dock-bg');
    dock.classList.remove('light');
  }
}

function fmtDur(sec) {
  const m = Math.floor(sec / 60);
  return m >= 60 ? `${Math.floor(m / 60)}h ${m % 60}m` : `${m}m`;
}

rotmaxxing.onState((s) => {
  const pageChanged = s.page !== state.page;
  state = s;
  renderState();
  if (pageChanged) {
    reportRect();
    if (s.page === 'settings') renderSettings();
    if (s.page === 'downloads') checkYtdlp();
  }
});
rotmaxxing.onToast(toast);

// ---- Downloads --------------------------------------------------------------

const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));

function renderDownloads() {
  const list = $('#dl-list');
  $('#dl-empty').hidden = downloads.length > 0;
  list.innerHTML = downloads.map((d) => {
    const plat = d.platform === 'instagram' ? 'camera' : 'note';
    let meta;
    if (d.status === 'running') meta = `${d.percent.toFixed(0)}%${d.speed ? ' · ' + esc(d.speed) : ''}${d.eta && d.eta !== 'NA' ? ' · ' + esc(d.eta) + ' left' : ''}`;
    else if (d.status === 'queued') meta = 'Waiting…';
    else if (d.status === 'done') meta = esc(d.files && d.files.length > 1 ? `${d.files.length} files` : (d.files?.[0] || 'Done').split(/[\\/]/).pop());
    else meta = esc(d.error || 'Failed');
    const actions = d.status === 'done'
      ? `<button class="btn ghost" data-act="show" data-id="${d.id}">Show</button>`
      : d.status === 'error'
        ? `<button class="btn ghost" data-act="retry" data-id="${d.id}">Retry</button>`
        : `<button class="btn ghost" data-act="cancel" data-id="${d.id}">Cancel</button>`;
    return `<li class="dl">
      <span class="plat">${svg(plat)}</span>
      <div style="min-width:0">
        <div class="title" title="${esc(d.url)}">${esc(d.title || d.url)}</div>
        <div class="meta${d.status === 'error' ? ' err' : ''}">${meta}</div>
        ${d.status === 'running' || d.status === 'queued' ? `<div class="progress"><i style="width:${d.percent || 0}%"></i></div>` : ''}
      </div>
      <div class="actions">${actions}</div>
    </li>`;
  }).join('');

  const active = downloads.filter((d) => d.status === 'running' || d.status === 'queued');
  const badge = $('#dl-badge');
  badge.hidden = !active.length;
  badge.textContent = active.length;
  const running = active.find((d) => d.status === 'running');
  $('#status-dl').textContent = running
    ? `Downloading ${running.title || 'post'} — ${running.percent.toFixed(0)}%${active.length > 1 ? ` (+${active.length - 1} more)` : ''}`
    : '';
}

$('#dl-list').addEventListener('click', (e) => {
  const b = e.target.closest('button[data-act]');
  if (!b) return;
  const { act, id } = b.dataset;
  if (act === 'show') rotmaxxing.showFile(id);
  if (act === 'retry') rotmaxxing.retryDownload(id);
  if (act === 'cancel') rotmaxxing.cancelDownload(id);
});
$('#dl-form').addEventListener('submit', async (e) => {
  e.preventDefault();
  const input = $('#dl-url');
  const r = await rotmaxxing.downloadUrl(input.value);
  if (r.ok) input.value = '';
  else toast(r.error);
});
$('#dl-clear').addEventListener('click', () => rotmaxxing.clearDownloads());
$('#dl-open-dir').addEventListener('click', () => rotmaxxing.openDownloadDir());
$('#dl-get-ytdlp').addEventListener('click', (e) => { e.preventDefault(); getYtdlp(); });
rotmaxxing.onDownloads((items) => { downloads = items; renderDownloads(); });

async function checkYtdlp() {
  const r = await rotmaxxing.ytdlpStatus();
  ytdlpOk = !!r;
  $('#dl-ytdlp-hint').hidden = ytdlpOk;
  $('#set-ytdlp-status').textContent = r ? `Version ${r.version} · ${r.path}` : 'Not installed';
  $('#set-get-ytdlp').textContent = r ? 'Update yt-dlp' : 'Get yt-dlp';
}

async function getYtdlp() {
  const btn = $('#set-get-ytdlp');
  btn.disabled = true;
  $('#ytdlp-progress').hidden = false;
  toast('Downloading yt-dlp from GitHub…');
  const r = await rotmaxxing.ytdlpFetch();
  btn.disabled = false;
  $('#ytdlp-progress').hidden = true;
  toast(r.ok ? `yt-dlp ${r.version} is ready` : `Couldn't get yt-dlp: ${r.error}`);
  checkYtdlp();
}
rotmaxxing.onYtdlpProgress((f) => { $('#ytdlp-progress i').style.width = `${Math.round(f * 100)}%`; });

// ---- Settings ---------------------------------------------------------------

const getPath = (obj, p) => p.split('.').reduce((o, k) => (o == null ? o : o[k]), obj);
const nest = (p, v) => p.split('.').reverse().reduce((acc, k) => ({ [k]: acc }), v);

function renderSettings() {
  $$('[data-setting]').forEach((el) => {
    const v = getPath(settings, el.dataset.setting);
    if (el.type === 'checkbox') el.checked = !!v;
    else el.value = v ?? '';
  });
  $('#set-dl-dir').textContent = settings.downloadDir || defaultDir;
  renderUsage();
  checkYtdlp();
}

$$('[data-setting]').forEach((el) => {
  el.addEventListener('change', async () => {
    let v = el.type === 'checkbox' ? el.checked : el.value;
    if (el.type === 'number') v = Math.max(0, Math.min(1440, parseInt(v, 10) || 0));
    settings = await rotmaxxing.setSettings(nest(el.dataset.setting, v));
  });
});
$('#set-choose-dir').addEventListener('click', async () => {
  const dir = await rotmaxxing.chooseDownloadDir();
  if (dir) { settings.downloadDir = dir; $('#set-dl-dir').textContent = dir; }
});
$('#set-get-ytdlp').addEventListener('click', getYtdlp);
$$('[data-signout]').forEach((b) => b.addEventListener('click', async () => {
  if (await rotmaxxing.signOut(b.dataset.signout)) toast('Signed out');
}));

let usageDays = {};
function renderUsage() {
  const days = [];
  for (let i = 6; i >= 0; i--) {
    const d = new Date(Date.now() - i * 864e5);
    const key = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
    const u = (i === 0 ? state.usage : usageDays[key]) || usageDays[key] || {};
    days.push({ label: d.toLocaleDateString(undefined, { weekday: 'short' }), tt: u.tiktok || 0, ig: u.instagram || 0 });
  }
  const max = Math.max(600, ...days.map((d) => d.tt + d.ig));
  $('#usage-week').innerHTML = days.map((d) => `
    <div class="day" title="TikTok ${fmtDur(d.tt)} · Instagram ${fmtDur(d.ig)}">
      <span>${fmtDur(d.tt + d.ig)}</span>
      <div class="bar" style="height:${Math.max(2, ((d.tt + d.ig) / max) * 70)}px">
        <i class="tt" style="flex:${d.tt}"></i><i class="ig" style="flex:${d.ig}"></i>
      </div>
      <span>${d.label}</span>
    </div>`).join('') ;
  if (!$('#usage-legend')) {
    $('#usage-week').insertAdjacentHTML('afterend',
      '<div class="legend" id="usage-legend"><span><i style="background:var(--accent)"></i>TikTok</span><span><i style="background:var(--accent-2)"></i>Instagram</span></div>');
  }
}

// ---- Daily limit ------------------------------------------------------------

rotmaxxing.onLimit(({ minutes }) => {
  $('#limit-text').textContent = `You've spent ${minutes} minutes on TikTok and Instagram today.`;
  $('#limit').hidden = false;
});
$('#limit-snooze').addEventListener('click', () => { $('#limit').hidden = true; rotmaxxing.snoozeLimit(5); });
$('#limit-close').addEventListener('click', () => { $('#limit').hidden = true; rotmaxxing.closeForToday(); });

// ---- Updates ----------------------------------------------------------------

function showUpdate(u) {
  const b = $('#btn-update');
  b.textContent = `Update to ${u.version}`;
  b.hidden = false;
  $('#set-update-status').textContent = `Version ${u.version} is available`;
}
rotmaxxing.onUpdate(showUpdate);
async function installUpdate() {
  const b = $('#btn-update');
  b.disabled = true;
  const r = await rotmaxxing.installUpdate();
  if (!r.ok && !r.cancelled) toast(`Couldn't update: ${r.error}`);
  if (r.ok && !r.opened) toast('Installing the update. RotMaxxing will open again in a moment.');
  b.disabled = false;
}
$('#btn-update').addEventListener('click', installUpdate);
$('#set-check-update').addEventListener('click', async () => {
  const btn = $('#set-check-update');
  btn.disabled = true;
  $('#set-update-status').textContent = 'Checking…';
  const r = await rotmaxxing.checkUpdate();
  btn.disabled = false;
  if (!r.ok) $('#set-update-status').textContent = `Couldn't check: ${r.error}`;
  else if (!r.update) $('#set-update-status').textContent = "You're on the latest version";
  else { showUpdate(r.update); installUpdate(); }
});

// ---- Start ------------------------------------------------------------------

let defaultDir = '';
rotmaxxing.init().then((init) => {
  $('#set-version').textContent = init.version;
  if (init.update) showUpdate(init.update);
  settings = init.settings;
  downloads = init.downloads;
  defaultDir = init.downloadDir;
  usageDays = init.usageDays || {};
  renderDownloads();
  renderState();
  reportRect();
});
