// Downloads through yt-dlp, using the signed-in session's cookies so private
// and login-only posts work. yt-dlp can be fetched from inside the app.
const { spawn, execFile } = require('child_process');
const crypto = require('crypto');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { EventEmitter } = require('events');

const ASSET = { win32: 'yt-dlp.exe', darwin: 'yt-dlp_macos', linux: 'yt-dlp_linux' }[process.platform] || 'yt-dlp';
const RELEASE = 'https://github.com/yt-dlp/yt-dlp/releases/latest/download/';
const MAX_PARALLEL = 2;

class Downloader extends EventEmitter {
  constructor({ store, binDir, getSession, net }) {
    super();
    this.store = store;
    this.binDir = binDir;
    this.getSession = getSession;
    this.net = net;
    this.procs = new Map();
    // Anything left running when the app last closed did not finish.
    for (const it of this.items) if (it.status === 'running' || it.status === 'queued') {
      it.status = 'error';
      it.error = 'Interrupted when RotMaxxing closed';
    }
  }

  get items() { return this.store.downloads.data.items; }

  emitChange() {
    this.store.downloads.saveSoon();
    this.emit('change', this.items);
  }

  // ---- yt-dlp binary -------------------------------------------------------

  bundledPath() { return path.join(this.binDir, ASSET); }

  async findYtdlp() {
    const custom = this.store.settings.data.ytdlpPath;
    const candidates = [custom, this.bundledPath(), 'yt-dlp'].filter(Boolean);
    for (const c of candidates) {
      const version = await new Promise((resolve) => {
        execFile(c, ['--version'], { timeout: 15000, windowsHide: true }, (err, out) => resolve(err ? null : out.trim()));
      });
      if (version) return { path: c, version };
    }
    return null;
  }

  async fetchYtdlp(onProgress) {
    const sums = await (await this.net.fetch(RELEASE + 'SHA2-256SUMS')).text();
    const line = sums.split('\n').find((l) => l.trim().endsWith(' ' + ASSET) || l.trim().endsWith('*' + ASSET));
    if (!line) throw new Error(`No checksum published for ${ASSET}`);
    const expected = line.trim().split(/\s+/)[0].toLowerCase();

    const res = await this.net.fetch(RELEASE + ASSET);
    if (!res.ok) throw new Error(`Download failed: HTTP ${res.status}`);
    const total = Number(res.headers.get('content-length')) || 0;
    const reader = res.body.getReader();
    const chunks = [];
    let got = 0;
    for (;;) {
      const { done, value } = await reader.read();
      if (done) break;
      chunks.push(Buffer.from(value));
      got += value.length;
      if (total) onProgress?.(got / total);
    }
    const buf = Buffer.concat(chunks);
    const actual = crypto.createHash('sha256').update(buf).digest('hex');
    if (actual !== expected) throw new Error('Checksum mismatch: the downloaded yt-dlp was discarded');

    fs.mkdirSync(this.binDir, { recursive: true });
    const dest = this.bundledPath();
    fs.writeFileSync(dest + '.part', buf, { mode: 0o755 });
    fs.renameSync(dest + '.part', dest);
    return this.findYtdlp();
  }

  // ---- queue ---------------------------------------------------------------

  add(url, platform) {
    const item = {
      id: crypto.randomUUID(),
      url,
      platform,
      title: '',
      status: 'queued',
      percent: 0,
      speed: '',
      eta: '',
      files: [],
      error: '',
      added: Date.now(),
    };
    this.items.unshift(item);
    if (this.items.length > 200) this.items.length = 200;
    this.emitChange();
    this.pump();
    return item;
  }

  cancel(id) {
    const p = this.procs.get(id);
    if (p) p.kill();
    const it = this.items.find((i) => i.id === id);
    if (it && (it.status === 'queued' || it.status === 'running')) {
      it.status = 'error';
      it.error = 'Cancelled';
      this.emitChange();
    }
  }

  retry(id) {
    const it = this.items.find((i) => i.id === id);
    if (!it || it.status === 'running') return;
    Object.assign(it, { status: 'queued', percent: 0, error: '', files: [] });
    this.emitChange();
    this.pump();
  }

  clearFinished() {
    this.store.downloads.data.items = this.items.filter((i) => i.status === 'running' || i.status === 'queued');
    this.emitChange();
  }

