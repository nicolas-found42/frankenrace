# Factory redlines for four GT1 street profiles

Four directly decoded stock profiles use a manufacturer-published tachometer redline. The profile override supplies that single numeric field. The original GT1 game limiter, real fuel cutoff and RPM of maximum rated power have separate meanings.

| GT1 catalog code | Road application | Rated power RPM | Tach redline RPM | Published fuel cutoff RPM | Previous model reference RPM |
| --- | --- | ---: | ---: | ---: | ---: |
| `gt_simulation_ccrcn` | 1996 U.S. Corvette coupe, LT4 six-speed | 5,800 | 6,300 | About 6,400 | 6,264 |
| `gt_simulation_ccrvn` | 1996 U.S. Corvette Grand Sport coupe, LT4 six-speed | 5,800 | 6,300 | About 6,400 | 6,264 |
| `gt_simulation_hinrn` | U.S. Integra Type R five-speed, represented by 1997 specifications | 8,000 | 8,400 | 8,500 | 8,640 |
| `gt_simulation_hinsn` | U.S. Integra GS-R five-speed coupe, year unspecified in game | 7,600 | 8,000 | 8,100 | 8,208 |

- Chevrolet's 1996 kit, printed p. 43 and PDF p. 46, supplies 330 hp at 5,800, 340 lb-ft at 4,500, a six-speed manual and the 6,300 rpm redline for LT4. Both stock IDs agree with the rating and gearbox tuple. Same model year and displacement also occur with the LT1 automatic, for which Chevrolet gives 5,700 rpm redline and about 5,850 rpm cutoff. The owner manual labels both fuel-shutoff thresholds approximate. [Chevrolet vehicle information kit](https://news.chevrolet.com/content/dam/company/no_search/heritage-archive-docs/vehicle-information-kits/chevrolet/1996-Chevrolet-Corvette.pdf#page=46) · [1996 owner manual](https://www.dezosmanuals.com/wp-content/uploads/2021/07/1996-Chevrolet-Corvette.pdf#page=117)
- The U.S. 1997 Type R brochure reports 195 SAE net hp at 8,000, 130 lb-ft at 7,500, five forward ratios of 3.230, 2.105, 1.458, 1.107, 0.848 and a 4.400 final drive. The rated power, torque and ratios identify the game grade. The two RPM limits recur in U.S. 1998 and 2001 releases. Honda's Japanese 1996-spec Type R names the engine B18C and explicitly calls 8,400 the maximum permissible speed, with 200 PS at 8,000. The identical RPM value has a different source label, and the Japanese technical release supplies no numeric fuel-cut value. [Acura 1997 brochure](https://www.auto-brochures.com/makes/acura/integra/Acura_US%20Integra-R_1997.pdf#page=5) · [Acura 1998 release](https://acuranews.com/en-US/releases/release-4daa514515b060f1fb5e0e004c34c986-1998-acura-integra-type-r-specifications) · [Acura 2001 release](https://acuranews.com/en-US/releases/2001-acura-integra-type-r-specifications) · [Honda Japan 1995 factbook](https://www.honda.co.jp/factbook/auto/INTEGRA/19950824/in95-003.html)
- The GS-R grade matches the game name, 170 SAE net hp at 7,600, 128 lb-ft at 6,200, a five-speed gearbox and 4.400 final drive. Six U.S. releases (1994–1998 and 2000) give 8,000 redline and 8,100 fuel cutoff. RS, LS, GS or SE siblings on the same specification pages have 6,800 redline and 7,000 cutoff. The decoded catalog year is empty for both Acuras. The inputs apply to the matched grade and market across the corroborated years. [Acura 1994](https://acuranews.com/en-US/releases/release-bb9bc17e55dea0697a6de8004c34ca1f-1994-acura-integra-specifications) · [Acura 1995](https://acuranews.com/en-US/releases/release-6283b2b02a3a80cc1e0b08004c34ca11-1995-acura-integra-specifications) · [Acura 1996](https://acuranews.com/en-US/releases/release-6b63042ee0312d5959491b004c34c9e9-1996-acura-integra-specifications) · [Acura 1997](https://acuranews.com/en-US/releases/release-1656ba0b4a4b69cbcbd1e0004c34c9a8-1997-acura-integra-specifications) · [Acura 1998](https://acuranews.com/en-US/releases/release-25be7a7ab7e8ff73a28066004c34c967-1998-acura-integra-specifications) · [Acura 2000](https://acuranews.com/en-US/releases/release-516d49d9d1f53ced13279f004c34c93b-2000-acura-integra-specifications)

## Applicability and scale

A batch screen of nine Acura U.S. newsroom releases produced 16 fully labeled application rows. It accounted for combined grade cells, explicit grade columns, wrapped continuation rows, and manual/automatic tags. The six GS-R rows agree. The two Type R newsroom rows agree with the independently inspected 1997 brochure. The 1991 NSX release provides a transmission counterexample on the same 3.0 L engine type. The five-speed is 8,000 redline, 8,300 cutoff, 7,100 at peak power. The automatic is 7,500 redline, 7,800 cutoff and 6,600 at peak power. The GT1 Honda NSX peak RPM differs from that U.S. Acura control, leaving the market join unqualified in this pass. [Acura NSX specifications](https://acuranews.com/en-US/releases/1991-acura-nsx-specifications)

The production join keys on the named US grade, peak power and torque in stated units with paired RPM, and the decoded transmission. The parser checks exact labels and tags. A missing or ambiguous label stays outside the join. This method can process a curated manufacturer document batch. The tested EPA, Japanese MLIT fuel and Swiss type-approval projections lack an explicit tach-redline or ECU-cut scalar. No qualified cross-make historical bulk source was located in this pass. The 178 direct GT1 stock rows include non-road applications and serve as the input corpus rather than a count of candidates for factory road limits. [Swiss registry audit](registry/research.md) · [Japan MLIT audit](japan-mlit/README.md) · [GT1 stock and race-body accounting](gt1-race-bodies.md)

Run `python3 -O tools/vehicle_specs/redlines/check.py` from the repository root. It replays the four joins against the catalog and stock data and verifies the production scalar and source URL. It checks 21 source and grade keys, including separate market and transmission cases. Six corruption tests cover the wrong gearbox, metric power, a claimed year absent from the game, a swapped fuel-cut or peak-power value and the JDM application. The offline input contains numeric facts and source locators. Its page hashes refer to the captured publisher Markdown for newsroom pages and the original bytes for PDFs. [Verifier](../../tools/vehicle_specs/redlines/check.py) · [Pinned source projection](gt1-street-redline-sources.json)

The 1997 U.S. Dodge brochure's 6,000 tach redline and 6,200 fuel shutoff apply to the GTS coupe described on printed pp. 4–5, with 450 hp at 5,200. The 1996 GTS period test also reports a 6,000 rpm redline. The game omits year for both Vipers. The GTS confirmation remains a candidate pending the earlier OEM application, and the brochure section does not qualify the open RT grade with the same modeled power and ratios. Both retain their 5,616 rpm derived reference. A sensitivity run tried 6,000 for each, raising the GTS settled result from 182.824 to 188.311 mph. That performance change supplies no evidence of roadster applicability. [Dodge U.S. 1997 factory brochure](https://xr793.com/wp-content/uploads/2017/01/1997-Dodge.pdf#page=4) · [Road & Track 1996 GTS](https://www.roadandtrack.com/car-culture/a38108655/1996-dodge-viper-gts-review/)

## Solver and held-out road tests

The prior reference was 1.08 times rated power RPM for these four profiles. Under full throttle, the scheduler can upshift earlier if the next gear gives greater wheel force and requests an upshift at the redline when another gear exists. The same parameter shapes the estimated post-peak torque and starts a progressive fade ending 1.5% above it. Its use of the published tach RPM preserves that architecture. An ECU cut and resume law would need separate controls. The separately decoded original GT1 8,500 rpm gate belongs to the original game's powertrain behavior. [Production inputs](../../crates/frankenrace-sim/src/vehicle.rs) · [Solver](../../crates/frankenrace-sim/src/dynamics.rs) · [GT1 race powertrain](gt1-race-powertrains.md)

The A/B run changed only this runtime reference. Each run used an unloaded, dry, flat, zero-rollout launch and default shift logic. The period articles do not specify the start correction or trap window. Their published results are independent checks, with the 1994 GS-R and 1997 Type R serving as same-grade controls for year-unspecified catalog IDs. Reported road values were never used to choose the RPM. The base `ccrcn` and Grand Sport `ccrvn` return identical values in the current modeled configuration. The Grand Sport road test applies only to `ccrvn`.

| Period control | Metric | Reference | Previous | Published redline | New minus reference |
| --- | --- | ---: | ---: | ---: | ---: |
| 1996 Corvette Grand Sport | 0–60 mph (s) | 5.1 | 5.477 | 5.475 | +0.375 |
| | 0–100 mph (s) | 12.7 | 10.873 | 10.865 | −1.835 |
| | Quarter mile (s) | 13.7 | 13.669 | 13.664 | −0.036 |
| | Top speed (mph) | 168 | 174.003 | 174.177 | +6.177 |
| 1997 Integra Type R | 0–60 mph (s) | 6.6 | 7.620 | 7.658 | +1.058 |
| | 0–100 mph (s) | 17.9 | 16.287 | 17.105 | −0.795 |
| | Quarter mile (s) | 15.2 | 15.899 | 15.971 | +0.771 |
| | Top speed (mph) | 143 | 148.734 | 148.706 | +5.706 |
| 1994 Integra GS-R, new | 0–60 mph (s) | 6.9 | 8.023 | 8.077 | +1.177 |
| | 0–100 mph (s) | 19.2 | 17.890 | 18.551 | −0.649 |
| | Quarter mile (s) | 15.4 | 16.240 | 16.296 | +0.896 |
| | Top speed (mph) | 135 | 140.477 | 140.459 | +5.459 |

[Car and Driver 1996 Corvette Grand Sport](https://www.caranddriver.com/reviews/a45192191/1996-chevrolet-corvette-grand-sport-archive-test/) · [Car and Driver 1997 Integra Type R](https://www.caranddriver.com/reviews/a15141504/1997-acura-integra-type-r-archived-test-review/) · [Car and Driver 1994 Integra GS-R long-term test](https://www.caranddriver.com/reviews/a15142652/acura-integra-gs-r-archived-long-term-test-review/)

At 120 Hz the Type R begins its 3→4 upshift just above 98.15 mph after the change. The GS-R begins it just above 99.03 mph. Previously both were still in third at 100 mph. The shift delay explains the large changes in 0–100 mph relative to the launch and quarter mile. The Corvette first upshift moves from 51.58 to 51.88 mph. The 240 Hz endpoint checks agree at the precision shown. Source-level RPM agreement gives no estimate of tire or aero error, or of the road test's unreported launch protocol.

Run the production examples from the repository root. Use the pre-overlay revision with the same simulation/benchmark code for the previous column, or remove the four published GT1 rows for the isolated A/B.

```sh
cargo run --release -p frankenrace-sim --example vehicle_test -- --top-speed \
  --car gran-turismo/gt_simulation_ccrcn --car gran-turismo/gt_simulation_ccrvn \
  --car gran-turismo/gt_simulation_hinrn --car gran-turismo/gt_simulation_hinsn
```

For direct PDF restoration, the SHA-256 values used here are `f122ff7e207a7cbcbc2b707d03bd4e67806870f5962d32d32b853ebd4d6934c4` for the GM kit, `2a2f897b293b7ffaacd3581a2aaef8e7ec8258c6923f24d007c5be1fd37e30a2` for the Corvette owner manual, `79e503994c9a63fe2c80f8ac294ffc6e9232ac115010ea30d28f240188b112af` for the 1997 Acura brochure and `d4b1ae627a86ebd1ed196b337a38bb1a86ef63f399207ba5d7dd855fd34422aa` for the 1997 Dodge brochure.
