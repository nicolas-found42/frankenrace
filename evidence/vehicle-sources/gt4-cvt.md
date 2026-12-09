# GT4 stock continuously variable transmissions

GT4 mode 1 represents a continuously variable transmission with two stored forward ratio bounds. Reading those bounds as gear steps left the Honda Jazz, Mitsubishi i and Mitsubishi Colt in their launch reduction. The native extractor now publishes a forward range for all three, with the separate final-drive and reverse ratios from the same stock GEAR records. The simulator uses its existing CVT controller. [Stock extractor](../../tools/carmodels/extract_gt_stock.py) [Native verification receipt](gt4-original-gears-check.json)

## Source and classification

The verified PAL `GT4_EU2560` stock join covers all 730 selected cars. GEAR byte 35 gives 715 mode-0, three mode-1, nine mode-2, two mode-3 and one mode-4 rows. GEAR byte 36 is the slot count, byte 37 is the generation flag, and byte 41 controls any secondary reduction. All three mode-1 rows have count 2, generation flag 0, and no secondary reduction. The positive words at offsets 0, 2, 22 and 28 hold maximum forward, minimum forward, reverse and final drive respectively, in thousandths. The final-drive limits at offsets 24 and 26 equal the recorded default. The receipt includes the three complete GEAR records and native row IDs.

| GT4 catalog entry | GEAR row | Forward range, min–max | Final drive | Reverse |
| --- | ---: | ---: | ---: | ---: |
| Honda Jazz 1.4 i-DSI SE Sport '01 | 4518 | 0.407–2.367 | 5.777 | 4.226 |
| Mitsubishi i '03 | 3690 | 0.445–2.316 | 5.219 | 2.588 |
| Mitsubishi Colt 1.5 Sport X Version '02 | 3733 | 0.445–2.319 | 5.219 | 2.588 |

As negative controls, the Benz Patent Motor Wagen has one mode-0 slot. The Daimler Motor Carriage, Model T and C1 Corvette have two mode-0 slots. The two Prius power-split hybrids have one mode-3 slot apiece, and Toyota's fuel-cell Motor Triathlon Race Car has one mode-4 slot. The Cube EX’s donor data describes Nissan’s four-speed automatic. The Skyline 350GT-8’s mode-2 donor has eight virtual ratios. The two Nissan CVTs retain their independent OEM-backed runtime ranges. The Honda Insight's stock five-speed manual remains a separate configuration. [Nissan and Honda stock reverse controls](gt4-reverse.md)

## Original numerical path

At `0x441ed0–0x441ed8`, the original PAL executable copies GEAR byte 35 to expanded offset `0x158`. At `0x34b054–0x34b058` the expanded byte becomes the running transmission mode at offset 18. The runtime helper `0x3f1f78` tests specifically for mode 1. The stock ratio constructor multiplies raw gear words by the final reduction at `0x34b134–0x34b15c`. At `0x34b754–0x34b7a8` the constructor normalizes the later ratio entries by the launch ratio for the applicable modes.

The active mode-1 helper `0x3f1fb0` selects the launch ratio at low input speed. It then computes a continuous multiplier from shaft speed, using the last normalized slot as the lower bound. The original running path calls this helper at `0x363940`. The speed calculation path at `0x360704–0x360730` skips a discrete gear change for mode 1.

The original executable replay verifies 13 controlled cases. Three configured speeds exercise the launch bound, an interior value and the minimum bound for each of the three native profiles. Four controls send the same inputs with mode 0, 2, 3 or 4 and leave them untouched. These runs exercise the original ratio helper with controlled inputs. The separate 854-slot replay verifies the 127 generated gearsets. Neither numerical replay measures a physical vehicle or reproduces a full PS2 driving trace. [Native checker and replay command](gt4-generated-gears.md#reproduce)

## Straight-line behavior

The flat-road benchmark holds full throttle and records the last stable 20-second speed window inside a 180-second horizon. Only these three cars changed in the 11-car 120 Hz and 240 Hz A/B. The eight controls included both authored Nissan CVTs, both Prius hybrids, the fuel-cell MTRC, Benz Patent Motor Wagen, Model T and C1 Corvette. They produced identical straight-line benchmark outputs. Unchanged power and tire data contribute to the differences from physical tests.

| Catalog entry | Prior settled mph | CVT settled mph | CVT 0–60 mph | CVT 0–100 km/h |
| --- | ---: | ---: | ---: | ---: |
| Honda Jazz | 32.88 | 109.52 | 8.64 s | 9.22 s |
| Mitsubishi i | 36.57 | 106.71 | 9.23 s | 9.84 s |
| Mitsubishi Colt | 40.01 | 114.07 | 8.79 s | 9.32 s |

All three failed to reach 60 mph before the change. The active per-car ranges, fixed reverse ratios and throttle cutoffs are exercised in the runtime tests. The settings retain one active forward Drive state, which represents the live variable ratio. The Drive state keeps the range available throughout the run. An explicitly sourced higher-layer fixed or electric transmission supersedes an inherited donor CVT and its reverse, including when its launch ratio happens to match.

Honda’s first European-market 1.4 i-DSI SE Sport CVT release from June 2002 matches both native endpoints and the 5.777 final drive. The game’s badge uses '01, before that documented European launch. Honda publishes a variable reverse range of 4.226 to 2.367. The game stores and the model uses the 4.226 end as a fixed mechanical reverse ratio. The benchmark records Honda’s claims for the June 2002 European SE Sport/ES CVT as 160 km/h maximum speed and 12.3 s from rest to 100 km/h. It converts the reported whole-km/h speed to mph for comparison and keeps the published tenth-second precision. Honda gives no rollout, operating mode, test load, road, weather or top-speed measurement method. The revised simulation reaches 176.26 km/h and 9.22 s. This identifies the formerly stuck launch ratio and leaves a measurable performance gap. [Honda Jazz CVT release and technical table](https://hondanews.eu/eu/en/cars/media/pressreleases/34281/jazz-cvt)

Mitsubishi confirms that its Japanese-market November 2002 1.5-litre production Colt used an INVECS-III CVT. The exact Sport-X catalog confirms the two forward words, final reduction and reverse. Mitsubishi’s engineering paper identifies the 2003 show car’s gasoline CVT architecture. The i concept’s ratio values remain donor-game values without an independent exact hardware table. No measured acceleration or terminal figures for either exact Mitsubishi configuration were used to set the model. [Mitsubishi production Colt engineering table](https://device.report/m/b48305557e267790db466722a6c1ae72e477d80b6b77be4e361d82e8c2d5e88b.pdf#page=113) [Colt Sport-X catalog](https://www.goo-net.com/catalog/MITSUBISHI/COLT/4007943/) [Mitsubishi concept i powertrain engineering report](https://mmc-manuals.ru/manuals/misc/technical_review/technical_review_2004.pdf#page=47)
