# Frankenrace racing interface rubric · v2

A perfect result means **100 of 100**. Each criterion is worth one point. The design target is at least 0.80 **on every criterion**. A high average cannot cancel a miss. Missing evidence keeps the total open.

The [question file](racing-ui-rubric.json) is the source of the exact wording below. [Original scores](racing-ui-grades.csv) belong to [v1](racing-ui-rubric-v1.json). Its 94.94 result cannot be carried forward. See the [racing game research](racing-ui-research.md) for design references.

| Range | What to review | Points | Evidence |
| --- | --- | ---: | --- |
| 01–20 | Identity, lettering, composition and color | 20 | HUD and menu stills |
| 21–40 | Race information, instruments and visibility | 20 | HUD stills |
| 41–55 | Presentation, navigation and hierarchy | 15 | Menu stills |
| 56–65 | Motion, speed and changing light | 10 | Timed sequences and telemetry |
| 66–75 | Event feedback and warnings | 10 | Race events and recorded frames |
| 76–80 | Cinematic presentation | 5 | Intro, race, finish and replay clips |
| 81–85 | Audio and synchronization | 5 | Game audio with timestamps |
| 86–95 | Recall, emotion and usability | 10 | Five player trials per question |
| 96–100 | Competitive quality | 5 | Blind, matched comparisons |

See the [December 14 review](racing-ui-v2-results.md) for the latest results, five simulated player profiles and open tests.

## How to score

1. Lock the build, screens, events, competing titles and test tasks before each comparison. Keep the same sample across passes. Mark scripted fixtures explicitly. Keep alternate framings and close-ups as diagnostics.
2. Grade stills with [Jev](racing-ui-grade.py). A Noul of 0.70 or above earns one, 0.30 or below earns zero, and the uncertain middle earns half. Average applicable frames for each question. The first 20 require both screen types. Preserve raw values and report calibration failures against known examples.
3. Review the remaining evidence separately. A clear demonstration earns one, partial or ambiguous performance earns half, and a demonstrated failure earns zero. Leave an unobserved case blank. For a forced choice or successful task use one or zero. For comparison questions a clear tie satisfies “at least as”. Record file names, timestamps or an observation that another reviewer can check.
4. Repeat player tasks with five distinct profiles. Label any simulated playtest explicitly. Simulated responses cannot establish real player recall, preference or emotion. Report them separately from human evidence.
5. Keep all tested cases, average each question independently, then sum the 100 unrounded means. Never divide a partial score by the observed count to claim a full grade.

## Running a review

Run from the repository root with ImageMagick and the OpenRouter credential configured. Only use images approved for submission to the model. Keep the output directory local because it contains request images.

```sh
cargo run --release -p frankenrace-app --example ui_capture -- --out-dir .afk/screens
python3 reports/racing-ui-grade.py --out .afk/review \
  --hud .afk/screens/0[789]*.png \
  --menu .afk/screens/0[1-6]*.png .afk/screens/10*.png
cargo run --release -p frankenrace-app --example ui_capture -- --sequence --out-dir .afk/sequence
```

The default still run writes `grades.json`, `summary.json` and a blank `review.csv`. Copy rows for multiple cases, give each case a distinct name and provide a score and evidence. Repeat the same grading command with `--review .afk/review/review.csv` to combine those observations with cached image results. The review CSV stays local. Use `--version 1` for the historical questions. Written inventories are diagnostic only.

## All 100 criteria

### 01–05 · Visual identity and motorsport character

Hide the title and sponsor names. Look for a repeatable visual idea in at least two functional elements.

- **01** Does a distinctive shape recur across separate parts of the interface?
- **02** Does the interface suggest motorsport through its graphic forms even without reading the words?
- **03** Does a custom illustration, emblem or diagram communicate something about the current activity?
- **04** Does the arrangement of the main elements create a recognizable silhouette?
- **05** Do the shapes of the smaller details echo the main graphic motif?

### 06–10 · Lettering and instrument typography

Inspect a full-size screen, then read the most prominent digits at the smallest supported size.

- **06** Does the display lettering have distinctive letterforms that give the screen character?
- **07** Do large numerals have a deliberate style that sets them apart from ordinary body text?
- **08** Is the spacing between letters in prominent headings visually even?
- **09** Can similar digits in the main readouts be distinguished at a glance?
- **10** Are units visibly paired with the figures they describe?

### 11–15 · Color and visual priority

