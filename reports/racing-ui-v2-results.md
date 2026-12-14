# Frankenrace interface review · December 14, 2026

The build at `e406cf1` earned **80.89 points across 98 scored criteria**. Of the 100 criteria, **69** met the 0.80 minimum, **29** fell short and **2** remain open. Only 56 earned the full point. Neither the individual minimums nor the perfect-score goal have been met. The overall grade stays open.

Read the [100 questions and scoring rules](racing-ui-rubric.md), [scores by pass](racing-ui-v2-grades.csv), [raw still probabilities](racing-ui-v2-stills.csv), [review evidence](racing-ui-v2-review.csv) and [individual simulated answers](racing-ui-v2-trials.csv). The original [v1 comparison](racing-ui-research.md) uses different questions.

| Area | Points earned | Met target | Below target | Open |
| --- | ---: | ---: | --- | --- |
| 01–20 · Identity and composition | 15.90 | 13 | 04, 05, 06, 11, 15, 16, 20 | — |
| 21–40 · Driving HUD | 15.33 | 13 | 25, 29, 34–38 | — |
| 41–55 · Menu | 12.36 | 9 | 43, 46, 49, 50, 52, 55 | — |
| 56–65 · Motion | 9.50 | 9 | 59 | — |
| 66–75 · Events | 10.00 | 10 | — | — |
| 76–80 · Race presentation | 5.00 | 5 | — | — |
| 81–85 · Sound | 4.00 | 3 | 82, 84 | — |
| 86–95 · Simulated player tasks | 7.30 | 6 | 91, 94, 95 | 88 |
| 96–100 · Comparisons | 1.50 | 1 | 96–98 | 99 |

## What changed during testing

The fixed ten-screen sample went from 42.30/55 to **43.59/55**. The nine successive scores were 42.76, 42.60, 41.96, 43.49, 42.64, 43.36, 43.03, 43.48 and 43.59. The ten screens cover three race views and seven menu or setup views. The remaining 45 criteria use separate evidence on the last build. Blank cells for earlier passes mean those reviews are incomplete.

The revised HUD gives rank and lap separate number plates. A rev arc, fixed-width speed digits and a shift alert replace the small horizontal gauge. A gain or loss is measured at the same gate on the fastest previous lap. The car preview now has a common power-to-weight scale for all four entrants on larger displays. During playtesting, selecting a rival in a solo Lab session initially changed the text while leaving the BMW in view. After the fix the blue Subaru appears at frame 35 and the BMW returns by 39. A regression test exercises all four slots and checks the Lab vehicle afterward.

## Five simulated players

Each profile supplied a different task priority to the same Jev model. These are correlated predictions from one system. There were no human participants. The agent provided the choices and executed the common route through the headless game. The profiles selected controls from screen images. They did not independently operate five running clients.

| Profile | Expected behavior | Observation on the final run |
| --- | --- | --- |
| Mina · first race | Looks for a direct route to the grid | Chose Race and Start Grand Prix. Missed the four-way menu match. |
| Rui · time trials | Looks for signed splits and unnecessary distractions | Read the loss of 2.17 seconds. Chose our unobstructed road in both image orders. |
| Liv · garage | Wants mechanical detail and visible confirmation | Selected the front spring increase and read 105%. Matched the menu with the strongest confidence of the five. |
| Noah · couch | Relies on broad shapes and large numbers | Read fourth place and identified tire wear. Viewing distance was simulated through the prompt. |
| Sam · arcade | Prioritizes rhythm, color and race drama | Predicted anticipation and a rewarding win from frame sequences. No audio was sent to Jev. |

All five profiles found the race and tuning paths, picked the faster instrument sequence, identified the gate violation and recognized the tire warning. The simulated task choices converged on the same path. Pointer clicks and key commands exercised it once in the recorded run. Timed perception and simultaneous driving have weaker evidence. Criteria 91, 94 and 95 receive half credit because the test used sampled frames, an untimed position read and auto-drive respectively. Criteria 89 and 90 record only the simulated yes/no predictions.

