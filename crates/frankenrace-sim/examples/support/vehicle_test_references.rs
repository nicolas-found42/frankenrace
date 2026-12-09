//! Published comparisons indexed by the simulated asset, separate from physics inputs.
use serde::Serialize;

pub(super) const NISSAN: &str = "midnight-club-3-remix/mc3_vp_350z_04";
const KMH_PER_MPH: f64 = 1.609344;

#[derive(Serialize)]
pub(super) struct Reference {
    pub(super) value: f64,
    kind: &'static str,
    model_match: &'static str,
    configuration: &'static str,
    published: &'static str,
    source: &'static str,
    protocol: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<&'static str>,
}

impl Reference {
    pub(super) fn source_url(&self) -> &'static str {
        self.source
    }
}

struct RoadTest {
    configuration: &'static str,
    published: &'static str,
    source: &'static str,
    protocol: &'static str,
    endpoints: &'static [(&'static str, f64)],
}

const C_D_PROTOCOL: &str = concat!(
    "Standing-start and standing quarter mile, 70–0 mph stopping distance, 300-ft-diameter skidpad. ",
    "Car and Driver documents a 3 mph threshold before its December 2019 change to one-foot rollout. ",
    "The period article does not specify the logger setup or speed-trap window.",
);
const MT_PROTOCOL: &str = concat!(
    "Standing-start and standing quarter mile. MotorTrend documents roughly one foot of rollout. ",
    "The period article does not specify the exact rollout or speed-trap window. ",
    "Braking distances use the published approach speed.",
);

const NISSAN_TEST: RoadTest = RoadTest {
    configuration: "2004 US Nissan 350Z Track coupe, 6MT, Bridgestone Potenza RE040",
    published: "MotorTrend, March 2004 issue",
    source: "https://www.motortrend.com/reviews/2004-honda-s2000-vs-mazda-rx-8-vs-nissan-350z-compact-sport-coupe-comparison",
    protocol: MT_PROTOCOL,
    endpoints: &[
        ("0–30 mph", 1.8),
        ("0–60 mph", 5.3),
        ("0–100 mph", 13.0),
        ("quarter-mile elapsed", 13.77),
        ("quarter-mile final 66-ft average", 100.94),
        ("60–0 mph", 113.0),
        ("100–0 mph", 318.0),
        ("200-ft skidpad", 0.87),
    ],
};

const S2000_AUTOWEEK: RoadTest = RoadTest {
    configuration: "2000 US Honda S2000 AP1 roadster, 2.0 L F20C1, 6MT",
    published: "Autoweek, period S2000 road test",
    source: "https://www.autoweek.com/news/a2124291/honda-s2000-wind-s2000-9000-rpm-and-its-twin-cam-heart-sets-pulses-racing/",
    protocol: "Instrumented standing-start times. Test payload and rollout protocol are unspecified.",
    endpoints: &[
        ("0–30 mph", 2.02),
        ("0–60 mph", 5.75),
        ("0–100 km/h", 6.00),
        ("quarter-mile elapsed", 14.27),
        ("quarter-mile final 66-ft average", 97.8),
    ],
};

const S2000_CAR_AND_DRIVER: RoadTest = RoadTest {
    configuration: S2000_AUTOWEEK.configuration,
    published: "Car and Driver, August 1999 issue",
    source: "https://www.caranddriver.com/reviews/a15142081/2000-honda-s2000-archived-test-review/",
    protocol: "Instrumented US launch-model test. The car had 345 miles and the driver reported a bog despite launching near 8000 rpm. Curb weight 2780 lb.",
    endpoints: &[("0–100 mph", 16.4)],
};

const NSX_JAPAN_LAUNCH: RoadTest = RoadTest {
    configuration: "1990 Japanese-market Honda NSX E-NA1 fixed-roof coupe, C30A, five-speed manual",
    published: "Honda Japan NSX launch factbook, September 1990",
    source: "https://www.honda.co.jp/factbook/auto/NSX/19900913/ns90-013.html",
    protocol: "Honda reports standing 0–100 km/h and standing 400 m for the five-speed. Test load, rollout, surface and weather are unspecified.",
    endpoints: &[("0–100 km/h", 5.5), ("standing 400 m", 13.6)],
};

const ECLIPSE_GSX_RUSS: RoadTest = RoadTest {
    configuration: "Stock US 1999 Mitsubishi Eclipse GSX coupe, turbo 2.0 L, AWD, five-speed manual, P215/50VR17 Goodyear Eagle RS-A",
    published: "Carey Russ, The Auto Channel, 1999 Mitsubishi Eclipse GSX",
    source: "https://www.theautochannel.com/vehicles/new/reviews/1999/russ9847.html",
    protocol: "The review publishes 0–60 mph and quarter-mile elapsed time. Measurement origin, instrumentation, rollout, operating load and conditions are unspecified. The listed 3157 lb is curb weight.",
    endpoints: &[("0–60 mph", 6.5), ("quarter-mile elapsed", 15.1)],
};

const PRIUS_THS_TEST: RoadTest = RoadTest {
    configuration: "2002 US Toyota Prius sedan, first-generation THS",
    published: "MotorTrend, High-Mileage Hybrids",
    source: "https://www.motortrend.com/reviews/high-mileage-hybrids",
    protocol: "Instrumented US car. Battery charge, launch conditions and exact rollout unspecified.",
    endpoints: &[("0–60 mph", 12.7)],
};

const PRIUS_THS_II_TEST: RoadTest = RoadTest {
    configuration: "2004 US Toyota Prius liftback, second-generation THS II",
    published: "MotorTrend, 2004 Car of the Year",
    source: "https://www.motortrend.com/reviews/04-coy-win",
    protocol: "Instrumented US car. Battery charge, launch conditions and exact rollout unspecified.",
    endpoints: &[("0–30 mph", 3.1), ("0–60 mph", 9.8)],
};

const PRIUS_THS_MATCH: &str = "same generation and model year, US test of a Japanese-market asset";
const PRIUS_THS_II_MATCH: &str =
    "same generation, US model year 2004 proxy for Japanese-market 2003 Touring";
const PRIUS_SCE_MATCH: &str =
    "same generation, US specimen of unspecified model year for Japanese-market 2002 Prius G";
const INSIGHT_SCE_MATCH: &str =
    "US model year 2001 ZE1 five-speed proxy for Japanese-market 1999 Insight";

const PRIUS_THS_AVTA: RoadTest = RoadTest {
    configuration: "2002 US Toyota Prius NHW11; Bridgestone Potenza P175/65R14, 35/33 psi",
    published: "DOE HEV America, 2002 Toyota Prius baseline fact sheet",
    source: "https://avt.inl.gov/sites/default/files/pdf/hev/toyotaprius2002.pdf#page=1",
    protocol: "Controlled dry stop. Delivered curb weight 2790 lb. Occupied test weight unpublished.",
    endpoints: &[("60–0 mph", 153.6)],
};

const PRIUS_THS_II_AVTA: RoadTest = RoadTest {
    configuration: "2004 US Toyota Prius NHW20; Goodyear Integrity P185/65R15, 35/33 psi",
    published: "DOE HEV America, 2004 Toyota Prius baseline fact sheet",
    source: "https://avt.inl.gov/sites/default/files/pdf/hev/prius2004hevamerica.pdf#page=1",
    protocol: "Acceleration at source-labeled 100% SOC and separately reported controlled dry stop. Delivered curb weight 2936 lb. Occupied weight and launch clock unpublished.",
    endpoints: &[("0–60 mph", 12.04), ("60–0 mph", 137.6)],
};

const PRIUS_THS_SCE: RoadTest = RoadTest {
    configuration: "US early first-generation Toyota Prius NHW11; model year unspecified",
    published: "Southern California Edison and INEEL, 2001 tests, Tables 5–6",
    source: "https://inldigitallibrary.inl.gov/sites/sti/sti/3025017.pdf#page=16",
    protocol: "Published means of four standing-start runs. Certified scale weight 2770 lb. Occupied weight, launch SOC and rollout unpublished.",
    endpoints: &[
        ("0–30 mph", 4.5),
        ("0–60 mph", 13.1),
        ("quarter-mile elapsed", 19.4),
    ],
};

const INSIGHT_SCE: RoadTest = RoadTest {
    configuration: "2001 US Honda Insight ZE1, 1.0 L IMA and five-speed manual",
    published: "Southern California Edison and INEEL, 2000 tests, Tables 5–6",
    source: "https://avt.inl.gov/sites/default/files/pdf/hev/hondainsightfinal.pdf#page=17",
    protocol: "Published standing-start means. Six 0–60 mph runs and three quarter-mile runs. Certified scale weight 1790 lb. Occupied weight, launch SOC and rollout unpublished.",
    endpoints: &[
        ("0–30 mph", 4.20),
        ("0–60 mph", 12.65),
        ("quarter-mile elapsed", 19.130),
    ],
};

