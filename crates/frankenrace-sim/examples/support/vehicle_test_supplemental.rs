//! Audited comparison-only panels. No files are opened and no sources are fetched at runtime.
use super::vehicle_test_references::{
    ONE_FOOT_METRICS, THREE_MPH_METRICS, additional_reference, reference,
};
use frankenrace_sim::car_catalog;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const AUDITED_PANELS: &str =
    include_str!("../../../../evidence/vehicle-sources/motorweek/accepted.json");
const KM77_PANELS: &str = include_str!("../../../../evidence/vehicle-sources/km77/accepted.json");
const LAUNCH_METRICS: [&str; 3] = ["0–60 mph", "0–100 mph", "quarter-mile elapsed"];
pub(super) const RECOVERY_METRICS: [&str; 6] = [
    "80–120 km/h from gear 3",
    "80–120 km/h from gear 4",
    "80–120 km/h from gear 5",
    "80–120 km/h from gear 6",
    "80–120 km/h from gear 7",
    "80–120 km/h from gear 8",
];

#[derive(Clone, Copy, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Timing {
    StandingNoRollout,
    OneFootRollout,
    ThreeMphRollout,
    Unspecified,
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum MatchScope {
    SameConfiguration,
    SameRoadModelDonorInputs,
    MarketProxy,
    ModelYearProxy,
    YearAndMarketProxy,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    schema: u32,
    panels: Vec<Panel>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Panel {
    car_id: String,
    source_test_id: String,
    source: String,
    source_region: String,
    test_model_year: u16,
    test_gear_count: usize,
    transmission: String,
    model_match: String,
    match_scope: MatchScope,
    configuration: String,
    published: String,
    protocol: String,
    timing: Timing,
    independent: bool,
    endpoints: Vec<Endpoint>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum SpeedBasis {
    FinishLineInstantaneous,
    Final66FtAverage,
    ReportedTrapUnknownWindow,
    MeasuredTerminalMaximum,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Endpoint {
    metric: String,
    unit: String,
    value: f64,
    speed_basis: Option<SpeedBasis>,
}

#[derive(Clone, Serialize)]
pub(super) struct SupplementalReference {
    pub(super) value: f64,
    kind: &'static str,
    source_test_id: String,
    source_metric: &'static str,
    source: String,
    source_region: String,
    test_model_year: u16,
    test_gear_count: usize,
    transmission: String,
    model_match: String,
    match_scope: MatchScope,
    configuration: String,
    published: String,
    protocol: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    source_timing: Option<Timing>,
    independent: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<&'static str>,
}

type Endpoints = BTreeMap<&'static str, Vec<SupplementalReference>>;

pub(super) struct Supplemental(BTreeMap<String, Endpoints>);

pub(super) static NO_SUPPLEMENTAL: Supplemental = Supplemental(BTreeMap::new());

fn canonical_source(source: &str) -> &str {
    source
        .split('#')
        .next()
        .unwrap_or(source)
        .trim_end_matches('/')
}

fn metric_unit(name: &str) -> Option<(&'static str, &'static str)> {
    if let Some(&metric) = RECOVERY_METRICS.iter().find(|&&metric| metric == name) {
        return Some((metric, "s"));
    }
    Some(match name {
        "0–30 mph" => ("0–30 mph", "s"),
        "0–60 mph" => ("0–60 mph", "s"),
        "0–100 mph" => ("0–100 mph", "s"),
        "0–100 km/h" => ("0–100 km/h", "s"),
        "80–120 km/h" => ("80–120 km/h", "s"),
        "120–0 km/h" => ("120–0 km/h", "m"),
        "0–200 km/h" => ("0–200 km/h", "s"),
        "200–0 km/h" => ("200–0 km/h", "s"),
        "quarter-mile elapsed" => ("quarter-mile elapsed", "s"),
        "quarter-mile exit speed" => ("quarter-mile exit speed", "mph"),
        "quarter-mile final 66-ft average" => ("quarter-mile final 66-ft average", "mph"),
        "60–0 mph" => ("60–0 mph", "ft"),
        "70–0 mph" => ("70–0 mph", "ft"),
        "100–0 mph" => ("100–0 mph", "ft"),
        "200-ft skidpad" => ("200-ft skidpad", "g"),
        "300-ft skidpad" => ("300-ft skidpad", "g"),
        "top speed" => ("top speed", "mph"),
        _ => return None,
    })
}

fn speed_note(
    metric: &str,
    basis: Option<SpeedBasis>,
) -> Result<Option<&'static str>, &'static str> {
    match (metric, basis) {
        ("quarter-mile exit speed", Some(SpeedBasis::FinishLineInstantaneous))
        | ("quarter-mile final 66-ft average", Some(SpeedBasis::Final66FtAverage)) => Ok(None),
        ("quarter-mile final 66-ft average", Some(SpeedBasis::ReportedTrapUnknownWindow)) => {
            Ok(Some(
                "Published trap speed. The final-66-ft comparison is conditional because the published timing window is unknown.",
            ))
        }
        ("top speed", Some(SpeedBasis::MeasuredTerminalMaximum)) => Ok(Some(
            "Published measured maximum. The simulator scores only a settled terminal run. Site, direction and averaging may differ.",
        )),
        ("quarter-mile exit speed" | "quarter-mile final 66-ft average" | "top speed", _)
        | (_, Some(_)) => Err("speed basis does not support this metric"),
        (_, None) => Ok(None),
    }
}

fn is_launch(name: &str) -> bool {
    name.starts_with("0–") || name == "quarter-mile elapsed"
}

fn timing_metric(name: &'static str, timing: Timing) -> Option<&'static str> {
    if !is_launch(name) {
        return Some(name);
    }
    match timing {
        Timing::StandingNoRollout | Timing::Unspecified => Some(name),
        Timing::OneFootRollout | Timing::ThreeMphRollout => {
            let index = LAUNCH_METRICS.iter().position(|base| *base == name)?;
            Some(match timing {
                Timing::OneFootRollout => ONE_FOOT_METRICS[index],
                _ => THREE_MPH_METRICS[index],
            })
        }
    }
}

fn curated_source_exists(id: &str, base: &str, source: &str) -> bool {
    let same_source = |entry: super::vehicle_test_references::Reference| {
        canonical_source(entry.source_url()) == canonical_source(source)
    };
    [
        Timing::StandingNoRollout,
        Timing::OneFootRollout,
        Timing::ThreeMphRollout,
    ]
    .into_iter()
    .filter_map(|timing| metric_unit(base).and_then(|(name, _)| timing_metric(name, timing)))
    .any(|name| {
        reference(id, name).is_some_and(same_source)
            || additional_reference(id, name).is_some_and(same_source)
    })
}

impl Supplemental {
    pub(super) fn embedded() -> Result<Self, String> {
        Self::parse_sources(&[AUDITED_PANELS, KM77_PANELS])
    }

    #[cfg(test)]
    pub(super) fn parse(raw: &str) -> Result<Self, String> {
        Self::parse_sources(&[raw])
    }

    fn parse_sources(sources: &[&str]) -> Result<Self, String> {
        let mut panels = Vec::new();
        for raw in sources {
            let input: Input =
                serde_json::from_str(raw).map_err(|e| format!("supplemental panels: {e}"))?;
            if input.schema != 1 {
                return Err(format!("unsupported supplemental schema {}", input.schema));
            }
            panels.extend(input.panels);
        }
        let mut index = BTreeMap::<String, Endpoints>::new();
        let mut attached = BTreeSet::new();
        let mut published = BTreeMap::new();
        let mut links = BTreeMap::new();
        for panel in panels {
            let id = panel.car_id.as_str();
            let label = format!("{id} {}", panel.source_test_id);
            let car = car_catalog()
                .by_id(id)
                .ok_or_else(|| format!("{label}: unknown catalog ID"))?;
            let year_matches = car.year.parse::<u16>().ok() == Some(panel.test_model_year);
            let same_year_scope = matches!(
                panel.match_scope,
                MatchScope::SameConfiguration
                    | MatchScope::SameRoadModelDonorInputs
                    | MatchScope::MarketProxy
            );
            if same_year_scope && !year_matches
                || car.running_gear().gear_count != panel.test_gear_count
                || panel.test_gear_count == 0
            {
                return Err(format!(
                    "{label}: test year or gearbox does not match the selected scope"
                ));
            }
            let url = canonical_source(&panel.source);
            if !panel.independent
                || !url.starts_with("https://")
                || url[8..].split('/').next().is_none_or(str::is_empty)
                || panel.source.contains(char::is_whitespace)
                || panel
                    .source_test_id
                    .split_once(':')
                    .is_none_or(|(publisher, test)| publisher.is_empty() || test.is_empty())
                || panel.source_region.len() != 2
                || !panel
                    .source_region
                    .bytes()
                    .all(|byte| byte.is_ascii_uppercase())
                || panel.endpoints.is_empty()
                || [
                    &panel.model_match,
                    &panel.configuration,
                    &panel.published,
                    &panel.protocol,
                    &panel.transmission,
                ]
                .into_iter()
                .any(|part| part.trim().is_empty())
            {
                return Err(format!(
                    "{label}: incomplete or non-independent source metadata"
                ));
            }
            for endpoint in &panel.endpoints {
                if let Some(index) = RECOVERY_METRICS
                    .iter()
                    .position(|&name| name == endpoint.metric)
                    && !super::recovery::supports(&car.running_gear(), index + 3)
                {
                    return Err(format!(
                        "{label}: selected vehicle cannot start this geared recovery"
                    ));
                }
                let (base, unit) = metric_unit(&endpoint.metric)
                    .ok_or_else(|| format!("{label}: unsupported endpoint {}", endpoint.metric))?;
                let note = speed_note(base, endpoint.speed_basis)
                    .map_err(|error| format!("{label}: {error} for {base}"))?;
                let metric = timing_metric(base, panel.timing)
                    .ok_or_else(|| format!("{label}: no supported rollout scenario for {base}"))?;
                if endpoint.unit != unit || !endpoint.value.is_finite() || endpoint.value <= 0.0 {
                    return Err(format!("{label}: invalid value or units for {base}"));
                }
                let specimen = (
                    panel.source_test_id.clone(),
                    panel.configuration.clone(),
                    base,
                );
                if !attached.insert((id.to_owned(), specimen.clone()))
                    || curated_source_exists(id, base, &panel.source)
                {
                    return Err(format!(
                        "{label}: duplicate original observation for {base}"
                    ));
                }
                // Distinct configurations at one article URL are separate observations.
                // A second publisher ID must not relabel an already identified observation.
                let link = (url.to_owned(), panel.configuration.clone(), base);
                if let Some(previous) = links.insert(link, panel.source_test_id.clone())
                    && previous != panel.source_test_id
                {
                    return Err(format!("{label}: conflicting IDs for the same observation"));
                }
                let observation = (url.to_owned(), endpoint.value, metric, endpoint.speed_basis);
                if let Some(previous) = published.insert(specimen, observation.clone())
                    && previous != observation
                {
                    return Err(format!(
                        "{label}: inconsistent reused original observation for {base}"
                    ));
                }
                index
                    .entry(id.to_owned())
                    .or_default()
                    .entry(metric)
                    .or_default()
                    .push(SupplementalReference {
                        value: endpoint.value,
                        kind: "instrumented",
                        source_test_id: panel.source_test_id.clone(),
                        source_metric: base,
                        source: panel.source.clone(),
                        source_region: panel.source_region.clone(),
                        test_model_year: panel.test_model_year,
                        test_gear_count: panel.test_gear_count,
                        transmission: panel.transmission.clone(),
                        model_match: panel.model_match.clone(),
                        match_scope: panel.match_scope,
                        configuration: panel.configuration.clone(),
                        published: panel.published.clone(),
                        protocol: panel.protocol.clone(),
                        source_timing: is_launch(base).then_some(panel.timing),
                        independent: panel.independent,
                        note,
                    });
            }
        }
        Ok(Self(index))
    }

    pub(super) fn get(&self, id: &str, metric: &'static str) -> &[SupplementalReference] {
        self.0
            .get(id)
            .and_then(|endpoints| endpoints.get(metric))
            .map_or(&[], Vec::as_slice)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn scion() -> Value {
        let mut input: Value = serde_json::from_str(AUDITED_PANELS).unwrap();
        input["panels"].as_array_mut().unwrap().truncate(1);
        input
    }

    #[test]
    fn supplemental_metadata_rejects_wrong_configuration_units_and_source_identity() {
        for (field, value, error) in [
            ("test_model_year", json!(2006), "year or gearbox"),
            ("test_gear_count", json!(4), "year or gearbox"),
            ("independent", json!(false), "non-independent"),
            ("source_region", json!("USA"), "source metadata"),
        ] {
            let mut input = scion();
            input["panels"][0][field] = value;
            assert!(
                Supplemental::parse(&input.to_string())
                    .err()
                    .unwrap()
                    .contains(error)
            );
        }
        let mut input = scion();
        input["panels"][0]["endpoints"][2]["unit"] = json!("m");
        assert!(
            Supplemental::parse(&input.to_string())
                .err()
                .unwrap()
                .contains("units")
        );

        let mut input = scion();
        let duplicate = input["panels"][0].clone();
        input["panels"].as_array_mut().unwrap().push(duplicate);
        assert!(
            Supplemental::parse(&input.to_string())
                .err()
                .unwrap()
                .contains("duplicate")
        );

        let mut input = scion();
        input["panels"][0]["source"] =
            json!("https://www.caranddriver.com/reviews/a15132327/scion-tc-road-test/#data");
        assert!(
            Supplemental::parse(&input.to_string())
                .err()
                .unwrap()
                .contains("duplicate original")
        );
    }

    #[test]
    fn supplemental_article_allows_distinct_specimens_and_shared_observation() {
        let mut input = scion();
        let first = input["panels"][0].clone();
        let mut ford = first.clone();
        ford["car_id"] = json!("gran-turismo-4/gt4_ford0006");
        ford["configuration"] = json!("2005 US Ford GT, synthetic test fixture");
        ford["test_gear_count"] = json!(6);
        ford["endpoints"][0]["value"] = json!(3.7);
        let mut repeated = ford.clone();
        repeated["car_id"] = json!("gran-turismo-4/gt4_ford0015");
        input["panels"] = json!([first, ford, repeated]);
        for article_id in ["motorweek:1662", "motorweek:fixture-ford"] {
            input["panels"][1]["source_test_id"] = json!(article_id);
            input["panels"][2]["source_test_id"] = json!(article_id);
            let panels = Supplemental::parse(&input.to_string()).unwrap();
            assert_eq!(
                panels.get("gran-turismo-4/gt4_ford0015", "0–60 mph")[0].value,
                3.7
            );
        }
        input["panels"][2]["endpoints"][0]["value"] = json!(4.0);
        assert!(
            Supplemental::parse(&input.to_string())
                .err()
                .unwrap()
                .contains("inconsistent reused")
        );
    }

    #[test]
    fn supplemental_top_speed_requires_measured_terminal_basis() {
        let mut input = scion();
        input["panels"][0]["endpoints"][1] =
            json!({"metric":"top speed","unit":"mph","value":125.0});
        assert!(
            Supplemental::parse(&input.to_string())
                .err()
                .unwrap()
                .contains("speed basis")
        );
        input["panels"][0]["endpoints"][1]["speed_basis"] = json!("measured_terminal_maximum");
        let supplements = Supplemental::parse(&input.to_string()).unwrap();
        let id = input["panels"][0]["car_id"].as_str().unwrap();
        let report = super::super::metric(id, "top speed", "mph", None, &supplements);
        assert!(report.reference.is_some());
        assert_eq!(report.delta, None);
        let report = super::super::metric(id, "top speed", "mph", Some(124.0), &supplements);
        assert_eq!(report.delta, Some(-1.0));
    }

    #[test]
    fn supplemental_quarter_speed_requires_identified_speed_protocol() {
        let mut input = scion();
        input["panels"][0]["endpoints"][1] =
            json!({"metric":"quarter-mile exit speed","unit":"mph","value":87.0});
        assert!(
            Supplemental::parse(&input.to_string())
                .err()
                .unwrap()
                .contains("speed basis")
        );
        input["panels"][0]["endpoints"][1]["metric"] = json!("quarter-mile final 66-ft average");
        input["panels"][0]["endpoints"][1]["speed_basis"] = json!("reported_trap_unknown_window");
        let panels = Supplemental::parse(&input.to_string()).unwrap();
        let id = input["panels"][0]["car_id"].as_str().unwrap();
        assert!(
            panels.get(id, "quarter-mile final 66-ft average")[0]
                .note
                .is_some()
        );
        assert!(panels.get(id, "quarter-mile exit speed").is_empty());
    }
}
