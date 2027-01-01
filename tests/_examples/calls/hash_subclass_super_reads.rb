class Headers < Hash
  KNOWN = { "Content-Type" => "content-type" }.freeze

  def [](key)
    super(downcase_key(key))
  end

  def []=(key, value)
    super(KNOWN[key] || key.downcase.freeze, value)
  end

  def downcase_key(key)
    key.is_a?(String) ? KNOWN[key] || key.downcase : key
  end
end

class Response
  def initialize
    @headers = Headers.new
  end

  def fill(count)
    found = 0
    count.times do
      @headers["Content-Type"] = "application/json"
      found += 1 if @headers["Content-Type"]
    end
    found
  end
end

puts Response.new.fill(1000)
headers = Headers.new
headers["X-Trace"] = "abc"
p headers
p headers["x-trace"]
p headers[:missing]