const CUBE_CVT_TEST: RoadTest = RoadTest {
    configuration: "October 2002 Nissan Cube 1.4 L with JATCO CVT; precise trim unspecified",
    published: "JATCO Technical Review No. 4, Fig. 13",
    source: "https://www.jatco.co.jp/wp-jatco/wp-content/themes/JATCO/assets/document/review/4/JTR04.pdf#page=19",
    protocol: "The transmission supplier reports 0–100 km/h time for the CVT vehicle. Trim, tires, load, launch timing, road and weather are unspecified.",
    endpoints: &[("0–100 km/h", 13.1)],
};

const JAZZ_CVT_CLAIM: RoadTest = RoadTest {
    configuration: "European Honda Jazz 1.4 i-DSI SE Sport/ES, CVT-7, 185/55R15",
    published: "Honda Europe, Jazz CVT release, 17 June 2002",
    source: "https://hondanews.eu/eu/en/cars/media/pressreleases/34281/jazz-cvt",
    protocol: "Honda reports the SE Sport/ES standing-start time to 0.1 s and maximum speed as 160 km/h, converted to mph for this comparison. Launch timing, rollout, CVT mode, load, road, weather and maximum-speed measurement method are unspecified.",
    endpoints: &[("0–100 km/h", 12.3), ("top speed", 160.0 / KMH_PER_MPH)],
};

const VANTAGE_CLAIM: RoadTest = RoadTest {
    configuration: "2007 Aston Martin V8 Vantage Roadster, 4.3 L",
    published: "Aston Martin, 2007 model brochure",
    source: "https://xr793.com/wp-content/uploads/2022/01/2007-Aston-Martin-Vantage-Roadster.pdf#page=30",
    protocol: "Advertised standing-start figures. Rollout, tires and test transmission unspecified.",
    endpoints: &[("0–60 mph", 4.9), ("0–100 km/h", 5.0)],
};

const C6_TEST: RoadTest = RoadTest {
    configuration: "2007 Chevrolet Corvette Z06 C6 coupe, LS7, 6MT, 3180 lb car",
    published: "Car and Driver, March 2007 issue",
    source: "https://www.caranddriver.com/reviews/comparison-test/a15389157/2007-chevrolet-corvette-z06-vs-2007-lotus-exige-s-2007-porsche-911-gt3-comparison-tests/",
    protocol: C_D_PROTOCOL,
    endpoints: &[
        ("0–60 mph", 3.6),
        ("0–100 mph", 8.3),
        ("quarter-mile elapsed", 11.8),
        ("quarter-mile final 66-ft average", 122.0),
        ("70–0 mph", 153.0),
        ("300-ft skidpad", 0.99),
    ],
};

const C6_REPEAT_TEST: RoadTest = RoadTest {
    configuration: "2007 US Chevrolet Corvette Z06 C6, LS7, 6MT, Goodyear Eagle F1 Supercar EMT, 3198 lb",
    published: "Car and Driver, October 2007 issue",
    source: "https://www.caranddriver.com/reviews/comparison-test/a15389566/2008-dodge-viper-srt10-vs-2007-chevrolet-corvette-z06-comparison-test/",
    protocol: C_D_PROTOCOL,
    endpoints: &[
        ("0–60 mph", 3.7),
        ("quarter-mile elapsed", 11.7),
        ("quarter-mile final 66-ft average", 125.0),
        ("70–0 mph", 149.0),
        ("300-ft skidpad", 0.99),
    ],
};

const C4_ZR1_TEST: RoadTest = RoadTest {
    configuration: "1990 US Chevrolet Corvette ZR-1 C4, 5.7 L LT5, 6MT",
    published: "Car and Driver, April 1990 issue",
    source: "https://www.caranddriver.com/reviews/a64928177/1990-chevrolet-corvette-zr-1-archive-test/",
    protocol: C_D_PROTOCOL,
    endpoints: &[
        ("0–60 mph", 4.6),
        ("0–100 mph", 10.6),
        ("quarter-mile elapsed", 12.9),
        ("quarter-mile final 66-ft average", 111.0),
        ("70–0 mph", 162.0),
        ("300-ft skidpad", 0.87),
    ],
};

const GT1_CD_PROTOCOL: &str = "Period instrumented test. Launch timing, rollout, quarter-mile speed window, weather and run-specific loading are unspecified.";

const INTEGRA_GS_R_TEST: RoadTest = RoadTest {
    configuration: "1994 US Acura Integra GS-R coupe, 1.8 L B18C1, 5MT, Michelin 195/55 XGT-V4, 2661 lb curb weight",
    published: "Car and Driver, November 1994 issue, new-car results",
    source: "https://www.caranddriver.com/reviews/a15142652/acura-integra-gs-r-archived-long-term-test-review/",
    protocol: GT1_CD_PROTOCOL,
    endpoints: &[
        ("0–60 mph", 6.9),
        ("0–100 mph", 19.2),
        ("quarter-mile elapsed", 15.4),
        ("quarter-mile final 66-ft average", 92.0),
        ("top speed", 135.0),
        ("70–0 mph", 186.0),
        ("300-ft skidpad", 0.81),
    ],
};

const INTEGRA_TYPE_R_TEST: RoadTest = RoadTest {
    configuration: "1997 US Acura Integra Type R coupe, 1.8 L B18C5, 5MT, 2560 lb curb weight",
    published: "Car and Driver, March 1997 issue",
    source: "https://www.caranddriver.com/reviews/a15141504/1997-acura-integra-type-r-archived-test-review/",
    protocol: GT1_CD_PROTOCOL,
    endpoints: &[
        ("0–60 mph", 6.6),
        ("0–100 mph", 17.9),
        ("quarter-mile elapsed", 15.2),
        ("quarter-mile final 66-ft average", 93.0),
    ],
};

const CORVETTE_GRAND_SPORT_MATCH: &str =
    "same model year, Grand Sport coupe and LT4 six-speed; test car has optional Z51";

const CORVETTE_GRAND_SPORT_TEST: RoadTest = RoadTest {
    configuration: "1996 US Chevrolet Corvette Grand Sport C4 coupe, LT4, 6MT, Z51 Performance Handling Package",
    published: "Car and Driver, January 1996 issue",
    source: "https://www.caranddriver.com/reviews/a45192191/1996-chevrolet-corvette-grand-sport-archive-test/",
    protocol: GT1_CD_PROTOCOL,
    endpoints: &[
        ("0–60 mph", 5.1),
        ("0–100 mph", 12.7),
        ("quarter-mile elapsed", 13.7),
        ("quarter-mile final 66-ft average", 104.0),
        ("top speed", 168.0),
        ("70–0 mph", 164.0),
        ("300-ft skidpad", 0.89),
    ],
};

const CORVETTE_GRAND_SPORT_RT_TEST: RoadTest = RoadTest {
    configuration: CORVETTE_GRAND_SPORT_TEST.configuration,
    published: "Road & Track, period Grand Sport road test",
    source: "https://www.roadandtrack.com/new-cars/reviews/a9823/1996-chevrolet-corvette-grand-sport/",
    protocol: "Instrumented test with an estimated 3530 lb test weight. Stopping distance is the published minimum. Launch timing, rollout and trap window are unspecified.",
    endpoints: &[
        ("0–30 mph", 2.2),
        ("0–60 mph", 5.2),
        ("0–100 mph", 12.4),
        ("quarter-mile elapsed", 13.7),
        ("quarter-mile final 66-ft average", 105.1),
        ("60–0 mph", 121.0),
        ("200-ft skidpad", 0.88),
    ],
};

const VIPER_GTS_MATCH: &str =
    "1997 US production GTS coupe represents the year-unspecified GT1 GTS with matching powertrain";

const VIPER_GTS_MT_TEST: RoadTest = RoadTest {
    configuration: "1997 US Dodge Viper GTS coupe, 8.0 L V10, 6MT, Michelin Pilot MXX3, 3375 lb curb weight",
    published: "MotorTrend, May 1997 issue",
    source: "https://www.motortrend.com/reviews/1997-dodge-viper-gts",
    protocol: "Instrumented comparison; standing-start timing and trap window are unspecified. The quarter-mile speed and measured terminal speed are separate observations.",
    endpoints: &[
        ("0–60 mph", 4.0),
        ("quarter-mile elapsed", 12.2),
        ("quarter-mile final 66-ft average", 119.3),
        ("top speed", 187.3),
    ],
};

