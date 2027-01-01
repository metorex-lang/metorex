# Walking a long array calls a block once per element without allocating for
# the call, and first(n) and last(n) copy only the elements they answer.
class Readings
  def initialize(count)
    @values = Array.new(count) { |index| index }
  end

  def total_by_each
    sum = 0
    @values.each { |value| sum += value }
    sum
  end

  def edges
    @values.first(2).sum + @values.last(2).sum
  end

  def count_even
    found = 0
    @values.select { |value| break if found > 3; found += 1 if value.even? }
    found
  end

  def doubled_head
    @values.first(3).map { |value| value * 2 }
  end
end

readings = Readings.new(100_000)
each_total = 0
6.times { each_total += readings.total_by_each }
edge_total = 0
even_total = 0
300.times do
  edge_total += readings.edges
  even_total += readings.count_even
end
p each_total, edge_total, even_total, readings.doubled_head
