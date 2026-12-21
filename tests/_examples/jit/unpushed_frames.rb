class Amount
  def initialize(value)
    @value = value
  end

  def +(other)
    Amount.new(@value + other)
  end

  def value
    @value
  end

  def -(other)
    caller(0, 2).map { |line| line[/'.*'/] }
  end
end

class Counter
  LIMIT = 3

  def self.const_missing(name)
    name
  end

  def initialize
    @count = 0
  end

  def bump
    @count += 1
  end

  def me
    self
  end

  def each_up_to(limit)
    step = 0
    while step < limit
      yield step
      step += 1
    end
    step
  end

  def given
    yield if LIMIT > 2
  end

  def plus(other)
    total = other + LIMIT
    total
  end

  def minus(other)
    other - 1
  end

  def missing
    Absent
  end

  def check(number)
    raise ArgumentError, "negative" if number < 0
    number
  end
end

counter = Counter.new
calls = (ARGV.first || 400).to_i
calls.times { counter.bump }
p counter.bump

2.times do
  p counter.me.equal?(counter)
  seen = []
  p counter.each_up_to(3) { |step| seen << step }
  p seen
  p counter.given { :yielded }
  begin
    counter.given
  rescue LocalJumpError => error
    p error.message
  end
  p counter.plus(Amount.new(4)).value
  p counter.plus(1)
  p counter.minus(Amount.new(4))
  p counter.missing
  [-1, 2].each do |number|
    p counter.check(number)
  rescue ArgumentError => error
    p error.message
    p error.backtrace.first[/'.*'/]
  end
end
