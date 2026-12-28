names = {}
2_000.times { |index| names["glyph#{index}".b.to_sym] = index }
p [names.size, names[:glyph1999], names["glyph7".b.to_sym], names.key?(:glyph2000)]
p ["glyph7".b.to_sym.encoding, "glyph7".b.to_sym.equal?(:glyph7)]
p [names.delete("glyph5".b.to_sym), names.key?(:glyph5), names.fetch(:glyph6), names.keys.first.encoding]
latin = "caf\xE9".dup.force_encoding("ISO-8859-1").to_sym
accents = { latin => 1, cafe: 2 }
p [accents[latin], accents[:cafe], accents.keys.map(&:encoding)]
