# `undef` in a block handed to class_exec removes the method from the class
# class_exec was called on, when class_exec is called from a block that a
# method of a Module subclass passes to a method that yields.
class Library < Module
  def initialize(&definition)
    @definition = definition
  end

  def self.in_frame
    yield
  end

  def apply(shelf, &block)
    Library.in_frame do
      shelf.class_exec(&@definition)
      shelf.class_exec(&block)
    end
  end
end

SIZED = Library.new { def size = 1 }

class Shelf
  def self.shelved(&block)
    subclass = Class.new(self)
    subclass.module_exec(&block)
    subclass
  end

  def self.sized(&customization)
    shelved { SIZED.apply(self, &customization) }
  end
end

made = []
Shelf.shelved do
  made << sized { undef :size; def size = 2 }
  shelved do
    made << sized { undef :size; def size = 3 }
    shelved do
      made << sized { undef :size; def size = 4 }
      shelved do
        made << sized { undef :size; def size = 5 }
      end
    end
  end
end
p made.map { |shelf| shelf.new.size }
