# Gran Turismo 4 secondary final drives

## Native decoder

The GT4 EU2560 stock equipment links 730 selected assets through `GENERIC_CAR → DEFAULT_PARTS → GEAR`. Twenty-six linked rows carry a nonzero secondary reduction word. All 26 also carry a populated static forward gear vector. The signed 16-bit gear ratios begin at byte 0 and the reverse mechanical ratio is at byte 22. The reference primary final drive is at byte 28. Byte 30 starts the signed secondary ratio and byte 41 selects its application. Ratios are dimensionless and stored at 1,000 counts per unit.

The `SCUS-97328` `CORE.elf` implementation establishes how the game consumes the layout, with the PAL EU2560 records providing the catalog values. At `0x441e78` the loader copies the secondary word and mode into the expanded drivetrain block at `+0x152` and `+0x154`. The drivetrain setup at `0x34aca8` builds the primary-final products. Its branches at `0x34b1a4–0x34b2e4` resolve the following modes. Slot zero is reverse and the remaining slots are the one-based forward gears.

| Native mode | Static rows | Application |
| --- | ---: | --- |
| 1 | 13 | Gear ratio × primary final × secondary reduction for every slot, including reverse |
| 2 | 8 | Secondary final replaces primary final in gears 5 and higher and in reverse |
| 3 | 1 | Secondary final replaces primary final in gears 3 and 4 and in reverse |
| 4 | 4 | The resolver bypasses the secondary word |

The four bypass rows are the 2006 Mitsubishi Eclipse GT and three Suzuki kei cars, the Alto Works RS-Z, Kei Works and Wagon R RR. The solver applies the 22 active selections to wheel-coupled RPM, longitudinal torque and shift thresholds. AI uses the same effective forward ratio. The stored mechanical gear ratios and primary final remain available in the vehicle export. An authored change to the forward ratio table or final, a changed gear count or a CVT overlay drops the earlier secondary mapping unless that record also supplies one. Identical components retain it. A mechanical reverse ratio supplied independently can use the same shaft mapping. [GT4 source extractor](../../tools/carmodels/extract_gt_stock.py) · [Stock profiles](../../assets/gt_stock.json)

## Manufacturer controls

| Donor configuration | Primary control and applicability |
| --- | --- |
| 1999 Honda S2000 AP1 | Honda's Japanese launch table matches all six forward ratios, reverse 2.800 and both 1.160 and 4.100 reductions. The ratios apply in series. The later AP2 has its own gearing. |
| 2003 Ford Focus ST170 | Ford's Australian spec sheet identifies the 4.24 final for third and fourth and 2.87 for the other forward gears. The contemporary German Ford sheet gives the exact donor values 4.238 and 2.871 and assigns reverse to 4.238. The Australian brochure differs slightly on some individual forward gear ratios. |
| Audi A3 3.2 quattro DSG, 2003 | Audi's German September 2003 table gives 4.800 for first–fourth and 3.600 for fifth, sixth and reverse. Its DSG forward ratios match the donor to 0.001. The production profile applies the OEM 3.857 mechanical reverse with the 3.600 final for 13.8852 overall. The game preserves 3.352, close to the manual variant's 3.350. |
| VW 02M, including Golf IV V6 variants | Factory training identifies first–fourth on one output and fifth, sixth and reverse on the other. Its illustrated 2.8-litre VR6 is an architecture control. A Japanese-market period catalog lists 4.235 and 3.272 explicitly for the 2003 Golf IV R32. |
| 2005 Mazda6 MPS | Mazda training shows the same shaft assignment and mechanical forward ratios for the A26MX-R. The documented European finals 3.941 and 3.350 differ from GT4's 3.611 and 3.095. The game values retain donor provenance. |
| 2003 Audi TT 3.2 quattro | Audi's December 2003 sheet confirms the separate shaft finals and the 4.059 DSG primary. The published 3.136 DSG secondary differs from the donor's 3.315. The layout is independently supported and the numerical secondary remains a game value. |

