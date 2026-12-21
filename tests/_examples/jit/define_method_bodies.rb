define_method(:zero) { :b }
define_method(:one) { |arg| arg }
define_method(:pair) { |left, right| left * 10 + right }

calls = (ARGV.first || 400).to_i
total = 0
calls.times do |i|
  zero
  total += one(i) + pair(i, 1)
end
p total
p zero
p method(:zero).source_location[1]

count = 0
define_method(:bump) { count += 1 }
define_method(:early) { |value| next value * 2 if value > 1; value }
define_method(:stopped) { |value| break value + 1 }
define_method(:again) { |value| value += 1; redo if value < 3; value }
define_method(:divided) { |value| 10 / value }
define_method(:shadow) { |count| count }

def maker
  Object.send(:define_method, :yielding) { yield }
end
maker { :given }

2.times do
  bump
  p count
  p early(1), early(3)
  p stopped(4)
  p again(0)
  p shadow(9), count
  p yielding
  begin
    divided(0)
  rescue ZeroDivisionError => error
    p error.backtrace[1][/'.*'/]
  end
  begin
    one(1, 2)
  rescue ArgumentError => error
    p error.message
  end
end

class Holder
  LIMIT = 3
  @@made = 5
  define_method(:limit) { LIMIT }
  define_method(:made) { @@made }
  define_method(:inner) { def inside = :inside }
  define_method(:constant) { SET = 1 }
  define_method(:keyed) { |amount:| amount }
end

class Child < Holder
  define_method(:limit) { super() + 1 }
end

class Object
  RATE = 4
  define_method(:rate) { |times| RATE * times }
end

holder = Holder.new
2.times do
  p holder.limit, holder.made, holder.inner, holder.inside, holder.keyed(amount: 2)
  p Child.new.limit
  p rate(2)
end
p holder.constant, Holder::SET
