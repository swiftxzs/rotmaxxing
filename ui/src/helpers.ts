// Pure, DOM-free helpers shared by site adapters and covered by `node --test`.

export function isRecord(v: unknown): v is Record<string, unknown> {
  return Boolean(v) && typeof v === 'object' && !Array.isArray(v);
}

export function parseMutedKeywords(raw: string | undefined): string[] {
  return String(raw || '')
    .split(/[\n,]+/)
    .map((s) => s.trim().toLowerCase())
    .filter(Boolean);
}

export function matchesMutedKeyword(text: string, keywords: readonly string[]): boolean {
  if (!keywords.length || !text) return false;
  const low = text.toLowerCase();
  return keywords.some((w) => low.includes(w));
}

export function isTikTokAdItem(it: unknown): boolean {
  if (!isRecord(it)) return false;
  const commerce = it['commerceInfo'];
  return Boolean(
    it['isAd'] ||
      it['is_ad'] ||
      it['isAdVirtual'] ||
      it['adAuthorization'] ||
      it['ad_info'] ||
      it['adInfo'] ||
      it['brandOrganicType'] ||
      (isRecord(commerce) && commerce['adSource']) ||
      it['adLabelVersion'],
  );
}

export interface CleanFeedResult {
  text: string;
  seen: number;
  dropped: number;
  samples: string[][];
}

export function cleanTikTokFeedJson(text: string): CleanFeedResult {
  if (!text.includes('itemList') && !text.includes('item_list')) {
    return { text, seen: 0, dropped: 0, samples: [] };
  }
  try {
    const parsed: unknown = JSON.parse(text);
    if (!isRecord(parsed)) return { text, seen: 0, dropped: 0, samples: [] };
    const listKey = Array.isArray(parsed['itemList'])
      ? 'itemList'
      : Array.isArray(parsed['item_list'])
        ? 'item_list'
        : null;
    if (!listKey) return { text, seen: 0, dropped: 0, samples: [] };
    const rawList = parsed[listKey] as unknown[];
    const kept = rawList.filter((it) => !isTikTokAdItem(it));
    const dropped = rawList.length - kept.length;
    if (!dropped) return { text, seen: rawList.length, dropped: 0, samples: [] };
    const samples: string[][] = [];
    for (const it of rawList) {
      if (samples.length >= 3) break;
      if (isTikTokAdItem(it) && isRecord(it)) {
        samples.push(Object.keys(it).filter((k) => /ad|brand|commerce/i.test(k)));
      }
    }
    parsed[listKey] = kept;
    return { text: JSON.stringify(parsed), seen: rawList.length, dropped, samples };
  } catch {
    return { text, seen: 0, dropped: 0, samples: [] };
  }
}

export function computePipSize(
  w: number,
  h: number,
  fallbackW = 720,
  fallbackH = 1280,
  maxDim = 960,
): [number, number] {
  if (!w || !h || !isFinite(w) || !isFinite(h) || w <= 0 || h <= 0) {
    return [fallbackW || 720, fallbackH || 1280];
  }
  // Clamp extreme aspect ratios (9:16 to 16:10) so PiP never stretches too wide or skinny.
  const ratio = Math.max(0.5625, Math.min(1.6, w / h));
  const cw = ratio >= 1 ? maxDim : Math.round(maxDim * ratio);
  const ch = ratio >= 1 ? Math.round(maxDim / ratio) : maxDim;
  return [Math.max(2, Math.round(cw / 2) * 2), Math.max(2, Math.round(ch / 2) * 2)];
}

export function parseInstagramPayloadLines(raw: string): unknown[] {
  const cleaned = raw.replace(/^\s*for\s*\(;;\);/, '').trim();
  if (!cleaned) return [];
  if (cleaned.startsWith('{') || cleaned.startsWith('[')) {
    try {
      return [JSON.parse(cleaned) as unknown];
    } catch {
      /* fall through to NDJSON line-by-line parsing */
    }
  }
  const lines = cleaned.includes('\n') ? cleaned.split('\n') : [cleaned];
  const out: unknown[] = [];
  for (const line of lines) {
    const trimmed = line.trim();
    if (!trimmed.startsWith('{') && !trimmed.startsWith('[')) continue;
    try {
      out.push(JSON.parse(trimmed) as unknown);
    } catch {
      /* ignore malformed chunk */
    }
  }
  return out;
}

