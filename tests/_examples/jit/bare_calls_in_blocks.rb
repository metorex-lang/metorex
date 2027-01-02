# Bare calls on self from a block handed to a method of the same object
# that declares an anonymous block parameter, where the block assigns a local
# of its own and runs an ensure, and the top level binds locals named as two
# of the methods.
class Endpoint
  attr_reader :calls

  def initialize
    @calls = 0
  end

  def listening? = false

  def instrument(&)
    return yield unless listening?

    [].each(&)
  end

  def befores = []

  def status = 200

  def body = "ok"

  def note(filters)
    @calls += filters.size + 1
  end

  def run
    instrument do
      begin
        note befores
        response = body
        [status, response]
      ensure
        note befores
      end
    end
  end
end

status = :top_level
body = :top_level
endpoint = Endpoint.new
last = nil
1_000.times { last = endpoint.run }
p last
p endpoint.calls
p [status, body]
