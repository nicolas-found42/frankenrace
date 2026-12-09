"""Replay OEM engine, driveline and curb-mass specifications for two reviewed EPA controls."""

import argparse
import hashlib
import html
import json
import re
import subprocess
import tempfile
from decimal import Decimal
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
EVIDENCE = REPO / "evidence/vehicle-sources/oem-engine"
G500 = "midnight-club-3-remix/mc3_vp_g500_03"
SILVERADO = "midnight-club-3-remix/mc3_vp_silverado_ss_04"
FT_LBF_NM = Decimal("0.3048") * Decimal("4.4482216152605")
LB_KG = Decimal("0.45359237")


def require(condition, message):
    if not condition:
        raise ValueError(message)


def load(path):
    return json.loads(path.read_text(encoding="utf-8"))


def checksum(path):
    with path.open("rb") as blob:
        return hashlib.file_digest(blob, "sha256").hexdigest()


def match_once(pattern, value, label, flags=0):
    matches = list(re.finditer(pattern, value, flags))
    require(len(matches) == 1, f"expected one {label}, found {len(matches)}")
    return matches[0]


def power_pair(raw, expected_hp):
    pair = re.fullmatch(r"(\d+) hp(?:/| @ )(\d+) rpm", raw)
    require(pair is not None, f"expected mechanical hp paired with rpm: {raw!r}")
    require(
        int(pair[1]) == expected_hp,
        f"power differs from the reviewed EPA control: {raw!r}",
    )
    return int(pair[2])


def torque_pair(raw):
    pair = re.fullmatch(r"(\d+) (Nm|lb\.-ft\.)(?:/| @ )(\d+) rpm", raw)
    require(
        pair is not None, f"expected torque in Nm or lb.-ft. paired with rpm: {raw!r}"
    )
    torque = int(pair[1])
    rpm = int(pair[3])
    if pair[2] == "lb.-ft.":
        return float(Decimal(torque) * FT_LBF_NM), rpm
    return torque, rpm


def select_g500(receipt):
    require(
        (receipt["year"], receipt["market"], receipt["page"])
        == (2003, "United States", 312),
        "manual year, market, or printed page differs from the reviewed control",
    )
    selected = [
        row
        for row in receipt["rows"]
        if (row["model"], row["type"], row["engine"], row["displacement_cuin"])
        == ("G 500", "463.249", "113", 303.0)
    ]
    require(len(selected) == 1, "expected the exact standard G 500 column")
    return selected[0]


def g500_fields(receipt, expected_hp):
    row = select_g500(receipt)
    require(
        row["power_label"] == "Output acc. to SAE J 1349", "wrong power source label"
    )
    require(
        row["torque_label"] == "Maximum torque acc. to SAE J 1349",
        "wrong torque source label",
    )
    rpm = power_pair(row["power"], expected_hp)
    si = re.fullmatch(r"(\d+) kW/(\d+) rpm", row["power_si"])
    require(
        si is not None
        and int(si[2]) == rpm
        and abs(int(si[1]) - expected_hp * 0.745699872) < 0.5,
        "the manufacturer SI equivalent contradicts the mechanical hp rating",
    )
    torque, torque_rpm = torque_pair(row["torque"])
    require(
        row["limit_label"] == "Maximum engine speed", "wrong engine speed source label"
    )
    limit = re.fullmatch(r"(\d+) rpm", row["limit"])
    require(limit is not None and int(limit[1]) > rpm, "invalid maximum engine speed")
    return {
        "power_rpm": (rpm, "rpm", row["power_label"], row["power"]),
        "torque_nm": (torque, "N·m", row["torque_label"], row["torque"]),
        "torque_rpm": (torque_rpm, "rpm", row["torque_label"], row["torque"]),
        "redline_rpm": (int(limit[1]), "rpm", row["limit_label"], row["limit"]),
    }


