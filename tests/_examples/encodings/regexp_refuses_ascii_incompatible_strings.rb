wide = "a%41".encode(Encoding::UTF_16LE)

[
  -> { wide.gsub(/%[0-9a-f]{2}/i) { "" } },
  -> { wide =~ /a/ },
  -> { wide.match?(/a/) },
  -> { wide.sub(/a/, "") },
  -> { wide.scan(/a/) },
  -> { wide.split(/a/) },
  -> { /a/.match(wide) },
].each do |attempt|
  attempt.call
  puts "no error"
rescue Encoding::CompatibilityError => error
  puts error.message
end
