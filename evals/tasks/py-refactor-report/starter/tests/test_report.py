import unittest
from report import sales_report, stock_report
ROWS=[('pen',2,10.0),('book',1,250.5)]
class T(unittest.TestCase):
    def test_sales(self): self.assertIn('pen', sales_report(ROWS)); self.assertTrue(sales_report(ROWS).startswith('SALES'))
    def test_stock(self): self.assertTrue(stock_report(ROWS).startswith('STOCK'))
    def test_amount(self): self.assertIn('250.50', sales_report(ROWS))
