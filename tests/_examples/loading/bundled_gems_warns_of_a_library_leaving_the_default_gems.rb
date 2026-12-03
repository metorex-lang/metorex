require "stringio"
require "bundled_gems"

captured = StringIO.new
$stderr = captured
Gem::BUNDLED_GEMS.replace_require([])
require "tsort"
require "tsort"
require "set"
$stderr = STDERR
puts captured.string.sub(%r{\A.*/}, "")
