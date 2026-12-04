# A forked process with a second thread traps SIGCHLD and reaps its own
# children while its main thread waits on a pipe that nothing writes to.
report_read, report_write = IO.pipe
middle = fork do
  report_read.close
  stop_read, _stop_write = IO.pipe
  children = []
  Signal.trap("CHLD") do
    children.reject! { |pid| Process.wait(pid, Process::WNOHANG) rescue true }
    if children.empty?
      report_write.puts "reaped every child"
      report_write.close
      exit!(0)
    end
  end
  Thread.new { loop { sleep 0.05 } }
  2.times { children << fork { exit!(0) } }
  stop_read.read(1)
end
report_write.close
puts report_read.gets
Process.wait(middle)
p $?.success?