For 86 and 87, title regions were masked and four choices shuffled with seed 3912. The HUD match succeeded five times and the menu match four times. For 88 the initial impression test offered answer options. A stateless choice request cannot supply unprompted recall after ten minutes, so that row stays blank.

## Comparison and measurement limits

Each comparison used five profiles, randomized placement and a second trial with the pair reversed. A vote for Frankenrace or an explicit tie earns one. The two orders are retained as separate cases. Matching was approximate. Source aspect ratios, vehicle models, art direction and camera distances differ.

| Criterion | Pair | Result for Frankenrace |
| --- | --- | --- |
| 96 · Visual identity | Frame 300 and [New Star GP](https://store.steampowered.com/app/2217580/New_Star_GP/) screenshot 00 | 0/10 in a chase view with traffic |
| 97 · Instrument detail | Frame 299 and [The Crew Motorfest](https://store.steampowered.com/app/2698940/The_Crew_Motorfest/) screenshot 00 | 5/10. All ten answers chose the lower image. The result reflects position bias and gives no reliable preference. |
| 98 · Garage | Still 05 and Motorfest screenshot 04 | 0/10 despite the improved lighting, larger preview and entrant comparison |
| 99 · Menu transition | New Star GP launch trailer | Open. The trailer edits between customization views. It cannot establish equivalent transition timing. |
| 100 · Road clarity | Event at 67.15 s and Motorfest screenshot 00 | 10/10. Both chase views have no rival visible ahead. |

The clearest remaining design gaps are a weak focal point and a garage that still loses every comparison. A useful next experiment would separate the 3D reveal from the catalog list and measure whether the model name, chosen vehicle and primary action become easier to associate. For the instruments, compare equal-size isolated crops with randomized left/right placement in addition to the original complete frames.

The six still controls pair a HUD and a menu from RaceRoom, New Star GP and Horizon Chase Turbo. They scored 38.42/55 collectively. Criterion 36 gave all three control HUDs only 0.5 and all three Frankenrace HUDs zero despite the visible outlines in the chase views. The 04 tuning screen and 06 grid screen were byte-identical after preprocessing on passes 8 and 9. Their scores moved by +0.5 and −1.5 points. Small changes can be model variation. No threshold adjustments or score overrides were applied.

The fixed sample includes countdown and early race views. The separate timing diagnostic at 67.15, 97.07 and 104.78 seconds scored 1.00 for the reference time and 0.67 for the sign. Those frames do not replace the fixed sample. All five profiles read the loss correctly in the last frame.

## Reproducing the review

Run the [capture and grading commands](racing-ui-rubric.md#running-a-review) on the recorded revision. The sequence saves 1,010 zero-based frames at 30 fps, a telemetry CSV, event stills and offline mono float audio at 48 kHz. Use frame number divided by 30 for video time. Named event stills use simulation time. The review skips stretches of the race at frames 540 and 598 and switches to a separate exhibition at 952. The exhibition pits the player against three slower cars to exercise the victory cue. The early personal best, tire wear and gate denial are staged. The later overtakes, personal best, gate splits and classifications come from the simulation.

The review examined frame sequences and telemetry. Audio checks used the mixed waveform and frequency measurements. Confirmation and cancellation have opposite pitch contours. The warning pulses at frames 400 and 405 are measurable above the engine near 8,186 rpm. Independent audibility remains unverified. The headless harness rebuilds the view tree and does not establish persistent keyboard focus or real-time performance on a particular display.

The final set used 10 still decisions and 115 simulated choices with `typesafe/jev-1.14-20261014` through OpenRouter. Reported usage was 421,007 input tokens and 11,930 output tokens. Across the 588 distinct saved responses including diagnostics, probes and prior passes, reported usage was 2,049,519 input tokens and 93,190 output tokens. No reference images or credentials are stored in the report.

To audit the arithmetic offline, run `python3 reports/test_racing_ui_grade.py`. The raw still CSV preserves Noul values by image. The review CSV contains the remaining judgments. Use the recorded sheet only with the corresponding capture set. Start a fresh sheet for any new build.
