import unittest
from csvparse import parse_line
class T(unittest.TestCase):
    def test_plain(self): self.assertEqual(parse_line('a,b,c'), ['a','b','c'])
    def test_quoted_comma(self): self.assertEqual(parse_line('"a,b",c'), ['a,b','c'])
    def test_escaped_quote(self): self.assertEqual(parse_line('"say ""hi""",x'), ['say "hi"','x'])
    def test_empty_field(self): self.assertEqual(parse_line('a,,c'), ['a','','c'])
