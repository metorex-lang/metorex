class Pattern
  def self.supported_options(*list)
    @supported_options ||= []
    options = @supported_options.concat(list)
    options += superclass.supported_options if self < Pattern
    options
  end

  supported_options :decode
end

class RegexpBased < Pattern
  supported_options :cache
end

class Sinatra < RegexpBased
  supported_options :capture
end

p Pattern.supported_options
p RegexpBased.supported_options
p Sinatra.supported_options
p Sinatra < Pattern, Pattern < Pattern
