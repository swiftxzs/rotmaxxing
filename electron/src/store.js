// Settings and usage, kept as JSON files in the app's user-data folder.
const fs = require('fs');
const path = require('path');

const DEFAULTS = {
  startPlatform: 'tiktok',
  startPage: { tiktok: 'home', instagram: 'home' }, // 'home' | 'following'
  filters: {
    hideSponsored: true,
    hideSuggested: true,
    hideReelsTab: false,
    hideExplore: false,
    hideLive: false,
    hideShop: true,
    hideCounts: false,
    grayscale: false,
  },
  blockTrackers: true,
  pauseOnSwitch: true,
  minimizeToTray: false,
  dailyLimitMinutes: 0,
  downloadDir: '',
  ytdlpPath: '',
  zoom: { tiktok: 0, instagram: 0 },
  windowBounds: null,
};

function merge(base, over) {
  if (Array.isArray(base) || typeof base !== 'object' || base === null) return over === undefined ? base : over;
  const out = { ...base };
  for (const k of Object.keys(over || {})) {
    out[k] = k in base && base[k] && typeof base[k] === 'object' && !Array.isArray(base[k])
      ? merge(base[k], over[k])
      : over[k];
  }
  return out;
}

class JsonFile {
  constructor(file, defaults) {
    this.file = file;
    this.timer = null;
    let data = {};
    try { data = JSON.parse(fs.readFileSync(file, 'utf8')); } catch { /* first run */ }
    this.data = merge(defaults, data);
  }
  saveSoon() {
    clearTimeout(this.timer);
    this.timer = setTimeout(() => this.saveNow(), 400);
  }
  saveNow() {
    clearTimeout(this.timer);
    fs.mkdirSync(path.dirname(this.file), { recursive: true });
    const tmp = this.file + '.tmp';
    fs.writeFileSync(tmp, JSON.stringify(this.data, null, 2));
    fs.renameSync(tmp, this.file);
  }
}

function createStores(userData) {
  const settings = new JsonFile(path.join(userData, 'settings.json'), DEFAULTS);
  const usage = new JsonFile(path.join(userData, 'usage.json'), { days: {} });
  const downloads = new JsonFile(path.join(userData, 'downloads.json'), { items: [] });
  return {
    settings,
    usage,
    downloads,
    update(partial) {
      settings.data = merge(settings.data, partial);
      settings.saveSoon();
      return settings.data;
    },
  };
}

module.exports = { createStores, DEFAULTS };
