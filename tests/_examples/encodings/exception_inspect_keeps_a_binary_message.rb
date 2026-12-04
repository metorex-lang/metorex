text = "HTTP/1.1\xC2\x9B31m".b
error = RuntimeError.new("Bad protocol #{text}")
inspected = error.inspect
p inspected.encoding
p inspected.bytesize
p inspected
joined = ["at noon", ": #{inspected}"].join("").force_encoding(Encoding::UTF_8)
p joined.valid_encoding?
p joined.bytesize
