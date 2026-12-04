# After `srand`, `rand` draws the numbers Ruby draws from the same seed, so
# a test runner that takes its order from `rand` orders tests the same.
srand(1)
p([rand(0xFFFF), rand(0xFFFF), rand(10), rand])
