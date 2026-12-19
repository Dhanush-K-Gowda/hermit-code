import { test } from 'node:test';
import assert from 'node:assert';
import { reducer } from '../src/reducer.js';
test('add and restock', () => {
  let s = reducer({items:[]}, {type:'ADD_ITEM', id:'a', qty:2});
  s = reducer(s, {type:'RESTOCK', id:'a', qty:3});
  assert.deepEqual(s.items, [{id:'a', qty:5}]);
});
test('clear and unknown', () => {
  assert.deepEqual(reducer({items:[{id:'a',qty:1}]}, {type:'CLEAR'}).items, []);
  const s = {items:[]}; assert.equal(reducer(s, {type:'NOPE'}), s);
});
