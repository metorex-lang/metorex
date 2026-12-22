class Probe
  def through(value)
    yield value
  end

  def checked(value)
    found = yield value
    return found if found
    :none
  end

  def sum(left, right)
    left + right
  end

  def traced_after(trace)
    checked(10) { |value| value }
    trace.enable
    :after
  end
end

probe = Probe.new
seen = []
trace = TracePoint.new(:return) do |point|
  seen << [point.method_id, point.lineno] if point.path == __FILE__
end

2.times do
  "caller" =~ /all/
  probe.sum(1, 2)
  probe.through(3) { |value| value }
  p $~[0]

  probe.through(4) { "inner" =~ /nn/ }
  p $~[0]

  seen.clear
  probe.through(5) do
    probe.through(6) do
      trace.enable
      :done
    end
    probe.sum(7, 8)
  end
  trace.disable
  p seen

  seen.clear
  p(probe.checked(9) { |value| trace.enable; value })
  trace.disable
  p seen

  seen.clear
  probe.traced_after(trace)
  trace.disable
  p seen
end
