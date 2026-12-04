# Evaluated code hands on the arguments of the method it runs in only as
# that method's anonymous parameters allow: `...` needs a `...` parameter,
# and code outside any method can hand on none.
begin
  eval("x = 1\n\nfoo(...)", binding, "forwarding.rb", 5)
rescue SyntaxError => error
  puts(error.message)
end

def shown(*arguments, **options, &block)
  "#{arguments} #{options} #{block&.call}"
end

def forwards_everything(...)
  eval("shown(...)")
end

def forwards_positionals(*)
  puts(eval("shown(*)"))
  eval("shown(...)")
rescue SyntaxError => error
  puts(error.message.lines.last(2))
end

puts(forwards_everything(1, key: 2) { 3 })
forwards_positionals(4, 5)
