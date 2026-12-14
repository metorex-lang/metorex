# A trace switched on inside a method's body hears that method return, and
# reads its locals off the return event's binding. A return handler that
# raises ends the call with that error.
class Recorder
  def start(trace)
    mark = :started
    trace&.enable
    mark
  end

  def finish(trace)
    trace.disable
  end
end

seen = []
trace = TracePoint.new(:return) do |point|
  if point.method_id == :start
    seen << [point.method_id, point.return_value, point.binding.local_variable_get(:mark)]
  end
end
recorder = Recorder.new
recorder.start(nil)
recorder.start(trace)
recorder.finish(trace)
p seen

raising = TracePoint.new(:return) do |point|
  raise ArgumentError, "refused #{point.method_id}" if point.method_id == :start
end
begin
  recorder.start(raising)
rescue ArgumentError => error
  puts error.message
end
recorder.finish(raising)
puts "done"
