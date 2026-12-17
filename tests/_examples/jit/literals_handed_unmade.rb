class Walker
  def each_up_to(limit)
    index = 0
    while index < limit
      yield index
      index += 1
    end
    limit
  end
end

class Caller
  def initialize
    @walker = Walker.new
  end

  def total
    sum = 0
    @walker.each_up_to(4) { |index| sum += index }
    sum
  end

  def found
    @walker.each_up_to(5) { |index| return index * 100 if index == 3 }
    :not_found
  end

  def broken
    @walker.each_up_to(5) { |index| break index * 10 if index == 2 }
  end

  def raised
    @walker.each_up_to(5) { |index| raise ArgumentError, "at #{index}" if index == 1 }
  rescue ArgumentError => error
    error.message
  end

  def nested
    seen = []
    @walker.each_up_to(2) do |outer|
      @walker.each_up_to(2) { |inner| seen << [outer, inner] }
    end
    seen
  end
end

caller = Caller.new
3.times do
  p [caller.total, caller.found, caller.broken, caller.raised, caller.nested]
end
