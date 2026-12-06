# A constant read kept by its reference, read again before and after a method
# of the constant's name is defined beside it.
Limit = 1

def read_limit = Limit

def misses_while
  _, before = __constant_cache_counts__
  answered = yield
  _, after = __constant_cache_counts__
  [answered, after - before]
end

read_limit
p misses_while { read_limit }
def Limit = 2
p misses_while { read_limit }
p misses_while { read_limit }
p Limit()
