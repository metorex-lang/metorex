names = []
encoding = Class.new(Encoding) do
  define_singleton_method(:find) do |name|
    names << name
    super(name)
  end
end
p encoding.find("utf-8")
p names

class Lookup < Encoding
  def self.find(name) = super
end
p Lookup.find("binary")

class Text < String; end
p Text.try_convert("x")
class Table < Hash; end
p Table.try_convert({})
class Moment < Time; end
p Moment.at(0).class
