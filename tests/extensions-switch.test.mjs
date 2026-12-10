import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const css = readFileSync('src/lib/components/extensions/extensions.css', 'utf8');
const rule = selector => {
  const start = css.indexOf(`${selector} {`);
  assert.notEqual(start, -1, `missing rule ${selector}`);
  return css.slice(start, css.indexOf('}', start));
};

test('the switch keeps its width next to a long description', () => {
  // Everything inside it is absolutely placed, so a flex row could shrink it until the knob
  // left the track (the "Update extensions automatically" row did).
  assert.match(rule('.extensions-panel .toggle-switch'), /flex-shrink:\s*0/);
});

test('a switch that is on shows its knob in the colour made for the accent', () => {
  // The default accent is near white, the same as the knob of a switch that is off.
  assert.match(rule('.extensions-panel input:checked + .slider:before'), /background-color:\s*var\(--accent-foreground/);
});