def silverado_fields(page, expected_hp):
    require(
        "04CHESILSPE01" in page, "missing MY2004 Chevrolet Silverado sheet identifier"
    )
    match_once(
        r"^\s*Silverado SS AWD\s", page, "2004 Silverado SS AWD price row", re.MULTILINE
    )
    section = match_once(
        r"^\s*Vortec high-output 6000 V8 SFI[^\n]*\n((?:[^\n]*\n){3})",
        page,
        "high-output 6000 V8 section",
        re.MULTILINE,
    )[1]
    require(
        "standard on Silverado SS models" in section,
        "engine section does not name Silverado SS",
    )
    power = match_once(r"^\s*(\d+ hp @ \d+ rpm)\b", section, "rated hp", re.MULTILINE)[
        1
    ]
    torque = match_once(
        r"^\s*(\d+) (lb\.-ft\.) of torque @ (\d+ rpm)\b",
        section,
        "rated torque",
        re.MULTILINE,
    )
    torque_raw = f"{torque[1]} {torque[2]} @ {torque[3]}"
    peak, torque_rpm = torque_pair(torque_raw)
    return {
        "power_rpm": (
            power_pair(power, expected_hp),
            "rpm",
            "High-output Vortec 6000 horsepower",
            power,
        ),
        "torque_nm": (peak, "N·m", "High-output Vortec 6000 torque", torque_raw),
        "torque_rpm": (torque_rpm, "rpm", "High-output Vortec 6000 torque", torque_raw),
    }


def confirm_g500_vin(page):
    require("Model Year 2003" in page, "wrong Mercedes-Benz VIN table year")
    match_once(
        r"YR49\s+W463 \(G-Class\)\s+G500\s+4-door MPV\s+MB 5\.0 Liter[^\n]*292 Net b",
        page,
        "G500 W463 VIN table entry",
    )


def g500_curb_mass(cover, imprint, specification, corroboration, expected_hp):
    require(
        "217 HO Intro" in cover and "2-17-03" in cover,
        "wrong G-Class training handout revision",
    )
    require(
        "Copyright Mercedes-Benz USA, LLC, 2003" in imprint,
        "wrong G-Class training handout market or date",
    )
    match_once(
        r"^ *USA Models\s*\n *G500 +G55 AMG\s*\n *463\.249 +463\.246\s*$",
        specification,
        "USA Models G500/G55 column order",
        re.MULTILINE,
    )
    match_once(
        rf"^\s*• Engine: +5\.0 V8 +5\.5 V8\s*\n\s*• Horse power: +{expected_hp} hp +349 hp\s*$",
        specification,
        "reviewed 5.0-liter G500 rating",
        re.MULTILINE,
    )
    pounds = match_once(
        r"^\s*• (Curb weight): +(\d+ lbs\.) +5540 lbs\.\s*$",
        specification,
        "curb weight in the G500 column",
        re.MULTILINE,
    )
    curb_lb = int(pounds[2].split()[0])
    mass_kg = curb_lb * LB_KG
    match_once(
        r"^SUSPENSION AND STEERING +G 500 +G 55 AMG\s*$",
        corroboration,
        "G-Class brochure G500/G55 column order",
        re.MULTILINE,
    )
    match_once(
        rf"^\s*Curb weight +{curb_lb:,} lb/{round(mass_kg):,} kg +5,540 lb/2,512 kg\s*$",
        corroboration,
        "corroborating G500 curb weight",
        re.MULTILINE,
    )
    return float(mass_kg), "kg", pounds[1], pounds[2]


