module Declares
  def declare!
    defined?(super) ? "above" : "none"
  end
end

class Base
  extend Declares
end

class Derived < Base
end

puts Base.declare!
puts Derived.declare!

module Lower
  def declare!
    "lower"
  end
end

class Stacked
  extend Lower
  extend Declares
end

class StackedChild < Stacked
end

puts Stacked.declare!
puts StackedChild.declare!

class Written
  def self.declare!
    "written"
  end
end

class Extending < Written
  extend Declares
end

puts Extending.declare!
