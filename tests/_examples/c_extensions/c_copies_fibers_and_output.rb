# A C extension checking a copy as initialize_copy does, naming Fiber,
# writing to an IO through the functions ruby.h declares, and reading the
# header an extconf.rb's create_header wrote.
require "tmpdir"
require "stringio"
require_relative "build_helper"

directory = Dir.mktmpdir
Dir.chdir(directory) do
  $defs.push("-DHAVE_CONFIGURED_CHECK=1")
  create_header
end
require(build_extension("c_copies_fibers_and_output.c", "c_copies_fibers_and_output", directory))
helpers = CCopiesFibersAndOutput.new

held = +"held"
p(helpers.init_copy(held, held))
p(helpers.init_copy(+"copy", "original"))
report { helpers.init_copy("frozen".freeze, "original") }
report { helpers.init_copy(+"copy", :original) }
p([helpers.fiber_class.equal?(Fiber), helpers.fiber?(Fiber.new {}), helpers.fiber?(1)])
p(helpers.written(StringIO.new).string)
p(helpers.configured?)

FileUtils.rm_rf(directory)
