# A C extension converting numbers, Symbols, and strings with the RB_
# spellings of MRI's conversion macros and the functions liquid-c and
# io-event call.
require "tmpdir"
require_relative "build_helper"

directory = Dir.mktmpdir
require(build_extension("c_conversion_macros.c", "c_conversion_macros", directory))
macros = CConversionMacros.new

p([macros.long_long(2**40), macros.unsigned_long_long(2**40), macros.symbol_round_trip(:name), macros.int_number])
p(macros.process_id(1234))
p([macros.string_to_integer("0x1A", 0, false), macros.string_to_integer("12abc", 10, false),
   macros.string_to_integer("abc", 0, false), macros.string_to_integer("ff", 16, true)])
report { macros.string_to_integer("12abc", 10, true) }
p([macros.to_float(3), macros.to_float(1.5), macros.to_float(Rational(1, 4)), macros.to_float(2**70)])
report { macros.to_float("1.5") }
report { macros.to_float(nil) }
report { macros.to_float(true) }
report { macros.to_float(Object.new) }
p(macros.literals.map { |text| [text, text.encoding] })
copied = macros.frozen_copy(+"held")
p([copied, copied.frozen?])

FileUtils.rm_rf(directory)
