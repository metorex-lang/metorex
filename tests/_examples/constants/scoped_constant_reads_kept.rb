module Limits
  MAX = 1
  HIDDEN = 2
  OLD = 3
end

module Extra
  ADDED = 4
end

def read_max = Limits::MAX
def read_hidden = Limits::HIDDEN
def read_old = Limits::OLD
def read_added = Limits::ADDED
def read_top = Object::TOP

def misses_while(times)
  _, misses = __constant_cache_counts__
  times.times { yield }
  __constant_cache_counts__.last - misses
end

2.times { p read_max }
p misses_while(5) { read_max }
Limits.send(:remove_const, :MAX)
Limits.const_set(:MAX, 10)
2.times { p read_max }

p read_hidden
Limits.private_constant :HIDDEN
begin
  read_hidden
rescue NameError => error
  puts error.message
end
Limits.public_constant :HIDDEN
p read_hidden

p read_old
Warning[:deprecated] = true
Limits.deprecate_constant :OLD
def Warning.warn(message) = puts(message.sub(/\A.*warning: /, "warning: "))
p read_old

begin
  read_added
rescue NameError => error
  puts error.message
end
Limits.include(Extra)
2.times { p read_added }

TOP = 5
2.times { p read_top }
p misses_while(5) { read_top }
