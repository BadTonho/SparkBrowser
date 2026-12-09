import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import ts from 'typescript';

const source = readFileSync('src/lib/components/extensions/extensions-position.ts', 'utf8');
const { outputText } = ts.transpileModule(source, { compilerOptions: { module: ts.ModuleKind.ESNext } });
const { extensionsPosition } = await import(`data:text/javascript;base64,${Buffer.from(outputText).toString('base64')}`);

test('the extension panel sits below controls on either side and fits narrow windows', () => {
  for (const anchor of [
    { left: 280, top: 40, width: 28, height: 28, rightRail: true },
    { left: 12, top: 40, width: 28, height: 28, leftBar: true },
  ]) {
    assert.deepEqual(extensionsPosition(anchor, 320, 480), {
      left: 8, top: 76, bottom: undefined, width: 304, maxHeight: 396,
    });
  }
});

test('the extension panel moves above its trigger when little room remains below', () => {
  const anchor = { left: 1200, top: 710, width: 28, height: 28, rightRail: true };
  assert.deepEqual(extensionsPosition(anchor, 1280, 800), {
    left: 748, top: undefined, bottom: 98, width: 480, maxHeight: 560,
  });
});
