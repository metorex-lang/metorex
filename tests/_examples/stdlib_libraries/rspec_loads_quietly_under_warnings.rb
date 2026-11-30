# Rex's own RSpec files replace methods of the RSpec libraries it carries,
# which loading them under -w leaves unreported.
require "rbconfig"

loaded = 'require "rspec/expectations"; require "rspec/mocks"; require "rspec/core"; puts :loaded'
printed = IO.popen([RbConfig.ruby, "-w", "-e", loaded], err: [:child, :out], &:read)
p printed

# A redefinition written in the program is still reported.
redefined = "class Shelf; def size = 1; def size = 2; end"
p IO.popen([RbConfig.ruby, "-w", "-e", redefined], err: [:child, :out], &:read).lines.size
