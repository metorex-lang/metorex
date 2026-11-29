module Outer
  module Inner
    class Builder < Module
      def initialize(*keys)
        super()
        define_method(:keys) { keys }
      end
    end

    def self.Builder(*keys)
      Builder.new(*keys)
    end
  end

  def self.Builder(*keys)
    ::Outer::Inner::Builder.new(*keys, :outer)
  end
end

class Record
  include Outer::Builder(:values)
end

class Entry
  include Outer::Inner::Builder(:name, :size)
end

p Record.new.keys
p Entry.new.keys
p Outer::Inner::Builder.new(:plain).instance_methods
built = Outer::Builder :bare
p built.class
