# Calls of methods written under `using`, the way HexaPDF's layout code calls
# its own methods with its refinements of Numeric in force.
module Measures
  refine Integer do
    def points = self * 72
  end

  refine Float do
    def points = self * 72.0
  end
end

using Measures

class Ruler
  def width(inches)
    inches.points
  end
end

ruler = Ruler.new
total = 0
1_000_000.times { |step| total += ruler.width(step % 7) }
puts total
