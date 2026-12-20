export function paginate(items, page, perPage) {
  const start = (page - 1) * perPage;
  return { items: items.slice(start, start + perPage), totalPages: Math.ceil(items.length / perPage) };
}
