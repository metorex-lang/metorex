def add(left:, right:)
  left + right
end

def scaled(value, by:, plus: 0)
  total = value * by
  total + plus
end

def doubled(count:)
  count *= 2
  count
end

def checked(amount:)
  raise ArgumentError, "negative" if amount < 0
  caller(0, 1).first[/'.*'/]
end

calls = (ARGV.first || 400).to_i
sum = 0
calls.times do |i|
  sum += add(left: i, right: 1)
  sum += add(right: 2, left: 1)
end
p sum
p scaled(3, by: 4)
p scaled(3, by: 4, plus: 1)
p doubled(count: 5)
2.times do
  options = { left: 2, right: 3 }
  p add(**options)
  add = 10
  p add(left: add, right: 1)
  p checked(amount: 1)
  begin
    checked(amount: -1)
  rescue ArgumentError => error
    p error.message
    p error.backtrace.first[/'.*'/]
  end
end
begin
  add(left: 1)
rescue ArgumentError => error
  p error.message
end
begin
  add(left: 1, right: 2, up: 3)
rescue ArgumentError => error
  p error.message
end
def removed(value:)
  value
end
p removed(value: 1)
Object.send(:remove_method, :removed)
begin
  p removed(value: 2)
rescue NoMethodError => error
  p error.name
end
