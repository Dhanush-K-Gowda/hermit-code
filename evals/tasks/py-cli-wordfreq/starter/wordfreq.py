import sys
from collections import Counter
def main():
    path = sys.argv[1]
    words = open(path).read().split()
    for word, count in Counter(words).most_common(3):
        print(word, count)
if __name__ == '__main__':
    main()
