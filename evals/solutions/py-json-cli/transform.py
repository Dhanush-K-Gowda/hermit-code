import sys, json
from collections import defaultdict
def main():
    data = json.load(sys.stdin)
    totals = defaultdict(float)
    for row in data:
        totals[row['category']] += row['amount']
    print(json.dumps({k: round(totals[k], 2) for k in sorted(totals)}))
if __name__ == '__main__':
    main()
