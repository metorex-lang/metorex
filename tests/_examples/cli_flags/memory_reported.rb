# A program METOREX_MEMORY_REPORT measures: it keeps 100,000 strings, two
# instances of a class of its own, and a slice sharing the first one's entries
# alive until it ends.
class Ledger
  def initialize
    @entries = []
  end

  def record(entry) = @entries << entry

  def size = @entries.size

  def recent = @entries[100..]
end

ledger = Ledger.new
50_000.times { |index| ledger.record("invoice #{index} due 2026-11-01") }
recent = ledger.recent
later = Ledger.new
50_000.times { |index| later.record("receipt #{index} paid 2026-11-02") }
puts ledger.size, recent.size, later.size
