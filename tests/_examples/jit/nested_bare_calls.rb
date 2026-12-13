# Bare names of methods on `self`, read in blocks nested in blocks at the
# top level and in a method, run often enough to be compiled, with a
# method of the same name defined on the receiver's singleton class
# between runs and `self` changed by instance_exec.
define_method(:zero) { :b }

seen = []
[1].each do
  30.times { seen << zero }
end
p seen.uniq

def self.zero = :main
seen = []
[1].each do
  30.times { seen << zero }
end
p seen.uniq

class Counter
  def zero = :counter
  def run = [1].flat_map { 30.times.map { zero } }.uniq
end
counter = Counter.new
p counter.run
def counter.zero = :own
p counter.run

class Other
  def zero = :other
end
reader = proc { [1].flat_map { 30.times.map { zero } }.uniq }
p [Counter.new, Other.new].map { |each_one| each_one.instance_exec(&reader) }
