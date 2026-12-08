ruling(Expected, Seen, forward, clear) :- Expected =:= Seen.
ruling(Expected, Seen, forward, out_of_order) :- Expected =\= Seen.
ruling(_, _, reverse, wrong_direction).
ruling(1, 0, launch, release).
