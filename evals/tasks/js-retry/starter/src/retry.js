export async function retry(fn, attempts) {
  try { return fn(); } catch (e) { if (attempts <= 1) throw e; return retry(fn, attempts - 1); }
}
