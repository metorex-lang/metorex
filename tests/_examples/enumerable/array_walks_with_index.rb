# `with_index` on the walk an Array method answers without its block, with
# an element that is itself an Array, an offset, and each method that yields
# one element at a time.
pairs = [[1, 2], [3, 4]]
p pairs.map.with_index { |pair, index| [pair, index] }
p pairs.map.with_index { |(left, right), index| left + right + index }
p %w[a b c].map.with_index(1) { |letter, index| "#{index}#{letter}" }
p %w[a b c].collect.with_index(2.9) { |letter, index| [letter, index] }
p %w[a b c].each.with_index { |letter, index| letter * index }
p (1..6).to_a.select.with_index { |number, index| index.even? }
p (1..6).to_a.filter.with_index { |number, index| number > index + 1 }
p (1..6).to_a.reject.with_index { |number, index| index.odd? }
p [[1], [2]].flat_map.with_index { |list, index| list + [index] }
p [5, 6, 7].filter_map.with_index { |number, index| number * 10 if index.positive? }
p %w[a b].each_with_index.with_index(5) { |(letter, inner), outer| [letter, inner, outer] }
p %w[a b].each_slice(1).with_index { |slice, index| [slice, index] }
walk = %w[x y].map.with_index
p walk
p walk.each { |letter, index| letter * (index + 1) }
p %w[x y].map.with_index(3)
p %w[x y].each.with_index("1".to_i).to_a
