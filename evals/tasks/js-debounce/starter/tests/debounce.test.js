import { test } from 'node:test';
import assert from 'node:assert';
import { debounce } from '../src/debounce.js';
const sleep = ms => new Promise(r => setTimeout(r, ms));
test('collapses and uses latest args', async () => {
  const calls = [];
  const d = debounce(x => calls.push(x), 30);
  d(1); d(2); d(3);
  assert.deepEqual(calls, []);
  await sleep(60);
  assert.deepEqual(calls, [3]);
});
