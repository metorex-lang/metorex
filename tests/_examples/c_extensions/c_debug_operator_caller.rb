# The debug inspector reads the locals of a method that only works an
# operator, from inside the operator's own method.
require "tmpdir"
require_relative "build_helper"

class Amount
  def initialize(debug)
    @debug = debug
  end

  def +(other)
    @debug.frames[2][2]
  end
end

def combined(left, right)
  held = :in_combined
  left + right
end

directory = Dir.mktmpdir
require(build_extension("c_debug.c", "c_debug", directory))
debug = CDebug.new

2.times do
  caller_binding = combined(Amount.new(debug), 1)
  p([caller_binding.local_variables.sort, caller_binding.local_variable_get(:held), caller_binding.receiver.class])
end

FileUtils.rm_rf(directory)
