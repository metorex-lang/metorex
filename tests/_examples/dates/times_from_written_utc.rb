# A date and time written out and read in UTC, the way a database stores
# them, with each spelling that reads differently.
def show(written, **options)
  read = Time.new(written, **options)
  p [read.strftime("%F %T"), read.nsec, read.utc?, read.utc_offset]
rescue ArgumentError => error
  p error.class
end

show "2026-12-27 13:52:32", in: "UTC"
show "2026-12-27 13:52:32.5", in: "UTC"
show "2026-12-27 13:52:32.123456", in: "UTC"
show "2026-12-27T13:52:32.123456789", in: "Z"
show "2026-12-27 13:52:32.123456789123", in: "UTC"
show "2026-12-27 13:52:32.123", precision: 2, in: "UTC"
show "2026-12-27 13:52:32Z"
show "2026-12-27 13:52:32 UTC"
show "2026-12-27 13:52:32.25+09:00"
show "2026-12-27 13:52:32", in: "+05:30"
show "2026-12-27 13:52:32 ", in: "UTC"
show "2026-12-27 13:52:32.", in: "UTC"
show "2026-13-27 13:52:32", in: "UTC"
show "2026-12-00 13:52:32", in: "UTC"
show "2026-12-27 24:00:00", in: "UTC"
show "2026-12-27 13:60:00", in: "UTC"
show "2026-12-27 13:52:60", in: "UTC"
show "2026-1x-27 13:52:32", in: "UTC"
show "2026/12/27 13:52:32", in: "UTC"
show "20261-12-27 13:52:32", in: "UTC"
show "2026-12-27 13:52:32 PST", in: "UTC"
p Time.new("2026-12-27 13:52:32").utc?

# Time.at of a Time is the same instant, read in UTC when that one is.
utc = Time.new("2026-12-27 13:52:32.123456", in: "UTC")
p [Time.at(utc).nsec, Time.at(utc).utc?, Time.at(utc) == utc]
exact = Time.at(Rational(1, 3))
p [Time.at(exact).subsec, Time.at(exact).utc?]
begin
  Time.__written_utc__(1)
rescue NoMethodError => error
  p error.class
end
