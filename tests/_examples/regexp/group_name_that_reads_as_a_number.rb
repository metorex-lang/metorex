pattern = Regexp.new("/(?<.42>[^/]*)(?<a>x)?")
p pattern.named_captures
found = pattern.match("/a")
p found[".42"]
p found.named_captures
