# A `?`, `*`, or `+` written on another, directly or through `(?:...)`,
# is read as one repetition, and Ruby warns as the pattern is read: that
# the outer one is redundant, or what the pair was replaced with. A
# counted repetition other than {0,1}, {0,}, and {1,}, a capture group,
# and a group that sets flags give no warning.
require "stringio"

captured = StringIO.new
$stderr = captured
eval(<<~RUBY, binding, "patterns.rb", 1)
  warned = [/a**/, /(?:a+)*/, /(?:a*)??/, /a??+/, /(?:a+?)??/]
  counted = [/a{1,}+/, /a{0,1}*/]
  quiet = [/ab{2}+a/, /ab{2,3}+a/, /(a?)?/, /(?i:a?)?/, /a?+/, /a+?+/]
RUBY
Regexp.new("a+*")
Regexp.new("ab{2}+a")
$stderr = STDERR
puts(captured.string.gsub(/^.*?:\d+: /, ""))

# A flip-flop with an Integer at each end warns once per side, however
# many times it runs.
captured = StringIO.new
$stderr = captured
$VERBOSE = true
eval("3.times { 1 if 1..2 }", binding, "flip_flop.rb", 1)
$VERBOSE = false
$stderr = STDERR
puts(captured.string)
