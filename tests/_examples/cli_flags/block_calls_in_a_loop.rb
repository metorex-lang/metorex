# Calls of a method handed a block literal, made from a block run once per
# pass. The passes are counted from the environment.
class C
  CALL_BLOCK = false

  def ruby_func
    yield if CALL_BLOCK
  end
end

INSTANCE = C.new
passes = Integer(ENV.fetch("PASSES", "10"))
calls = 0
passes.times do |i|
  INSTANCE.ruby_func {}
  calls += 1
end
p [passes, calls]
