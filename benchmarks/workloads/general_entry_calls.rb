# Calls of the shapes Grape's request handling makes most often, one shape
# per run, named by the first argument: a method with an optional parameter
# passed every argument, a method with a rest parameter, a method taking a
# block parameter, a native predicate reached through an alias, and a method
# defined on a Hash subclass that calls super.
class Endpoint
  def run_filters(filters, type = :other)
    filters.size + type.size
  end

  def gather(*values)
    values.size
  end

  def with_block(&block)
    block
  end

  def required(filters, type)
    filters.size + type.size
  end
end

class Array
  alias_method :none?, :empty?
end

class Headers < Hash
  def [](key)
    super(key.downcase)
  end
end

shape = ARGV.fetch(0)
count = Integer(ARGV.fetch(1, "1000000"))
endpoint = Endpoint.new
filters = [1, 2]
headers = Headers.new
headers["accept"] = 1
total = 0
case shape
when "empty_block" then count.times { total }
when "adding_block" then count.times { total += 1 }
when "array_size" then count.times { total += filters.size }
when "symbol_size" then count.times { total += :before.size }
when "required" then count.times { total += endpoint.required(filters, :before) }
when "optional" then count.times { total += endpoint.run_filters(filters, :before) }
when "optional_default" then count.times { total += endpoint.run_filters(filters) }
when "rest" then count.times { total += endpoint.gather(1, 2) }
when "block_parameter" then count.times { total += 1 if endpoint.with_block }
when "native_alias" then count.times { total += 1 if filters.none? }
when "hash_super" then count.times { total += headers["Accept"] }
end
puts total
