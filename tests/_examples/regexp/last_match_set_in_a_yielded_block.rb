# A block run by another method sets `$~` and `$_` in the method it was
# written in, and leaves the running method's own as they were.
def yielder
  "inner" =~ /inn/
  yield
  p $~ && $~[0]
end

def yielder_without_a_match
  yield
  p $~
end

def writer
  yielder_without_a_match { "abc" =~ /b/ }
  p $~[0]
  yielder { "xyz" =~ /y/ }
  p $~[0]
  yielder_without_a_match { $_ = "line" }
  p $_
  yielder_without_a_match { "none" =~ /q/ }
  p $~
end

writer
p $~
