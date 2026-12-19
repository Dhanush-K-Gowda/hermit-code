import csv, io
def parse_line(line):
    return next(csv.reader(io.StringIO(line.strip())))
