"""Score source-fixed physical controls and isolated same-mass solver replay."""
import argparse
import json
import subprocess
from collections import defaultdict
from pathlib import Path
from statistics import mean

C_D_1993 = "https://www.derekspratt.com/PDFs/Automotive/1994%20Toyota%20Supra/Car%20%26%20Driver%20-%20Toyota%20Supra%20-%20September%201993.pdf"
CONTROLS = {
    "dvpgn": ("period_family", .49, "US 1996 Viper GTS launch drive; measurement conditions unreported",
              "https://www.autoweek.com/news/auto-shows/a1963471/topped-its-lot-more-merely-roadster-roof/"),
    "hinsn": ("period_family", .64, "US 1996 GS-R coupe 5MT 1210 kg, dimensions/ratios agree; GT1 year unspecified",
              "https://acuranews.com/en-US/releases/release-6b63042ee0312d5959491b004c34c9e9-1996-acura-integra-specifications"),
    "hnsxn": ("period_family", .42, "US 1991 Acura NSX 5MT 1365 kg; GT1 Honda label, matching date/chassis/mass, different gearbox ratios",
              "https://acuranews.com/en-US/releases/1991-acura-nsx-specifications"),
    "ccrvn": ("occupancy_estimate", .50, "1996 LT4 US Grand Sport 6MT; estimated with-driver distribution, option configuration unresolved",
              "https://www.roadandtrack.com/new-cars/reviews/a9823/1996-chevrolet-corvette-grand-sport/"),
    "ccrcn": ("other_model_year", .52, "US 1993 C4 LT1 coupe, later 1996 base coupe in GT1", C_D_1993),
    "hpnvn": ("other_model_year", .631, "US 1999 Prelude Type SH scaled front; same US grade/generation, GT1 MY unproven",
              "https://www.caranddriver.com/reviews/a27505060/1999-honda-prelude-type-sh-by-the-numbers/"),
    "tcegn": ("market_proxy", .61, "UK 1994 Celica ST205 5MT; same gearset, different curb mass/market",
              "https://media.toyota.co.uk/wp-content/uploads/sites/5/pdf/Celica-Gen6-GT-Four-UK-launch-pack.pdf#page=31"),
    "tspnn": ("market_proxy", .534, "1993 US Supra Turbo 6MT; Japan RZ donor, curb mass and power differ", C_D_1993),
    "afo7n": ("market_proxy", .50, "1993 US FD RX-7 measured; Japanese Type-R '91 donor", C_D_1993),
    "mgotn": ("market_proxy", .575, "1993 US 3000GT VR4 5MT; Japanese 1992 GTO TT donor, curb mass differs", C_D_1993),
    "nzxsn": ("market_proxy", .537, "1993 US 300ZX Turbo 5MT; Japanese Version S 2-seater TT, not the 2+2", C_D_1993),
}


def simulate(binary, row, fraction, dt):
    command = [str(binary), "--car", row["id"], "--dt", str(dt)]
    (catalog,) = json.loads(subprocess.check_output(command))
    command.extend(["--test-mass-kg", str(catalog["operating_mass_kg"])])
    (base,) = json.loads(subprocess.check_output([*command, "--test-front-fraction", "0.52"]))
    (out,) = json.loads(subprocess.check_output([*command, "--test-front-fraction", str(fraction)]))
    if base["operating_mass_kg"] != out["operating_mass_kg"]:
        raise ValueError(f"Mass changed during front-load comparison for {row['id']}")
    return [{"metric": a["name"], "base": a["value"], "native_fraction": b["value"],
             "reference": a.get("reference"), "reference_delta_before": a.get("delta"),
             "reference_delta_with_native": b.get("delta")}
            for a, b in zip(base["metrics"], out["metrics"], strict=True)]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("native", type=Path, help="Native audit JSON emitted by check_gt1_axle_load.py")
    parser.add_argument("binary", type=Path, help="Compiled vehicle_test executable")
    args = parser.parse_args()
    native = json.loads(args.native.read_text())["selected"]
    rows = {}
    by_cohort = defaultdict(list)
    for code, (kind, target, description, source) in CONTROLS.items():
        row = native[code]
        wheels = row["default"]["front_fraction"]
        sprung = row["default"]["front_sprung_q12"] / 4096
        row_error_pp = {"native_static_total": (wheels-target)*100, "native_sprung_share": (sprung-target)*100,
                        "blind_52": (.52-target)*100}
        rows[code] = {"cohort": kind, "target": target, "native_static_total": wheels,
                      "native_sprung_share": sprung, "target_scope": description, "source": source,
                      "errors_percentage_points": row_error_pp}
        by_cohort[kind].append(row_error_pp)
    by_cohort["all_nonduplicate_controls"] = [r["errors_percentage_points"] for r in rows.values()]
    results = {
        "physical_comparisons": rows,
        "stats": {kind: {method: {"n": len(values), "MAE_pp": mean(abs(row[method]) for row in values),
                                  "max_abs_pp": max(abs(row[method]) for row in values)}
                         for method in values[0]} for kind, values in by_cohort.items()},
        "replays": {code: {hz: simulate(args.binary.resolve(), native[code], rows[code]["native_static_total"], 1/hz) for hz in (120, 240)}
                    for code in ("dvpgn", "ccrvn", "hinsn", "hnsxn", "tcegn", "tspnn")},
    }

    print(json.dumps(results, indent=2))


if __name__ == "__main__":
    main()
