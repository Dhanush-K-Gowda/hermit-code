import { readFileSync } from 'node:fs';
const src = readFileSync('src/reducer.js', 'utf8');
const n = (src.match(/findIndex/g) || []).length;
if (n !== 1) { console.error('findIndex appears', n, 'times'); process.exit(1); }
console.log('ok');
