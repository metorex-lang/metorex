# strftime templates of plain numeric directives, and the templates beside
# them that read any other directive, flag, or year.
held = Time.utc(2026, 1, 2, 3, 4, 5, 123456.789r)
p held.strftime("%Y-%m-%d %H:%M:%S")
p held.strftime("'%Y-%m-%d %H:%M:%S.%6N'")
p [held.strftime("%N"), held.strftime("%L"), held.strftime("%1N"), held.strftime("%9N"), held.strftime("%3L")]
p [held.strftime("100%%"), held.strftime("%0N"), held.strftime("%10N"), held.strftime("%-d"), held.strftime("%3Y")]
p [held.strftime("%Y年"), held.strftime("%:"), held.strftime("%a %b %e")]
["tail %", "tail %3", "a%-", "%"].each do |template|
  held.strftime(template)
rescue ArgumentError => error
  p error.message
end
p [held.to_s, held.inspect]
p [Time.utc(12345, 6, 7).strftime("%Y-%m-%d"), Time.utc(-12, 6, 7).strftime("%Y-%m-%d")]
p Time.at(Rational(1, 3)).utc.strftime("%S.%N")
p Time.new(2026, 1, 2, 3, 4, 5, "+09:00").strftime("%Y-%m-%d %H:%M:%S")
p [held.strftime("%Y".encode("US-ASCII")).encoding, held.strftime("%Y").encoding, held.strftime("%Y".b).encoding]
p [held.strftime("%a".encode("US-ASCII")).encoding, held.strftime("%a %Y年").encoding]
[[1, 2, 3], ["%Y", [1.5, 1, 1, 0, 0, 0], nil], ["%Y", [1, 2], nil]].each do |arguments|
  Time.__plain_format__(*arguments)
rescue NoMethodError => error
  p error.class
end
