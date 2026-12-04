# An empty UTF-8 string that ASCII-only BINARY text is appended to stays
# UTF-8, so what a block puts in its place is written as UTF-8.
built = +""
built << "http://example.com".b << "{/list*}"
p built.encoding
built.gsub!(/\{[^}]+\}/) { "/Café/b" }
p built, built.valid_encoding?, built.bytesize

copied = +""
copied << "abc".b
p copied.sub(/b/) { "é" }, copied.gsub("c") { "ü" }