const VIPER_GTS_CD_TEST: RoadTest = RoadTest {
    configuration: "1997 US Dodge Viper GTS coupe, 8.0 L V10, 6MT, 3410 lb test car",
    published: "Car and Driver, July 1997 issue",
    source: "https://www.caranddriver.com/reviews/a35728264/1997-dodge-viper-gts-vs-porsche-911-turbo-s-vs-acura-nsx-t-comparison-test/",
    protocol: GT1_CD_PROTOCOL,
    endpoints: &[
        ("0–60 mph", 4.0),
        ("0–100 mph", 8.8),
        ("quarter-mile elapsed", 12.2),
        ("quarter-mile final 66-ft average", 118.0),
        ("top speed", 186.0),
        ("70–0 mph", 177.0),
        ("300-ft skidpad", 0.95),
    ],
};

const DB7_COUPE_TEST: RoadTest = RoadTest {
    configuration: "1997 US Aston Martin DB7 coupe, supercharged 3.2 L I6, 5MT, Bridgestone Expedia S-O1, 3804 lb base curb weight",
    published: "MotorTrend, October 1996 issue",
    source: "https://www.motortrend.com/reviews/aston-martin-db7-and-db7-volante",
    protocol: "Instrumented coupe column and 0–30 mph in the test narrative. Exact timing, rollout, trap window and test load are unspecified. The article also supplies separately published static inputs for the simulated profile.",
    endpoints: &[
        ("0–30 mph", 2.1),
        ("0–60 mph", 5.7),
        ("quarter-mile elapsed", 14.3),
        ("quarter-mile final 66-ft average", 98.1),
        ("60–0 mph", 125.0),
    ],
};

const VIPER_TEST: RoadTest = RoadTest {
    configuration: "2003 Dodge Viper SRT-10 roadster, 8.3 L V10, 6MT",
    published: "Car and Driver, November 2002 issue",
    source: "https://www.caranddriver.com/reviews/a15136532/dodge-viper-srt-10-road-test/",
    protocol: C_D_PROTOCOL,
    endpoints: &[
        ("0–60 mph", 3.9),
        ("0–100 mph", 8.5),
        ("quarter-mile elapsed", 12.1),
        ("quarter-mile final 66-ft average", 121.0),
        ("70–0 mph", 153.0),
        ("300-ft skidpad", 1.00),
    ],
};

const VIPER_BRAKE_60: RoadTest = RoadTest {
    configuration: VIPER_TEST.configuration,
    published: "Autoweek, November 2003",
    source: "https://www.autoweek.com/news/a2098471/2003-dodge-viper-srt-10-once-bitten-no-one-wants-antidote-vipers-venom/",
    protocol: "Instrumented 60–0 mph. The review identifies Michelin Pilot Sports and gives no run-specific surface or loading.",
    endpoints: &[("60–0 mph", 109.0)],
};

const VIPER_BRAKE_100: RoadTest = RoadTest {
    configuration: VIPER_TEST.configuration,
    published: "Road & Track, August 2003",
    source: "https://www.derekspratt.com/PDFs/Automotive/Other/Road%20%26%20Track%20-%200-100-0%20Comparo%20-%20August%202003.pdf#page=4",
    protocol: "Braking distance within an instrumented 0–100–0 mph run. Test weight 3600 lb. Transition above 100 mph was recorded separately.",
    endpoints: &[("100–0 mph", 290.0)],
};

const CHARGER_TEST: RoadTest = RoadTest {
    configuration: "2006 Dodge Charger SRT8 sedan, 6.1 L, 5AT, Goodyear Eagle F1 Supercar",
    published: "MotorTrend, December 2005 issue",
    source: "https://www.motortrend.com/reviews/2006-dodge-charger-srt8-vs-2005-pontiac-gto-comparison-review",
    protocol: MT_PROTOCOL,
    endpoints: &[
        ("0–30 mph", 2.1),
        ("0–60 mph", 5.0),
        ("0–100 mph", 11.9),
        ("quarter-mile elapsed", 13.5),
        ("quarter-mile final 66-ft average", 106.3),
        ("60–0 mph", 124.0),
    ],
};

const FORD_GT_TEST: RoadTest = RoadTest {
    configuration: "2005 production Ford GT, 550 hp, 6MT, 3520 lb car",
    published: "Car and Driver, August 2005 issue",
    source: "https://www.caranddriver.com/reviews/comparison-test/a15385739/aston-martin-db9-vs-ferrari-f430-ford-gt-lamborghini-gallardo-m-b-sl65-amg-porsche-911-turbo-s-cabriolet-comparison-tests/",
    protocol: C_D_PROTOCOL,
    endpoints: &[
        ("0–60 mph", 3.6),
        ("quarter-mile elapsed", 12.0),
        ("quarter-mile final 66-ft average", 123.0),
        ("70–0 mph", 173.0),
        ("300-ft skidpad", 0.94),
    ],
};

const VANQUISH_TEST: RoadTest = RoadTest {
    configuration: "2002 Aston Martin V12 Vanquish, 454 hp, 6-speed paddle-actuated manual",
    published: "Autoweek, July 22, 2002",
    source: "https://www.autoweek.com/news/a2111261/2002-aston-martin-vanquish-vanquish-your-foes-new-aston-martin-kicks-bum/",
    protocol: "Standing-start test. The driver reported launch wheelspin and a repeatable engine         management intervention about 60 ft into the run. 200-ft skidpad. Rollout unspecified.",
    endpoints: &[
        ("0–30 mph", 2.15),
        ("0–60 mph", 5.06),
        ("0–100 km/h", 5.46),
        ("quarter-mile elapsed", 13.42),
        ("quarter-mile final 66-ft average", 108.6),
        ("60–0 mph", 115.0),
        ("200-ft skidpad", 0.84),
    ],
};

const G500_CLAIM: RoadTest = RoadTest {
    configuration: "US G500 463.249, 5.0 L M113 V8, five-speed automatic",
    published: "Mercedes-Benz USA 2003 introductory training handout, USA Models table",
    source: "https://www.scribd.com/document/18233692/217-HO-01-Intro-ICC-OP-TF-2-17-03",
    protocol: "Preliminary manufacturer figure. Test load, surface, atmosphere and start timing are unspecified.",
    endpoints: &[("0–60 mph", 10.2)],
};

const C_D_BRAKE_AND_PAD: &str = "Instrumented 70–0 mph braking distance and 300-ft-diameter skidpad. The article does not specify run-specific surface or loading.";

const C_D_PERIOD_LAUNCH: &str = "Instrumented standing-start and standing quarter-mile times. The archived panel gives no run-specific rollout or measurement thresholds. The model is timed from throttle application.";
const C_D_MUSTANG_LAUNCH: &str = "Instrumented standing-start and standing quarter-mile times. The archived panel reports omitting 0.3 s for one-foot rollout. The model is timed from its own one-foot crossing.";
pub(super) const ONE_FOOT_METRICS: [&str; 3] = [
    "0–60 mph (1-ft rollout)",
    "0–100 mph (1-ft rollout)",
    "quarter-mile elapsed (1-ft rollout)",
];
pub(super) const THREE_MPH_METRICS: [&str; 3] = [
    "0–60 mph (3-mph rollout)",
    "0–100 mph (3-mph rollout)",
    "quarter-mile elapsed (3-mph rollout)",
];

const ACURA_CL_TEST: RoadTest = RoadTest {
    configuration: "2003 US Acura 3.2CL Type-S coupe, 3.2 L V6, 6MT, Michelin Pilot HX MXM4 215/50VR17, 3481 lb tested curb",
    published: "Car and Driver, July 2002 issue",
    source: "https://www.caranddriver.com/reviews/comparison-test/a60357725/2002-acura-3-2-cl-type-s-vs-2002-bmw-330ci-archive-test/",
    protocol: "Car and Driver's Acura retrospective explicitly identifies this July 2002 panel as using 3-mph rollout. Timing starts at the first rising 3 mph crossing during a standing launch. The simulation keeps the quarter-mile finish at 1320 ft from nominal rest. The original panel's exact distance datum and trap averaging window are unspecified.",
    endpoints: &[
        (THREE_MPH_METRICS[0], 5.9),
        (THREE_MPH_METRICS[1], 15.2),
        (THREE_MPH_METRICS[2], 14.6),
    ],
};

