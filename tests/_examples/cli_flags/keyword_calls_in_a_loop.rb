# Calls of a method taking two required keywords, made from a block run once
# per pass. The passes are counted from the environment.
def add(left:, right:)
  left + right
end

passes = Integer(ENV.fetch("PASSES", "10"))
total = 0
passes.times do |i|
  total = add(left: 1, right: i)
end
p [passes, total]
