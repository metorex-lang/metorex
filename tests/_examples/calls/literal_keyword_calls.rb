# Calls passing keywords written as `name: value` pairs, to each kind of
# callee: a method taking them by name, one taking the rest in `**`, one
# taking them as a positional Hash, a block, a native method, and `super`.
def add(left:, right: 10)
  left + right
end

def rest(first:, **others)
  [first, others]
end

def positional(options)
  options
end

def count(**options) = options.size

class Base
  def greet(name:, punctuation: "!")
    "hello #{name}#{punctuation}"
  end
end

class Derived < Base
  def greet(name:, punctuation: "?")
    super(name: name.upcase, punctuation: punctuation)
  end
end

p add(left: 1, right: 2)
p add(right: 5, left: 1)
p add(left: 1)
p add(left: 1, left: 2)
3.times { |i| p add(left: i, right: i) { :ignored } }
p rest(first: 1, second: 2, third: 3)
p positional(a: 1, b: 2)
p positional({ c: 3 })
p positional("d" => 4, e: 5)
p count(k1: 1, k2: 2, k3: 3, k4: 4, k5: 5, k6: 6, k7: 7, k8: 8, k9: 9, k10: 10, k11: 11, k12: 12, k13: 13, k14: 14, k15: 15, k16: 16, k17: 17, k18: 18, k19: 19, k20: 20, k21: 21, k22: 22, k23: 23, k24: 24, k25: 25, k26: 26, k27: 27, k28: 28, k29: 29, k30: 30, k31: 31, k32: 32, k33: 33)
p self.add(left: 4, right: 4)
p Derived.new.greet(name: "x")
p Struct.new(:a, :b, keyword_init: true).new(a: 1, b: 2).to_h
p({ a: 1 }.merge(b: 2))
p (1..300).map { |i| { a: i }.merge(b: i) }.last
yielder = ->(left:, right:) { left * right }
p yielder.call(left: 3, right: 4)
def run_block = yield(left: 2, right: 5)
p run_block { |left:, right:| left - right }
begin
  add(right: 1)
rescue ArgumentError => error
  p error.message
end
begin
  add(left: 1, middle: 2)
rescue ArgumentError => error
  p error.message
end
