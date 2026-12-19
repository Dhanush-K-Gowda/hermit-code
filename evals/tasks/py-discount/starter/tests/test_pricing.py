import unittest
from pricing import final_price
class T(unittest.TestCase):
    def test_none(self): self.assertEqual(final_price(50), 50.0)
    def test_boundary_100(self): self.assertEqual(final_price(100), 90.0)
    def test_boundary_500(self): self.assertEqual(final_price(500), 400.0)
    def test_rounding(self): self.assertEqual(final_price(199.99), 179.99)
