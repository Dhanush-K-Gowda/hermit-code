def _row(name, qty, price):
    return f'{name:<12} x{qty:<3} Rs {qty*price:>8.2f}'
def _report(title, rows):
    return '\n'.join([title] + [_row(*r) for r in rows])
def sales_report(rows): return _report('SALES', rows)
def stock_report(rows): return _report('STOCK', rows)
def returns_report(rows): return _report('RETURNS', rows)
