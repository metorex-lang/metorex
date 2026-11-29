require "securerandom"

p Random.alphanumeric(30).size
p Random.alphanumeric(8).match?(/\A[A-Za-z0-9]{8}\z/)
p Random.new(42).alphanumeric(5).size
p Random.hex(3).size
p Random.singleton_class.include?(Random::Formatter)
p Random.include?(Random::Formatter)
p SecureRandom.singleton_class.include?(Random::Formatter)
p SecureRandom.alphanumeric(4).size
p SecureRandom.uuid.size
