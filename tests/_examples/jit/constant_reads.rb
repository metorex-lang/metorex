LIMIT = 3

class Lazy
  def self.const_missing(name)
    name.to_s.length
  end

  def self.reads
    3.times.map { |pass| Missing + pass }
  end
end

def read_constants
  seen = []
  3.times do |pass|
    seen << LIMIT + pass
    seen << TOPLEVEL_BINDING.class
    begin
      seen << Undefined
    rescue NameError => error
      seen << error.name
    end
  end
  seen
end

p read_constants
p Lazy.reads
