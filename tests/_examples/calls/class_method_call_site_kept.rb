class Report
  def self.title = "first"
  def self.call_title = title
end

module Format
  def self.wrap(text) = "[#{text}]"
end

def read_title = Report.title
def wrap_word = Format.wrap("word")

def hits_while(times)
  hits, = __method_cache_counts__
  times.times { yield }
  __method_cache_counts__.first - hits
end

2.times { puts read_title }
2.times { puts wrap_word }
p hits_while(5) { read_title }
p hits_while(5) { wrap_word }

def Report.title = "second"
2.times { puts read_title }

Report.singleton_class.send(:private, :title)
begin
  read_title
rescue NoMethodError => error
  puts error.message
end
puts Report.call_title

Report.singleton_class.send(:public, :title)
puts read_title

class Report
  class << self
    protected def counted = 3
    def count_through(other) = other.counted
  end
end
puts Report.count_through(Report)
begin
  Report.counted
rescue NoMethodError => error
  puts error.message
end
