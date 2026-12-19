function upsert(items, id, qty) {
  const next = [...items];
  const idx = next.findIndex(i => i.id === id);
  if (idx >= 0) next[idx] = { ...next[idx], qty: next[idx].qty + qty };
  else next.push({ id, qty });
  return next;
}
export function reducer(state, action) {
  if (action.type === 'ADD_ITEM' || action.type === 'RESTOCK')
    return { ...state, items: upsert(state.items, action.id, action.qty) };
  if (action.type === 'CLEAR') return { ...state, items: [] };
  return state;
}
