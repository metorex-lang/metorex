payload = [2024, 5, 17, 9, 30]

(
  year,
  month,
  day,
  hour,
  minute,
) = payload
p [year, month, day, hour, minute]

(first, second,) = [:a, :b, :c]
p [first, second]

(
  head,
  *rest
) = [1, 2, 3]
p [head, rest]
