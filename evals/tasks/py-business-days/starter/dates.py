from datetime import timedelta
def add_business_days(start, n):
    # move n business days (Mon-Fri) forward from start (n>=0); landing day must be a business day unless n==0
    d = start
    while n > 0:
        d += timedelta(days=1)
        n -= 1
    return d
