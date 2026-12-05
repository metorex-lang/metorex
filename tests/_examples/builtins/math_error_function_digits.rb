# The bits of each answer, which the test compares with what the C library's
# erf, erfc, tgamma, and lgamma_r answer on the machine running it.
def bits(value) = [value].pack("G").unpack1("H*")

puts bits(Math.erf(0.3))
puts bits(Math.erfc(3.3))
puts bits(Math.erfc(2.1))
puts bits(Math.erf(-0.0))
puts bits(Math.gamma(4.5))
puts bits(Math.gamma(0.1))
[10.5, -2.5].each do |argument|
  value, sign = Math.lgamma(argument)
  puts "#{bits(value)} #{sign}"
end
