module Helpers
  def self.included(base)
    puts "Helpers included in #{base}"
  end
end

module Bundle
  include Helpers
end

class Page
  include Bundle
end

module Hooked
  def self.included(base)
    puts "Hooked included in #{base}"
  end
end

module Wrapper
  include Hooked
  def self.included(base)
    super
    puts "Wrapper included in #{base}"
  end
end

class View
  include Wrapper
end

p Bundle.singleton_methods, Page.ancestors.take(3)
