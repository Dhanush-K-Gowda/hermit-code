import assert from 'node:assert';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';
const { groupBy } = await import(pathToFileURL(join(process.cwd(), 'src/groupby.js')).href);
assert.deepEqual(groupBy([1,2,3,4], n => n % 2 ? 'odd' : 'even'), { odd:[1,3], even:[2,4] });
assert.deepEqual(groupBy([], x => x), {});
assert.deepEqual(groupBy([{t:'a',v:1},{t:'a',v:2}], x => x.t).a.length, 2);
console.log('ok');
