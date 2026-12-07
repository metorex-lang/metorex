require "coverage"
Coverage.start(lines: true, branches: true)
require_relative "two_files/first"
require_relative "two_files/second"
3.times do |count|
  first_step(count)
  second_step(count)
end
require_relative "two_files/later"
later_step
first_step(5)
Coverage.result.sort.each do |path, modes|
  puts File.basename(path)
  p modes[:lines]
  p modes[:branches].values.map(&:values)
end
