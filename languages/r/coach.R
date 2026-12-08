# Values at ranks k, including ties, using the empirical distribution.
rank_value <- function(x, k) {
  result <- 0
  for (i in 1:length(x)) {
    below <- 0
    at_or_below <- 0
    for (j in 1:length(x)) {
      if (x[j] < x[i]) { below <- below + 1 }
      if (x[j] <= x[i]) { at_or_below <- at_or_below + 1 }
    }
    if (below < k && at_or_below >= k) { result <- x[i] }
  }
  result
}
middle <- function(x) {
  n <- length(x)
  (rank_value(x, floor((n+1)/2)) + rank_value(x, floor((n+2)/2))) / 2
}
consistency <- function(x) {
  n <- length(x)
  if (n < 2) { c(n, 0, 0) } else {
    m <- middle(x)
    spread <- middle(abs(x-m))
    c(n, m, spread)
  }
}
