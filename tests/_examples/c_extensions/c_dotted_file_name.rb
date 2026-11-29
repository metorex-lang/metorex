# A C extension whose file name holds more than one dot, which is started by
# the Init function named for the part before the first dot.
require "tmpdir"
require "fileutils"
require_relative "build_helper"

directory = Dir.mktmpdir
built = build_extension("c_dotted.c", "c_dotted", directory)
dotted = File.join(directory, "c_dotted.io_ext.#{RbConfig::CONFIG["DLEXT"]}")
FileUtils.mv(built, dotted)
require dotted
puts CDotted.started

FileUtils.rm_rf(directory)