def confirm_g500_transfer_case(source, year):
    match_once(
        rf"<title>GF28\.10-P-0002GA[^<]*{year} Mercedes Benz G 500 \(463\.249\)"
        r" V8-5\.0L \(113\.962\)[^<]*</title>",
        source,
        f"MY{year} G500 WIS transfer case application",
    )
    text = " ".join(html.unescape(re.sub(r"<[^>]*>", " ", source)).split())
    match_once(
        r"MODEL 463\.244 /245 /247 /248 /249 /250 /254 /303 /309 /322 /323 /332 /333 "
        r"/340 /341 up to 31\.8\.08 with TRANSFER CASE 750\.654",
        text,
        "463.249 WIS 750.654 transfer case",
    )
    require(
        'A "HIGH" on-road driving' in text and "D Differential lock engaged" in text,
        "WIS must identify HIGH on-road and differential lock as separate cases",
    )


def g500_drive_fraction(specification):
    match_once(
        r"^ENGINE +G 500 +G 55 AMG\s*$",
        specification,
        "G-Class brochure G500/G55 column order",
        re.MULTILINE,
    )
    split = match_once(
        r"^\s*Drive system (Permanent full-time 4-wheel drive, with (\d+)/(\d+) "
        r"front/rear torque split) and mechanically locking center, rear and front "
        r"differentials, sequentially activated by driver\.",
        specification,
        "nominal permanent-drive front/rear split",
        re.MULTILINE,
    )
    front, rear = int(split[2]), int(split[3])
    require(
        (front, rear) == (50, 50),
        "nominal split differs from reviewed 50:50 front:rear",
    )
    return front / 100, "fraction", "Drive system", split[1]


def confirm_silverado_kit(page):
    require(
        "2004 Chevrolet Silverado Truck Restoration Kit" in page,
        "wrong Chevrolet kit year",
    )
    section = match_once(
        r"Silverado SS taps into Chevy heritage\s*(.*?)\s*New Silverado 1500 Crew Cabs",
        page,
        "Silverado SS application in original GM kit",
        re.DOTALL,
    )[1]
    for phrase in (
        "1500 Extended Cab",
        "345 horsepower",
        "380",
        "four-speed automatic",
        "full-time, all-wheel-drive (AWD) viscous-coupled transfer case",
    ):
        require(
            phrase in section, f"missing Silverado SS application evidence: {phrase}"
        )


def silverado_drive_fraction(option_page, transfer_page):
    for page in (option_page, transfer_page):
        require(
            "2004 Chevrolet Silverado Truck Restoration Kit" in page,
            "wrong Chevrolet kit year",
        )
    match_once(
        r"^NP3\s+\[?Transfer Case, All-Wheel Drive\b",
        option_page,
        "NP3 all-wheel-drive option",
        re.MULTILINE,
    )
    section = match_once(
        r"Transfer Case - NVG 149-NP3 \(One Speed Automatic\)\s+"
        r"(The NVG 149 RPO NP3 is a single speed, single mode transfer case\.[^\n]*"
        r"(?:\n[^\n]+)+)",
        transfer_page,
        "NVG 149-NP3 normal specification",
    )[1]
    section = " ".join(section.split())
    require("full-time all wheel drive" in section, "wrong transfer-case drive mode")
    split = match_once(
        r"splits the torque, normally (\d+) percent to the front wheels "
        r"and (\d+) percent to the rear wheels\.",
        section,
        "normal front and rear torque split",
    )
    front, rear = int(split[1]), int(split[2])
    require(
        (front, rear) == (38, 62),
        "nominal split differs from reviewed 38:62 front:rear",
    )
    return (
        front / 100,
        "fraction",
        "Planetary differential normal torque split",
        split[0],
    )


def source_file(directory, entry, restore):
    path = directory / entry["file"]
    if restore and not path.is_file():
        with tempfile.NamedTemporaryFile(dir=directory) as staged:
            subprocess.run(
                [
                    "curl",
                    "--fail",
                    "--silent",
                    "--show-error",
                    "--location",
                    "--max-time",
                    "45",
                    "--output",
                    staged.name,
                    entry["url"].split("#", 1)[0],
                ],
                check=True,
            )
            require(
                checksum(Path(staged.name)) == entry["sha256"],
                f"download hash differs: {path.name}",
            )
            path.write_bytes(Path(staged.name).read_bytes())
    require(checksum(path) == entry["sha256"], f"source hash differs: {path.name}")
    return path


