import unittest
from ttlcache import TTLCache
class T(unittest.TestCase):
    def test_expiry_boundary(self):
        now=[100.0]; c=TTLCache(10, lambda: now[0]); c.set('a',1)
        now[0]=109.9; self.assertEqual(c.get('a'),1)
        now[0]=110.0; self.assertIsNone(c.get('a'))
    def test_missing(self):
        c=TTLCache(10, lambda: 0.0); self.assertIsNone(c.get('x'))
