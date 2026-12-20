import unittest
from datetime import date
from dates import add_business_days
class T(unittest.TestCase):
    def test_weekday(self): self.assertEqual(add_business_days(date(2026,12,21),1), date(2026,12,22))  # Mon->Tue
    def test_over_weekend(self): self.assertEqual(add_business_days(date(2026,12,25),1), date(2026,12,28))  # Fri->Mon
    def test_zero(self): self.assertEqual(add_business_days(date(2026,12,26),0), date(2026,12,26))  # Sat, n=0
    def test_five(self): self.assertEqual(add_business_days(date(2026,12,21),5), date(2026,12,28))
