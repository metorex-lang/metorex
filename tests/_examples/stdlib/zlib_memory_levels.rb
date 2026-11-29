require "zlib"

rows = (1..6000).map { |row| "#{row % 97} #{(row * row) % 1009} #{row.to_s(36)}\n" }.join

[1, 6, 8, 9].each do |memory_level|
  deflater = Zlib::Deflate.new(9, Zlib::MAX_WBITS, memory_level)
  written = deflater.deflate(rows) + deflater.finish
  deflater.close
  puts "#{memory_level}: #{written.bytesize} #{Zlib.crc32(written)} #{Zlib::Inflate.inflate(written) == rows}"
end
