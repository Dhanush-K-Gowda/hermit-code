import unittest
from client import deadline, backoff
class T(unittest.TestCase):
    def test_deadline(self): self.assertEqual(deadline(100), 130)
    def test_backoff(self): self.assertEqual(backoff(0), 3.0)