const COBRA_R_TEST: RoadTest = RoadTest {
    configuration: "2000 US Ford SVT Mustang Cobra R, 5.4 L, 6MT",
    published: "Car and Driver, February 2001 issue",
    source: "https://www.caranddriver.com/reviews/comparison-test/a60703249/2001-chevrolet-corvette-zo6-vs-dodge-viper-gts-acr-vs-ford-svt-mustang-cobra-r-archive-test/",
    protocol: C_D_BRAKE_AND_PAD,
    endpoints: &[
        ("0–60 mph", 4.5),
        ("0–100 mph", 10.7),
        ("quarter-mile elapsed", 13.0),
        ("70–0 mph", 169.0),
        ("300-ft skidpad", 0.99),
    ],
};

const COBRA_R_RT_TEST: RoadTest = RoadTest {
    configuration: "2000 US Ford SVT Mustang Cobra R, 5.4 L, 6MT, BFGoodrich g-Force T/A 265/40ZR18",
    published: "Road & Track, April 2000 issue, Cobra R Road Test panel",
    source: "https://bringatrailer.com/wp-content/uploads/2020/10/16019223032498ef18cadCobra-R-04012000-73-scaled.jpg",
    protocol: "Standing acceleration, minimum stop from 60 mph and 200-ft skidpad. Rollout is unspecified. The panel lists 3610 lb curb and 3790 lb test weight. Simulated values use catalog mass. The printed 57/44 front/rear split with driver is inconsistent.",
    endpoints: &[
        ("0–30 mph", 2.0),
        ("0–60 mph", 4.8),
        ("0–100 mph", 10.9),
        ("quarter-mile elapsed", 13.2),
        ("60–0 mph", 123.0),
        ("200-ft skidpad", 0.99),
    ],
};

const MUSTANG_GT_TEST: RoadTest = RoadTest {
    configuration: "2005 US Ford Mustang GT fastback, 4.6 L, 5MT, Pirelli P Zero Nero M+S",
    published: "Car and Driver, December 2004 issue",
    source: "https://www.caranddriver.com/reviews/a15132034/ford-mustang-gt-road-test/",
    protocol: C_D_BRAKE_AND_PAD,
    endpoints: &[
        (ONE_FOOT_METRICS[0], 5.2),
        (ONE_FOOT_METRICS[1], 13.2),
        (ONE_FOOT_METRICS[2], 13.8),
        ("70–0 mph", 183.0),
        ("300-ft skidpad", 0.87),
    ],
};

const COBALT_SS_TEST: RoadTest = RoadTest {
    configuration: "2005 US Chevrolet Cobalt SS Supercharged coupe, 2.0 L LSJ, 5MT, optional Performance Package with Quaife LSD",
    published: "Car and Driver, Chevrolet Cobalt SS Supercharged",
    source: "https://www.caranddriver.com/reviews/a18201562/chevrolet-cobalt-ss-supercharged-short-take-road-test/",
    protocol: C_D_BRAKE_AND_PAD,
    endpoints: &[("70–0 mph", 160.0), ("300-ft skidpad", 0.88)],
};

const SCION_TC_TEST: RoadTest = RoadTest {
    configuration: "2005 US Scion tC liftback, naturally aspirated 2.4 L 2AZ-FE, 5MT, Bridgestone Potenza RE92 215/45R17",
    published: "Car and Driver, August 1, 2004",
    source: "https://www.caranddriver.com/reviews/a15132327/scion-tc-road-test/",
    protocol: "Instrumented standing-start acceleration and quarter mile, 70–0 mph braking and 300-ft-diameter skidpad. The period article does not specify launch technique, rollout, trap timing window, occupied mass or conditions.",
    endpoints: &[
        ("0–60 mph", 7.4),
        ("0–100 mph", 20.9),
        ("quarter-mile elapsed", 15.7),
        ("quarter-mile final 66-ft average", 88.0),
        ("70–0 mph", 179.0),
        ("300-ft skidpad", 0.81),
    ],
};

const CADILLAC_XLR_TEST: RoadTest = RoadTest {
    configuration: "2004 US Cadillac XLR retractable hardtop, 4.6 L Northstar V8, 5AT",
    published: "Car and Driver, October 2003 issue",
    source: "https://www.caranddriver.com/reviews/comparison-test/a73285796/2004-cadilac-jaguar-lexus-mercedes-benz-porsche-luxury-convertible-archive-comparison-test/",
    protocol: C_D_BRAKE_AND_PAD,
    endpoints: &[
        ("0–60 mph", 5.8),
        ("0–100 mph", 14.0),
        ("quarter-mile elapsed", 14.2),
        ("70–0 mph", 182.0),
        ("300-ft skidpad", 0.88),
    ],
};

const CADILLAC_XLR_RT_TEST: RoadTest = RoadTest {
    configuration: CADILLAC_XLR_TEST.configuration,
    published: "Road & Track, July 2003 issue, p. 73",
    source: "https://www.xlr-net.com/specs/2004/RT_2004-Cadillac-XLR_data.pdf#page=1",
    protocol: "Instrumented test at 3840 lb and 48/52 front/rear with driver, on Michelin Pilot HX MXM4 ZP P235/50R18 tires in heavy wind. The article reports its quickest launches at 2500 rpm with brake torque. Timing trigger, rollout and quarter-mile speed window are unspecified.",
    endpoints: &[
        ("0–30 mph", 2.1),
        ("0–60 mph", 5.6),
        ("0–100 mph", 13.3),
        ("quarter-mile elapsed", 14.0),
        ("quarter-mile final 66-ft average", 102.6),
        ("60–0 mph", 122.0),
        ("200-ft skidpad", 0.88),
    ],
};

const CADILLAC_CTS_V_TEST: RoadTest = RoadTest {
    configuration: "2004 US Cadillac CTS-V sedan, 5.7 L LS6, Tremec 6MT, Goodyear Eagle F1",
    published: "MotorTrend, April 2004 issue",
    source: "https://www.motortrend.com/reviews/comparison-2004-cadillac-cts-v-vs-jaguar-s-type-r-archive",
    protocol: "Instrumented standing-start acceleration, quarter mile and 60–0 mph test. The specification table quotes 3850 lb curb weight. Occupied test mass, rollout and trap timing window are unspecified.",
    endpoints: &[
        ("0–30 mph", 2.0),
        ("0–60 mph", 5.1),
        ("0–100 mph", 12.3),
        ("quarter-mile elapsed", 13.48),
        ("quarter-mile final 66-ft average", 105.33),
        ("60–0 mph", 121.0),
    ],
};

const GOLF_R32_TEST: RoadTest = RoadTest {
    configuration: "2008 US Volkswagen Golf R32, 3.2 L, AWD, 6-speed DSG",
    published: "Car and Driver, March 2008 issue",
    source: "https://www.caranddriver.com/reviews/comparison-test/a15147885/subaru-sti-vs-mitsubishi-evo-vs-vw-r32-comparison-tests/",
    protocol: C_D_BRAKE_AND_PAD,
    endpoints: &[
        ("0–60 mph", 5.4),
        ("0–100 mph", 14.9),
        ("quarter-mile elapsed", 14.2),
        ("70–0 mph", 175.0),
        ("300-ft skidpad", 0.89),
    ],
};

const PONTIAC_GTO_TEST: RoadTest = RoadTest {
    configuration: "2004 US Pontiac GTO coupe, 5.7 L LS1, 6MT, BFGoodrich g-Force T/A KDWS",
    published: "Car and Driver, December 2003 issue",
    source: "https://www.caranddriver.com/reviews/a15134185/2004-pontiac-gto-road-test/",
    protocol: C_D_PROTOCOL,
    endpoints: &[
        ("0–60 mph", 5.3),
        ("0–100 mph", 13.4),
        ("quarter-mile elapsed", 14.0),
        ("quarter-mile final 66-ft average", 102.0),
        ("70–0 mph", 185.0),
        ("300-ft skidpad", 0.88),
    ],
};

const DODGE_SRT4_CD_TEST: RoadTest = RoadTest {
    configuration: "2003 US Dodge Neon SRT-4 sedan, 2.4 L turbo, 5MT",
    published: "Car and Driver, May 2003 issue",
    source: "https://www.caranddriver.com/reviews/comparison-test/a15135665/2003-dodge-neon-srt-4-vs-ford-svt-focus-mazdaspeed-protege-nissan-sentra-se-r-spec-v-comparison-tests/",
    protocol: C_D_PROTOCOL,
    endpoints: &[
        ("0–60 mph", 5.6),
        ("quarter-mile elapsed", 14.1),
        ("quarter-mile final 66-ft average", 102.0),
        ("70–0 mph", 167.0),
        ("300-ft skidpad", 0.85),
    ],
};

