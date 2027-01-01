class Layouter
  def initialize(items)
    @items = items
  end

  def rest_after(index)
    @items[index..-1]
  end
end

layouter = Layouter.new(Array.new(100_000, 0))
total = 0
1000.times { |index| total += layouter.rest_after(index).size }
p total
