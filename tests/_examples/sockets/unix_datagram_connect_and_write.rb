require "socket"
require "tmpdir"

Dir.mktmpdir do |dir|
  path = File.join(dir, "notify.sock")
  listener = Socket.new(:UNIX, :DGRAM, 0)
  listener.bind Addrinfo.unix(path)

  Addrinfo.unix(path, :DGRAM).connect { |sender| p sender.write("READY=1") }
  p listener.recv(100)

  sender = Socket.new(:UNIX, :DGRAM)
  p sender.connect(Socket.pack_sockaddr_un(path))
  sender.send("STATUS=up", 0)
  p listener.recv(100)
  sender.close
  listener.close

  begin
    Addrinfo.unix(File.join(dir, "missing.sock"), :DGRAM).connect
  rescue SystemCallError => error
    p error.class
  end
end
