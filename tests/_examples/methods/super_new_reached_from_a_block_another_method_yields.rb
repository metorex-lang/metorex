class Cache
  def initialize
    @held = {}
  end

  def fetch(key)
    @held[key] ||= yield
  end
end

class Pattern
  def self.new(string, **options)
    @cache ||= Cache.new
    @cache.fetch([string, options]) { super(string, **options) { options } }
  end

  def initialize(string, **options)
    @string = string
    @options = yield
  end

  attr_reader :string, :options
end

class Templated < Pattern
end

built = Templated.new("/items/:id", decode: true)
p built.class, built.string, built.options
p Templated.new("/items/:id", decode: true).equal?(built)
p Pattern.new("/").class
