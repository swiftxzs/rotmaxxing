// The two sites RotMaxxing shows, and how to reach their pages.

const enc = encodeURIComponent;

const PLATFORMS = {
  tiktok: {
    id: 'tiktok',
    name: 'TikTok',
    partition: 'persist:tiktok',
    home: 'https://www.tiktok.com/',
    following: 'https://www.tiktok.com/following',
    // Hosts whose pages may load inside the TikTok view.
    hosts: ['tiktok.com'],
    search: (q) => `https://www.tiktok.com/search?q=${enc(q)}`,
    profile: (u) => `https://www.tiktok.com/@${enc(u)}`,
  },
  instagram: {
    id: 'instagram',
    name: 'Instagram',
    partition: 'persist:instagram',
    home: 'https://www.instagram.com/',
    following: 'https://www.instagram.com/?variant=following',
    hosts: ['instagram.com'],
    search: (q) => `https://www.instagram.com/explore/search/keyword/?q=${enc(q)}`,
    profile: (u) => `https://www.instagram.com/${enc(u)}/`,
  },
};

// Sign-in providers that may open in a popup window sharing the site's session.
const AUTH_HOSTS = [
  'accounts.google.com',
  'appleid.apple.com',
  'facebook.com',
  'x.com',
  'twitter.com',
  'api.twitter.com',
];

function hostMatches(host, list) {
  host = (host || '').toLowerCase();
  return list.some((h) => host === h || host.endsWith('.' + h));
}

function safeUrl(u) {
  try {
    const url = new URL(u);
    return url.protocol === 'http:' || url.protocol === 'https:' ? url : null;
  } catch {
    return null;
  }
}

function platformForUrl(u) {
  const url = safeUrl(u);
  if (!url) return null;
  for (const p of Object.values(PLATFORMS)) if (hostMatches(url.hostname, p.hosts)) return p.id;
  return null;
}

function isAuthUrl(u) {
  const url = safeUrl(u);
  return !!url && hostMatches(url.hostname, AUTH_HOSTS);
}

module.exports = { PLATFORMS, AUTH_HOSTS, hostMatches, safeUrl, platformForUrl, isAuthUrl };
