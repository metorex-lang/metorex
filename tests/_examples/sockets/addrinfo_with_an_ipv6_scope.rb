# An IPv6 link-local address names the interface it belongs to after a `%`,
# and Addrinfo keeps the name. The loopback interface is `lo` on Linux and
# `lo0` on macOS.
require "socket"
loopback = RUBY_PLATFORM.include?("linux") ? "lo" : "lo0"
held = Addrinfo.ip("fe80::1%#{loopback}")
p held
p held.ip_address
p held.ipv6_linklocal?
