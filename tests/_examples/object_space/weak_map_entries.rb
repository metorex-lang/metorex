# A WeakMap finds each key by identity among many entries, and keeps the
# order keys were stored in.

map = ObjectSpace::WeakMap.new
keys = Array.new(500) { Object.new }
values = keys.each_with_index.map { |_, index| "value #{index}" }
keys.each_with_index { |key, index| map[key] = values[index] }
puts map.size
puts map[keys[0]]
puts map[keys[499]]
puts map[Object.new].inspect
puts map.key?(keys[250])

replacement = "replaced"
map[keys[10]] = replacement
puts map[keys[10]]
puts map.size
puts map.keys.index(keys[10])

puts map.delete(keys[20])
puts map.delete(keys[20]).inspect
puts map.delete(Object.new) { |missing| missing.class }
puts map.size

text_key = "a"
equal_text = "a"
map[text_key] = replacement
puts map[equal_text].inspect
puts map[text_key]

