import sys, json
def main():
    data = json.load(sys.stdin)
    print(json.dumps({}))
if __name__ == '__main__':
    main()
