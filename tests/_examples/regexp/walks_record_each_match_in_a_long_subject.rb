# A `gsub` or `scan` with a block records each match as `$~` while it walks a
# long subject, and a match the block makes in other text in between leaves
# the walk's own matches as they were.
subject = "%23" * 5_000 + "x"
offsets = []
replaced = subject.gsub(/%([0-9a-f]{2})/i) do
  offsets << $~.begin(0)
  $1.to_i(16).chr
end
p replaced.length, replaced[0, 6], offsets.length, offsets.last, $~.begin(0)

nested = []
answer = ("ab," * 2_000).gsub(/(a)(b)/) do
  swapped = $2 + $1
  outer = $~.begin(0)
  inner = "zzz".gsub(/z/) { $~.begin(0).to_s }
  nested << [outer, inner, $~.begin(0)] if nested.length < 2
  swapped
end
p answer[0, 9], nested, $~.begin(0), $~.pre_match.length

found = []
("k=v;" * 3_000).scan(/(\w)=(\w)/) do |key, value|
  found << [key, value, $~.begin(0)] if found.length < 2
  "skip".match(/k/)
end
p found, $~.begin(0)
