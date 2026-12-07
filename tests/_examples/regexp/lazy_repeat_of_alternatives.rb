# A lazy repetition of alternatives whose first reads one character tries
# what follows it at each place the first alternative reaches, then the
# other alternatives from the furthest place back.
segment = /\A(?:[a-z]|%\h\h)*?x\z/
p segment.match?("ab%41x")
p segment.match?("%41%42x")
p segment.match?("ab%4x")

# The fewest turns it may take come before anything that follows.
p(/(?:[a-z]|\d){2,}?/.match("abc")[0])
p(/(?:[a-z]|\d){2,}?/.match("a1c")[0])
p(/(?:[a-z]|\d){2,}?/.match("a"))

# The most turns it may take stop it where they run out.
p(/\A(?:[a-z]|\d){1,2}?z/.match("abz")[0])
p(/\A(?:[a-z]|\d){1,2}?z/.match("abcz"))
p(/\A(?:[a-z]|\d\d){1,2}?z/.match("a12z")[0])
p(/\A(?:[a-z]|\d\d){0,1}?z/.match("12z")[0])

# Groups inside the alternatives take what the turn that matched read.
p(/\A(?:[a-z]|%(\h\h))*?x\z/.match("a%41bx")[1])
p(/\A(?<name>(?:[a-z]|%\h\h)*?)\/(?<rest>(?:[a-z]|%\h\h)*?)\z/.match("ab%2F/cd").named_captures)

# A subject that fails after many places is given up on in time with the
# subject's length, as the places it already failed from are skipped.
template = /\A(?:|(?<a>(?:[\/a-z\-]|%\h\h)*?)?)\/(?:|(?<b>(?:[a-z\-]|%\h\h)*?)?)-(?:|(?<c>(?:[\/a-z\-]|%\h\h)*?)?)\z/
p template.match(("/b-" * 4000) + " ")
p template.match(("/b-" * 4000) + "x")[:b]
p template.match(("/b-" * 4000) + "x")[:c].size
