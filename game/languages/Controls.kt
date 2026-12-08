package race

// Independent steering and pedal pointers can remain down together.
fun steering(left: Double, right: Double, old: Double, dt: Double): Double {
    val target = when { right-left > 1 -> 1.0; right-left < -1 -> -1.0; else -> right-left }
    val limit = (if (target == 0.0) 22.0 else 18.0) * dt
    val diff = target - old
    return old + when { diff > limit -> limit; diff < -limit -> -limit; else -> diff }
}

fun pedals(touches: Int, keyboard: Int): Int = (touches or keyboard) and 7
