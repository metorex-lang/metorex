class Registry < Module
  def initialize
    @held = {}
  end

  def [](name)
    @held[name]
  end

  def []=(name, value)
    @held[name] = value
  end

  def <<(value)
    self[value.to_s] = value
    self
  end
end

registry = Registry.new
registry << :first
registry["second"] = 2
p registry["first"], registry["second"]
registry[:third] ||= 3
p registry[:third]
p registry.respond_to?(:[]=)
