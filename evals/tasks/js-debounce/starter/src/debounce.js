export function debounce(fn, wait) {
  let t;
  return (...args) => { fn(...args); clearTimeout(t); t = setTimeout(() => {}, wait); };
}
