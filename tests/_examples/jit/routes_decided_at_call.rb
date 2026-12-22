# Calls written without a receiver whose arguments are literals and
# locals, run often enough to be compiled: on main, on an object of a
# class of its own, past a local of the call's name, to a method with an
# optional parameter, raising inside a rescue, and with an argument the
# call computes.
def add(left:, right:)
  left + right
end

def scaled(number, by = 2)
  number * by
end

def pair(first, second) = [first, second]

def refuses(step)
  raise ArgumentError, "refused #{step}" if step > 30

  step
end

def guarded(step)
  refuses(step)
rescue ArgumentError => error
  error.message
end

p 40.times.sum { |step| add(left: step, right: 1) }
p 40.times.map { scaled(3) }.uniq
p 40.times.map { |step| scaled(step, 3) }.last

pair = :local
p 40.times.map { pair(pair, 1) }.last

p 40.times.map { |step| guarded(step) }.last(2)
p 40.times.map { |step| add(left: step + 1, right: 0) }.last

class Tally
  def initialize
    @total = 0
  end

  def count(by)
    @total += by
  end

  def run
    40.times { count(2) }
    @total
  end
end
p Tally.new.run
