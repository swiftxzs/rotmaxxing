// Ad and tracker requests RotMaxxing cancels. Kept short on purpose: only hosts and
// paths that the sites keep working without.
const { hostMatches } = require('./platforms');

const BLOCKED_HOSTS = [
  // Ad networks and analytics
  'doubleclick.net',
  'googlesyndication.com',
  'googleadservices.com',
  'google-analytics.com',
  'googletagmanager.com',
  'adservice.google.com',
  // TikTok ads / pixel / analytics
  'analytics.tiktok.com',
  'analytics-sg.tiktok.com',
  'ads.tiktok.com',
  'business-api.tiktok.com',
  // Meta pixel
  'connect.facebook.net',
  'pixel.facebook.com',
  'an.facebook.com',
];

const BLOCKED_PATHS = [
  /^https:\/\/www\.instagram\.com\/logging_client_events/,
  /^https:\/\/www\.instagram\.com\/ajax\/bz/,
  /^https:\/\/www\.facebook\.com\/tr[/?]/,
];

function shouldBlock(url) {
  let host;
  try { host = new URL(url).hostname; } catch { return false; }
  if (hostMatches(host, BLOCKED_HOSTS)) return true;
  return BLOCKED_PATHS.some((re) => re.test(url));
}

module.exports = { shouldBlock };