export const RESERVED_IG_ROUTES: ReadonlySet<string> = new Set([
  'explore',
  'reels',
  'direct',
  'accounts',
  'stories',
  'p',
  'tv',
  'legal',
  'about',
  'nametag',
  'developer',
  'emails',
]);

export function extractInstagramAuthor(hrefs: Iterable<string>): string {
  for (const h of hrefs) {
    const match = h.match(/^\/([\w.]+)\/$/);
    if (match && match[1] && !RESERVED_IG_ROUTES.has(match[1].toLowerCase())) {
      return match[1];
    }
  }
  return '';
}

const IG_DMS_ALLOWED_SEGMENTS: ReadonlySet<string> = new Set([
  'direct',
  'accounts',
  'challenge',
  'consent',
  'two_factor',
  'checkpoint',
  'login',
  'session',
  'suspended',
]);

export function isIgDmsPathAllowed(pathname: string): boolean {
  const seg = pathname.replace(/^\/+/, '').split('/')[0]?.toLowerCase() ?? '';
  return IG_DMS_ALLOWED_SEGMENTS.has(seg);
}

// Multi-locale aria-label matchers for Instagram Like / Save / Audio controls.
const IG_UNLIKE_RE =
  /^(unlike|batal suka|ya no me gusta|je n['’]aime plus|gefällt mir nicht mehr|descurtir|non mi piace più|vind ik niet meer leuk|nie lubię|beğenmekten vazgeç|не нравится|いいね[!！]?を取り消す|좋아요 취소|取消赞|取消讚|เลิกถูกใจ|bỏ thích|إلغاء الإعجاب)$/i;
const IG_LIKE_RE =
  /^(like|suka|me gusta|j['’]aime|gefällt mir|curtir|mi piace|vind ik leuk|lubię to|beğen|нравится|いいね[!！]?|좋아요|赞|讚|ถูกใจ|thích|إعجاب)$/i;
const IG_UNSAVE_RE =
  /^(remove|hapus|eliminar|supprimer|entfernen|remover|rimuovi|verwijderen|usuń|kaldır|удалить|削除|삭제|移除|ลบออก|xóa|إزالة)$/i;
const IG_SAVE_RE =
  /^(save|simpan|guardar|enregistrer|speichern|salvar|salva|opslaan|zapisz|kaydet|сохранить|保存|저장|收藏|บันทึก|lưu|حفظ)$/i;
const IG_AUDIO_MUTED_RE =
  /(audio is muted|suara dibisukan|audio silenciado|le son est coupé|audio ist stummgeschaltet|o áudio está mudo|audio disattivato|audio is gedempt|dźwięk jest wyciszony|ses kapatıldı|звук отключен|音声がミュート|오디오 음소거|音频已静音|音訊已靜音|ปิดเสียง|âm thanh đã tắt|تم كتم الصوت)/i;
const IG_AUDIO_PLAYING_RE =
  /(audio is playing|suara diputar|el audio se está reproduciendo|le son est activé|audio wird abgespielt|o áudio está tocando|audio attivo|audio wordt afgespeeld|odtwarzanie dźwięku|ses çalıyor|звук включен|音声を再生中|오디오 재생 중|正在播放音频|正在播放音訊|กำลังเล่นเสียง|đang phát âm thanh|الصوت قيد التشغيل)/i;

export function matchIgLikeAria(aria: string): 'like' | 'unlike' | null {
  const t = aria.trim();
  if (!t) return null;
  if (IG_UNLIKE_RE.test(t)) return 'unlike';
  if (IG_LIKE_RE.test(t)) return 'like';
  return null;
}

export function matchIgSaveAria(aria: string): 'save' | 'remove' | null {
  const t = aria.trim();
  if (!t) return null;
  if (IG_UNSAVE_RE.test(t)) return 'remove';
  if (IG_SAVE_RE.test(t)) return 'save';
  return null;
}

export function matchIgAudioAria(aria: string): 'muted' | 'playing' | null {
  const t = aria.trim();
  if (!t) return null;
  if (IG_AUDIO_MUTED_RE.test(t)) return 'muted';
  if (IG_AUDIO_PLAYING_RE.test(t)) return 'playing';
  return null;
}
