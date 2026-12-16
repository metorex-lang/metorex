# A block literal on a call whose method only yields to it is made into a
# block the first time the method yields, as it would have been where the
# call was written.
require_relative "unmade_block_literals/walker"

module Outside
  LIMIT = 2

  class Caller
    def initialize
      @walker = Walker.new
    end

    def name
      "caller"
    end

    # `self`, a constant of the caller's nesting, the caller's file, and a
    # local the block assigns.
    def gather
      seen = []
      total = 0
      @walker.each_up_to(LIMIT) do |index|
        total += index
        seen << [index, name, LIMIT, File.basename(__FILE__)]
      end
      [seen, total]
    end

    # A `return` in the block returns from the method it was written in.
    def found
      @walker.each_up_to(5) { |index| return index * 100 if index == 3 }
      :not_found
    end

    # A `break` in the block returns from the call it was written on.
    def broken
      @walker.each_up_to(5) { |index| break index * 10 if index == 1 }
    end

    def given
      [@walker.given { :never }, @walker.given]
    end

    def bound
      @walker.bound(7) { |count| count + 1 }
    end
  end
end

caller = Outside::Caller.new
results = Array.new(3) do
  [caller.gather, caller.found, caller.broken, caller.given, caller.bound]
end
results.each { |result| p result }

walker = Walker.new
sum = 0
300.times { |pass| walker.each_up_to(1) { |index| sum += pass + index } }
p sum
