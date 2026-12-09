"""Fetch and fingerprint the Swiss FEDRO passenger-approval workbook and JSON records."""
import hashlib
import json
import shutil
from urllib.request import Request, urlopen

ASTRA = ("https://opendata.astra.admin.ch/ivzod/4000-Typengenehmigungen_TAS/"
         "4300-Datensaetze/TAS_Personenwagen.xlsb")

STR_FIELDS = (
    "chTypeApprovalNumber", "businessId", "versionNo", "dateOfApproval",
    "dateOfLastChange", "cancelationDate", "dateOfApprovalExpiry",
    "vehicleCategoryCode", "makeName", "commercialName", "type", "variant", "version",
    "typeApprovalNumber", "typeApprovalNumberExtFrom", "typeApprovalNumberExtTo",
    "chVehicleBodyFormCode", "chNrOfDoors", "engineType", "engineCapacity", "driveType",
    "gearboxEmissions1.chGearboxType", "gearboxEmissions2.chGearboxType",
    "gearboxEmissions3.chGearboxType", "gearboxEmissions4.chGearboxType",
)
NUM_FIELDS = (
    "lengthMinimum", "lengthMaximum", "widthMinimum", "widthMaximum",
    "axleSpacingMinimum12", "axleSpacingMaximum12",
    "chMassOfTheVehicleInRunningOrderMinimum", "chMassOfTheVehicleInRunningOrderMaximum",
    "maximumNetPower", "engineSpeedMaximumNetPower", "maximumTorque", "engineSpeedMaximumTorque",
    "maximumSpeedMechanicGearboxFrom", "maximumSpeedMechanicGearboxTo",
    "maximumSpeedAutomaticGearboxFrom", "maximumSpeedAutomaticGearboxTo",
)

def open_url(url):
    return urlopen(Request(url, headers={"User-Agent": "Frankenrace bulk vehicle evidence/1"}), timeout=100)


def fetch_astra(cache, refresh):
    path = cache / ASTRA.rsplit("/", 1)[-1]
    receipt_path = path.with_suffix(".receipt.json")
    receipt = {}
    if refresh or not path.exists():
        temp = path.with_suffix(".part")
        with open_url(ASTRA) as response, temp.open("wb") as output:
            receipt = {key: response.headers[key] for key in ("ETag", "Last-Modified")
                       if response.headers.get(key)}
            shutil.copyfileobj(response, output)
        temp.replace(path)
        receipt_path.write_text(json.dumps(receipt))
    elif receipt_path.exists():
        receipt = json.loads(receipt_path.read_text())
    with path.open("rb") as file:
        digest = hashlib.file_digest(file, "sha256").hexdigest()
    return path, {"url": ASTRA, "bytes": path.stat().st_size, "sha256": digest, **receipt}


def number(value):
    normalized = str(value).replace(",", ".")
    try:
        numeric = float(normalized)
    except ValueError as exc:
        raise ValueError(f"Unexpected numeric value {value!r}") from exc
    return int(numeric) if numeric.is_integer() else numeric


def fetch_approvals(cache, approvals, *, refresh=False):
    """Return official German JSON records and proof of the exact response bytes."""
    directory = ASTRA.rsplit("/", 2)[0] + "/4100-json-Files/"
    records = {}
    receipts = {}
    for approval in sorted(approvals):
        path = cache / f"MV_{approval}.json"
        url = directory + path.name
        if refresh or not path.exists():
            with open_url(url) as response:
                raw = response.read()
            path.write_bytes(raw)
        else:
            raw = path.read_bytes()
        receipts[approval] = {"url": url, "bytes": len(raw),
                              "sha256": hashlib.sha256(raw).hexdigest()}
        for row in json.loads(raw):
            if row["languageCode"] == "de" and row["chTypeApprovalNumber"] == approval:
                key = approval + ":" + str(row["versionNo"])
                if key in records:
                    raise ValueError(f"Repeated German approval record {key}")
                records[key] = row
    return records, receipts
