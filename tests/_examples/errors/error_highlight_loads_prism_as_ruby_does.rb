# Ruby's error_highlight reads the node a backtrace names with prism, so
# the report of a NameError raised at a place in the code loads prism's
# Ruby library. One that names no place leaves it unloaded.
error = NameError.new("no place", :missing)
error.detailed_message
p(defined?(Prism))

error.set_backtrace([])
error.detailed_message
p(defined?(Prism))

begin
  eval("missing_in_eval")
rescue NameError => error
  error.detailed_message(error_highlight: false)
end
p(defined?(Prism))

begin
  eval("missing_in_eval")
rescue NameError => error
  error.detailed_message
end
p(defined?(Prism))
