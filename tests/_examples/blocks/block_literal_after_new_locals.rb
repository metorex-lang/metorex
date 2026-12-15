def run
  pass = 0
  seen = []
  while pass < 3
    [pass].each { |value| seen << value }
    later = pass
    latest = later
    pass += 1
  end
  [seen, later, latest]
end

p run
