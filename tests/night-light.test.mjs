import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  MAX_BANDS, MAX_INTENSITY, PREVIEW_MS, defaultNightLight, intensityAt, isStaleOverride, manualOverride,
  nextChange, nextTickDelay, normalizeNightLight, parseNightLight, parsePreview, shownIntensity, targetIntensity,
} from '../src/lib/services/night-light-schedule.js';

// Local wall-clock moments; 2 March 2026 is a Monday.
const at = (day, hours, minutes = 0) => new Date(2026, 2, day, hours, minutes).getTime();
const config = (patch = {}) => ({ ...defaultNightLight(), enabled: true, fadeMinutes: 0, ...patch });

test('it starts turned off, and black so that it only darkens', () => {
  const initial = defaultNightLight();
  assert.equal(initial.enabled, false);
  assert.equal(initial.color, '#000000');
  assert.equal(intensityAt(initial, at(2, 23)), 0);
});

test('the daily schedule crosses midnight', () => {
  const daily = config({ daily: { start: '19:00', end: '06:00', intensity: 40 } });
  for (const [moment, expected] of [[at(2, 18, 59), 0], [at(2, 19), 40], [at(3, 0), 40], [at(3, 5, 59), 40], [at(3, 6), 0], [at(3, 12), 0]]) {
    assert.equal(intensityAt(daily, moment), expected, new Date(moment).toString());
  }
  assert.equal(nextChange(daily, at(2, 12)), at(2, 19));
  assert.equal(nextChange(daily, at(2, 20)), at(3, 6));
});

test('equal start and end last the whole day, and then nothing changes', () => {
  const always = config({ daily: { start: '08:00', end: '08:00', intensity: 20 } });
  assert.equal(intensityAt(always, at(2, 7)), 20);
  assert.equal(intensityAt(always, at(2, 8)), 20);
  assert.equal(nextChange(always, at(2, 12)), null);
});

test('each weekday has its own slot, which belongs to the day it starts', () => {
  const weekly = defaultNightLight().weekly.map(day => ({ ...day, active: false }));
  weekly[1] = { active: true, start: '22:00', end: '02:00', intensity: 50 };
  weekly[3] = { active: true, start: '10:00', end: '11:00', intensity: 15 };
  const value = config({ mode: 'weekly', weekly });
  assert.equal(intensityAt(value, at(2, 23)), 50);
  assert.equal(intensityAt(value, at(3, 1)), 50, 'Monday night reaches Tuesday');
  assert.equal(intensityAt(value, at(3, 23)), 0, 'Tuesday is off');
  assert.equal(intensityAt(value, at(4, 10, 30)), 15);
  assert.equal(nextChange(value, at(4, 12)), at(9, 22), 'the next one is a week away');
});

test('overlapping time ranges do not add up: the strongest wins', () => {
  const value = config({
    mode: 'bands',
    bands: [{ start: '19:00', end: '23:30', intensity: 30 }, { start: '23:00', end: '06:00', intensity: 60 }],
  });
  assert.equal(intensityAt(value, at(2, 22)), 30);
  assert.equal(intensityAt(value, at(2, 23, 15)), 60);
  assert.equal(nextChange(value, at(2, 22)), at(2, 23));
});

test('the transition is a straight ramp from the scheduled time, in and out', () => {
  const value = config({ fadeMinutes: 10, daily: { start: '19:00', end: '06:00', intensity: 40 } });
  for (const [moment, expected] of [[at(2, 19), 0], [at(2, 19, 5), 20], [at(2, 19, 10), 40], [at(3, 6), 40], [at(3, 6, 5), 20], [at(3, 6, 10), 0]]) {
    assert.equal(intensityAt(value, moment), expected, new Date(moment).toString());
  }
});

test('between two ranges the ramp goes straight from one strength to the other', () => {
  const value = config({ mode: 'bands', fadeMinutes: 20 });
  assert.equal(intensityAt(value, at(2, 22, 59)), 25);
  assert.equal(intensityAt(value, at(2, 23, 10)), 35);
  assert.equal(intensityAt(value, at(2, 23, 20)), 45);
});

