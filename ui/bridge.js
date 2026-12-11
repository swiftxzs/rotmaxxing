// Bridge between the UI and the Rust host: requests go out through
// window.ipc.postMessage, replies and events come back through __rd_recv.
'use strict';
(() => {
  const pending = new Map();
  const listeners = {};
  let seq = 0;

  window.__rd_recv = (msg) => {
    if (msg.reply != null) {
      const resolve = pending.get(msg.reply);
      pending.delete(msg.reply);
      if (resolve) resolve(msg.data);
    } else {
      (listeners[msg.event] || []).forEach((fn) => fn(msg.data));
    }
  };

  const send = (cmd, arg) => window.ipc.postMessage(JSON.stringify({ cmd, arg }));
  const invoke = (cmd, arg) => new Promise((resolve) => {
    const id = ++seq;
    pending.set(id, resolve);
    window.ipc.postMessage(JSON.stringify({ id, cmd, arg }));
  });
  const on = (event) => (fn) => { (listeners[event] = listeners[event] || []).push(fn); };

  window.rotmaxxing = {
    init: () => invoke('init'),
    setContentRect: (r) => send('content-rect', r),
    show: (page) => send('show', page),
    nav: (action) => send('nav', action),
    go: (text) => send('go', text),
    downloadCurrent: () => invoke('download-current'),
    downloadUrl: (url) => invoke('download-url', url),
    cancelDownload: (id) => send('download-cancel', id),
    retryDownload: (id) => send('download-retry', id),
    clearDownloads: () => send('download-clear'),
    showFile: (id) => send('show-file', id),
    openDownloadDir: () => send('open-download-dir'),
    pip: () => invoke('pip'),
    openExternal: () => send('open-external'),
    setSettings: (partial) => invoke('set-settings', partial),
    chooseDownloadDir: () => invoke('choose-download-dir'),
    ytdlpStatus: () => invoke('ytdlp-status'),
    ytdlpFetch: () => invoke('ytdlp-fetch'),
    signOut: (id) => invoke('sign-out', id),
    checkUpdate: () => invoke('update-check'),
    installUpdate: () => invoke('update-install'),
    snoozeLimit: (min) => send('limit-snooze', min),
    closeForToday: () => send('limit-close'),

    onState: on('state'),
    onDownloads: on('downloads'),
    onToast: on('toast'),
    onLimit: on('limit-reached'),
    onFocusAddress: on('focus-address'),
    onYtdlpProgress: on('ytdlp-progress'),
    onUpdate: on('update'),
  };

  // App shortcuts while the app's own UI has focus.
  const KEYS = {
    'Ctrl+1': 'tiktok', 'Ctrl+2': 'instagram', 'Ctrl+3': 'downloads', 'Ctrl+,': 'settings',
    'Ctrl+L': 'address', 'Ctrl+D': 'download', 'Ctrl+Shift+P': 'pip', 'F11': 'fullscreen',
    'Ctrl+R': 'reload', 'F5': 'reload', 'Alt+ArrowLeft': 'back', 'Alt+ArrowRight': 'forward',
  };
  addEventListener('keydown', (e) => {
    const k = (e.ctrlKey ? 'Ctrl+' : '') + (e.altKey ? 'Alt+' : '') + (e.shiftKey ? 'Shift+' : '') +
      (e.key.length === 1 ? e.key.toUpperCase() : e.key);
    const action = KEYS[k];
    if (!action) return;
    e.preventDefault();
    send('key', action);
  }, true);
})();
