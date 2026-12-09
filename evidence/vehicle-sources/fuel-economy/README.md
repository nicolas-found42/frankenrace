# US federal fuel economy family matches

The adapter compares catalog entries to every configuration in a FuelEconomy.gov `(year, make, baseModel)` family. Its pinned ZIP contains 50,744 configuration rows. Both methods use the same US assignment and stock-road eligibility filters for field qualification. The exact-label audit also reports less-qualified search hits for comparison. [FuelEconomy.gov downloads](https://www.fueleconomy.gov/feg/download.shtml) · [Field documentation](https://www.fueleconomy.gov/feg/ws/index.shtml)

| Result | Exact label | Token-boundary family prefix |
| --- | ---: | ---: |
| Unique candidates from stock catalog profiles with independent US assignment and explicit make | 9 | 7 |
| Candidates unique to this route | 7 | 5 |
| Qualified axle values in standalone comparison | 4 | 1 |
| Qualified physical gear counts in standalone comparison | 0 | 0 |
| Accepted fields added by the route in the combined adapter | 4 | 0 |

The exact audit found 55 unique search hits across the 1,262-entry catalog. Of those, 24 had an explicit make and nine also met stock and US-assignment criteria. The prefix method starts with the 50 catalog entries whose authored metadata independently specifies a US stock configuration. It requires the federal make and all base-model tokens to begin the catalog title, same model year, and extra trim or body tokens. Explicit competing market and non-stock markers are ineligible. If multiple families plausibly match, no prefix match qualifies. The exact route has priority where both methods independently suggest the same family. The prefix route independently validates the Lotus Esprit’s rear driven axle, which the exact route already supplies.

## What the extra candidates established

| Catalog entry | Federal family | Family axle | Physical gear counts listed |
| --- | --- | --- | --- |
| 2003 Acura CL 3.2 Type-S | CL | Front | 5, 6 |
| 2001 Acura Integra Type R | Integra | Front | 4, 5 |
| 2005 Ford Mustang GT | Mustang | Rear | 5 |
| 2000 Ford Mustang SVT Cobra R | Mustang | Rear | 4, 5, 6 |
| 2003 Honda Accord Coupe EX V6 (US) | Accord | Front | 5, 6 |

These five prefixes are consistent with all five already-authored axle fields. The 2005 Mustang family has a single federal gear count, which is already authored. The CL, Integra, 2000 Mustang, and Accord include different counts across the full family. The adapter consequently adds no runtime values via the prefix route in this release. It remains available by default for future candidates that clear the same checks.

For drive, every row must specify the same axle layout. A federal four-wheel/AWD description cannot supply the front torque fraction. For `gear_count`, every row must identify the same physical stepped forward count. Codes for conventional manual, automatic, lockup, select-shift automatic, and automated-manual transmissions can qualify. Explicit variable transmissions (including virtual select-shift steps), ambiguous descriptions, absent labels, EV and fuel-cell configurations are excluded. A conventional stepped description may have EPA’s separate `CLKUP` control annotation for the lockup clutch. The physical count must fit the simulator’s eight slots and agree with existing donor and effective ratios/counts. Direct and estimated authored fields take precedence. [Official transmission code definitions](https://www.fueleconomy.gov/feg/findacarhelp.shtml#trany) · [Fuel economy guide](https://www.fueleconomy.gov/feg/pdfs/guides/FEG2019.pdf#page=3)

The four retained drive fields are the 2002 Lotus Esprit V8, 2008 Cadillac XLR-V, 2008 Mercedes-Benz CL65 AMG, and 2009 Mitsubishi Eclipse. Each accepted field carries the release digest, source column, values for all family row IDs, identity lookup method, and catalog US market reference. The complete 2009 Eclipse family includes eight EPA configurations, covering the body styles and transmission variants under that family.

## Qualification checks

The 45 checks use the pinned raw data and focused in-memory mutations. The original 2005 Ford GT family proves a real positive gear count when the existing authored values are withheld for the control. The same check verifies that the real, authored rows are preserved. Negative controls cover wrong year, missing make, token continuation, race, concept and market conflicts, multiple plausible families, mixed and unknown axle data, mixed or malformed gear counts, CVT, EV, fuel cell, capacity limits, and conflicting donor or effective gearing.

From the repository root, fetch the source archive and produce the effective catalog JSON with the Rust `vehicle_inputs` example. The Python verifier requires only the standard library. It checks the archive’s pinned SHA-256 before reading it, reruns all 45 controls, and compares all three artifacts byte for byte. FuelEconomy.gov can replace its download at the same URL. If the checksum differs, supply a saved copy of the pinned archive.

```sh
work=$(mktemp -d)
curl --fail --location \
  https://www.fueleconomy.gov/feg/epadata/vehicles.csv.zip \
  --output "$work/vehicles.csv.zip"
cargo run --locked --quiet -p frankenrace-sim --example vehicle_inputs \
  > "$work/vehicle-inputs.json"
tools/vehicle_specs/check_fuel_economy.py \
  "$work/vehicles.csv.zip" "$work/vehicle-inputs.json"
```

Repeat the verifier command with `--write` to regenerate all three evidence files. Use `--output-dir PATH` to generate or check a scratch directory. The compact method comparison records only the exact and prefix identities that met the stock and US criteria. The importer’s existing `--output` option still provides the complete audit when needed.

[Accepted fields](accepted.json) · [Method comparison and configuration rows](method-comparison.json) · [Qualification check results](qualification-checks.json)
