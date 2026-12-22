module Units
  class Base
    def +(other)
      [:base, other]
    end
  end

  class Meter < Base
    @@made = 0

    def initialize(count)
      @count = count
    end

    def +(other)
      @@made += 1
      [__method__, Module.nesting, @@made, super]
    end
  end
end

def add(left, right)
  left + right
end

def halve(number, by)
  number / by
end

define_method(:same) { |value| value }

class Caller
  LIMIT = 3
  @@calls = 0

  def run
    totals = []
    LIMIT.times do |step|
      totals << add(step, 10)
      @@calls += 1
    end
    [totals, same(:kept), @@calls, LIMIT, Module.nesting]
  end

  def handed
    add(1, 2) { :ignored }
    block_given?
  end

  def yields
    add(3, 4) { :ignored }
    yield
  end
end

def failure_label
  add(nil, 1)
rescue NoMethodError => error
  [error.message, error.backtrace_locations.map(&:label).include?("Object#add")]
end

def zero_label
  halve(1, 0)
rescue ZeroDivisionError => error
  error.backtrace_locations.first(2).map(&:label)
end

2.times do
  p add(Units::Meter.new(1), 2)
  p Caller.new.run
  p Caller.new.handed
  p Caller.new.yields { :from_the_caller }
  p failure_label
  p zero_label
end
