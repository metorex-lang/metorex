# The report for code `eval` refuses comes from MRI's parser, which leaves
# prism's Ruby library unloaded, so `Prism` stays undefined.
begin
  eval("puts )(")
rescue SyntaxError => error
  puts(error.message.sub(/\A\(eval at [^)]*\)/, "(eval)"))
end
p(defined?(Prism))

# The code is refused before a BEGIN block in it runs.
begin
  p(catch(:valid) { eval("BEGIN{throw :valid}\nputs )(") })
rescue SyntaxError => error
  puts(error.message.lines.first.sub(/\A\(eval at [^)]*\)/, "(eval)"))
end
