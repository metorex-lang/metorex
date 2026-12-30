module Measures
  refine Integer do
    def points = self * 72
  end

  refine Float do
    def points = self * 72.0
  end

  refine String do
    def shouted = upcase
  end
end

using Measures

class Ruler
  def width(inches)
    inches.points
  end

  def total(sizes)
    sizes.sum { |inches| inches.points }
  end
end

ruler = Ruler.new
sum = 0
1000.times { sum += ruler.width(2) }
puts sum
puts ruler.width(0.5)
puts ruler.total([1, 2, 3])
puts "label".shouted
