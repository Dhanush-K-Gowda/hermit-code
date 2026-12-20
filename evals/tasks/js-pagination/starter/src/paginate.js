export function paginate(items, page, perPage) {
  const start = page * perPage;
  return { items: items.slice(start, start + perPage), totalPages: Math.floor(items.length / perPage) };
}
