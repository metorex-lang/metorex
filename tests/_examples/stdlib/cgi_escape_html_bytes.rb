require "cgi/escape"

class Markup < String
end

plain = "no markup here".freeze
escaped = CGI.escapeHTML(plain)
p [escaped, escaped.equal?(plain), escaped.frozen?]

p CGI.escapeHTML("caf\u00e9 <b>&amp;</b> 'q' \"d\"")
broken = "a\xFF<b>".dup.force_encoding("UTF-8")
p [CGI.escapeHTML(broken).bytes, CGI.escapeHTML(broken).encoding, CGI.escapeHTML(broken).valid_encoding?]
sjis = "\x83\x41<".dup.force_encoding("Shift_JIS")
p [CGI.escapeHTML(sjis).bytes, CGI.escapeHTML(sjis).encoding]
p [CGI.escapeHTML("<\xFF>".b), CGI.escapeHTML("<\xFF>".b).encoding]
p [CGI.escapeHTML(Markup.new("<i>")), CGI.escapeHTML(Markup.new("<i>")).class]
p CGI.escapeHTML("")
