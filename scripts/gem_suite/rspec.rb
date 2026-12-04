# Runs the spec files named on the command line, as the rspec command does,
# reading the options in the gem's .rspec.
#
# RSpec draws the seed of a random order from `rand` unless one is given, so
# seeding it from SEED orders a suite's examples the same under each engine,
# and an example that depends on another counts the same under each, while a
# suite that orders its examples as defined stays in that order.
srand(Integer(ENV.fetch("SEED", "1")))
require "rspec/core"

exit RSpec::Core::Runner.run(ARGV)
