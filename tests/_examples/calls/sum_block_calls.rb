class Style
  def initialize
    @widths = {}
  end

  def scaled_width(item)
    @widths[item] ||= item * 2
  end
end

class Fragment
  def initialize(items)
    @items = items
    @style = Style.new
  end

  attr_reader :style

  def width
    @items.sum { |item| style.scaled_width(item) }
  end
end

fragment = Fragment.new([1, 2, 3, 4, 5])
total = 0
1000.times { total += fragment.width }
puts total
p [1.5, 2].sum { |n| n * 2 }
p [].sum { |n| n }
p ["a", "b"].sum("") { |s| s.upcase }
p [1, 2].sum(10)
