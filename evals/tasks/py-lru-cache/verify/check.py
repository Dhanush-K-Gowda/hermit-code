import sys; sys.path.insert(0,'.')
from lru import LRUCache
c=LRUCache(2); c.put(1,10); c.put(2,20)
assert c.get(1)==10
c.put(3,30)  # evicts 2
assert c.get(2)==-1 and c.get(3)==30 and c.get(1)==10
c.put(1,11); assert c.get(1)==11
c.put(4,40)  # evicts 3 (1 was refreshed)
assert c.get(3)==-1
print('ok')
