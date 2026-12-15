class Tally
  def initialize
    @base = 100
  end

  def sums(values)
    total = 0
    values.each { |value| total += value + @base }
    total
  end

  def locals_seen
    outer = 1
    seen = nil
    [2].each do |inner|
      doubled = inner * 2
      seen = [local_variables.sort, binding.local_variable_get(:doubled), eval("inner + outer")]
    end
    seen
  end

  def closures
    [1, 2].map { |held| -> { held * 10 } }.map(&:call)
  end

  def defaults_and_splats
    [[1], [1, 2, 3]].map { |first, second = :none, *rest| [first, second, rest] }
  end

  def block_locals
    shadowed = :outer
    [1].each { |_; shadowed| shadowed = :inner }
    shadowed
  end

  def receiver_in_block
    [1].map { self.class.name }.first
  end

  def given_in_block
    [1].map { block_given? }.first
  end

  def assigns_through_binding
    [5].map do |start|
      binding.local_variable_set(:start, start + 1)
      start
    end
  end
end

tally = Tally.new
p tally.sums([1, 2, 3])
p tally.locals_seen
p tally.closures
p tally.defaults_and_splats
p tally.block_locals
p tally.receiver_in_block
p tally.given_in_block
p(tally.given_in_block {})
p tally.assigns_through_binding

counter = 0
3.times { |step| counter += step }
p counter

define_method(:echo) { |arg| [arg, self.class] }
p echo(7)

class Meter
  count = 0
  by = 100
  define_method(:bump) { |by| count += by }
  define_method(:read) { count }
  define_method(:given) { |&handed| [block_given?, handed&.call] }
  define_method(:seen) do |first, second: 2|
    doubled = first * second
    [binding.local_variables.sort, doubled]
  end
end

class Shade
  second = 9
  define_method(:shadow) { |held = binding, second: 2| second }
end

p [Shade.new.shadow, Shade.new.shadow(second: 4)]

meter = Meter.new
meter.bump(3)
meter.bump(4)
p meter.read
p Meter.new.bump(1)
p meter.given
p(meter.given { :called })
p meter.seen(5)
p meter.seen(5, second: 3)
