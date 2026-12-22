LIMIT = :top

class Base
  def label
    :base
  end
end

class Probe
  LIMIT = :probe
  YIELDS = false

  def limit
    LIMIT
  end

  def given
    block_given?
  end

  def twice
    yield LIMIT
    yield LIMIT
  end

  def first_only
    yield 1 if block_given?
  end

  def skipped
    yield if YIELDS
    :skipped
  end

  def missing
    UNDEFINED_HERE
  end

  define_method(:limit_from_a_block) { LIMIT }
end

class Caller < Base
  @@calls = 0

  def label
    probe = Probe.new
    seen = []
    probe.twice { |limit| seen << [limit, __method__, super(), @@calls += 1] }
    seen
  end

  def stopped
    Probe.new.twice { |limit| break [:stopped, limit] }
  end
end

def missing_labels
  Probe.new.missing
rescue NameError => error
  [error.message, error.backtrace_locations.first(2).map(&:label)]
end

2.times do
  probe = Probe.new
  p [probe.limit, probe.limit_from_a_block]
  p [probe.given, probe.given {}]
  p Caller.new.label
  p Caller.new.stopped
  p [probe.first_only, probe.first_only { |value| value + 1 }]
  p [probe.skipped {}, probe.skipped {}]
  p missing_labels
end
