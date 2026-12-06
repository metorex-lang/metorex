# The regexps addressable builds for URI templates whose expressions take
# reserved characters, matched against long subjects that each expression
# could take most of, ending in each character a template might stop on.
reserved = '(?:[\:\/\?\#\[\]\@\!\$\&\'\(\)\*\+\,\;\=a-zA-Z0-9\-\.\_\~]|[^\x00-\x7F]|%[a-fA-F0-9][a-fA-F0-9])*?'
unreserved = '(?:[a-zA-Z0-9\-\.\_\~]|[^\x00-\x7F]|%[a-fA-F0-9][a-fA-F0-9])*?'

patterns = {
  "{+a}/{b}-{+c}" => [
    Regexp.new("\\A(?:|(?<a>#{reserved})?)/(?:|(?<b>#{unreserved})?)\\-(?:|(?<c>#{reserved})?)\\z"),
    ("/b-" * 3_200) + " "
  ],
  "{+a}/{b,c}/{+d}" => [
    Regexp.new("\\A(?:|(?<a>#{reserved})?)/(?:|(?<b>(?:#{unreserved}(?=,))??),?(?<c>#{unreserved})?)/(?:|(?<d>#{reserved})?)\\z"),
    ("/b," * 2_400) + " "
  ],
  "{+base}\#{a}" => [
    Regexp.new("\\A(?:|(?<base>#{reserved})?)(?:\\#|%23)(?:|(?<a>#{unreserved})?)\\z"),
    ("%23" * 5_000) + " "
  ]
}

endings = ["", "/", "?", "#", ":", ",", ".", "=", "&", ";", "-", "%"]
patterns.each do |name, (pattern, payload)|
  subjects = [payload] + endings.map { |ending| payload.sub(/ \z/, "") + ending }
  found = subjects.map do |subject|
    matched = pattern.match(subject)
    matched ? matched.captures.map { |capture| capture&.length } : nil
  end
  puts name
  p found
end
