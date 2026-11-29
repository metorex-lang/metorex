class Shouting < String
  def ==(other)
    super(other.upcase)
  end
  alias_method :same?, :==
end

word = Shouting.new("HELLO")
p word == "hello"
p word.same?("hello")
p word.same?("bye")

class Counted < Array
  def include?(value)
    super(value * 2)
  end
  alias_method :holds?, :include?
end

p Counted.new([2, 4]).holds?(2)

class Listed < Array
  def ==(other)
    super(other.to_a)
  end
end

p Listed.new([1, 2]) == [1, 2]
p Listed.new([1, 2]) == [2]