const DODGE_SRT4_MT_TEST: RoadTest = RoadTest {
    configuration: DODGE_SRT4_CD_TEST.configuration,
    published: "MotorTrend, June 2003 issue",
    source: "https://www.motortrend.com/reviews/2003-dodge-srt-4-vs-ford-svt-focus-vs-mazdaspeed-protege-comparison-test",
    protocol: MT_PROTOCOL,
    endpoints: &[
        ("0–30 mph", 2.1),
        ("0–60 mph", 5.4),
        ("0–100 mph", 13.5),
        ("quarter-mile elapsed", 13.9),
        ("quarter-mile final 66-ft average", 101.9),
        ("60–0 mph", 112.0),
        ("200-ft skidpad", 0.86),
    ],
};

const R32_AUTOMOBILE_TEST: RoadTest = RoadTest {
    configuration: GOLF_R32_TEST.configuration,
    published: "Automobile, December 2007 comparison",
    source: "https://www.motortrend.com/reviews/2007-volkswagen-mkv-gti-2008-r32-comparison",
    protocol: "Standing-start 0–60 mph measured in the comparison with a modified GTI. The R32 arrived on factory all-season tires and its separate braking and cornering tests used the GTI summer tires. Rollout and timing equipment unspecified.",
    endpoints: &[("0–60 mph", 6.2)],
};

const CLK_BLACK_SERIES_TEST: RoadTest = RoadTest {
    configuration: "2008 US Mercedes-Benz CLK 63 AMG Black Series coupe, 6.2 L, 7AT, Pirelli PZero Corsa",
    published: "MotorTrend, First Test: 2008 Mercedes-Benz CLK63 AMG Black Series",
    source: "https://www.motortrend.com/reviews/first-test-2008-mercedes-benz-clk63-amg-black-series-archive",
    protocol: "Instrumented 60–0 and 100–0 mph braking distances. The article gives 3911 lb curb weight.",
    endpoints: &[("60–0 mph", 106.0), ("100–0 mph", 306.0)],
};

const BMW_CSL_SUPERTEST: RoadTest = RoadTest {
    configuration: "2003 European BMW M3 CSL E46, 265 kW, six-speed SMG, Michelin Pilot Sport Cup",
    published: "sport auto Supertest, August 2003, p. 26",
    source: "https://www.m3csl.de/images/misc/sa_supertest/SA_CSL_5.jpg",
    protocol: "Standing-start 0–200 km/h and timed 200–0 km/h stop, reported as separate segments of the 0–200–0 exercise. The publication reports a 1421 kg car. Driver load, timing thresholds, rollout, exact surface and weather are unspecified.",
    endpoints: &[("0–200 km/h", 16.7), ("200–0 km/h", 4.7)],
};

const RANGE_ROVER_UK_MATCH: &str =
    "same model year and supercharged grade, UK claim for North American profile";
const RANGE_ROVER_UK_PROTOCOL: &str = "Land Rover UK performance claims for the Supercharged petrol column. Launch timing, vehicle loading, weather and the maximum-speed limiter mechanism are unspecified. The simulated engine uses the North American SAE rating.";
const RANGE_ROVER_UK: RoadTest = RoadTest {
    configuration: "2008 UK Range Rover Supercharged L322, 4.2 L V8, 6AT",
    published: "Land Rover UK, MY2008 Engines and Performance",
    source: "https://www.allcarcentral.com/Land_Rover-pdf/Land%20Rover_Range%20Rover_2008_UK-Enginesandperformance.pdf#page=2",
    protocol: RANGE_ROVER_UK_PROTOCOL,
    endpoints: &[("0–60 mph", 7.1), ("0–100 km/h", 7.5), ("top speed", 130.0)],
};
const RANGE_ROVER_SPORT_UK: RoadTest = RoadTest {
    configuration: "2008 UK Range Rover Sport Supercharged L320, 4.2 L V8, 6AT",
    published: "Land Rover UK, MY2008 Range Rover Sport Engines and Performance",
    source: "https://allcarcentral.com/Land_Rover-pdf/Land%20Rover_Range_Rover_Sport_2008_UK-Enginesandperformance.pdf#page=2",
    protocol: RANGE_ROVER_UK_PROTOCOL,
    endpoints: &[("0–60 mph", 7.2), ("0–100 km/h", 7.6), ("top speed", 140.0)],
};

