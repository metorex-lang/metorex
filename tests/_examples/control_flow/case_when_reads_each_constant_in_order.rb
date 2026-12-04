module Outer
  module Inner
    class Encoder
      def kind_of_value(value)
        case value
        when Integer then :integer
        when NotDefinedAnywhere then :never
        when String then :string
        end
      end
    end
  end
end

encoder = Outer::Inner::Encoder.new
p encoder.kind_of_value(1)
begin
  p encoder.kind_of_value("text")
rescue NameError => error
  puts error.message
end

def scoped_kind(value)
  case value
  when Outer::NotDefinedEither then :never
  else :other
  end
end
begin
  p scoped_kind(1)
rescue NameError => error
  puts error.message
end

module Outer
  def self.const_missing(name)
    name == :Lazy ? String : super
  end
end
p(case "text" when Outer::Lazy then :string else :other end)
p(case "text" when ::Outer::Lazy then :string else :other end)
