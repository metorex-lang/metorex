class Widget
end

class Gadget < Widget
end

module Sized
  def area
  end
end

def ask(object, name, include_private = false)
  object.respond_to?(name, include_private)
end

def ask_three_times(object, name)
  [ask(object, name), ask(object, name), ask(object, name)]
end

widget = Widget.new
gadget = Gadget.new

p ask_three_times(widget, :size)
class Widget
  def size
  end
end
p ask_three_times(widget, :size)
p ask_three_times(gadget, :size)

class Widget
  private :size
end
p [ask(widget, :size), ask(widget, :size, true), ask(gadget, :size)]

class Widget
  protected :size
end
p [ask(widget, :size), ask(widget, :size, true)]

class Widget
  public :size
end
p [ask(widget, :size), ask(widget, "size")]

class Gadget
  undef_method :size
end
p [ask(widget, :size), ask(gadget, :size)]

class Widget
  remove_method :size
end
p [ask(widget, :size), ask(widget, :size)]

p ask(widget, :area)
Widget.include(Sized)
p [ask(widget, :area), ask(gadget, :area)]

Widget.define_method(:weight) { 3 }
Widget.alias_method(:mass, :weight)
p [ask(widget, :weight), ask(widget, :mass)]

shiny = Widget.new
p [ask(shiny, :shine), ask(widget, :shine)]
def shiny.shine
end
p [ask(shiny, :shine), ask(widget, :shine)]

module Glowing
  def glow
  end
end
lit = Widget.new
p ask(lit, :glow)
lit.extend(Glowing)
p [ask(lit, :glow), ask(widget, :glow)]

p ask(widget, :everywhere)
class Object
  def everywhere
  end
end
p [ask(widget, :everywhere), ask(gadget, :everywhere)]

class Haunted
  def respond_to_missing?(name, include_private)
    @asked = (@asked || 0) + 1
    name == :ghost && @asked.odd?
  end
end
haunted = Haunted.new
p ask_three_times(haunted, :ghost)
p ask_three_times(haunted, :phantom)

p [widget.send(:respond_to?, :weight), widget.send(:respond_to?, :weight)]

seen = []
trace = TracePoint.new(:c_call) { |point| seen << point.method_id if point.method_id == :respond_to? }
trace.enable { ask(widget, :weight) }
p seen

plain = Object.new
p ask_three_times(plain, :everywhere)

answers = []
40.times do
  answers << [widget.respond_to?(:weight), gadget.respond_to?(:shine), widget.respond_to?(:area, true)]
  answers << [widget.respond_to?(*[:weight]), widget.respond_to?(:weight) { }, 3.respond_to?(:+)]
  answers << [widget.respond_to?(:weight, all: true), widget.respond_to?("weight")]
  answers << [shiny.respond_to?(:shine), widget.__send__(:respond_to?, :weight)]
end
p answers.uniq

Widget.define_method(:height) { 2 }
p 40.times.map { widget.respond_to?(:height) }.uniq

Warning[:experimental] = false
carried = Widget.new
port = Ractor::Port.new
port.send(carried, move: true)
port.receive
begin
  40.times { carried.respond_to?(:weight) }
rescue => error
  p error.class
end

module Shrinking
  refine Widget do
    def tiny
    end
  end
end
using Shrinking
p 40.times.map { widget.respond_to?(:weight) }.uniq
