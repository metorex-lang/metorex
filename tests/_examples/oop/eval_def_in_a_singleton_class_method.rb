# A `def` that a string evaluates inside a method of `class << self` defines
# a method on the singleton class, as a `def` written there would, also when
# the class is opened inside a block.
def run_block = yield

run_block do
  class Gauge
    class << self
      def define_reading
        eval "def reading; self; end"
        reading
      end
    end
  end
end

p Gauge.define_reading
p Gauge.reading
p Gauge.singleton_class.instance_methods(false).sort
p Object.private_method_defined?(:reading)

run_block do
  class Gauge
    class << self
      def nesting_here = Module.nesting
    end
  end
end
p Gauge.nesting_here
