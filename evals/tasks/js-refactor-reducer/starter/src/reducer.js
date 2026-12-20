export function reducer(state, action) {
  if (action.type === 'ADD_ITEM') {
    const items = [...state.items];
    const idx = items.findIndex(i => i.id === action.id);
    if (idx >= 0) items[idx] = { ...items[idx], qty: items[idx].qty + action.qty };
    else items.push({ id: action.id, qty: action.qty });
    return { ...state, items };
  }
  if (action.type === 'RESTOCK') {
    const items = [...state.items];
    const idx = items.findIndex(i => i.id === action.id);
    if (idx >= 0) items[idx] = { ...items[idx], qty: items[idx].qty + action.qty };
    else items.push({ id: action.id, qty: action.qty });
    return { ...state, items };
  }
  if (action.type === 'CLEAR') return { ...state, items: [] };
  return state;
}
