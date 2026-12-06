# Calls on a Regexp and a Range, which a call site answers from the method it
# kept for the receiver's class, and the methods a program gives one object
# or the whole class afterward, which the same site then reaches.
def classes_of(pattern, range, times)
  index = 0
  while index < times
    pattern.class
    range.class
    index += 1
  end
  [pattern.class, range.class]
end

pattern = /x/
range = 1..2
classes_of(pattern, range, 1)
hits_before, = __method_cache_counts__
p classes_of(pattern, range, 100)
hits_after, = __method_cache_counts__
p hits_after - hits_before

own = Regexp.new("y")
def own.class = :own
p classes_of(own, range, 1)
p classes_of(pattern, range, 1)

class Regexp
  def class = :reopened
end

class Range
  def class = :reopened_range
end
p classes_of(pattern, range, 1)
