class Layouter
  def initialize(items)
    @items = items
  end

  def rest_after(index)
    @items[index..-1]
  end
end

items = (1..200).to_a
rest = Layouter.new(items).rest_after(50)
p rest.size, rest.first, rest.last

tail = rest[100..]
p tail.size, tail.first

items[60] = :changed
p rest[10], items[60]

rest[0] = :written
p rest[0], items[50], tail.first

tail << :pushed
p tail.size, tail.last, rest.size

items.push(:more)
p items.size, rest.size, tail.size

middle = items.slice(10, 100)
middle.reverse!
p middle.first, items[10]

sorted = items[0, 150].map { |each| each.is_a?(Integer) ? each : 0 }.sort
p sorted.last

short = items[0..3]
p short

class Marker
  attr_accessor :list
end

def shared_cycle
  source = Array.new(100) { Marker.new }
  part = source[0..79]
  source.each { |marker| marker.list = part }
  p part.size, source.size
  nil
end

def lone_slice_cycle
  part = Array.new(100) { Marker.new }[10..]
  part.each { |marker| marker.list = part }
  nil
end

def written_cycle
  source = Array.new(100) { Marker.new }
  part = source[0..79]
  source << part
  part << source
  nil
end

def kept_slice
  source = Array.new(100) { Marker.new }
  part = source[0..79]
  source.each { |marker| marker.list = part }
  part
end

kept = kept_slice
GC.start
p kept.size, kept.last.list.equal?(kept)
kept = nil

shared_cycle
lone_slice_cycle
written_cycle
GC.start
p ObjectSpace.each_object(Marker).count

pages = (1..1000).to_a
count = 0
while pages.size > 64
  pages = pages[64..-1]
  count += 1
end
p count, pages.size, pages.first
