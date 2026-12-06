# Byte and character escapes next to characters written in more than one
# byte, and a \G after such characters.
patterns = [/\x41/, /a\x7f/, /é\x41/, /\é/, /x\éA/, Regexp.new("\\x4")]
p patterns.map { |pattern| [pattern.encoding, pattern.fixed_encoding?] }
p "ééa".scan(/\Gé/)
p "aaé".gsub(/\Ga/, "x")
p "éé\\Ga".sub(/é\\G/, "-")
