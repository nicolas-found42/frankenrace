package race

object Director {
  def pickHighlight(times: Array[Double], notes: Array[String], duration: Double): Array[Double] = {
    var best = -1
    var bestScore = -1
    var i = 0
    while (i < notes.length) {
      val note = notes(i)
      val t = times(i)
      var holdsLead = true
      var j = i + 1
      while (j < notes.length && holdsLead) {
        if (notes(j).contains("takes the lead")) {
          holdsLead = (times(j) - t) >= 3000.0
          j = notes.length
        } else {
          j += 1
        }
      }
      var afterStop = false
      var k = 0
      while (k < i && !afterStop) {
        if (notes(k).contains("Rejoined") && (t - times(k)) < 4500.0) {
          afterStop = true
        }
        k += 1
      }
      val score =
        if (note.contains("takes the lead") && holdsLead) 80 + (if (afterStop) 20 else 0)
        else if (note.contains("Rejoined")) 60
        else if (note.contains("Wets fitted")) 45
        else if (note.contains("Finish")) 30
        else 0
      if (score > bestScore) {
        best = i
        bestScore = score
      }
      i += 1
    }
    if (best < 0) Array(0.0, math.min(duration, 7000.0), -1.0)
    else Array(math.max(times(best) - 3500.0, 0.0), math.min(times(best) + 3000.0, duration), best.toDouble)
  }
}