pub(super) fn reference(id: &str, metric: &str) -> Option<Reference> {
    if metric == "top speed"
        && let Some(claim) = terminal_reference(id)
    {
        return Some(claim);
    }
    let (test, kind, model_match) = match id {
        "gran-turismo-4/gt4_hond0073" => (
            &NSX_JAPAN_LAUNCH,
            "manufacturer claim",
            "exact Japanese-market 1990 Honda NSX five-speed coupe",
        ),
        "midnight-club-los-angeles/mcla_vp_mit_eclipse_99" => (
            &ECLIPSE_GSX_RUSS,
            "publisher-reported figure",
            "exact model year, trim and transmission",
        ),
        "gran-turismo-4/gt4_acra0009" => (
            &ACURA_CL_TEST,
            "instrumented",
            "exact road-car model with donor-game physical inputs",
        ),
        "gran-turismo-4/gt4_hond0029" => (
            &JAZZ_CVT_CLAIM,
            "manufacturer claim",
            "June 2002 European CVT launch specification for the same grade with a 2001 game label",
        ),
        "midnight-club-los-angeles/mcla_vpd_lr_hse_08" => {
            (&RANGE_ROVER_UK, "manufacturer claim", RANGE_ROVER_UK_MATCH)
        }
        "midnight-club-los-angeles/mcla_vpd_lr_sport_08" => (
            &RANGE_ROVER_SPORT_UK,
            "manufacturer claim",
            RANGE_ROVER_UK_MATCH,
        ),
        "gran-turismo/gt_simulation_hinsn" => (
            &INTEGRA_GS_R_TEST,
            "instrumented",
            "1994 US five-speed GS-R coupe represents the year-unspecified GT1 GS-R",
        ),
        "gran-turismo/gt_simulation_hinrn" => (
            &INTEGRA_TYPE_R_TEST,
            "instrumented",
            "US 1997 coupe acceleration proxy; GT1 ratings and gears match the US engine, while SPEC dimensions differ",
        ),
        "gran-turismo/gt_simulation_ccrvn" => (
            match metric {
                "0–30 mph" | "60–0 mph" | "200-ft skidpad" => &CORVETTE_GRAND_SPORT_RT_TEST,
                _ => &CORVETTE_GRAND_SPORT_TEST,
            },
            "instrumented",
            CORVETTE_GRAND_SPORT_MATCH,
        ),
        "gran-turismo/gt_simulation_dvpgn" => (
            match metric {
                "0–100 mph" | "70–0 mph" | "300-ft skidpad" => &VIPER_GTS_CD_TEST,
                _ => &VIPER_GTS_MT_TEST,
            },
            "instrumented",
            VIPER_GTS_MATCH,
        ),
        "gran-turismo/gt_simulation_ld7cn" => (
            &DB7_COUPE_TEST,
            "instrumented",
            "US launch coupe with matching supercharged six and five-speed manual represents the year-unspecified GT1 DB7",
        ),
        "gran-turismo-4/gt4_chev0013" => (
            &C4_ZR1_TEST,
            "instrumented",
            "exact road-car model with donor-game physical inputs",
        ),
        "gran-turismo-4/gt4_pont0005" => (
            &PONTIAC_GTO_TEST,
            "instrumented",
            "exact road-car model with donor-game physical inputs",
        ),
        "gran-turismo-4/gt4_dodg0003" => (
            if DODGE_SRT4_CD_TEST
                .endpoints
                .iter()
                .any(|(name, _)| *name == metric)
            {
                &DODGE_SRT4_CD_TEST
            } else {
                &DODGE_SRT4_MT_TEST
            },
            "instrumented",
            "exact road-car model with donor-game physical inputs",
        ),
        "gran-turismo-4/gt4_bmw_0011" => (
            &BMW_CSL_SUPERTEST,
            "instrumented",
            "exact road-car model with donor-game physical inputs",
        ),
        NISSAN => (
            &NISSAN_TEST,
            "instrumented",
            "representative trim for asset",
        ),
        "gran-turismo-4/gt4_hond0049" => (
            if metric == "0–100 mph" {
                &S2000_CAR_AND_DRIVER
            } else {
                &S2000_AUTOWEEK
            },
            "instrumented",
            "US AP1 launch model proxy for the 1999 Japanese S2000",
        ),
        "midnight-club-3-remix/mc3_vp_g500_03" => (
            &G500_CLAIM,
            "manufacturer claim",
            "same US model year and powertrain configuration",
        ),
        "gran-turismo-4/gt4_toyt0010" => match metric {
            "60–0 mph" => (&PRIUS_THS_AVTA, "instrumented", PRIUS_THS_MATCH),
            "0–30 mph" | "quarter-mile elapsed" => {
                (&PRIUS_THS_SCE, "instrumented", PRIUS_SCE_MATCH)
            }
            _ => (&PRIUS_THS_TEST, "instrumented", PRIUS_THS_MATCH),
        },
        "gran-turismo-4/gt4_toyt0008" => (
            if metric == "60–0 mph" {
                &PRIUS_THS_II_AVTA
            } else {
                &PRIUS_THS_II_TEST
            },
            "instrumented",
            PRIUS_THS_II_MATCH,
        ),
        "gran-turismo-4/gt4_hond0012" => (&INSIGHT_SCE, "instrumented", INSIGHT_SCE_MATCH),
        "gran-turismo-4/gt4_niss0019" => (
            &CUBE_CVT_TEST,
            "manufacturer test",
            "same launch period, 1.4 L engine and CVT; representative trim",
        ),
        "midnight-club-los-angeles/mcla_vp_am_vantage_07" => (
            &VANTAGE_CLAIM,
            "manufacturer claim",
            "same model year and body",
        ),
        "midnight-club-los-angeles/mcla_vp_chv_corvettez06_07" => (
            &C6_TEST,
            "instrumented",
            "exact model year, trim and transmission",
        ),
        "midnight-club-3-remix/mc3_vp_viper_03" => {
            let test = match metric {
                "60–0 mph" => &VIPER_BRAKE_60,
                "100–0 mph" => &VIPER_BRAKE_100,
                _ => &VIPER_TEST,
            };
            (
                test,
                "instrumented",
                "exact model year, trim and transmission",
            )
        }
        "midnight-club-los-angeles/mcla_vp_dge_charger_06" => (
            &CHARGER_TEST,
            "instrumented",
            "exact model year, trim and transmission",
        ),
        "ford-racing-2/ford_gt" => (
            &FORD_GT_TEST,
            "instrumented",
            "representative production model for asset labeled 2004",
        ),
        "gran-turismo-4/gt4_ford0006" | "gran-turismo-4/gt4_ford0015" => (
            &FORD_GT_TEST,
            "instrumented",
            "exact road-car model with donor-game physical inputs",
        ),
        "gran-turismo-4/gt4_asmt0004" => (
            &VANQUISH_TEST,
            "instrumented",
            "earlier model-year proxy for 2004 Vanquish",
        ),
        "gran-turismo-4/gt4_ford0008" | "ford-racing-2/cobra" => (
            match metric {
                "0–30 mph" | "60–0 mph" | "200-ft skidpad" => &COBRA_R_RT_TEST,
                _ => &COBRA_R_TEST,
            },
            "instrumented",
            "exact model year, trim and transmission",
        ),
        "gran-turismo-4/gt4_ford0011" => (
            &MUSTANG_GT_TEST,
            "instrumented",
            "exact road-car model with donor-game physical inputs",
        ),
        "midnight-club-3-remix/mc3_vp_d_cobalt_05" => (
            &COBALT_SS_TEST,
            "instrumented",
            "same trim with optional limited-slip package unconfirmed for asset",
        ),
        "midnight-club-3-remix/mc3_vp_d_scion_tc_05" => (
            &SCION_TC_TEST,
            "instrumented",
            "exact road-car model with donor-game physical inputs",
        ),
        "midnight-club-3-remix/mc3_vp_d_xlr_04" => {
            let test = match metric {
                "0–30 mph" | "quarter-mile final 66-ft average" | "60–0 mph" | "200-ft skidpad" => {
                    &CADILLAC_XLR_RT_TEST
                }
                _ => &CADILLAC_XLR_TEST,
            };
            (
                test,
                "instrumented",
                "exact model year, trim and transmission",
            )
        }
        "midnight-club-3-remix/mc3_vp_ctsv_04" => (
            &CADILLAC_CTS_V_TEST,
            "instrumented",
            "exact model year, trim and transmission",
        ),
        "midnight-club-los-angeles/mcla_vp_vw_golf_07" => (
            &GOLF_R32_TEST,
            "instrumented",
            "exact model year, trim and transmission",
        ),
        "midnight-club-los-angeles/mcla_vpd_mbz_clk63amg_08" => (
            &CLK_BLACK_SERIES_TEST,
            "instrumented",
            "exact model year, trim and transmission",
        ),
        _ => return None,
    };
    test_reference(id, metric, test, kind, model_match)
}

pub(super) fn additional_reference(id: &str, metric: &str) -> Option<Reference> {
    let (test, model_match) = match (id, metric) {
        (
            "gran-turismo-4/gt4_ford0008" | "ford-racing-2/cobra",
            "0–60 mph" | "0–100 mph" | "quarter-mile elapsed",
        ) => (&COBRA_R_RT_TEST, "exact model year, trim and transmission"),
        (
            "midnight-club-3-remix/mc3_vp_d_xlr_04",
            "0–60 mph" | "0–100 mph" | "quarter-mile elapsed",
        ) => (
            &CADILLAC_XLR_RT_TEST,
            "exact model year, trim and transmission",
        ),
        ("gran-turismo-4/gt4_toyt0010", "0–60 mph") => (&PRIUS_THS_SCE, PRIUS_SCE_MATCH),
        ("gran-turismo-4/gt4_toyt0008", "0–60 mph") => (&PRIUS_THS_II_AVTA, PRIUS_THS_II_MATCH),
        (
            "gran-turismo/gt_simulation_ccrvn",
            "0–60 mph" | "0–100 mph" | "quarter-mile elapsed" | "quarter-mile final 66-ft average",
        ) => (&CORVETTE_GRAND_SPORT_RT_TEST, CORVETTE_GRAND_SPORT_MATCH),
        (
            "gran-turismo/gt_simulation_dvpgn",
            "0–60 mph" | "quarter-mile elapsed" | "quarter-mile final 66-ft average" | "top speed",
        ) => (&VIPER_GTS_CD_TEST, VIPER_GTS_MATCH),
        ("midnight-club-los-angeles/mcla_vp_chv_corvettez06_07", _) => {
            (&C6_REPEAT_TEST, "exact model year, trim and transmission")
        }
        (
            "gran-turismo-4/gt4_dodg0003",
            "0–60 mph" | "quarter-mile elapsed" | "quarter-mile final 66-ft average",
        ) => (
            &DODGE_SRT4_MT_TEST,
            "exact road-car model with donor-game physical inputs",
        ),
        ("midnight-club-los-angeles/mcla_vp_vw_golf_07", "0–60 mph") => (
            &R32_AUTOMOBILE_TEST,
            "exact model year, trim and transmission",
        ),
        _ => return None,
    };
    test_reference(id, metric, test, "instrumented", model_match)
}

