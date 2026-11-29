def options(key, scope: "errors", **)
  { key:, scope:, ** }
end

def spread_first(**)
  { **, last: true }
end

def listed(*)
  [:first, *]
end

p options(:min, count: 2)
p options(:max)
p spread_first(a: 1)
p listed(1, 2)
