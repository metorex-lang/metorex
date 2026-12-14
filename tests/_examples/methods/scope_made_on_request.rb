# Method bodies asking for their locals, their receiver, or their block
# after their parameters were bound and some locals were assigned.
class Box
  def initialize(size)
    @size = size
  end

  def locals_after(first, second = 2, third:)
    total = first + second + third
    [local_variables, binding.local_variable_get(:total), eval("first * 10")]
  end

  def closure_over(count)
    step = 3
    add = ->(more) { count + step + more }
    count = 100
    add.call(1)
  end

  def passes_block
    [block_given?, yield(@size)]
  end

  def passes_no_block
    block_given?
  end

  def receiver_in_binding(name)
    seen = binding
    [seen.receiver.equal?(self), seen.local_variable_get(:name)]
  end

  def assigns_through_binding(value)
    binding.local_variable_set(:value, value + 1)
    value
  end

  def defined_names(given)
    later = defined?(given)
    [later, defined?(missing_local)]
  end
end

box = Box.new(7)
p box.locals_after(1, third: 4)
p box.locals_after(5, 6, third: 7)
p box.closure_over(10)
p box.passes_block { |size| size * 2 }
p box.passes_no_block
p box.receiver_in_binding("label")
p box.assigns_through_binding(41)
p box.defined_names(:held)
