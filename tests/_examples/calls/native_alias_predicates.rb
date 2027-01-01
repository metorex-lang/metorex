class Array
  alias_method :blank?, :empty?
end

class Hash
  alias_method :blank?, :empty?
end

class Filters
  def initialize
    @befores = []
    @options = { format: :json }
  end

  def run_filters(filters)
    return 0 if filters.blank?

    filters.size
  end

  def pass(count)
    total = 0
    count.times do
      total += run_filters(@befores)
      total += 1 if @options.blank?
    end
    total
  end
end

puts Filters.new.pass(1000)
puts [1].blank?
puts({}.blank?)
