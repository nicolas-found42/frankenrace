# Frankenrace

A rain front is crossing the circuit. You have three laps, four cars and a decision to make on slicks. Stay out for one more lap, or take the long way through the pits?

Frankenrace runs an entire race weekend inside **one offline HTML file**. Thirty programming languages have jobs on the crew. Python brings the rain, Java drives the field, C# releases the car after service, and COBOL signs the results sheet.

[![Play in browser](media/play-in-browser.png)](https://nicolas-found42.github.io/frankenrace/frankenrace.html)

[Get the offline game](https://nicolas-found42.github.io/frankenrace/manual/start.html#offline) · [Open the pit manual](https://nicolas-found42.github.io/frankenrace/manual/start.html) · [Meet all 30 languages](https://nicolas-found42.github.io/frankenrace/manual/languages.html)

[![Four cars accelerate off the grid in the rotating pursuit camera](media/field.gif)](https://nicolas-found42.github.io/frankenrace/frankenrace.html)

## Your first weekend

Choose **Start race weekend**. Leave **AI drives my car** checked for a first look from the pit wall. Practice gives you a lap to learn the course. Qualifying sets the grid. Then the Grand Prix brings a moving shower over six sectors.

Ready to drive? In **Timing → Driver controls**, clear **AI drives my car**. The other cars keep their shared Java driver. You can also choose **Start Grand Prix only** and go straight to the race.

| At the wheel | Controls |
| --- | --- |
| Accelerate and brake | W / S or ↑ / ↓ |
| Steer | A / D or ← / → |
| Drift | Space |
| Call for your selected tyres | P while driving manually |

For an offline weekend, choose **Download offline HTML** on the project homepage and open the saved file in your browser. The cars, circuit, sound, language runtimes and replay recorder travel with it.

## Watch the pit wall work

[![Cars peel off the straight into their service boxes as rain falls at dusk](media/pitlane.gif)](https://nicolas-found42.github.io/frankenrace/manual/guides.html#pit-stop)

Pick **Pit grandstand** to watch the cars leave the fast lane and turn into their boxes. After the finish, open **Watch race replay** and search the race diary for **NOVA pit lap:1**. You can jump from the call to the tyre change and see where the other cars were at that instant.

[Call a pit stop](https://nicolas-found42.github.io/frankenrace/manual/guides.html#pit-stop) · [Find an incident in the replay](https://nicolas-found42.github.io/frankenrace/manual/guides.html#replay) · [Compare two laps](https://nicolas-found42.github.io/frankenrace/manual/guides.html#compare)

## Open the engine cover

The starter lights run on a synthesized Verilog circuit. A small Piet painting tells each car about nearby traffic. A Prolog steward rules on checkpoint crossings before SQL records the split. Go keeps the film, and Rockstar plays the winner out.

Open **Programme**, then expand a language to see its source and execution record. The technical manual explains which parts compile to WebAssembly or JavaScript, which use interpreters, and how the four backends share the original race loop.

[Language-by-language reference](https://nicolas-found42.github.io/frankenrace/manual/languages.html) · [Architecture and verification](https://nicolas-found42.github.io/frankenrace/manual/engineering.html) · [Control reference](https://nicolas-found42.github.io/frankenrace/manual/controls.html)

The offline verification weekend took all four cars through practice, qualifying and a wet Grand Prix. All four stopped for wets. Its 584-frame replay reached their recorded finishing positions, and the weekend and tool checks observed all 30 language jobs. [Read the test evidence](https://nicolas-found42.github.io/frankenrace/manual/engineering.html#verified-weekend)

Scenery adapts IGN aerial imagery of Dijon-Prenois to an original circuit. [Scenery and software credits](https://nicolas-found42.github.io/frankenrace/manual/engineering.html#credits)
