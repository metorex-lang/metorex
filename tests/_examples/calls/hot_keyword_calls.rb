# Calls on self that pass keywords written as name: value pairs, each made
# often enough for the code holding it to be compiled.
def add(left:, right: 10)
  left + right
end

def tagged(名前:)
  名前
end

def with_rest(left:, **others)
  [left, others]
end

def gathered(first, *rest, last:, &block)
  [first, rest, last.class, block&.call]
end

def counted(start:, step: (stepped = false; 1))
  [start + step, stepped]
end

class Shape
  def area(width:, height: width)
    width * height
  end

  def report
    area(width: 3)
  end
end

class Square < Shape
  def area(width:, height: 1)
    width * height + 1
  end
end

# Each shape has a singleton class, as main does, which is what lets a call
# on self in its methods be made as a known call.
shape = Shape.new
square = Square.new
def shape.label = "shape"
def square.label = "square"

PASSES = 300
results = Hash.new { |hash, key| hash[key] = [] }
PASSES.times do |i|
  results[:both] << add(left: i, right: 1)
  results[:defaulted] << add(left: i)
  results[:named] << tagged(名前: "n#{i % 2}")
  results[:rest] << with_rest(left: 1, other: i % 3)
  results[:gathered] << gathered(1, 2, last: proc { :value }) { :block }
  results[:counted] << counted(start: i % 2)
  results[:shapes] << [shape.report, square.report, shape.label]
  results[:missing] << begin
    add(right: 1)
  rescue ArgumentError => error
    error.message
  end
  results[:unknown] << begin
    add(left: 1, middle: 2)
  rescue ArgumentError => error
    error.message
  end
end

p results[:both].sum
p results[:defaulted].last
p results[:named].uniq
p results[:rest].last
p results[:gathered].uniq
p results[:counted].uniq
p results[:shapes].uniq
p results[:missing].uniq
p results[:unknown].uniq
