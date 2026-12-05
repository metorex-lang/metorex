# `yield` evaluated from a string where no method is running is refused
# when the code is compiled, also inside a block the string opens.
def run_block = yield

run_block do
  ["yield", "1.times { yield }"].each do |code|
    eval(code)
  rescue SyntaxError => error
    p error.message[/Invalid yield/]
  end
end

# A block `instance_exec` runs from a method is still written outside it.
def run_against_an_object(&block) = Object.new.instance_exec(&block)

run_against_an_object do
  eval("yield")
rescue SyntaxError => error
  p error.message[/Invalid yield/]
end

# A block written in a method reaches that method's block.
def yield_from_eval = run_block { eval("yield") }

p(yield_from_eval { :given })
