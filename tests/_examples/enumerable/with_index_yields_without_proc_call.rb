# `with_index` over an Array's walk yields to its block. A program's own
# `Proc#call` is not what runs it.
class Proc
  alias_method :original_call, :call
  def call(*args, &block)
    puts "Proc#call"
    original_call(*args, &block)
  end
end
p(%w[a b].map.with_index { |letter, index| letter * (index + 1) })
p(%w[a b].each.with_index(1) { |letter, index| })
doubled = ->(letter, index) { letter * index }
p(%w[a b].map.with_index(2, &doubled))
