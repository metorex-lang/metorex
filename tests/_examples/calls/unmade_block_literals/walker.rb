# Methods that read the block they are called with only through `yield` and
# `block_given?`, written in a file of their own.
class Walker
  def each_up_to(count)
    index = 0
    while index < count
      yield index
      index += 1
    end
    :walked
  end

  def given
    return block_given? unless block_given?
    yield if false
    block_given?
  end

  def bound(count)
    seen = binding.local_variable_get(:count)
    yield seen
  end
end
