import scala.scalajs.js
import scala.scalajs.js.annotation.JSExportTopLevel

object Director {
  @JSExportTopLevel("pickHighlight")
  def pick(times: js.Array[Double], notes: js.Array[String], duration: Double): js.Array[Double] = {
    var best = -1
    var bestScore = -1
    for (i <- 0 until notes.length) {
      val note = notes(i)
      val t = times(i)
      val nextChange = (i+1 until notes.length).find(j => notes(j).contains("takes the lead"))
      val holdsLead = nextChange.forall(j => times(j) - t >= 3000)
      val afterStop = (0 until i).exists(j => notes(j).contains("Rejoined") && t - times(j) < 4500)
      val score = if (note.contains("takes the lead") && holdsLead) 80 + (if (afterStop) 20 else 0)
                  else if (note.contains("Rejoined")) 60
                  else if (note.contains("Wets fitted")) 45
                  else if (note.contains("Finish")) 30 else 0
      if (score > bestScore) { best = i; bestScore = score }
    }
    if (best < 0) js.Array(0.0, duration.min(7000), -1.0)
    else js.Array((times(best)-3500).max(0), (times(best)+3000).min(duration), best.toDouble)
  }
}
object Boot { def main(args: Array[String]): Unit = () }