test('turning off by hand applies at once and lasts until the next change, without a jump after it', () => {
  const value = config({ fadeMinutes: 10, daily: { start: '19:00', end: '06:00', intensity: 40 } });
  const off = { ...value, override: manualOverride(value, false, at(2, 21)) };
  assert.equal(off.override.until, at(3, 6));
  assert.equal(intensityAt(off, at(2, 21)), 0);
  assert.equal(intensityAt(off, at(3, 5, 59)), 0);
  assert.equal(intensityAt(off, at(3, 6)), 0, 'the end of the slot does not bring the veil back');
  assert.equal(intensityAt(off, at(3, 6, 10)), 0);
  assert.equal(intensityAt(off, at(3, 19, 10)), 40, 'the next evening follows the schedule again');
});

test('turning on by hand outside the schedule uses the daily strength, then ramps into the schedule', () => {
  const value = config({ fadeMinutes: 10, daily: { start: '19:00', end: '06:00', intensity: 40 } });
  const on = { ...value, override: manualOverride(value, true, at(2, 15)) };
  assert.equal(on.override.until, at(2, 19));
  assert.equal(intensityAt(on, at(2, 15)), 40);
  assert.equal(intensityAt(on, at(2, 19, 5)), 40, 'no dip when the scheduled slot takes over');
  assert.equal(isStaleOverride(on, at(2, 19, 9)), false);
  assert.equal(isStaleOverride(on, at(2, 19, 10)), true);
});

test('with nothing scheduled a manual choice lasts until it is undone', () => {
  const value = config({ mode: 'bands', bands: [] });
  const on = { ...value, override: manualOverride(value, true, at(2, 15)) };
  assert.equal(on.override.until, null);
  assert.equal(targetIntensity(on, at(20, 15)), value.daily.intensity);
  assert.equal(isStaleOverride(on, at(20, 15)), false);
});

test('missing and malformed saved settings fall back to safe values', () => {
  for (const saved of [null, undefined, '', 'nope', '[]', '7']) assert.deepEqual(parseNightLight(saved), defaultNightLight());
  const value = normalizeNightLight({
    enabled: 'yes', color: 'red', mode: 'monthly', fadeMinutes: 999,
    daily: { start: '25:00', end: '7:00', intensity: 500 },
    bands: Array.from({ length: 20 }, () => ({ start: '01:00', end: '02:00', intensity: -4 })),
    override: { on: true },
  });
  assert.equal(value.enabled, false);
  assert.equal(value.color, '#000000');
  assert.equal(value.mode, 'daily');
  assert.equal(value.fadeMinutes, 60);
  assert.deepEqual(value.daily, { start: '19:00', end: '06:00', intensity: MAX_INTENSITY });
  assert.equal(value.bands.length, MAX_BANDS);
  assert.equal(value.bands[0].intensity, 0);
  assert.equal(value.weekly.length, 7);
  assert.equal(value.override, null);
});

test('the clock wakes often during a ramp and in time for the next change', () => {
  const value = config({ fadeMinutes: 10 });
  assert.equal(nextTickDelay(value, at(2, 19, 5)), 2000);
  assert.equal(nextTickDelay(value, at(2, 12)), 30_000);
  assert.equal(nextTickDelay(value, at(2, 19) - 1000), 1000);
});

test('a preview is only accepted while it is recent', () => {
  const now = at(2, 12);
  assert.deepEqual(parsePreview(JSON.stringify({ intensity: 99, until: now + 1000 }), now), { intensity: MAX_INTENSITY, until: now + 1000 });
  for (const saved of [null, 'x', JSON.stringify({ intensity: 20, until: now }), JSON.stringify({ intensity: 20, until: now + PREVIEW_MS + 1 })]) {
    assert.equal(parsePreview(saved, now), null);
  }
});

test('a running preview shows outside the hours, but never once the night light is turned off', () => {
  const now = at(2, 12);
  const preview = { intensity: 30, until: now + 3000 };
  assert.equal(shownIntensity(config(), preview, now), 30);
  assert.equal(shownIntensity(config(), preview, now + 3000), 0, 'it ends by itself');
  assert.equal(shownIntensity(config({ enabled: false }), preview, now), 0);
});
