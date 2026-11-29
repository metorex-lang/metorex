class Reader
  def initialize(items)
    @items = items
  end

  def nested
    "nested"
  end

  def read
    found = []
    @items.each do |item|
      if item == :inline
        found << nested
      else
        nested = item
        found << nested
      end
    end
    found
  end

  def read_with_while
    found = []
    index = 0
    while index < @items.size
      if @items[index] == :inline
        found << nested
      else
        nested = @items[index]
        found << nested
      end
      index += 1
    end
    found
  end
end

reader = Reader.new([:field, :inline, :field, :inline])
p reader.read
p reader.read_with_while
