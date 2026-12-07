class Listing
  def self.through_block(first, kind)
    later = nil
    names = [1].map { local_variables }.first
    later = 1
    names
  end

  def self.holding_a_method(first)
    held = method(:through_block)
    [1].map { local_variables }.first
  end

  def self.nested(first)
    [1].map { [2].map { local_variables }.first }.first
  end
end

3.times { p Listing.through_block(1, String) }
2.times { p Listing.holding_a_method(1) }
2.times { p Listing.nested(1) }