def pdf_text(path, page):
    return subprocess.check_output(
        ["pdftotext", "-layout", "-f", str(page), "-l", str(page), str(path), "-"],
        text=True,
    )


def pdf_ocr(path, page, mode=6):
    png = subprocess.check_output(
        [
            "pdftoppm",
            "-f",
            str(page),
            "-l",
            str(page),
            "-r",
            "180",
            "-gray",
            "-png",
            str(path),
        ],
    )
    return subprocess.check_output(
        ["tesseract", "stdin", "stdout", "--psm", str(mode)],
        input=png,
    ).decode("utf-8")


def accepted(fields, source, entry, source_sha256, hash_scope, identity_reference):
    out = {
        "source": source,
        "references": [entry["url"], identity_reference],
        "field_sources": {},
    }
    for field, (value, unit, label, raw) in fields.items():
        out[field] = value
        provenance = {
            "value": value,
            "unit": unit,
            "source_url": entry["url"],
            "source_sha256": source_sha256,
            "hash_scope": hash_scope,
            "locator": entry["locator"],
            "source_label": label,
            "source_value": raw,
        }
        if field == "redline_rpm":
            provenance["interpretation"] = (
                "Published maximum engine speed as a modeled limit; fuel-cut behavior is unspecified."
            )
        out["field_sources"][field] = provenance
    return out


def controls():
    anchors = load(REPO / "tools/vehicle_specs/epa/anchors.json")
    approved = load(REPO / "evidence/vehicle-sources/epa/accepted.json")
    expected = {
        G500: (2003, "United States", "Mercedes Benz", ["G500"], 303, 292, ["L5"], "4"),
        SILVERADO: (
            2004,
            "United States",
            "General Motors",
            ["K1500 SILVERADO AWD"],
            364,
            345,
            ["L4"],
            "4",
        ),
    }
    keys = (
        "year",
        "market",
        "maker",
        "models",
        "cubic_inches",
        "rated_hp",
        "transmissions",
        "drive",
    )
    for asset, identity in expected.items():
        require(asset in approved, f"missing accepted EPA road-load control: {asset}")
        require(
            tuple(anchors[asset][key] for key in keys) == identity
            and anchors[asset]["scope"] == "single_native_configuration",
            f"EPA control identity changed: {asset}",
        )
    return anchors


