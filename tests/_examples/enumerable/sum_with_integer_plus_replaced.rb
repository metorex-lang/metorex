class Integer
  alias_method :plain_plus, :+

  def +(other)
    plain_plus(other).plain_plus(100)
  end
end

p [1, 2, 3].sum
