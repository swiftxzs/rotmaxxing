// The bridge between the app's own UI and the main process.
const { contextBridge, ipcRenderer } = require('electron');

const on = (channel) => (cb) => {
  const h = (_e, data) => cb(data);
  ipcRenderer.on(channel, h);
  return () => ipcRenderer.removeListener(channel, h);
};

contextBridge.exposeInMainWorld('rotmaxxing', {
  init: () => ipcRenderer.invoke('shell:get-init'),
  setContentRect: (r) => ipcRenderer.send('shell:content-rect', r),
  show: (page) => ipcRenderer.send('shell:show', page),
  nav: (action) => ipcRenderer.send('shell:nav', action),
  go: (text) => ipcRenderer.send('shell:go', text),
  downloadCurrent: () => ipcRenderer.invoke('shell:download-current'),
  downloadUrl: (url) => ipcRenderer.invoke('shell:download-url', url),
  cancelDownload: (id) => ipcRenderer.send('shell:download-cancel', id),
  retryDownload: (id) => ipcRenderer.send('shell:download-retry', id),
  clearDownloads: () => ipcRenderer.send('shell:download-clear'),
  showFile: (id) => ipcRenderer.send('shell:show-file', id),
  openDownloadDir: () => ipcRenderer.send('shell:open-download-dir'),
  pip: () => ipcRenderer.invoke('shell:pip'),
  openExternal: () => ipcRenderer.send('shell:open-external'),
  setSettings: (partial) => ipcRenderer.invoke('shell:set-settings', partial),
  chooseDownloadDir: () => ipcRenderer.invoke('shell:choose-download-dir'),
  ytdlpStatus: () => ipcRenderer.invoke('shell:ytdlp-status'),
  ytdlpFetch: () => ipcRenderer.invoke('shell:ytdlp-fetch'),
  signOut: (id) => ipcRenderer.invoke('shell:sign-out', id),
  snoozeLimit: (min) => ipcRenderer.send('shell:limit-snooze', min),
  closeForToday: () => ipcRenderer.send('shell:limit-close'),

  onState: on('state'),
  onDownloads: on('downloads'),
  onToast: on('toast'),
  onLimit: on('limit-reached'),
  onFocusAddress: on('focus-address'),
  onYtdlpProgress: on('ytdlp-progress'),
});
