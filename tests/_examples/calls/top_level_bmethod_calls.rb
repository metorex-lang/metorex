define_method(:whoami) { self }
define_method(:echo) { |arg| arg }

def run_twice
  2.times { yield }
end

run_twice do
  p whoami
  p echo(4)
end

count = 0
define_method(:bump) { count += 1 }
3.times { bump }
p count
