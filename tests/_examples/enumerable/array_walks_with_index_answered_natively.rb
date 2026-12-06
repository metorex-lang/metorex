# `with_index` over an Array's own `map`, `collect`, and `each`: what a
# `break` answers, elements the block appends, a count past what fits in a
# machine word, a walk built from a block, and the `map` a program gives
# one array in place of Array's, aliases to another method, or undefines.
letters = %w[a b]
p letters.map.with_index { |letter, index| break [letter, index] if index == 1 }
grown = [1]
p grown.each.with_index { |number, index| grown << number + 1 if index < 2 }
p grown.collect.with_index(4_611_686_018_427_387_904) { |number, index| index - number }
p Enumerator.new { |out| out << :x << :y }.with_index(1).to_a
p letters.each.with_index(-1) { |letter, index| index }.equal?(letters)

own = %w[c d]
def own.map
  return to_enum(:map) unless block_given?
  [:own_map, yield(first)]
end
p own.map.with_index { |letter, index| [letter, index] }
aliased = %w[e f]
walk = aliased.map
class << aliased
  alias_method :map, :each
end
p walk.with_index { |letter, index| letter * 2 }
undone = %w[g h]
walk = undone.map
undone.singleton_class.send(:undef_method, :map)
p(begin; walk.with_index { |letter, index| letter }; rescue NoMethodError => error; error.name; end)
p %w[a].map.with_index(2**64) { |letter, index| index }
p({ a: 1 }.map.with_index { |pair, index| [pair, index] })
p %w[a b].to_enum("map").with_index { |letter, index| letter * (index + 1) }
