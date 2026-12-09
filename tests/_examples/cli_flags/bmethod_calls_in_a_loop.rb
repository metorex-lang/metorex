# Calls of a method defined with define_method at the top level, made from a
# block run once per pass. The passes are counted from the environment.
define_method(:zero) { :b }

passes = Integer(ENV.fetch("PASSES", "10"))
answered = nil
passes.times do
  answered = zero
end
p [passes, answered]