  downloadDir() {
    const dir = this.store.settings.data.downloadDir || path.join(require('electron').app.getPath('downloads'), 'RotMaxxing');
    fs.mkdirSync(dir, { recursive: true });
    return dir;
  }

  async pump() {
    while (this.procs.size < MAX_PARALLEL) {
      const next = this.items.slice().reverse().find((i) => i.status === 'queued');
      if (!next) return;
      next.status = 'running';
      this.procs.set(next.id, null); // reserve the slot before awaiting
      this.emitChange();
      this.run(next).finally(() => {
        this.procs.delete(next.id);
        this.emitChange();
        this.pump();
      });
    }
  }

  async run(item) {
    const bin = await this.findYtdlp();
    if (!bin) {
      item.status = 'error';
      item.error = 'yt-dlp is not installed. Get it in Settings → Downloads.';
      return;
    }
    let cookieFile = null;
    try {
      cookieFile = await this.writeCookies(item.platform);
      const args = [
        '--newline', '--progress', '--no-colors',
        '--progress-template', 'download:RDPROG|%(progress._percent_str)s|%(progress._speed_str)s|%(progress._eta_str)s',
        '--print', 'before_dl:RDTITLE|%(title)s',
        '--print', 'after_move:RDFILE|%(filepath)s',
        '-P', this.downloadDir(),
        '-o', '%(uploader,channel,uploader_id|unknown)s - %(title).80B [%(id)s].%(ext)s',
      ];
      if (cookieFile) args.push('--cookies', cookieFile);
      args.push('--', item.url);

      await new Promise((resolve) => {
        const p = spawn(bin.path, args, { windowsHide: true });
        this.procs.set(item.id, p);
        let errTail = '';
        const onLine = (line) => {
          line = line.trim();
          if (line.startsWith('RDPROG|')) {
            const [, pct, speed, eta] = line.split('|');
            item.percent = parseFloat(pct) || 0;
            item.speed = (speed || '').trim();
            item.eta = (eta || '').trim();
            this.emit('change', this.items);
          } else if (line.startsWith('RDTITLE|')) {
            item.title = line.slice(8);
            this.emit('change', this.items);
          } else if (line.startsWith('RDFILE|')) {
            item.files.push(line.slice(7));
          }
        };
        const splitter = (handler) => {
          let rest = '';
          return (chunk) => {
            rest += chunk.toString();
            const lines = rest.split(/\r?\n|\r/);
            rest = lines.pop();
            lines.forEach(handler);
          };
        };
        p.stdout.on('data', splitter(onLine));
        p.stderr.on('data', splitter((l) => {
          if (l.trim()) errTail = l.trim();
        }));
        p.on('error', (e) => { errTail = e.message; });
        p.on('close', (code) => {
          if (item.status !== 'running') return resolve(); // cancelled
          if (code === 0) {
            item.status = 'done';
            item.percent = 100;
          } else {
            item.status = 'error';
            item.error = errTail.replace(/^ERROR:\s*/, '') || `yt-dlp exited with code ${code}`;
          }
          resolve();
        });
      });
    } catch (e) {
      item.status = 'error';
      item.error = e.message;
    } finally {
      if (cookieFile) fs.rm(cookieFile, { force: true }, () => {});
    }
  }

  // Netscape cookies.txt from the platform's session, readable only by this user,
  // removed as soon as yt-dlp exits.
  async writeCookies(platform) {
    const ses = platform && this.getSession(platform);
    if (!ses) return null;
    const cookies = await ses.cookies.get({});
    if (!cookies.length) return null;
    const lines = ['# Netscape HTTP Cookie File'];
    for (const c of cookies) {
      const domain = c.hostOnly || !c.domain.startsWith('.') ? c.domain.replace(/^\./, '') : c.domain;
      lines.push([
        domain,
        domain.startsWith('.') ? 'TRUE' : 'FALSE',
        c.path || '/',
        c.secure ? 'TRUE' : 'FALSE',
        c.expirationDate ? Math.floor(c.expirationDate) : 0,
        c.name,
        c.value,
      ].join('\t'));
    }
    const file = path.join(os.tmpdir(), `rotmaxxing-${crypto.randomBytes(8).toString('hex')}.txt`);
    fs.writeFileSync(file, lines.join('\n') + '\n', { mode: 0o600 });
    return file;
  }
}

module.exports = { Downloader };
