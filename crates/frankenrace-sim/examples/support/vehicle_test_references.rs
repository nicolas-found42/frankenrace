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
    protocol: "Instrumented 60–0 mph braking distance and 200-ft-diameter skidpad. 3840 lb test weight, Michelin Pilot HX MXM4 ZP P235/50R18 tires and heavy wind.",
    endpoints: &[("60–0 mph", 122.0), ("200-ft skidpad", 0.88)],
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
        "gran-turismo-4/gt4_toyt0010" => (
            &PRIUS_THS_TEST,
            "instrumented",
            "same generation and model year, US test of a Japanese-market asset",
        ),
        "gran-turismo-4/gt4_toyt0008" => (
            &PRIUS_THS_II_TEST,
            "instrumented",
            "same generation, US model year 2004 proxy for Japanese-market 2003 Touring",
        ),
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
            &COBRA_R_TEST,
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
        "midnight-club-3-remix/mc3_vp_d_xlr_04" => {
            let test = match metric {
                "60–0 mph" | "200-ft skidpad" => &CADILLAC_XLR_RT_TEST,
                _ => &CADILLAC_XLR_TEST,
            };
            (
                test,
                "instrumented",
                "exact model year, trim and transmission",
            )
        }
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
    use super::{KMH_PER_MPH, reference};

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
}
