require "openssl"

context = OpenSSL::SSL::SSLContext.new
p context.security_level
context.ciphers = "DEFAULT:@SECLEVEL=0"
p context.security_level
context.ciphers = "HIGH:@SECLEVEL=2"
p context.security_level
context.security_level = 1
p context.security_level
context.ciphers = "DEFAULT"
p context.security_level