def run(directory, restore=False):
    entries = load(EVIDENCE / "source-manifest.json")
    anchors = controls()
    directory.mkdir(parents=True, exist_ok=True)
    mercedes = entries["g500_manual"]
    receipt = EVIDENCE / mercedes["receipt"]
    digest = checksum(receipt)
    require(
        digest == mercedes["receipt_sha256"],
        "reviewed G500 factual receipt hash differs",
    )
    vin = entries["g500_identity"]
    confirm_g500_vin(pdf_text(source_file(directory, vin, restore), vin["page"]))
    training = entries["g500_curb_mass"]
    handout = source_file(directory, training, restore)
    brochure = entries["g500_curb_mass_corroboration"]
    brochure_path = source_file(directory, brochure, restore)
    mass = g500_curb_mass(
        pdf_text(handout, training["cover_page"]),
        pdf_text(handout, training["imprint_page"]),
        pdf_text(handout, training["page"]),
        pdf_text(brochure_path, brochure["page"]),
        anchors[G500]["rated_hp"],
    )
    g500 = accepted(
        g500_fields(load(receipt), anchors[G500]["rated_hp"]),
        "Mercedes-Benz USA 2003 G-Class Operator's Manual and USA Models training handout",
        mercedes,
        digest,
        "reviewed factual receipt",
        vin["url"],
    )
    curb = accepted(
        {"mass_kg": mass},
        g500["source"],
        training,
        training["sha256"],
        "source PDF",
        brochure["url"],
    )
    g500["references"].extend(curb["references"])
    g500["mass_kg"] = curb["mass_kg"]
    g500["field_sources"]["mass_kg"] = curb["field_sources"]["mass_kg"]
    g500["field_sources"]["mass_kg"]["interpretation"] = (
        "Published U.S. stock curb weight, converted from pounds; "
        "the handout does not document a weigh-in or exact test loading."
    )
    g500["field_sources"]["mass_kg"]["corroborating_reference"] = brochure["url"]
    transfer_case = entries["g500_transfer_case"]
    manuals = entries["g500_transfer_case_application"]
    require(
        tuple(manual["year"] for manual in manuals) == (2003, 2004),
        "G500 transfer-case evidence must cover the exact and brochure model years",
    )
    for manual in manuals:
        confirm_g500_transfer_case(
            source_file(directory, manual, restore).read_text(encoding="utf-8"),
            manual["year"],
        )
    g500_drive = accepted(
        {
            "front_drive_fraction": g500_drive_fraction(
                pdf_text(brochure_path, transfer_case["page"])
            )
        },
        g500["source"],
        transfer_case,
        brochure["sha256"],
        "source PDF",
        manuals[0]["url"],
    )
    g500["references"].extend([*g500_drive["references"], manuals[1]["url"]])
    g500["front_drive_fraction"] = g500_drive["front_drive_fraction"]
    field = g500_drive["field_sources"]["front_drive_fraction"]
    field["interpretation"] = (
        "Nominal full-time front torque fraction for the 750.654 center differential "
        "with the driver-operated locks disengaged."
    )
    field["application_sources"] = [
        {
            "source_url": manual["url"],
            "source_sha256": manual["sha256"],
            "locator": manual["locator"],
            "model_year": manual["year"],
        }
        for manual in manuals
    ]
    g500["field_sources"]["front_drive_fraction"] = field
    gm = entries["silverado_specification"]
    gm_fields = silverado_fields(
        pdf_text(source_file(directory, gm, restore), gm["page"]),
        anchors[SILVERADO]["rated_hp"],
    )
    kit = entries["silverado_identity"]
    kit_path = source_file(directory, kit, restore)
    confirm_silverado_kit(pdf_ocr(kit_path, kit["page"]))
    options = entries["silverado_transfer_options"]
    transfer = entries["silverado_transfer_case"]
    fraction = silverado_drive_fraction(
        pdf_ocr(kit_path, options["page"], mode=11),
        pdf_ocr(kit_path, transfer["page"]),
    )
    silverado = accepted(
        gm_fields,
        "Chevrolet 2004 Silverado specification sheet and Truck Restoration Kit",
        gm,
        gm["sha256"],
        "source PDF",
        kit["url"],
    )
    drive = accepted(
        {"front_drive_fraction": fraction},
        silverado["source"],
        transfer,
        kit["sha256"],
        "source PDF",
        options["url"],
    )
    silverado["references"].extend(drive["references"])
    silverado["front_drive_fraction"] = drive["front_drive_fraction"]
    field = drive["field_sources"]["front_drive_fraction"]
    field["interpretation"] = (
        "Nominal front torque fraction of the full-time AWD planetary differential. "
        "The viscous coupling's slip-dependent bias is unspecified here."
    )
    field["application_references"] = [kit["url"], options["url"]]
    silverado["field_sources"]["front_drive_fraction"] = field
    return {
        G500: g500,
        SILVERADO: silverado,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "source_dir", type=Path, help="scratch directory for source documents"
    )
    parser.add_argument(
        "--restore", action="store_true", help="restore missing public sources"
    )
    args = parser.parse_args()
    try:
        print(
            json.dumps(
                run(args.source_dir, args.restore),
                indent=2,
            )
        )
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
