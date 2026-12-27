# A C extension doing what a sampling profiler such as stackprof does: reading
# the frames running, also from a timer's signal handler, triggering a postponed
# job from C and from a signal handler, counting allocations through the
# allocation event, and asking whether a collection is running.
require "tmpdir"
require_relative "build_helper"

directory = Dir.mktmpdir
require(build_extension("c_profiling.c", "c_profiling", directory))

class Sampler
  def inner
    CProfiling.frames(0)
  end

  def outer
    [1].map { inner }.first
  end

  def skipping
    CProfiling.frames(1).map(&:first)
  end
end

Sampler.new.outer.each { |label, first_line, line, fake| p [label, first_line, line, fake] }
p Sampler.new.skipping
p CProfiling.frame_file.map { |path| File.basename(path) }

CProfiling.trigger
p CProfiling.jobs
p CProfiling.register_one
p CProfiling.jobs

CProfiling.catch_usr2
Process.kill(:USR2, Process.pid)
100.times { break if CProfiling.jobs.size > 2 }
p CProfiling.jobs

class Shape; end
p CProfiling.count_allocations { 5.times { Shape.new } }
p CProfiling.count_allocations { 2 + 2 }
p CProfiling.during_gc?
p CProfiling.updated

class Reading
  def +(other)
    CProfiling.frames(0).first(3).map { |label, first_line, _, _| [label, first_line] }
  end
end

class Sampler
  def through_an_operator(reading, other)
    reading + other
  end

  def spread(*readings)
    through_an_operator(readings.first, 1)
  end
end

p Sampler.new.spread(Reading.new)

class Busy
  def spin
    CProfiling.start_sampling
    turns = 0
    turns += 1 until CProfiling.sampled?
    CProfiling.stop_sampling
  end
end

p Busy.new.spin

FileUtils.rm_rf(directory)
