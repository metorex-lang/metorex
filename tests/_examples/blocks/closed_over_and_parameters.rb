# A block reads and writes the locals it closed over and its own parameters
# the same way on every call, whatever it shadows, assigns, or rebinds.
total = 0
[1, 2, 3].each { |value| total += value }
p total

value = :outer
[10, 20].each { |value| value += 1; total += value }
p value, total

count = 0
adder = proc { |step| count += step; step = step * 2; step }
p adder.call(3), adder.call(4), count

seen = []
[1, 2].each do |item|
  later = item * 10
  seen << later
  seen << binding.local_variable_get(:item)
end
p seen, defined?(later)

shadowed = 5
[1].each { |element; shadowed| shadowed = element; p shadowed }
p shadowed

printer = method(:p)
[7].each { |callable| callable = printer; callable.call(:called) }

pairs = []
{a: 1, b: 2}.each { |key, number| pairs << [key, number]; number = 0 }
p pairs

results = [1, 2, 3].map do |number|
  next 0 if number == 2
  total = number
  number * total
end
p results, total

counter = 0
runner = lambda { |limit| limit.times { counter += 1 }; counter }
p runner.call(3), runner.call(2)

def yielding
  yield 1
  yield 2
end
sum = 0
yielding { |piece| sum += piece }
p sum

fresh = [1, 2].map { |entry| mine = (mine || 0) + entry; mine }
p fresh

eval_total = 0
[5].each { |number| binding.local_variable_set(:eval_total, number); eval_total += 1 }
p eval_total
