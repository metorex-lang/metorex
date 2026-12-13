def take
  yield
end

seen = []
4.times do |pass|
  total = 0
  seen << take { pass }
  seen << take { pass * 10 }
  take { total += pass }
  take { total += 100 }
  seen << total
end
p seen

kept = []
3.times do |pass|
  take { kept << pass }
  take { kept << -pass }
end
p kept
