# A class nested in another ends at its own `]`, so a parenthesis between the
# two closings is still a character of the outer class.
inner = /[^a\(\)b]/
outer = /[^#{inner}]/
p outer.source
p outer.match?("(")
p outer.match?("a")
p Regexp.new("[([\\)])]").match?(")")
p Regexp.new("[(]").match?("(")
begin
  Regexp.new("[a]b)")
rescue RegexpError => error
  p error.message
end
