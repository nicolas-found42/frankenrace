return function(water, blocked, previous)
  if blocked then return 2 end
  if water >= 0.83 then return 1 end
  if previous == 1 and water >= 0.73 then return 1 end
  return 0
end
