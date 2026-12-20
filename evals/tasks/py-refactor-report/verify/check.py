src=open('report.py').read()
assert src.count('Rs {') == 1, 'format string still duplicated'
print('ok')
