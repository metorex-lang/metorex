class Style
  def initialize(scale)
    @scale = scale
  end

  def scaled_item_width(item)
    item * @scale
  end
end

class Fragment
  attr_reader :style

  def initialize(items, style)
    @items = items
    @style = style
  end

  def width
    @width ||= @items.sum { |item| style.scaled_item_width(item) }
  end

  def y_offset
    @items.length
  end
end

widths = 0.0
offsets = 0
style = Style.new(2.0)
2_000.times do |index|
  fragments = [Fragment.new([1.5, 2.5, index.to_f], style), Fragment.new([0.5], style)]
  widths += fragments.sum(&:width)
  offsets += fragments.sum(&:y_offset)
end
p [widths, offsets]
