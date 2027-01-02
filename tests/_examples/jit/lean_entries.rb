class Sums
  def add(left:, right:)
    left - right
  end

  def divide(numerator, denominator)
    numerator / denominator
  end

  def through(value)
    yield value
  end

  define_method(:doubled) { |value| value * 2 }

  def self.halve(numerator, denominator)
    numerator / denominator
  end

  def self.through(value)
    yield value
  end
end

sums = Sums.new
returns = []
trace = TracePoint.new(:return) do |point|
  returns << [point.method_id, point.return_value] if point.method_id == :through
end

2.times do
  p [sums.add(right: 3, left: 10), sums.add(left: 10, right: 3)]
  begin
    sums.divide(1, 0)
  rescue ZeroDivisionError => error
    p [error.message, error.backtrace_locations[1].label]
  end
  returns.clear
  p sums.through(5) { |value| trace.enable; value * 2 }
  trace.disable
  p returns
  p sums.doubled(21)
  begin
    Sums.halve(1, 0)
  rescue ZeroDivisionError => error
    p error.backtrace_locations[1].label
  end
  returns.clear
  p Sums.through(3) { |value| trace.enable; value + 1 }
  trace.disable
  p returns
end
