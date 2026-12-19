import sys, argparse
from collections import Counter
def main():
    p = argparse.ArgumentParser(); p.add_argument('path'); p.add_argument('--top', type=int, default=3)
    a = p.parse_args()
    words = open(a.path).read().lower().split()
    for word, count in sorted(Counter(words).items(), key=lambda kv: (-kv[1], kv[0]))[:a.top]:
        print(word, count)
if __name__ == '__main__':
    main()
