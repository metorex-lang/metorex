require "openssl"
require "socket"

key = OpenSSL::PKey::RSA.new(2048)
name = OpenSSL::X509::Name.parse("/CN=localhost")
cert = OpenSSL::X509::Certificate.new
cert.version = 2
cert.serial = 1
cert.subject = name
cert.issuer = name
cert.public_key = key.public_key
cert.not_before = Time.now - 60
cert.not_after = Time.now + 3600
cert.sign(key, OpenSSL::Digest.new("SHA256"))

def exchange(server_context, client_context)
  server_socket, client_socket = UNIXSocket.pair
  server = OpenSSL::SSL::SSLSocket.new(server_socket, server_context)
  client = OpenSSL::SSL::SSLSocket.new(client_socket, client_context)
  accepting = Thread.new do
    server.accept
    server.write("y" * 20_000)
    [server.ssl_version, server.gets]
  rescue OpenSSL::SSL::SSLError => error
    error.class
  end
  begin
    client.connect
    client.write("a001 NOOP\r\n")
    received = client.read(20_000).size
    [client.ssl_version, client.cipher, received, accepting.value]
  rescue OpenSSL::SSL::SSLError => error
    [error.class, accepting.value]
  ensure
    client.close
    server_socket.close
  end
end

server_context = OpenSSL::SSL::SSLContext.new
server_context.cert = cert
server_context.key = key
server_context.ciphers = "DEFAULT:@SECLEVEL=0"

%i[TLS1 TLS1_1].each do |version|
  client_context = OpenSSL::SSL::SSLContext.new
  client_context.max_version = version
  client_context.ciphers = "DEFAULT:@SECLEVEL=0"
  p exchange(server_context, client_context)
end

def refusing(cert, key, options)
  context = OpenSSL::SSL::SSLContext.new
  context.cert = cert
  context.key = key
  context.ciphers = "DEFAULT:@SECLEVEL=0"
  context.options |= options
  context
end

def held_to(version)
  context = OpenSSL::SSL::SSLContext.new
  context.max_version = version
  context.ciphers = "DEFAULT:@SECLEVEL=0"
  context
end

aes128 = held_to(:TLS1)
aes128.ciphers = "ECDHE-RSA-AES128-SHA:@SECLEVEL=0"
p exchange(server_context, aes128)[1]
listed = held_to(:TLS1_1)
listed.ciphers = [["ECDHE-RSA-AES128-SHA", "TLSv1.0", 128, 128]]
listed.security_level = 0
p exchange(server_context, listed)[1]

p exchange(refusing(cert, key, OpenSSL::SSL::OP_NO_TLSv1), held_to(:TLS1))
p exchange(refusing(cert, key, OpenSSL::SSL::OP_NO_TLSv1), held_to(:TLS1_1))[0]
both = OpenSSL::SSL::OP_NO_TLSv1 | OpenSSL::SSL::OP_NO_TLSv1_1
p exchange(refusing(cert, key, both), held_to(:TLS1_1))
p exchange(refusing(cert, key, both), OpenSSL::SSL::SSLContext.new)[0]

p OpenSSL::SSL::SSLContext.new.ciphers.assoc("ECDHE-RSA-AES256-SHA")
p OpenSSL::SSL::SSLContext.new.ciphers.assoc("ECDHE-RSA-AES128-SHA")
