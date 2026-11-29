built = Module.new do
  @proxy = :the_proxy

  class << self
    def proxy = @proxy
  end

  def self.included(base)
    super
    base.instance_variable_set(:@seen, @proxy)
  end

  define_method(:helper) { :helped }
end

copy = built.dup
p copy.instance_variable_get(:@proxy)
p copy.proxy
p copy.equal?(built)

klass = Class.new { include copy }
p klass.instance_variable_get(:@seen)
p klass.new.helper
