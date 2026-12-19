import { test } from 'node:test';
import assert from 'node:assert';
import { paginate } from '../src/paginate.js';
const xs = [1,2,3,4,5,6,7];
test('first page', () => assert.deepEqual(paginate(xs,1,3), {items:[1,2,3], totalPages:3}));
test('last page', () => assert.deepEqual(paginate(xs,3,3), {items:[7], totalPages:3}));
test('out of range', () => assert.deepEqual(paginate(xs,9,3).items, []));
