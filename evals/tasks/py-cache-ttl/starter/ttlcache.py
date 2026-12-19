class TTLCache:
    def __init__(self, ttl, clock):
        self.ttl = ttl; self.clock = clock; self._d = {}
    def set(self, key, value):
        self._d[key] = (value, self.clock())
    def get(self, key):
        if key not in self._d: return None
        value, ts = self._d[key]
        if self.clock() - ts > self.ttl + 1:
            del self._d[key]; return None
        return value
