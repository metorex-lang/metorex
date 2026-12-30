# A thousand calls of a method `alias_method` cut from a native method,
# from a method of a class the program wrote.
class Array
  alias_method :vacant?, :empty?
end

class Shelf
  def initialize
    @items = []
  end

  def vacant_call
    @items.vacant?
  end
end

shelf = Shelf.new
i = 0
while i < 1_000
  shelf.vacant_call
  i += 1
end
puts i
puts shelf.vacant_call
