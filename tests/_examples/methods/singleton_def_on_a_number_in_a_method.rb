# A `def` on an object set up in its receiver, run in a method, raises when
# the object cannot hold singleton methods, and the method's caller rescues
# it with the method's locals and scopes put back.
def make(value)
  def (@held = value).described; end
end

[1, 2.5, :name, 2**70, 1].each do |value|
  begin
    make(value)
  rescue TypeError => error
    puts error.message
  end
end
p @held