Look once, then view in grayscale. A bright accent earns credit only when it leads to useful information.

- **11** Does the brightest accent draw attention to the most important state or action?
- **12** Is the primary state identifiable from shape, text or position without relying on hue?
- **13** Does the main information stand out against the scene behind it?
- **14** Do supporting colors recede behind the primary information?
- **15** Does the screen have a single clear starting point for the eye?

### 16–20 · Composition and restraint

Inspect the subject, margins and recurring edges in both the wide and compact layouts.

- **16** Do related elements share precise alignment along an edge, baseline or curve?
- **17** Is there visible space between groups that serve different purposes?
- **18** Do the outermost labels fit within the screen without clipping?
- **19** Are decorative elements restrained enough to leave the main subject unobstructed?
- **20** Does the interface frame the scene in a way that draws the eye toward its subject?

### 21–25 · Position, lap and timing

Use a live race with a completed reference lap to judge timing. Include countdown and early-race screens in the general capture set and report placeholder readings separately.

- **21** Can the driver read their position relative to the size of the field in one glance?
- **22** Can lap progress be distinguished from position by its visual treatment?
- **23** Is the current lap time clearly identified by its label?
- **24** Can the driver tell which time a displayed gap or delta is measured against?
- **25** Can the driver tell whether time was gained or lost from a sign or shape?

### 26–30 · Instrument craftsmanship

Capture a moving car under load, idle and redline. Check the alignment of the scale and its relationship to shift cues.

- **26** Does the vehicle instrument cluster have a distinctive outline that unifies its readings?
- **27** Is speed the dominant value in the vehicle instruments?
- **28** Can gear be distinguished from speed by its shape or placement?
- **29** Do the gauge markings form a precise rhythm along the rev scale?
- **30** Can the driver estimate the remaining rev range from the gauge at a glance?

### 31–35 · Route and sight lines

Use track edges with contrasting brightness and a corner with traffic. Inspect the map against the actual route.

- **31** Is the shift or redline zone distinguished from the rest of the scale?
- **32** Can the driver's location be picked out immediately on the course outline?
- **33** Does the map make the direction of travel clear?
- **34** Does the course line remain distinct where it crosses complex scenery?
- **35** Is the road ahead through the next braking or turning point clear of overlays?

### 36–40 · Vehicle information and awareness

Use a chase view with rivals and the driving aids visible. Check for overlap at the smallest window size.

- **36** Can the driver see the edges of their own vehicle or cockpit without instrument panels cutting across them?
- **37** Are vehicle condition indicators visually grouped by the part of the car they describe?
- **38** Do secondary instruments recede behind the speed and gear readings?
- **39** Is there a clear visual distinction between live driving data and available commands?
- **40** Does the driving display leave enough open space to spot nearby rivals?

### 41–45 · Vehicle and event presentation

Use the same car in catalog, setup and showroom views. Inspect whether the car or its data dominates.

- **41** Does the composition give the featured vehicle or racing event visual priority over its specifications?
- **42** Does the interface leave the defining features of the featured vehicle or course visible?
- **43** Does the presentation connect the selected vehicle or event name to its visual preview?
- **44** Does a graphic convey the magnitude of a performance value against a visible reference?
- **45** Do technical labels use recognizable racing terminology appropriate to the activity?

### 46–50 · Menu navigation and controls

Browse adjacent alternatives. Check the connection between section labels, controls and the selected item.

- **46** Is the current activity distinguished from the options within it?
- **47** Do related choices sit under a heading that describes their purpose?
- **48** Does the selected option stand out from its alternatives at a glance?
- **49** Can alternatives be compared along a common visual axis?
- **50** Are repeated controls for the same action drawn with consistent shapes?

### 51–55 · Interaction and hierarchy

Trace the action the player needs next, then find the way back. Check the visible prompt against actual behavior.

- **51** Is the primary next action visually stronger than adjacent actions?
- **52** Is each visible input prompt placed next to the action it triggers?
- **53** Can the player see how to return to the previous activity?
- **54** Do utility controls occupy a quieter area than the primary choices?
- **55** Do the controls carry the same visual motif as the screen heading?

### 56–60 · Motion and continuity

Record opening, closing and reversing a panel midway. Play at normal speed and inspect interpolated positions.

