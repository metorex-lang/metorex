def add(a, b)
  total = a + b
  total * 2
end

def scaled(value, by:)
  value * by
end

def count_down(from)
  steps = 0
  while from > 0
    from -= 1
    steps += 1
  end
  steps
end

def watch
  $returns = TracePoint.new(:return) do |tp|
    puts "total #{tp.binding.local_variable_get(:total)}" if tp.method_id == :traced
  end
  $returns.enable
end

def traced(a)
  watch()
  total = a + 1
  total
end

def watch_lines
  $lines = TracePoint.new(:line) do |tp|
    puts "step #{tp.binding.local_variable_get(:step).inspect}" if tp.method_id == :stepped
  end
  $lines.enable
end

def stepped(a)
  watch_lines()
  step = a + 1
  step *= 2
  step
end

calls = (ARGV.first || 400).to_i
sum = 0
calls.times { |i| sum += add(i, 1) }
p sum
p scaled(3, by: 4)
p send(:add, 2, 3)
p count_down(5)
2.times do
  p traced(9)
  $returns.disable
end
2.times do
  p stepped(4)
  $lines.disable
end
