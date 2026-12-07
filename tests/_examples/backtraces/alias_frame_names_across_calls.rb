# A method reached through an alias is named in a backtrace for the method
# it copies and the module that method was written in, on every call.
class Report
  def self.title
    raise "missing"
  end

  def heading
    raise "missing"
  end

  class << self
    alias_method :caption, :title
  end
  alias_method :banner, :heading
end

def label_of
  yield
rescue RuntimeError => error
  error.backtrace_locations.first.label
end

2.times { puts label_of { Report.caption } }
2.times { puts label_of { Report.new.banner } }

# An alias written in a module before the module has a name is named for
# the module once it has one.
helpers = Module.new do
  def shout
    raise "missing"
  end
  alias_method :yell, :shout
end
holder = Class.new { include helpers }
puts label_of { holder.new.yell }
Helpers = helpers
2.times { puts label_of { holder.new.yell } }
