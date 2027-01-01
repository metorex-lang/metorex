names = %i[before after_validation]
puts names.sum(&:size)
puts names.map(&:length).inspect
p :before.upcase
p :before.start_with?("be")
p :before.empty?
p :upcase.to_proc.call("shout")
p :before.frozen?
p :before.inspect
p :before.respond_to?(:size)
p :before.succ
