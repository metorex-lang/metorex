# The String forms of `instance_eval` and `class_eval` refuse code naming a
# parameter `self`, as `eval` does.
def report
  yield
rescue SyntaxError => error
  puts(error.message.sub(/\A\(eval at [^)]*\)/, "(eval)"))
end

report { instance_eval("def m(self) = self") }
report { Object.new.instance_eval("proc { |self| }") }
report { Class.new.class_eval("def m(self) = self") }
report { Module.new.module_eval("->(self) {}") }
puts(instance_eval("1 + 2"))
