# A cursor over a string that matches patterns at the place it has reached,
# which is how a hand-written parser reads its input.
class StringScanner
  Error = Class.new(StandardError)
  Version = "3.1.6"

  # Neither this nor `string=` calls a method a subclass may override, as
  # MRI's C code calls none.
  def initialize(string, fixed_anchor: false)
    @string = scanned_text(string)
    @position = 0
    @inside = 0
    forget_match
    @fixed_anchor = fixed_anchor
  end

  def string
    @string
  end

  def string=(text)
    @string = scanned_text(text)
    @position = 0
    @inside = 0
    forget_match
    text
  end

  private :initialize

  # A String subclass is copied into a plain String, which is what every
  # piece the scanner hands back is.
  private def scanned_text(text)
    converted = text.is_a?(String) ? text : text.to_str
    converted.instance_of?(String) ? converted : converted + ""
  end

  def fixed_anchor?
    @fixed_anchor ? true : false
  end

  def concat(text)
    unless text.is_a?(String)
      unless text.respond_to?(:to_str)
        raise TypeError, "no implicit conversion of #{text.class} into String"
      end
      text = text.to_str
    end
    @string << text
    self
  end

  def <<(text)
    concat(text)
  end

  # ── Where the cursor stands ──────────────────────────────────────────────

  # The cursor is reported in bytes, so a multi-byte character counts for
  # every byte it is made of.
  # The byte offset reached. It may stand inside a character, after
  # `pos=` or a byte read, which `@inside` counts the bytes of.
  def pos
    return @position + @inside if @string.ascii_only?
    @string[0, @position].bytesize + @inside
  end

  def pointer
    pos
  end

  def pos=(offset)
    counted = @string.bytesize
    landing = offset < 0 ? offset + counted : offset
    if landing < 0 || landing > counted
      raise RangeError, "index out of range"
    end
    if @string.ascii_only?
      @position = landing
      @inside = 0
      return offset
    end
    @position = characters_before landing
    @inside = landing - @string[0, @position].bytesize
    offset
  end

  # The number of whole characters standing before a byte offset.
  def characters_before(counted)
    at = @string.byteslice(0, counted).length
    # A character the offset falls inside of is not one before it.
    at -= 1 while at > 0 && @string[0, at].bytesize > counted
    at
  end
  private :characters_before

  def pointer=(offset)
    self.pos = offset
  end

  def charpos
    return @string.byteslice(0, pos).length if @inside > 0
    @string[0, @position].length
  end

  def reset
    @position = 0
    @inside = 0
    forget_match
    self
  end

  def terminate
    @position = @string.length
    @inside = 0
    forget_match
    self
  end

  def clear
    terminate
  end

  def rest
    return @string.byteslice(pos..) || "" if @inside > 0
    @string[@position..-1] || ""
  end

  def rest?
    !eos?
  end

  def rest_size
    rest.bytesize
  end

  def restsize
    rest_size
  end

  def eos?
    pos >= @string.bytesize
  end

  def empty?
    eos?
  end

  def beginning_of_line?
    return true if @position == 0
    return false if @position > @string.length
    @string[@position - 1] == "\n"
  end

  def bol?
    beginning_of_line?
  end

  # ── Matching ─────────────────────────────────────────────────────────────

  # How many of the Strings a scanner was given as patterns it keeps the
  # Regexp of.
  STRING_PATTERNS_KEPT = 32
  private_constant :STRING_PATTERNS_KEPT

  # The pattern a call was given, as a Regexp. A String stands for itself
  # rather than for what it would mean as a pattern.
  def as_pattern(pattern)
    return pattern if pattern.is_a?(Regexp)
    if pattern.is_a?(String)
      built = (@string_patterns ||= {})
      built.clear if built.size >= STRING_PATTERNS_KEPT
      return built[pattern] ||= Regexp.new(Regexp.escape(pattern))
    end
    raise TypeError, "wrong argument type #{pattern.class} (expected Regexp)"
  end
  private :as_pattern

  def forget_match
    @match = nil
    @spans = nil
    @match_start = nil
    @match_text = nil
    @previous = nil
  end
  private :forget_match

  # The groups of the last match. A match found from spans is made into one
  # only when a group is read.
  def current_match
    @match || (@spans && (@match = MatchSpans.new(@string, @spans, @scanned_with)))
  end
  private :current_match

  # Match the pattern against what is left. `anchored` requires the match to
  # begin where the cursor stands.
  # The pattern a searching call was given. Unlike the ones that match where
  # the cursor stands, these take a Regexp and nothing else.
  # A String is searched for as the text it holds, as strscan 3.1 does.
  def as_searched_pattern(pattern)
    as_pattern(pattern)
  end
  private :as_searched_pattern

  def attempt(pattern, anchored)
    compiled = if pattern.is_a?(Regexp)
      pattern
    else
      anchored ? as_pattern(pattern) : as_searched_pattern(pattern)
    end
    # A scanner asked for fixed anchors reads `^` and `\A` against the whole
    # string, so the match runs over it from where the scan stands rather
    # than over the rest as a string of its own.
    if @fixed_anchor
      found = compiled.match(@string, @position)
      if found.nil? || (anchored && found.begin(0) != @position)
        @match = nil
        @spans = nil
        @match_start = nil
        @match_text = nil
        return nil
      end
      @match = found
      @spans = nil
      @match_start = found.begin(0)
      @match_text = found[0]
      return found
    end
    spans = compiled.__scan_spans__(@string, @position, anchored)
    unless spans == false
      if spans.nil?
        @match = nil
        @spans = nil
        @match_start = nil
        @match_text = nil
        return nil
      end
      @match = nil
      @spans = spans
      @scanned_with = compiled
      @match_start = spans[0]
      @match_text = @string[@match_start, spans[1] - @match_start]
      return spans
    end
    remaining = rest
    found = compiled.match(remaining)
    if found.nil? || (anchored && found.begin(0) != 0)
      @match = nil
      @spans = nil
      @match_start = nil
      @match_text = nil
      return nil
    end
    @match = found
    @spans = nil
    @match_start = @position + found.begin(0)
    @match_text = found[0]
    found
  end
  private :attempt

  # The groups of a match, each read out of the scanned string when it is
  # asked for, which spares copying what is left of the string to match it.
  class MatchSpans
    # `spans` holds the start and end of each group one after the other, as
    # `Regexp#__scan_spans__` answers them for `pattern`.
    def initialize(string, spans, pattern)
      @string = string
      @spans = spans
      @pattern = pattern
    end

    def [](index)
      if index.is_a?(String) || index.is_a?(Symbol)
        name = index.to_s
        unless names.include?(name)
          raise IndexError, "undefined group name reference: #{name}"
        end
        return named(name)
      end
      number = Integer.try_convert(index)
      if number.nil?
        raise TypeError, "no implicit conversion from nil to integer" if index.nil?
        raise TypeError, "no implicit conversion of #{index.class} into Integer"
      end
      start = @spans[number * 2]
      start && @string[start, @spans[number * 2 + 1] - start]
    end

    def captures
      (1...@spans.size / 2).map { |index| self[index] }
    end

    def named_captures
      names.compact.uniq.to_h { |name| [name, named(name)] }
    end

    private

    def names
      @names ||= @pattern.__scan_names__
    end

    # A name may be written on more than one group, and the last one that
    # matched is the one it stands for.
    def named(name)
      found = nil
      names.each_with_index do |held, index|
        found = self[index] if held == name && @spans[index * 2]
      end
      found
    end
  end
  private_constant :MatchSpans

  def scan(pattern)
    found = attempt(pattern, true)
    return nil if found.nil?
    @previous = @position
    @position = @position + @match_text.length
    @inside = 0
    @match_text
  end

  def check(pattern)
    found = attempt(pattern, true)
    found.nil? ? nil : @match_text
  end

  def match?(pattern)
    found = attempt(pattern, true)
    found.nil? ? nil : @match_text.bytesize
  end

  def skip(pattern)
    found = attempt(pattern, true)
    return nil if found.nil?
    @previous = @position
    @position = @position + @match_text.length
    @inside = 0
    @match_text.bytesize
  end

  def scan_until(pattern)
    found = attempt(pattern, false)
    return nil if found.nil?
    @previous = @position
    taken = @string[@position, @match_start + @match_text.length - @position]
    @position = @match_start + @match_text.length
    @inside = 0
    taken
  end

  def check_until(pattern)
    found = attempt(pattern, false)
    return nil if found.nil?
    @string[@position, @match_start + @match_text.length - @position]
  end

  def skip_until(pattern)
    taken = scan_until(pattern)
    taken.nil? ? nil : taken.bytesize
  end

  def exist?(pattern)
    found = attempt(pattern, false)
    return nil if found.nil?
    @string[@position, @match_start + @match_text.length - @position].bytesize
  end

  def search_full(pattern, advance, return_string)
    found = attempt(pattern, false)
    return nil if found.nil?
    reach = @match_start + @match_text.length - @position
    taken = @string[@position, reach]
    if advance
      @previous = @position
      @position = @position + reach
      @inside = 0
    end
    return_string ? taken : taken.bytesize
  end

  def scan_full(pattern, advance, return_string)
    found = attempt(pattern, true)
    return nil if found.nil?
    reach = @match_text.length
    taken = @match_text
    if advance
      @previous = @position
      @position = @position + reach
      @inside = 0
    end
    return_string ? taken : taken.bytesize
  end

  def unscan
    raise Error, "unscan failed: previous match record not exist" if @previous.nil?
    @position = @previous
    @inside = 0
    forget_match
    self
  end

  # ── What the last match found ────────────────────────────────────────────

  def matched
    @match_text
  end

  def matched?
    !current_match.nil?
  end

  def matched_size
    @match_text.nil? ? nil : @match_text.bytesize
  end

  def pre_match
    return nil if current_match.nil?
    @string[0, @match_start]
  end

  def post_match
    return nil if current_match.nil?
    @string[@match_start + @match_text.length..-1] || ""
  end

  def [](index)
    if index.is_a?(Range)
      raise TypeError, "no implicit conversion of Range into Integer"
    end
    return nil if current_match.nil?
    current_match[index]
  end

  def captures
    return nil if current_match.nil?
    current_match.captures
  end

  def named_captures
    return {} if current_match.nil?
    current_match.named_captures
  end

  def values_at(*indexes)
    return nil if current_match.nil?
    indexes.map { |index| current_match[index] }
  end

  def size
    return nil if current_match.nil?
    current_match.captures.length + 1
  end

  # ── Reading a piece at a time ────────────────────────────────────────────

  # How many of the stored characters spell one character in the encoding the
  # string is tagged with. A string tagged with an encoding metorex does not
  # read holds one character per byte, so the lead byte says how many of them
  # belong together.
  def character_width(at)
    lead = @string.getbyte at
    case @string.encoding.name
    when "EUC-JP"
      return 3 if lead == 0x8f
      return 2 if lead == 0x8e || (lead >= 0xa1 && lead <= 0xfe)
      1
    when "Shift_JIS", "Windows-31J"
      return 2 if (lead >= 0x81 && lead <= 0x9f) || (lead >= 0xe0 && lead <= 0xfc)
      1
    else
      1
    end
  end
  private :character_width

  def getch
    return nil if eos?
    @previous = @position
    width = character_width @position
    letter = @string[@position, width]
    @match_start = @position
    @match_text = letter
    @match = letter.match(/\A./m)
    @spans = nil
    @position = @position + width
    @inside = 0
    letter
  end

  # One byte, which may be a part of a character.
  def get_byte
    return nil if eos?
    at = pos
    @previous = @position
    @match_start = @position
    @match_text = @string.byteslice(at, 1)
    @match = @match_text.b.match(/\A./mn)
    @spans = nil
    self.pos = at + 1
    @match_text
  end

  def scan_byte
    taken = get_byte
    taken.nil? ? nil : taken.getbyte(0)
  end

  # The next `length` bytes, which may end inside a character.
  def peek(length)
    raise ArgumentError, "negative string size (or size too big)" if length < 0
    if length > 9223372036854775807
      raise RangeError, "bignum too big to convert into 'long'"
    end
    @string.byteslice(pos, length) || ""
  end

  def peep(length)
    peek(length)
  end

  def peek_byte
    return nil if eos?
    @string.getbyte(pos)
  end

  # The number a scanner reads off the front, with an optional sign and an
  # optional base marker.
  def scan_integer(base: 10)
    unless base == 10 || base == 16
      raise ArgumentError, "Unsupported integer base: #{base.inspect}, expected 10 or 16"
    end
    pattern = base == 16 ? /\A[+-]?(0[xX])?\h+/ : /\A[+-]?\d+/
    found = scan(pattern)
    return nil if found.nil?
    base == 16 ? found.gsub(/0[xX]/, "").to_i(16) : found.to_i
  end

  def inspect
    return "#<StringScanner fin>" if eos?
    written = "#<StringScanner #{@position}/#{@string.length}"
    unless @position == 0
      before = @string[0, @position]
      before = before[before.length - 5, 5] if before.length > 5
      written += " #{trimmed(before, true)}"
    end
    "#{written} @ #{trimmed(rest, false)}>"
  end

  # A window on the string, written out with an ellipsis where it was cut.
  def trimmed(text, at_start)
    return text.inspect if text.length <= 5
    if at_start
      "...#{text[text.length - 5, 5]}".inspect
    else
      "#{text[0, 5]}...".inspect
    end
  end
  private :trimmed

  def must_C_version
    self
  end

  def self.must_C_version
    self
  end
end

# Raised when a scanner is asked to undo a scan it never made.
ScanError = StringScanner::Error
