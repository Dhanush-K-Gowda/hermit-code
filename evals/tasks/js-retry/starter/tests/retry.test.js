import { test } from 'node:test';
import assert from 'node:assert';
import { retry } from '../src/retry.js';
test('succeeds after failures', async () => {
  let n = 0;
  const v = await retry(async () => { n++; if (n < 3) throw new Error('x'); return 42; }, 5);
  assert.equal(v, 42); assert.equal(n, 3);
});
test('rethrows after attempts', async () => {
  let n = 0;
  await assert.rejects(retry(async () => { n++; throw new Error('no'); }, 2), /no/);
  assert.equal(n, 2);
});