fn test_reference(
    id: &str,
    metric: &str,
    test: &RoadTest,
    kind: &'static str,
    model_match: &'static str,
) -> Option<Reference> {
    let (_, value) = test.endpoints.iter().find(|(name, _)| *name == metric)?;
    let note = match (id, metric) {
        ("gran-turismo/gt_simulation_hinsn", "top speed")
        | ("gran-turismo/gt_simulation_ccrvn", "top speed") => Some(
            "Published measured maximum. The venue, averaging interval and direction treatment are unspecified.",
        ),
        ("gran-turismo/gt_simulation_dvpgn", "top speed") => Some(
            "Published measured maximum. The Car and Driver comparison reports gusts up to 12 mph during its top-speed runs.",
        ),
        ("gran-turismo-4/gt4_acra0009", _) => Some(
            "The July 2002 test panel labels the car 2002. Its six-speed manual first went on sale in March 2002 for model year 2003 and matches the GT4 donor gearbox. The test car weighed 3481 lb versus the stock model's 3446 lb curb mass.",
        ),
        (NISSAN, "100–0 mph") => Some(
            "The source’s online unit label is garbled. Feet are inferred from the companion stopping-distance row.",
        ),
        ("gran-turismo-4/gt4_ford0011", _) => Some(
            "Native GT4 gearing identifies the five-speed manual. The road-test vehicle is the 3523 lb specimen, while the physical profile uses Ford's standard 3487 lb curb figure.",
        ),
        ("midnight-club-3-remix/mc3_vp_d_cobalt_05", _) => Some(
            "The measured car has the factory optional Quaife limited-slip differential. The asset's original option package is unspecified.",
        ),
        ("midnight-club-3-remix/mc3_vp_d_scion_tc_05", "quarter-mile final 66-ft average") => Some(
            "The publisher reports 88 mph without a trap timing window. It is compared conditionally with the simulator's final 66-ft average. The tested manual matches the inferred MC3 transmission.",
        ),
        ("midnight-club-3-remix/mc3_vp_d_scion_tc_05", _) => Some(
            "Five donor forward gears distinguish the manual from the US four-speed automatic. The equipped test car's 3016 lb curb reading includes dealer audio and interior-light accessories. Its occupied test mass is unpublished.",
        ),
        (_, "quarter-mile final 66-ft average")
            if [C4_ZR1_TEST.source, C6_REPEAT_TEST.source].contains(&test.source) =>
        {
            Some(
                "The period article reports trap speed without a timing window or sampling location. The simulator averages 1254–1320 ft. A 1300-ft point-speed comparison would use a different convention.",
            )
        }
        (_, "quarter-mile final 66-ft average") => Some(
            "Published quarter-mile speed. The 66-ft comparison is conditional because the period speed window was not established.",
        ),
        _ => None,
    };
    let protocol = match (test.source, metric) {
        (source, metric)
            if source == MUSTANG_GT_TEST.source && ONE_FOOT_METRICS.contains(&metric) =>
        {
            C_D_MUSTANG_LAUNCH
        }
        (source, "0–60 mph" | "0–100 mph" | "quarter-mile elapsed")
            if [
                COBRA_R_TEST.source,
                CADILLAC_XLR_TEST.source,
                GOLF_R32_TEST.source,
            ]
            .contains(&source) =>
        {
            C_D_PERIOD_LAUNCH
        }
        _ => test.protocol,
    };
    Some(Reference {
        value: *value,
        kind,
        model_match,
        configuration: test.configuration,
        published: test.published,
        source: test.source,
        protocol,
        note,
    })
}

