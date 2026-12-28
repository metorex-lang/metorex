require "date"

plain = Date.new(2026, 1, 2)
p [plain.strftime, plain.strftime("%Y/%m/%d %T %z"), plain.to_s]

clock = DateTime.new(2026, 1, 2, 3, 4, Rational(16, 3), "-05:30")
p [clock.iso8601, clock.iso8601(3), clock.xmlschema(9), clock.to_s]
p [clock.strftime("%F %T"), clock.strftime("%z|%:z|%::z"), clock.strftime("%N %L %3N %5L")]

seconds_offset = DateTime.new(2026, 1, 2, 3, 4, 5, Rational(3723, 86400))
p [seconds_offset.strftime("%z %:z %::z"), seconds_offset.iso8601]

p [DateTime.new(12345, 6, 7).iso8601, DateTime.new(-12, 6, 7).strftime("%F")]
p [Date.new(1500, 3, 4).strftime("%F"), Date.new(2026, 1, 2, Date::JULIAN).strftime]
p [clock.strftime("%-d %^b %e"), clock.strftime("%:x 100%%"), clock.strftime("%Z")]
p [clock.strftime("%F".encode("US-ASCII")).encoding, clock.strftime("%F年").encoding]
p Time.utc(2026, 1, 2, 3, 4, 5).strftime("%F %T %z %:z")
p Date.new(-1, 12, 16).strftime("%Y|%5Y|%4Y|%-Y|%_Y|%06Y|%F")
