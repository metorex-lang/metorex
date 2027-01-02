# Methods declaring a block parameter, called with a block, with a Proc
# handed by `&`, with none, with keywords, and from methods that pass the
# block on.
class Reader
  def initialize(values)
    @values = values
  end

  def fetch(name, &block)
    @values.fetch(name, &block)
  end

  def read(name, &block)
    block ? block.call(@values[name]) : @values[name]
  end

  def given(&block) = [block.class, block_given?]

  def scaled(value, by:, &block) = block.call(value * by)

  def total(first, second = 10, &block)
    sum = first + second
    block ? yield(sum) : sum
  end

  def assigns(&block)
    block = :replaced
    block
  end

  def forwards(name, &block) = read(name, &block)
end

reader = Reader.new(a: 1, b: 2)
doubled = proc { |value| value * 2 }
counted = 0
40.times { counted += reader.read(:a) { |value| value + 1 } }
p counted
p reader.read(:b)
p reader.read(:b, &doubled)
p reader.fetch(:missing) { |key| "no #{key}" }
p reader.fetch(:a)
p reader.given
p reader.given { :block }
p reader.scaled(3, by: 4) { |value| value + 1 }
p reader.total(1)
p reader.total(1, 2) { |sum| sum * 10 }
p reader.assigns { :ignored }
p reader.forwards(:a) { |value| value - 5 }
p reader.forwards(:b)
begin
  reader.read
rescue ArgumentError => error
  p error.message
end