fn terminal_reference(id: &str) -> Option<Reference> {
    Some(match id {
        "midnight-club-3-remix/mc3_vp_d_xlr_04" => Reference {
            value: 155.0,
            kind: "electronic governor setting",
            model_match: "same US model year, Northstar 4.6 L and five-speed automatic",
            configuration: CADILLAC_XLR_RT_TEST.configuration,
            published: CADILLAC_XLR_RT_TEST.published,
            source: CADILLAC_XLR_RT_TEST.source,
            protocol: "Road & Track identifies 155 mph as the electronic limit. The simulation uses the same setting as a governing input, so agreement checks implementation of that setting.",
            note: None,
        },
        "gran-turismo-4/gt4_chev0013" => Reference {
            value: 176.0,
            kind: "instrumented",
            model_match: "exact road-car model with donor-game physical inputs",
            configuration: C4_ZR1_TEST.configuration,
            published: C4_ZR1_TEST.published,
            source: C4_ZR1_TEST.source,
            protocol: "Measured maximum on Transportation Research Center of Ohio's 7.5-mile high-speed oval. Direction averaging and run weather are unspecified.",
            note: Some(
                "The original article states that the observed car came from the production line.",
            ),
        },
        "midnight-club-los-angeles/mcla_vp_am_vantage_07" => Reference {
            value: 175.0,
            kind: "manufacturer claim",
            model_match: "same model year, 4.3 L engine and roadster body",
            configuration: "2007 Aston Martin V8 Vantage Roadster, 4.3 L",
            published: VANTAGE_CLAIM.published,
            source: VANTAGE_CLAIM.source,
            protocol: "Advertised maximum. Six-speed manual is standard and Sportshift is optional. The brochure gives no run-specific transmission, roof position, measurement method or weather.",
            note: None,
        },
        "midnight-club-los-angeles/mcla_vp_chv_corvettez06_07" => Reference {
            value: 198.0,
            kind: "manufacturer test",
            model_match: "same model year, LS7 Z06 trim and six-speed manual",
            configuration: "2007 Chevrolet Corvette Z06 C6 coupe, LS7, 6MT",
            published: "Chevrolet, 2007 Corvette brochure",
            source: "https://www.corvsport.com/wp-content/uploads/2023/01/2007-Corvette-Sales-Brochures.pdf#page=15",
            protocol: "Test-track result reported by Chevrolet. Timing, direction and weather are unspecified.",
            note: None,
        },
        "midnight-club-3-remix/mc3_vp_viper_03" => Reference {
            value: 190.0,
            kind: "publication estimate",
            model_match: "exact model year, trim and transmission",
            configuration: VIPER_TEST.configuration,
            published: VIPER_TEST.published,
            source: VIPER_TEST.source,
            protocol: "Car and Driver labels the speed estimated in its instrumented road-test article.",
            note: None,
        },
        "ford-racing-2/ford_gt" | "gran-turismo-4/gt4_ford0006" | "gran-turismo-4/gt4_ford0015" => {
            Reference {
                value: 205.0,
                kind: "manufacturer test",
                model_match: if id == "ford-racing-2/ford_gt" {
                    "representative production model for asset labeled 2004"
                } else {
                    "exact road-car model with donor-game physical inputs"
                },
                configuration: "2005 production Ford GT, 550 hp, 6MT",
                published: "Ford engineering release, June 2004",
                source: "https://www.theautochannel.com/news/2004/06/08/198949.html",
                protocol: "Ford-certified result from its 13 km Nardo durability and high-speed stability trials. The log and speed-averaging interval are unpublished.",
                note: Some(
                    "Nardo is a banked circular course. The simulation uses an unbanked straight.",
                ),
            }
        }
        "gran-turismo-4/gt4_asmt0004" => Reference {
            value: 190.0,
            kind: "manufacturer claim",
            model_match: "standard 460 bhp Vanquish matched to asset; calendar-year 2004 also saw the separately badged S",
            configuration: "Aston Martin V12 Vanquish, 460 bhp, six-speed paddle-actuated manual",
            published: "Aston Martin, 2021 V12 Vanquish retrospective",
            source: "https://media.astonmartin.com/celebrating-20-years-of-v12-vanquish-a-modern-classic/?lang=eng",
            protocol: "Advertised maximum for the original Vanquish. The source gives no run conditions.",
            note: None,
        },
        "gran-turismo-4/gt4_mbnz0014" => Reference {
            value: 250.0 / KMH_PER_MPH,
            kind: "electronic governor setting",
            model_match: "same standard road variant and R230 body",
            configuration: "2004 Mercedes-Benz SL 65 AMG, R230, standard 5-speed automatic",
            published: "Mercedes-Benz Public Archive, 2004–2006 SL 65 AMG",
            source: "https://mercedes-benz-publicarchive.com/marsClassic/en/instance/ko/SL-65-AMG--R-230-E-60-LA-2004---2006.xhtml?oid=2461807",
            protocol: "A nominal 250 km/h electronic limit. This specification is a modeled input and does not supply an instrumented terminal speed.",
            note: None,
        },
        "midnight-club-los-angeles/mcla_vpd_mbz_clk63amg_08" => Reference {
            value: 300.0 / KMH_PER_MPH,
            kind: "electronic governor setting",
            model_match: "same CLK 63 AMG Black Series, sold as MY2008 in the US",
            configuration: "Mercedes-Benz CLK 63 AMG Black Series, C209, 373 kW",
            published: "Mercedes-Benz Media, May 2020 AMG coupé retrospective",
            source: "https://media.mercedes-benz.com/en/article/49324cfc-b572-4f3e-8225-ea5366bedfb8",
            protocol: "A nominal 300 km/h electronic limit. This specification is a modeled input and does not supply an instrumented terminal speed.",
            note: None,
        },
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::{KMH_PER_MPH, additional_reference, reference};

    #[test]
    fn avta_hybrid_references_scope_market_and_metric() {
        let receipt: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../evidence/vehicle-sources/avta-hybrid-check.json"
        ))
        .unwrap();
        for panel in receipt["sources"].as_array().unwrap() {
            let id = panel["vehicle_id"].as_str().unwrap();
            let source = panel["source"].as_str().unwrap();
            assert_eq!(panel["test_market"], "US");
            assert_eq!(panel["roster_market"], "JP");
            for (metric, value) in panel["endpoints"].as_object().unwrap() {
                let comparisons: Vec<_> = [reference(id, metric), additional_reference(id, metric)]
                    .into_iter()
                    .flatten()
                    .filter(|entry| entry.source == source)
                    .collect();
                assert_eq!(comparisons.len(), 1, "{id} {metric} {source}");
                let comparison = &comparisons[0];
                assert_eq!(comparison.value, value.as_f64().unwrap());
                assert_eq!(comparison.kind, "instrumented");
                assert!(comparison.model_match.contains("US"));
                assert!(comparison.model_match.contains("Japanese-market"));
            }
        }
        let gen1 = "gran-turismo-4/gt4_toyt0010";
        let gen2 = "gran-turismo-4/gt4_toyt0008";
        let insight = "gran-turismo-4/gt4_hond0012";
        for (id, magazine_time) in [(gen1, 12.7), (gen2, 9.8)] {
            let primary = reference(id, "0–60 mph").unwrap();
            let repeat = additional_reference(id, "0–60 mph").unwrap();
            let stop = reference(id, "60–0 mph").unwrap();
            assert_eq!(primary.value, magazine_time);
            assert_ne!(primary.source, repeat.source);
            assert!(
                stop.protocol
                    .to_ascii_lowercase()
                    .contains("controlled dry")
            );
            assert!(additional_reference(id, "60–0 mph").is_none());
        }
        let manual = reference(insight, "0–60 mph").unwrap();
        assert!(manual.configuration.contains("five-speed manual"));
        assert!(reference(insight, "60–0 mph").is_none());
        for id in [gen1, gen2, insight] {
            for metric in [
                "0–50 mph",
                "25–0 mph",
                "quarter-mile final 66-ft average",
                "top speed",
            ] {
                assert!(reference(id, metric).is_none());
                assert!(additional_reference(id, metric).is_none());
            }
        }
    }

    #[test]
    fn gt1_period_tests_scope_their_variants_and_protocols() {
        let grand_sport = "gran-turismo/gt_simulation_ccrvn";
        let primary = reference(grand_sport, "0–60 mph").unwrap();
        let repeat = additional_reference(grand_sport, "0–60 mph").unwrap();
        assert_eq!((primary.value, repeat.value), (5.1, 5.2));
        assert_ne!(primary.source, repeat.source);
        assert!(primary.model_match.contains("optional Z51"));
        assert_eq!(reference(grand_sport, "60–0 mph").unwrap().value, 121.0);
        assert_eq!(reference(grand_sport, "70–0 mph").unwrap().value, 164.0);
        assert!(reference("gran-turismo/gt_simulation_ccrcn", "0–60 mph").is_none());

        let type_r = "gran-turismo/gt_simulation_hinrn";
        assert!(
            reference(type_r, "0–60 mph")
                .unwrap()
                .model_match
                .contains("proxy")
        );
        assert!(reference(type_r, "70–0 mph").is_none());

        let viper = "gran-turismo/gt_simulation_dvpgn";
        assert_eq!(reference(viper, "top speed").unwrap().value, 187.3);
        assert_eq!(
            additional_reference(viper, "top speed").unwrap().value,
            186.0
        );
        assert!(reference("gran-turismo/gt_simulation_d_pgr", "top speed").is_none());

        let db7 = "gran-turismo/gt_simulation_ld7cn";
        assert_eq!(reference(db7, "quarter-mile elapsed").unwrap().value, 14.3);
        assert!(reference(db7, "top speed").is_none());
        for other in [
            "gran-turismo/gt_simulation_l_7cn",
            "gran-turismo/gt_simulation_ld7vn",
        ] {
            assert!(reference(other, "0–60 mph").is_none());
        }
    }

    #[test]
    fn jdm_nsx_launch_uses_the_exact_coupe_and_metric_distance() {
        let nsx = "gran-turismo-4/gt4_hond0073";
        let speed = reference(nsx, "0–100 km/h").unwrap();
        let distance = reference(nsx, "standing 400 m").unwrap();
        assert_eq!((speed.value, distance.value), (5.5, 13.6));
        assert_eq!(speed.kind, "manufacturer claim");
        assert_eq!(distance.kind, "manufacturer claim");
        assert_eq!(speed.source, distance.source);
        assert!(reference(nsx, "quarter-mile elapsed").is_none());
        for other in [
            "gran-turismo-4/gt4_hond0074",
            "gran-turismo-4/gt4_hond0037",
            "gran-turismo-4/gt4_acra0003",
            "gran-turismo/gt_simulation_hnsxn",
        ] {
            assert!(reference(other, "standing 400 m").is_none());
        }
    }

    #[test]
    fn jazz_cvt_uses_only_the_european_se_sport_claims() {
        let jazz = "gran-turismo-4/gt4_hond0029";
        let acceleration = reference(jazz, "0–100 km/h").unwrap();
        let speed = reference(jazz, "top speed").unwrap();
        assert_eq!(acceleration.value, 12.3);
        assert_eq!(speed.value, 160.0 / KMH_PER_MPH);
        for claim in [acceleration, speed] {
            assert_eq!(claim.kind, "manufacturer claim");
            assert!(claim.model_match.contains("June 2002 European"));
            assert!(claim.configuration.contains("SE Sport/ES"));
        }
        assert!(reference(jazz, "0–60 mph").is_none());
        for other in ["gt4_spon0001", "gt4_mits0013", "gt4_mits0014"] {
            let id = format!("gran-turismo-4/{other}");
            assert!(reference(&id, "0–100 km/h").is_none());
            assert!(reference(&id, "top speed").is_none());
        }
    }

    #[test]
    fn eclipse_gsx_published_figures_scope_exact_configuration_and_metrics() {
        let gsx = "midnight-club-los-angeles/mcla_vp_mit_eclipse_99";
        for (metric, value) in [("0–60 mph", 6.5), ("quarter-mile elapsed", 15.1)] {
            let published = reference(gsx, metric).unwrap();
            assert_eq!(published.value, value);
            assert_eq!(published.kind, "publisher-reported figure");
            assert_eq!(
                published.model_match,
                "exact model year, trim and transmission"
            );
            assert!(published.protocol.contains("Measurement origin"));
            assert_eq!(
                published.source,
                "https://www.theautochannel.com/vehicles/new/reviews/1999/russ9847.html"
            );
            assert!(additional_reference(gsx, metric).is_none());
            for other in [
                "gran-turismo-4/gt4_mits0006",
                "midnight-club-3-remix/mc3_vp_eclipse_04",
                "midnight-club-los-angeles/mcla_vpd_mit_eclipse_09",
            ] {
                assert!(reference(other, metric).is_none());
            }
        }
        assert!(reference(gsx, "0–100 km/h").is_none());
        assert!(reference(gsx, "quarter-mile final 66-ft average").is_none());
    }

    #[test]
    fn cobra_r_period_panels_keep_original_sources_and_metric_definitions() {
        use super::{COBRA_R_RT_TEST, COBRA_R_TEST};

        for id in ["gran-turismo-4/gt4_ford0008", "ford-racing-2/cobra"] {
            for (metric, value) in [
                ("0–30 mph", 2.0),
                ("60–0 mph", 123.0),
                ("200-ft skidpad", 0.99),
            ] {
                let published = reference(id, metric).unwrap();
                assert_eq!(published.value, value);
                assert_eq!(published.kind, "instrumented");
                assert_eq!(published.source, COBRA_R_RT_TEST.source);
                assert!(additional_reference(id, metric).is_none());
            }
            for (metric, cd_value, rt_value) in [
                ("0–60 mph", 4.5, 4.8),
                ("0–100 mph", 10.7, 10.9),
                ("quarter-mile elapsed", 13.0, 13.2),
            ] {
                let primary = reference(id, metric).unwrap();
                let repeat = additional_reference(id, metric).unwrap();
                assert_eq!((primary.value, repeat.value), (cd_value, rt_value));
                assert_eq!(primary.source, COBRA_R_TEST.source);
                assert_eq!(repeat.source, COBRA_R_RT_TEST.source);
                assert_eq!(
                    repeat.model_match,
                    "exact model year, trim and transmission"
                );
            }
            for (metric, value) in [("70–0 mph", 169.0), ("300-ft skidpad", 0.99)] {
                let published = reference(id, metric).unwrap();
                assert_eq!(
                    (published.value, published.source),
                    (value, COBRA_R_TEST.source)
                );
                assert!(additional_reference(id, metric).is_none());
            }
            for withheld in [
                "quarter-mile exit speed",
                "quarter-mile final 66-ft average",
                "top speed",
            ] {
                assert!(reference(id, withheld).is_none());
                assert!(additional_reference(id, withheld).is_none());
            }
        }
        for other in ["gran-turismo-4/gt4_ford0011", "ford-racing-2/ford_gt"] {
            assert!(reference(other, "200-ft skidpad").is_none());
            assert!(additional_reference(other, "0–60 mph").is_none());
        }
    }
}
