module Levels
  NONE = 0
  FAST = 1
  BEST = 9
end

def filtering(level)
  case level
  when Levels::BEST then "paeth"
  when Levels::NONE..Levels::FAST then "none"
  else "up"
  end
end

puts filtering(0)
puts filtering(1)
puts filtering(5)
puts filtering(9)

LOW = 1
HIGH = 3
puts(case 2 when LOW..HIGH then "inside" else "outside" end)
puts(case 4 when LOW...HIGH then "inside" else "outside" end)
