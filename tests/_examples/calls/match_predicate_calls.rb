class Segmenter
  BREAK_RE = /[ \u{A}-\u{D}\u{85}\u{2028}\u{2029}\t\u{200B}\u{00AD}\u{00A0}-]/

  def breaks?(glyph)
    BREAK_RE.match?(glyph)
  end
end

segmenter = Segmenter.new
glyphs = ["a", " ", "b", "-", "\u00A0", "c"]
breaks = 0
1000.times { |turn| breaks += 1 if segmenter.breaks?(glyphs[turn % glyphs.size]) }
puts breaks
puts segmenter.breaks?("x")
puts(/b/.match?("abc", 2))
puts(/b/.match?("abc", 1))
puts(/b/.match?(:abc))
puts(/b/.match?(nil))
puts(/b/.match?("abc".encode("EUC-JP")))
puts(/(?<pair>a\g<pair>?b)/.match?("xaabb"))
puts(/(a)(b)\2/.match?("abb"))
