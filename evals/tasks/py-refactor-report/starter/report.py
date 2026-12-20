def sales_report(rows):
    out = ['SALES']
    for name, qty, price in rows:
        out.append(f'{name:<12} x{qty:<3} Rs {qty*price:>8.2f}')
    return '\n'.join(out)
def stock_report(rows):
    out = ['STOCK']
    for name, qty, price in rows:
        out.append(f'{name:<12} x{qty:<3} Rs {qty*price:>8.2f}')
    return '\n'.join(out)
def returns_report(rows):
    out = ['RETURNS']
    for name, qty, price in rows:
        out.append(f'{name:<12} x{qty:<3} Rs {qty*price:>8.2f}')
    return '\n'.join(out)
