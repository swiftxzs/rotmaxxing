import test from 'node:test';
import assert from 'node:assert/strict';

import {
  cleanTikTokFeedJson,
  computePipSize,
  extractInstagramAuthor,
  isIgDmsPathAllowed,
  matchIgAudioAria,
  matchIgLikeAria,
  matchIgSaveAria,
  matchesMutedKeyword,
  parseInstagramPayloadLines,
  parseMutedKeywords,
} from '../dist/helpers.mjs';

test('cleanTikTokFeedJson strips ads from camelCase itemList and snake_case item_list', () => {
  const camel = JSON.stringify({
    itemList: [
      { id: '1', desc: 'organic post' },
      { id: '2', isAd: true, adInfo: { id: 'a1' } },
      { id: '3', commerceInfo: { adSource: 1 } },
    ],
  });
  const res1 = cleanTikTokFeedJson(camel);
  assert.equal(res1.seen, 3);
  assert.equal(res1.dropped, 2);
  assert.deepEqual(JSON.parse(res1.text).itemList.map((x) => x.id), ['1']);

  const snake = JSON.stringify({
    item_list: [
      { id: '10', is_ad: true },
      { id: '11', desc: 'real post' },
    ],
  });
  const res2 = cleanTikTokFeedJson(snake);
  assert.equal(res2.seen, 2);
  assert.equal(res2.dropped, 1);
  assert.deepEqual(JSON.parse(res2.text).item_list.map((x) => x.id), ['11']);

  // Non-array itemList should fall through to array item_list
  const mixed = JSON.stringify({
    itemList: {},
    item_list: [
      { id: '20', isAd: true },
      { id: '21', desc: 'organic' },
    ],
  });
  const res3 = cleanTikTokFeedJson(mixed);
  assert.equal(res3.seen, 2);
  assert.equal(res3.dropped, 1);
  assert.deepEqual(JSON.parse(res3.text).item_list.map((x) => x.id), ['21']);
  assert.deepEqual(JSON.parse(res3.text).itemList, {});
});

test('parseInstagramPayloadLines handles for (;;); prefix, NDJSON chunks, and pretty-printed JSON', () => {
  const raw = 'for (;;);{"data":{"a":1}}\nnot-json\n{"data":{"b":2}}\n';
  const objs = parseInstagramPayloadLines(raw);
  assert.equal(objs.length, 2);
  assert.deepEqual(objs[0], { data: { a: 1 } });
  assert.deepEqual(objs[1], { data: { b: 2 } });

  const pretty = 'for (;;);{\n  "data": {\n    "nested": true\n  }\n}\n';
  const prettyObjs = parseInstagramPayloadLines(pretty);
  assert.equal(prettyObjs.length, 1);
  assert.deepEqual(prettyObjs[0], { data: { nested: true } });
});

test('extractInstagramAuthor ignores reserved routes', () => {
  assert.equal(extractInstagramAuthor(['/explore/', '/reels/', '/direct/', '/nasa/']), 'nasa');
  assert.equal(extractInstagramAuthor(['/explore/', '/accounts/', '/p/abc/']), '');
});

test('computePipSize clamps extreme ratios and returns even dimensions', () => {
  const [w1, h1] = computePipSize(1080, 1920);
  assert.equal(w1 % 2, 0);
  assert.equal(h1 % 2, 0);
  assert.equal(h1, 960);
  assert.equal(w1, 540);

  // Ultra-wide video clamped to 16:10 max ratio
  const [w2, h2] = computePipSize(3840, 1080);
  assert.equal(w2, 960);
  assert.equal(h2, 600);

  // Invalid dimensions fall back safely
  assert.deepEqual(computePipSize(0, 0, 720, 1280), [720, 1280]);
});

test('muted keyword parser matches long captions case-insensitively', () => {
  const kw = parseMutedKeywords('#TikTokShop, sponsored\n#promo');
  assert.deepEqual(kw, ['#tiktokshop', 'sponsored', '#promo']);
  const longCaption = 'a'.repeat(300) + ' check out #tiktokshop deal!';
  assert.equal(matchesMutedKeyword(longCaption, kw), true);
  assert.equal(matchesMutedKeyword('ordinary caption', kw), false);
});

test('multi-locale Instagram aria-label matchers recognize non-English labels', () => {
  assert.equal(matchIgLikeAria('Like'), 'like');
  assert.equal(matchIgLikeAria('Unlike'), 'unlike');
  assert.equal(matchIgLikeAria('Suka'), 'like');
  assert.equal(matchIgLikeAria('Batal suka'), 'unlike');
  assert.equal(matchIgLikeAria('Me gusta'), 'like');
  assert.equal(matchIgLikeAria('いいね！'), 'like');
  assert.equal(matchIgLikeAria('いいね!'), 'like');
  assert.equal(matchIgLikeAria('いいね'), 'like');
  assert.equal(matchIgLikeAria('いいね!を取り消す'), 'unlike');
  assert.equal(matchIgLikeAria('いいねを取り消す'), 'unlike');

  assert.equal(matchIgSaveAria('Save'), 'save');
  assert.equal(matchIgSaveAria('Remove'), 'remove');
  assert.equal(matchIgSaveAria('Simpan'), 'save');
  assert.equal(matchIgSaveAria('Guardar'), 'save');
  assert.equal(matchIgSaveAria('保存'), 'save');

  assert.equal(matchIgAudioAria('Audio is muted'), 'muted');
  assert.equal(matchIgAudioAria('Suara dibisukan'), 'muted');
  assert.equal(matchIgAudioAria('Audio is playing'), 'playing');
  assert.equal(matchIgAudioAria('Le son est coupé'), 'muted');
});

test('isIgDmsPathAllowed enforces exact path segments and permits auth flows', () => {
  assert.equal(isIgDmsPathAllowed('/direct/inbox/'), true);
  assert.equal(isIgDmsPathAllowed('/direct'), true);
  assert.equal(isIgDmsPathAllowed('/accounts/login/'), true);
  assert.equal(isIgDmsPathAllowed('/two_factor/'), true);
  assert.equal(isIgDmsPathAllowed('/checkpoint/challenge/'), true);
  assert.equal(isIgDmsPathAllowed('/director/'), false);
  assert.equal(isIgDmsPathAllowed('/'), false);
  assert.equal(isIgDmsPathAllowed('/reels/'), false);
  assert.equal(isIgDmsPathAllowed('/explore/'), false);
});
