# Times read from the text a database stores them as, the way ActiveModel
# reads a datetime column.
total = 0
25_000.times do |step|
  written = format("2026-%02d-%02d %02d:%02d:%02d.%06d", step % 12 + 1, step % 28 + 1, step % 24, step % 60, step % 59, step)
  read = Time.at(Time.new(written, in: "UTC"))
  total += read.usec + read.min
end
puts total
