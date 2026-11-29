# A C extension hashing bytes with st_hash, as jaro_winkler places
# characters in its own table, and asking how many bytes a character of an
# encoding takes.
require "tmpdir"
require_relative "build_helper"

directory = Dir.mktmpdir
require(build_extension("c_byte_hashes_and_widths.c", "c_byte_hashes_and_widths", directory))
helpers = CByteHashesAndWidths.new

p([helpers.same_hash?("held", +"held", 7), helpers.same_hash?("held", "hold", 7), helpers.seeds_differ?("held")])
encodings = %w[UTF-8 US-ASCII ASCII-8BIT UTF-16LE UTF-32BE EUC-JP Shift_JIS Windows-31J GB18030 ISO-8859-1]
encodings.each { |name| p [name, helpers.widths("".encode(name))] }

FileUtils.rm_rf(directory)
