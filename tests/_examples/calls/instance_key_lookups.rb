class Style
end

class Spacing
  def initialize(styles)
    @glues = {}
    styles.each_with_index { |style, index| @glues[style] = index }
  end

  def glue_for(style)
    @glues[style]
  end
end

styles = Array.new(4) { Style.new }
spacing = Spacing.new(styles)
total = 0
1000.times { |index| total += spacing.glue_for(styles[index % 4]) }
puts total
p spacing.glue_for(Style.new)

class Point
  attr_reader :x

  def initialize(x)
    @x = x
  end

  def hash
    x.hash
  end

  def eql?(other)
    other.is_a?(Point) && x == other.x
  end
end

p({ Point.new(1) => :one }[Point.new(1)])

Pair = Struct.new(:left, :right)
p({ Pair.new(1, 2) => :pair }[Pair.new(1, 2)])

lone = Style.new
twin = Style.new
def twin.hash
  lone_hash
end
def twin.eql?(other)
  true
end
def twin.lone_hash
  42
end
p({ twin => :twin }[Style.new])

module SameHash
  def hash
    7
  end

  def eql?(other)
    other.is_a?(Style)
  end
end

class Shared < Style
  include SameHash
end
p({ Shared.new => :shared }[Shared.new])

class Listing < Array
end
p({ Listing[1, 2] => :listing }[Listing[1, 2]])
p({ lone => :lone }[lone])

class Late
end
late = Late.new
table = { late => :before }
p table[late]
class Late
  def hash
    1
  end
end
p table[late]
table.rehash
p table[late]
