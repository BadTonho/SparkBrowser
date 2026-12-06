import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';

function load() {
  const window = {};
  runInNewContext(readFileSync('public/new-tab/wallpaper-presets-file.js', 'utf8'), { window, Blob, TextEncoder, TextDecoder, URL, DataView, Uint8Array, JSON, Date, Number, Math, Object, Array, Set, String });
  return window.__sparkWallpaperPresetFile;
}

const parts = {
  background: { enabled: true, source: 'we:1234567', dim: 37, framing: { pos: '12.345,200', zoom: '999', systemPos: null, systemZoom: '80' } },
  custom: { active: { id: 'p1', name: 'Mine', look: 'ocean', params: { a: 1 } } },
  schedule: {
    config: { enabled: true, periods: { dawn: { start: '05:30', source: 'preset:p2', media: null, stamp: 3 }, night: { start: '25:00', source: 'media', media: 'video', stamp: 9 } } },
    presets: [{ id: 'p2', name: 'Dawn', look: 'nebula', params: { b: 2 } }, { id: 7 }],
  },
  equalizer: { enabled: true, color: '#ABCDEF', intensity: 9, opacity: 0, style: 'radial', extra: true },
  music: { source: 'tab', playback: 'continuous', volume: 140, link: 'javascript:alert(1)', tab_id: 'tab-9' },
  unknown: { anything: true },
};

// Values made in the script's own context have other prototypes.
const plain = value => JSON.parse(JSON.stringify(value));
const bytes = (text, type) => new Blob([text], { type });

test('a preset file keeps its parts and its files, with values checked', async () => {
  const format = load();
  const media = [
    { slot: 'current', mediaType: 'image', mime: 'image/png', blob: bytes('picture', 'image/png') },
    { slot: 'schedule:night', mediaType: 'video', mime: 'video/mp4', blob: bytes('video!', 'video/mp4') },
    { slot: 'music', mediaType: 'audio', mime: 'audio/mpeg', name: 'song.mp3', blob: bytes('sound', 'audio/mpeg') },
  ];
  const file = format.pack({ name: '  Night\u0007 mode ', parts }, media);
  const read = await format.unpack(file);
  assert.equal(read.name, 'Night mode');
  assert.deepEqual(plain(Object.keys(read.parts)), ['background', 'custom', 'schedule', 'equalizer', 'music']);
  assert.deepEqual(plain(read.parts.background), { enabled: true, source: 'we:1234567', dim: 35, framing: { pos: '12.3,100', zoom: '300', systemPos: null, systemZoom: '80' } });
  assert.deepEqual(plain(read.parts.equalizer), { enabled: true, color: '#abcdef', intensity: 4, opacity: 0.1, style: 'radial' });
  assert.deepEqual(plain(read.parts.music), { source: 'tab', playback: 'continuous', volume: 100, link: null, tab_id: null });
  assert.equal(read.parts.schedule.config.periods.dawn.source, 'preset:p2');
  assert.equal(read.parts.schedule.config.periods.night.start, undefined, 'a broken time falls back to the default');
  assert.equal(read.parts.schedule.config.periods.day.media, null);
  assert.deepEqual(plain(read.parts.schedule.presets.map(item => item.id)), ['p2']);
  assert.deepEqual(plain(read.media.map(item => item.slot)), ['current', 'schedule:night', 'music']);
  assert.deepEqual(await Promise.all(read.media.map(item => item.blob.text())), ['picture', 'video!', 'sound']);
  assert.equal(read.media[2].name, 'song.mp3');
  assert.equal(read.media[1].blob.type, 'video/mp4');
});

test('only the chosen parts go into the file, and only their files', async () => {
  const format = load();
  const file = format.pack({ name: 'Calm', parts: { equalizer: parts.equalizer, background: parts.background } }, [
    { slot: 'current', mediaType: 'image', mime: 'image/jpeg', blob: bytes('p', 'image/jpeg') },
    { slot: 'music', mediaType: 'audio', mime: 'audio/mpeg', blob: bytes('s', 'audio/mpeg') },
  ]);
  const read = await format.unpack(file);
  assert.deepEqual(plain(Object.keys(read.parts)), ['background', 'equalizer']);
  assert.deepEqual(plain(read.media.map(item => item.slot)), ['current']);
  const withoutMedia = await format.unpack(format.pack({ name: 'Calm', parts: { music: parts.music } }));
  assert.deepEqual(plain(withoutMedia.media), []);
});

async function rejects(format, blob, code = 'configPresetInvalid') {
  await assert.rejects(format.unpack(blob), error => error.code === code);
}
function raw(manifest, extra = []) {
  const json = new TextEncoder().encode(typeof manifest === 'string' ? manifest : JSON.stringify(manifest));
  const head = new Uint8Array(12);
  head.set(new TextEncoder().encode('SPARKWP1'));
  new DataView(head.buffer).setUint32(8, json.length, true);
  return new Blob([head, json, ...extra]);
}

test('files that are not presets, are damaged or are newer are refused', async () => {
  const format = load();
  const good = { format: 'spark-wallpaper-preset', version: 1, name: 'x', parts: { equalizer: parts.equalizer }, media: [] };
  await rejects(format, new Blob(['hello']));
  await rejects(format, new Blob(['NOTSPARK' + 'x'.repeat(40)]));
  await rejects(format, raw('{not json'));
  await rejects(format, raw({ ...good, format: 'other' }));
  await rejects(format, raw({ ...good, version: 2 }), 'configPresetNewer');
  await rejects(format, raw({ ...good, parts: { unknown: {} } }));
  await rejects(format, raw({ ...good, media: [{ slot: 'current', mediaType: 'image', mime: 'image/png', offset: 0, size: 50 }] }, ['abc']));
  await rejects(format, raw({ ...good, parts: { background: parts.background }, media: [{ slot: 'current', mediaType: 'image', mime: 'text/html', offset: 0, size: 3 }] }, ['abc']));
  await rejects(format, raw({ ...good, media: [{ slot: '../../x', mediaType: 'image', mime: 'image/png', offset: 0, size: 3 }] }, ['abc']));
  await rejects(format, raw({ ...good, parts: { music: parts.music }, media: [{ slot: 'music', mediaType: 'video', mime: 'video/mp4', offset: 0, size: 3 }] }, ['abc']));
  // A manifest that claims to be longer than the file.
  const head = new Uint8Array(12);
  head.set(new TextEncoder().encode('SPARKWP1'));
  new DataView(head.buffer).setUint32(8, 5_000_000, true);
  await rejects(format, new Blob([head, '{}']));
  assert.ok(await format.unpack(raw(good)));
});

test('file names are safe on every system', () => {
  const format = load();
  assert.equal(format.fileName('Night: <blue>/red?'), 'Night_ _blue__red_.sparkwallpaper');
  assert.equal(format.fileName('...'), 'wallpaper.sparkwallpaper');
  assert.equal(format.fileName('Café da manhã'), 'Café da manhã.sparkwallpaper');
});
