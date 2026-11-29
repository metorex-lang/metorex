module Expressions
  def self./(left, right) = [:divide, left, right]
  def self.*(left, right) = [:multiply, left, right]
  def self.+(left, right) = [:add, left, right]
  def self.-(left, right) = [:subtract, left, right]
  def self.%(left, right) = [:modulo, left, right]
  def self.**(left, right) = [:power, left, right]
  def self.<<(left, right) = [:shift, left, right]
end

p Expressions./(6, 3)
p Expressions.*(2, 3)
p Expressions.+(1, 2)
p Expressions.-(5, 1)
p Expressions.%(7, 4)
p Expressions.**(2, 8)
p Expressions.<<(1, 4)
p [1, 2].map { |held| Expressions./(held, 2) }
p 10./(4)
p 3.*(5)
