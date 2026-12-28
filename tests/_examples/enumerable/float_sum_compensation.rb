def total(values)
  values.sum
end

p total([2.78, 5.0, 2.5, 4.72, 35.0])
p total([0.1] * 10)
p total([1, 2.5, 3r])
p [3.0, 1e100, -1e100].sum
p [1.0, Float::INFINITY, 2.0].sum
p [Float::NAN, 1.0].sum.nan?
p [-0.5, -2.5].sum.abs

class Amount
  attr_reader :cents

  def initialize(cents)
    @cents = cents
  end

  def +(other)
    Amount.new(@cents + (other.is_a?(Amount) ? other.cents : (other * 100).round))
  end

  def to_f
    :not_a_float
  end
end

p ([0.1] * 10).sum(0.0)
p [1r, 0.1, 0.2].sum
p [0.1, 1r, 0.2].sum
p [0.1, 0.2, 1r, 0.3].sum
p [1, 2**64, 0.5].sum
p [0.5, 2**64, 0.25].sum
p [Float::INFINITY, -Float::INFINITY].sum.nan?
p [Float::INFINITY, 1.0, Float::INFINITY].sum
p [1.0, Float::NAN, Float::INFINITY].sum.nan?
p [0.1, 0.2, 0.3].sum(Amount.new(5)).cents
p [Amount.new(1), Amount.new(2)].sum(Amount.new(0)).cents
p [1.5, 2.5].sum { |value| value * 2 }
p [1, 2, 3].sum { |value| value * 0.1 }
p [[1, 2], [3]].sum([])
p ["a", "b"].sum("")
p [1, 2].sum(10)
p (2**62..2**62 + 1).to_a.sum
begin
  [1, 2].sum(1, 2)
rescue ArgumentError => error
  p error.message
end
begin
  [1, "a"].sum
rescue TypeError => error
  p error.message
end
begin
  [0.5, "a"].sum
rescue TypeError => error
  p error.message
end
p ([0.1] * 10 + [1i]).sum
p [1e308, 1e308, -1e308].sum.nan?
p [0.5, 2**70 + 1, 3r / 7].sum
p [2**70 + 1, 0.5].sum
p [1, 2].sum(2**64)
p [0.1, 0.2].sum(1r)
