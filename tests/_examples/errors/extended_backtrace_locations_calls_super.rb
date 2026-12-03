module TrimmedBacktrace
  def backtrace
    super.grep_v(/never_matches/)
  end

  def backtrace_locations
    super.map(&:lineno)
  end
end

def call_missing_method_and_extend_the_error
  Object.new.undefined_thing
rescue NoMethodError => error
  error.extend(TrimmedBacktrace)
  raise error
end

begin
  call_missing_method_and_extend_the_error
rescue NoMethodError => error
  p error.backtrace_locations
  p error.singleton_class.ancestors.first(3).map { |named| named.inspect.sub(/0x\h+/, "0x") }
end

class ReportedError < StandardError
  def backtrace = ["reported.rb:1"]
end

begin
  raise ReportedError
rescue ReportedError => error
  p error.backtrace_locations
end
