# A block literal run again on each pass of a loop, where nothing keeps the
# block it made on the pass before, closes over the variables of the pass
# it runs in.
def call_now
  yield
end

def keep(&block)
  block
end

# The block parameter of each pass.
read = []
3.times { |pass| read << call_now { pass } }
p read

# A local the pass assigns only some of the time.
listed = []
3.times do |pass|
  odd = pass if pass.odd?
  listed << call_now { [local_variables.sort, odd] }
end
p listed

# A block the call keeps is not made again.
kept = []
3.times { |pass| kept << keep { pass } }
p kept.map(&:call)

# A method a block defines keeps what the block closed over.
class Maker
  3.times { |pass| define_method(:"made_#{pass}") { pass } }
end
maker = Maker.new
p [maker.made_0, maker.made_1, maker.made_2]

# A loop at the top level, outside any block.
count = 0
at_top = []
while count < 3
  at_top << call_now { count }
  count += 1
end
p at_top

# A pass with more locals than are searched in order.
def many_locals
  a = b = c = d = e = f = g = h = j = k = l = m = n = o = q = r = s = 1
  sums = []
  3.times do |pass|
    sums << call_now { pass + a + b + c + d + e + f + g + h + j + k + l + m + n + o + q + r + s }
  end
  sums
end
p many_locals

# A pass whose locals are searched in order, but whose block closes over
# more names than that, with `self` among them.
def fifteen_locals
  a = b = c = d = e = f = g = h = j = k = l = m = n = o = 1
  sums = []
  3.times do |pass|
    sums << call_now { pass + a + b + c + d + e + f + g + h + j + k + l + m + n + o }
  end
  sums
end
p fifteen_locals

# Enough passes for the loop to run as machine code.
total = 0
300.times { |pass| total += call_now { pass } }
p total
