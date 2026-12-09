# Ford SVT Focus gearing and effective rolling radius

The 2002 Ford Racing 2 SVT Focus and 2004 Midnight Club: Los Angeles SVT Focus use the US-market 170 hp 2.0 L Zetec, Getrag MT285 six-speed manual and 215/45R17 stock fitment. Ford's 2002 brochure and 2003 service training give the individual ratios and output shafts. Ford's 2004 owner's supplement confirms the engine, gearbox, tire size and rounded overall reductions. The 2004 game's three- or five-door body and appearance options remain unresolved. Those choices do not change the shared transmission or nominal tire size. [Ford 2002 brochure](https://xr793.com/wp-content/uploads/2024/01/2002-Ford-Focus-SVT.pdf#page=8) · [Ford service training](https://www.terminator-cobra.com/SVT%20Training%202003.pdf#page=94) · [Ford 2004 owner supplement](https://www.fordservicecontent.com/Ford_Content/catalog/owner_guides/04focsv1e.pdf#page=10)

| Selected gear | Individual ratio | Output shaft reduction | Implemented overall ratio |
| --- | ---: | ---: | ---: |
| 1 | 4.44 | 2.88 | 12.7872 |
| 2 | 2.67 | 2.88 | 7.6896 |
| 3 | 1.33 | 4.25 | 5.6525 |
| 4 | 1.08 | 4.25 | 4.5900 |
| 5 | 1.33 | 2.88 | 3.8304 |
| 6 | 1.08 | 2.88 | 3.1104 |
| Reverse | 2.82 | 4.25 | 11.9850 |

## EPA records and calculation

EPA defines passenger-car N/V as engine RPM divided by vehicle mph in the highest available gear, which is sixth on the MT285. The Test Car List identifies the two underlying columns as test-vehicle axle ratio and test-vehicle N/V. The records below identify model year, US Focus carline, 121 cubic inches, 170 hp, front-wheel drive, and six-speed manual. Each same-vehicle highway and city record repeats **2.88** and **44.3 RPM/mph**. Those rows repeat certification metadata and do not establish independent tire measurements. [EPA explanation of highest-gear N/V, footnote 37](https://nepis.epa.gov/Exe/ZyPURL.cgi?Dockey=9101KHQO.TXT) · [EPA 2005 engineering model, equation 10](https://nepis.epa.gov/Exe/ZyPURL.cgi?Dockey=P1001D6I.TXT) · [Test Car List field definitions](https://www.epa.gov/system/files/documents/2026-08/fuel-economy-test-car-list-field-definitions-for-model-years-2000-2009_1.pdf#page=4)

| Asset model year | EPA vehicle ID | Test IDs, city / highway | Source SHA-256 |
| --- | --- | --- | --- |
| 2002 | `2AK2-2.0-F-971` | `1041118` / `1041119` | `2ff2d0e671083e3dbd1962dd4fda8ffc0762bea426ead107087ffa29d799be9b` [2002 EPA CSV](https://www.epa.gov/sites/default/files/2016-07/02tstcar.csv) |
| 2004 | `2AK2-2.0-H-972` | `1051852` / `1051853` | `0e83e0bd3d7de1c9e92f4527411194b81217a9169da624dec88032f5bfb4a273` [2004 EPA CSV](https://www.epa.gov/sites/default/files/2016-07/04tstcar.csv) |

The chassis uses an estimated effective driven-wheel radius of **0.29973 m**, calculated as `1609.344 m/mi × 3.1104 / (60 × 2π × 44.3)`. This normalizes the EPA certification ratio to the factory gear ratios as published and implemented. Substituting the SCCA classification sheet's overall sixth ratio of 3.126 gives **0.30123 m**, a 1.50 mm sensitivity to ratio precision and source disagreement. The nominal `215/45R17` radius is **0.31265 m** from the rim diameter and sidewall code. The test records contain no tire SKU, pressure, load or direct tire-revolution measurement. [SCCA classification sheet, p. 3](https://www.crbscca.com/uploadedFiles/mvmaVTS/2002.5%20Focus%20SVT_1.pdf#page=3) · [Michelin rolling circumference definition](https://www.michelin.ca/en/assistance/glossary) · [SAE passenger tire revolutions per mile method](https://saemobilus.sae.org/standards/j966_201911-test-procedure-measuring-passenger-car-tire-revolutions-per-mile)

## Simulation verification

The native unit test locks each gear and checks the selected overall ratio and the wheel-implied engine speed. At 60 mph it observes 2,658 RPM in sixth, about 3,273 RPM in fifth, and about 3,922 RPM if the alternate shaft were used for sixth. The latter two contradict the certification ratio and serve as negative controls. Both exported flat-road traces reached sixth and reported a median 44.30 RPM/mph in that gear. The simulator reached 60 mph in 7.47 s for the 2002 car and 7.75 s for the 2004 car, down from 9.34 s and 7.93 s with the prior profiles. These are simulation comparisons. The EPA input qualifies the cruise gearing relationship and does not validate either acceleration time. [Chassis test](../../crates/frankenrace-sim/src/dynamics.rs) · [Telemetry runner](../../crates/frankenrace-sim/examples/vehicle_test.rs)

```sh
cargo test --release -p frankenrace-sim focus_svt --lib
cargo run --release -p frankenrace-sim --example vehicle_test -- \
  --car ford-racing-2/focus_svt --car midnight-club-los-angeles/mcla_vp_frd_focus_04 \
  --top-speed --trace-csv /tmp/focus-svt.csv
```

## Fleet radius comparison

Before this change 512 of 1,262 effective profiles used 0.320 m. Raw donor geometry covered 476 of those IDs across GT1, MC3 and MCLA. GT1's CAR headers supply native render radii, MC3 preview tire vertices can be measured at verified native wheel joints, and MCLA's preview sets tire radius equal to the source axle height. GT4 already supplies nominal stock size through its tire tables. These are different quantities from tire travel per revolution. [GT1 wheel assembly evidence](https://github.com/nicolas-found42/carmodels/blob/1a283f2463db4f71f73ac15f72d1b93c93e055b6/research/gran-turismo-wheels.md) · [MCLA preview construction](https://github.com/nicolas-found42/carmodels/blob/1a283f2463db4f71f73ac15f72d1b93c93e055b6/tools/mcla_preview.py) · [GT4 stock extractor](../../tools/carmodels/extract_gt_stock.py)

On five production configurations with matched tire-manufacturer rev/mile figures, the mean absolute differences were 24.63 mm for the constant, 9.26 mm for donor geometry, and 11.61 mm for coded nominal sizes. The five configurations represent four distinct tire fitments because the SRT8 Charger and 300C share the same rear tire. The broader sample includes much larger departures, such as the MC3 2003 Viper's 403.1 mm render radius against its 344.8 mm production nominal radius. On the 2007 Corvette Z06, Goodyear's exact rear fitment gives 327.54 mm while the existing EPA estimate gives 333.33 mm. The 5.79 mm spread illustrates the sensitivity to rolling-radius source and test conditions. This change adopts the qualified Focus ratios and leaves geometry-only fleet enrollment open. [Goodyear OE tire databook](https://device.report/m/affa128b21d5bf32dfa9da9f2d5e1ea5faf784146e80551c273a96293ef1e4be.pdf#page=15) · [Michelin M3 CSL tire data](https://www.tirerack.com/images/pdf/Michelin_Care_and_Feeding.pdf#page=20) · [2003 Viper road test](https://www.caranddriver.com/reviews/a15136532/dodge-viper-srt-10-road-test/)
