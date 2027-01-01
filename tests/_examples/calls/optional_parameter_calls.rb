class Endpoint
  def run_filters(filters, type = :other)
    "#{type}:#{filters.size}"
  end

  def middle(first, second = first * 2, third)
    [first, second, third]
  end

  def noted(amount, note = kept = :default)
    [amount, note, kept]
  end

  def counted(step, total = 0)
    total += step
    total
  end

  def yielding(value, scale = 1)
    yield value * scale
  end
end

endpoint = Endpoint.new
puts endpoint.run_filters([1, 2], :before)
puts endpoint.run_filters([1, 2])
p endpoint.middle(1, 5, 3)
p endpoint.middle(1, 3)
p endpoint.noted(4, :given)
p endpoint.noted(4)
sum = 0
40.times { |step| sum += endpoint.counted(step, step) }
puts sum
puts endpoint.yielding(3, 4) { |scaled| scaled + 1 }
puts endpoint.yielding(3) { |scaled| scaled + 1 }
begin
  endpoint.run_filters
rescue ArgumentError => error
  puts error.message
end
