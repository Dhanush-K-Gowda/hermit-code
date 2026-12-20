export class EventEmitter {
  #map = new Map();
  on(event, fn) { (this.#map.get(event) ?? this.#map.set(event, []).get(event)).push(fn); }
  off(event, fn) { const a = this.#map.get(event); if (a) this.#map.set(event, a.filter(f => f !== fn && f._orig !== fn)); }
  once(event, fn) { const wrap = (...a) => { this.off(event, wrap); fn(...a); }; wrap._orig = fn; this.on(event, wrap); }
  emit(event, ...args) { for (const fn of [...(this.#map.get(event) ?? [])]) fn(...args); }
}
