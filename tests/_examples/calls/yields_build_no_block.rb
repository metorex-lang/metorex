class Counter
  def each_up_to(limit)
    index = 0
    while index < limit
      yield index
      index += 1
    end
    limit
  end
end

total = 0
counted = Counter.new.each_up_to(1000) { |index| total += index }
$stdout.syswrite("#{counted} #{total}\n")
