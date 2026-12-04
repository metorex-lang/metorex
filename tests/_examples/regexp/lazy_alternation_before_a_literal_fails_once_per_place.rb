# A lazy repetition of alternatives that can each read the literal after it
# fails once at each place in a long subject, rather than once for each way
# of reaching that place, so a match found past many failed places is found.
pattern = /\A(?:|(?<a>(?:[\:\/\?\#\[\]\@\!\$\&\'\(\)\*\+\,\;\=a-zA-Z0-9\-\.\_\~]|[^\x00-\x7F]|%[a-fA-F0-9][a-fA-F0-9])*?)?)(?:\#|%23)(?:|(?<b>(?:[a-zA-Z0-9\-\.\_\~]|[^\x00-\x7F]|%[a-fA-F0-9][a-fA-F0-9])*?)?)\z/
p pattern.match("#" + ("%23" * 8000) + "/")
found = pattern.match(("%23" * 8000) + "/#y")
p found[:a].length, found[:b]
p pattern.match("x%23y").named_captures
