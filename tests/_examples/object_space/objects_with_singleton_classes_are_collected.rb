class Report
  def self.hooks = @hooks ||= Hooks.new(self)
end

class Hooks
  def initialize(owner)
    @owner = owner
  end
end

def make_report_with_hooks
  report = Report.new
  report.singleton_class.instance_variable_set(:@hooks, Hooks.new(report.singleton_class))
  report.instance_variable_set(:@title, "quarterly")
  nil
end

# The singleton class answering a class method of Report is given a singleton
# class of its own.
def make_report_answering_a_class_method
  Report.new.singleton_class.hooks
  nil
end

def make_report_whose_singleton_class_has_one
  Report.new.singleton_class.singleton_class
  nil
end

kept = Report.new
kept.singleton_class
make_report_with_hooks
make_report_answering_a_class_method
make_report_whose_singleton_class_has_one
GC.start
p ObjectSpace.each_object(Report).count
p ObjectSpace.each_object(Hooks).count
p kept.singleton_class.attached_object.equal?(kept)
