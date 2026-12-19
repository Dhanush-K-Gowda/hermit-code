import sys; sys.path.insert(0,'.')
from intervals import merge_intervals
assert merge_intervals([[1,3],[2,6],[8,10],[15,18]])==[[1,6],[8,10],[15,18]]
assert merge_intervals([[1,4],[4,5]])==[[1,5]]
assert merge_intervals([])==[]
assert merge_intervals([[5,7],[1,2]])==[[1,2],[5,7]]
print('ok')
