require "jmespath"
require "timeout"

count = Integer(ENV.fetch("CHAIN", "2000"))
data = {}
data["a"] = data
Timeout.timeout(30) do
  p JMESPath.search((["a"] * count).join("."), data).equal?(data)
  p JMESPath.search((["a"] * count).join(" | "), "a" => 1)
end
