# A C extension whose Data object's free function writes to another Data
# object freed in the same collection, as markly's tree of nodes does. An
# object whose pointer was cleared that way has no free function run, as MRI
# runs none for a NULL pointer, so no node is freed twice.
require "tmpdir"
require_relative "build_helper"

directory = Dir.mktmpdir
require(build_extension("c_data_freed_together.c", "c_data_freed_together", directory))

2.times { CDataFreedTogether.make_pair(true) }
3.times { CDataFreedTogether.make_pair(false) }
GC.start
GC.start
p CDataFreedTogether.freed

FileUtils.rm_rf(directory)
