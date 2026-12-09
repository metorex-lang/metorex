class Report
  def self.title = "first"
  def self.call_title = title
end

module Format
  def self.wrap(text) = "[#{text}]"
end

def read_title = Report.title
def wrap_word = Format.wrap("word")

2.times { puts read_title }
2.times { puts wrap_word }
hits, = __method_cache_counts__
5.times { read_title }
p __method_cache_counts__.first - hits
hits, = __method_cache_counts__
5.times { wrap_word }
p __method_cache_counts__.first - hits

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
