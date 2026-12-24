class Lean
  def twice
    yield 1
    yield 2
  end
end

class Holder
  @@seen = :holder

  def returned
    Lean.new.twice { |value| return [:returned, value] }
    :not_reached
  end

  def from_exec
    Object.new.instance_exec { Lean.new.twice { |value| return [@@seen, value] } }
  end
end

def proc_returned
  handed = proc { |value| return [:proc, value] }
  Lean.new.twice(&handed)
  :not_reached
end

def lambda_returned
  seen = []
  Lean.new.twice(&lambda { |value| seen << value; return :ignored })
  seen
end

3.times do
  holder = Holder.new
  p [holder.returned, holder.from_exec]
  p [proc_returned, lambda_returned]
end