[Honda Japan S2000 launch fact book](https://www.honda.co.jp/factbook/auto/s2000/199904/050.html) · [Ford Australia specifications](https://xr793.com/wp-content/uploads/2023/01/2004-Ford-Focus-Specs-AUS.pdf#page=3) · [Ford Germany specifications](https://www.fordfan.de/technische-daten/2004/04/15/technische-daten-ford-focus-st-170) · [Audi A3 factory specifications](https://www.a3-quattro.de/a3quattroneu/images/Audi%20_A3_32.PDF#page=1) · [VW Self-Study Programme 205](https://www.vaglinks.com/Docs/SSP/VWUSA.COM_SSP_205_02M_6-speed_Manual_Gearbox.pdf#page=6) · [Japanese Golf R32 listing](https://www.goo-net.com/catalog/VOLKSWAGEN/GOLF/10003899/) · [Mazda6 MPS service training, Driveline/Axle 03-1](https://www.scribd.com/document/677825441/6-mps-2005) · [Audi TT factory specifications](https://www.motor-talk.de/forum/aktion/Attachment.html?attachmentId=408458#page=1)

## Solver checks and independent road performance

With wheel rolling radius `r`, vehicle speed `v` and overall reduction `R`, locked engine speed is `60 × v × R / (2π × r)` and pre-grip tractive force is `T(RPM) × R × η / r` at full clutch engagement and full throttle. Here `η` is the modeled driveline efficiency. Using each native donor rolling radius at 60 mph shows the error from treating every gear as a primary-final gear.

| Asset and selected gear | Old model, rpm | Native reduction, rpm |
| --- | ---: | ---: |
| 2001 Honda S2000, fourth | 3,862 | 4,480 |
| 2003 Ford Focus ST170, third | 3,135 | 4,628 |
| 2003 VW Golf IV R32, fifth | 3,772 | 2,915 |
| 2003 Audi A3 3.2 quattro, sixth | 3,198 | 2,399 |
| 2005 Mazda6 MPS, fifth | 3,084 | 2,644 |

The isolated benchmark used the production solver for all 22 active rows at 120 and 240 Hz with only the auxiliary ratio toggled, plus the mode-4 Eclipse as a control. Vehicle-test acceleration timings agreed within 4 µs and speed differences across the two rates were below 0.00009 mph. The locked-RPM and force regression verifies several specific gears through the real drive solver at a known shaft speed. The Eclipse's metrics were identical with the model enabled or disabled.

| Benchmark and independent comparison scope | Baseline | Corrected | Published |
| --- | ---: | ---: | ---: |
| Focus ST170 0–100 km/h, Australian spec for European model family | 7.792 s | 7.792 s | 8.2 s |
| Focus ST170 quarter-mile, related US 2003 SVT Focus | 16.408 s | 15.929 s | 15.9 s |
| Golf IV R32 0–100 mph, US 2004 6MT counterpart | 13.628 s | 13.364 s | 15.2 s |
| Audi A3 0–100 km/h, German DSG claim | 5.377 s | 5.377 s | 6.4 s |
| 1999 Japanese S2000 0–60 mph, US 2000 launch test | 6.291 s | 5.676 s | 6.8 s |
| 1999 Japanese S2000 0–100 mph, US 2000 launch test | 12.899 s | 12.526 s | 16.4 s |
| Mazda6 MPS 0–100 mph, US 2006 Mazdaspeed6 figure | 13.711 s | 13.711 s | 14.5 s |

The road results were held out of the reconstruction. US tests use corresponding market variants that can differ in engine, tires, drivetrain or test mass. Honda, Volkswagen and Audi illustrate that fixing mechanical reduction can leave existing longitudinal performance errors or move a simulated time farther from the tested one. AWD behavior, production clutch control, DSG shift timing, coastdown, governor calibration, rolling radius under load and the road-test launch protocol can also affect the comparison. [ADAC Focus ST170 figures](https://assets.adac.de/Autodatenbank/GWInfo/gw0008-ford-focus-1998-2004-benziner-bericht.pdf#page=3) · [Car and Driver 2003 Focus SVT](https://www.caranddriver.com/reviews/comparison-test/a15135665/2003-dodge-neon-srt-4-vs-ford-svt-focus-mazdaspeed-protege-nissan-sentra-se-r-spec-v-comparison-tests/) · [Car and Driver Golf R32](https://www.caranddriver.com/reviews/a15132680/volkswagen-r32-short-take-road-test/) · [Audi A3 German specifications](https://www.a3-quattro.de/a3quattroneu/images/Audi%20_A3_32.PDF#page=1) · [Car and Driver 2000 S2000](https://www.caranddriver.com/reviews/a15142081/2000-honda-s2000-archived-test-review/) · [Car and Driver 2006 Mazdaspeed6](https://www.caranddriver.com/reviews/comparison-test/a15386738/2006-acura-tsx-vs-honda-accord-mazdaspeed-6-pontiac-g6-vw-jetta-comparison-tests/)