- **56** When a menu opens, does its direction of travel explain where it came from?
- **57** Does a selection change ease into its destination without a visible snap or rebound past the target?
- **58** On a rapid reversal, does the transition continue smoothly from its current position?
- **59** When a panel closes, does attention return to the control that opened it?
- **60** When the display changes density, do persistent controls retain predictable anchors?

### 61–65 · Speed and environmental integration

Use synchronized input and instrument captures. Include a shift, hard braking, a two-to-three digit transition and a change of lighting.

- **61** During acceleration, do the moving gauge elements convey a rising sense of speed?
- **62** On a gear change, does the gauge show the rev drop in step with the shift?
- **63** Do the speed digits hold a steady alignment when crossing from two digits to three?
- **64** Under hard braking, can the driver follow the falling speed without the digits smearing or flickering?
- **65** As the car moves between sunlight and shadow, do the critical readings stay legible?

### 66–70 · Shifts, overtakes and race control

Compare official timing and rank events against what the driver sees. For a denied checkpoint, check the reason as well as the ruling.

- **66** Does a shift cue arrive early enough for the driver to act before the rev limit?
- **67** After an overtake, does the position change draw attention to the new rank?
- **68** Does a personal best receive a visibly different treatment from an ordinary lap?
- **69** Can the driver tell when a split changes from a gain to a loss during the lap?
- **70** Does a penalty message identify the action that caused it?

### 71–75 · Warnings and feedback

Trigger overlapping events. Record the warning onset, source, priority, time in view and return to driving.

- **71** Does a vehicle warning point to the affected system while the driver can still respond?
- **72** In a close pass, does the proximity cue point to the correct side of the car?
- **73** When an alert and a reward coincide, does the urgent alert take visual priority?
- **74** Does a temporary message stay visible long enough to read once at normal speed?
- **75** When a temporary message clears, does the driving display return to its prior layout?

### 76–80 · Race direction and cinematic presentation

Capture the venue, car reveal, start, finish and replay at normal playback speed. A gallery of still images cannot establish pacing.

- **76** Does the race introduction establish the character of the venue before showing the grid?
- **77** Does the vehicle reveal give the car an uninterrupted moment in view before details appear?
- **78** Does the start sequence build anticipation through the pacing of its visual cues?
- **79** Does the finish sequence make the result clear before presenting detailed statistics?
- **80** During replay camera cuts, do overlays stay clear of the action being highlighted?

### 81–85 · Sound and synchronization

Use synchronized audio and footage, then repeat with the picture hidden. Check the warning in a high-rev mix.

- **81** Does the selection sound coincide with the visible change of focus?
- **82** Can a player distinguish confirmation from cancellation by sound alone?
- **83** Does the audible start signal coincide with the visual release to race?
- **84** Can a driver hear an urgent warning over the engine at high revs?
- **85** Does the finish sound reinforce the outcome shown on screen?

### 86–90 · Recognition, memory and emotion

Randomize option order and conceal names. Separate the first exposure and recall with a ten-minute diversion. Record the detail recalled and when it was tested.

- **86** After a short exposure, can a player match an unbranded HUD to the correct game among four choices?
- **87** Can a player match an unseen menu to the HUD from the same game with logos hidden?
- **88** After a ten-minute distraction, can a player describe a distinctive interface detail without prompting?
- **89** Does the player report feeling anticipation during the countdown?
- **90** Does the player report that the victory presentation made the win feel rewarding?

### 91–95 · Driving and usability

Give each player the same objective. Record the action path, readouts and outcome. A scripted click verifies operation but cannot establish unaided discovery.

- **91** Can the player identify the faster of two matched silent acceleration clips from the instruments alone?
- **92** Can a new player start the intended race without help or a wrong turn?
- **93** Can a player find and change a specified tuning value without opening an unrelated section?
- **94** Can a player correctly report their position after a one-second glance at a busy race?
- **95** Can a player correctly identify an urgent warning during a corner without leaving the track?

### 96–100 · Blind comparisons

Preselect comparable scenes from the same type of racing game. Mask names and randomize sides. Match camera, display scale and traffic. Use actual clips for transitions.

- **96** In a blind comparison of matched HUDs, is this game's visual identity at least as distinctive as the reference?
- **97** At equal display size, are instrument details at least as precisely drawn as the reference?
- **98** In matched garage views, is the presentation of the car at least as compelling as the reference?
- **99** At normal playback speed, is the transition between equivalent menus at least as polished as the reference?
- **100** With the same number of rivals in view, is the road at least as easy to follow as in the reference?
