# A date and time written the way a database stores it, read into the fields
# Date._parse names, with and without a fraction and an offset.
require "date"
["2026-12-27 13:52:32", "2026-12-27 13:52:32.123456", "2026-12-27T13:52:32.50", "2026-12-27 13:52:32.123456+0000", "2026-12-27 13:52:32 +09:00", "2026-12-27 13:52:32Z", " 2026-12-27 13:52:32 ", "26-12-27 13:52:32", "2026-13-45 25:61:61", "0000-00-00 00:00:00.000", "2026-12-27 13:52:32.", "2026-12-27 13:52:32 -0530"].each { |s| p Date._parse(s) }
