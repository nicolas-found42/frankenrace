"""Build the local FM4 garage from both supplied discs and their carmodels previews."""

import argparse
import hashlib
import json
import math
import sqlite3
import sys
import tempfile
from pathlib import Path

from forza_models import models, preview, verify_model

BENCHMARKS = (
    "SimTimeTo60MPH",
    "SimTimeTo100MPH",
    "SimTimeQuarterMile",
    "SimSpeedQuarterMile",
    "SimBrakeDistance60MPH",
    "SimBrakeDistance100MPH",
    "SimTopSpeed",
    "SimLatGees60MPH",
    "SimLatGees120MPH",
)


def one(db, table, key, value, stock=False):
    # Table and column names are internal constants. Never guess at a stock part.
    sql = f"SELECT * FROM {table} WHERE {key}=?" + (" AND IsStock=1" if stock else "")
    rows = db.execute(sql, (value,)).fetchall()
    if len(rows) != 1:
        raise ValueError(f"{table} {key}={value}: {len(rows)} matches")
    return rows[0]


def curve(row, count):
    return [row[f"v{i}"] for i in range(row[count])]


def compound(db, tire):
    def axis(name):
        group = one(
            db,
            "List_TireFrictionMultiCurve",
            "FrictionMultiCurveID",
            tire[f"FrictionMultiCurve{name}ID"],
        )
        data = []
        for n in (0, 1):
            row = one(
                db,
                "List_TireFrictionCurve",
                "FrictionCurveID",
                group[f"TireFrictionCurveID{n}"],
            )
            data.append(
                [v * row["FrictionScale"] for v in curve(row, "NumCurveValues")]
            )
        return {
            "limit": group["MaxSlip"],
            "loads": [group[k] * 9.80665 for k in ("MinLoadCurve", "MaxLoadCurve")],
            "samples": data,
        }

    def effect(name):
        row = one(
            db, "List_TireAffectCurve", "AffectCurveID", tire[f"AffectCurve{name}ID"]
        )
        return {
            "low": row["MinInput"],
            "high": row["MaxInput"],
            "values": [v * row["OutputScale"] for v in curve(row, "NumValues")],
        }

    return {
        "longitudinal": axis("Longitudinal"),
        "lateral": axis("Lateral"),
        "temperature": effect("TempAffectFriction"),
        "wear": effect("WearAffectFriction"),
        "camber_x": effect("CamberAffectLongFriction"),
        "camber_y": effect("CamberAffectLatFriction"),
    }


def engine_curve(db, car):
    engine = db.execute(
        "SELECT EngineID FROM List_UpgradeEngine WHERE Ordinal=? AND IsStock",
        (car["Id"],),
    ).fetchone()
    if engine:
        cam = one(db, "List_UpgradeEngineCamshaft", "EngineID", engine[0], True)
        inertia = one(db, "Data_Engine", "EngineID", engine[0])["MomentInertia"]
        step = cam["TorqueCurveMaxRPM"] / (cam["NumRPMEntriesArray"] - 1)
        start = cam["StartRPM"]
    else:
        motor = one(db, "List_UpgradeMotor", "Ordinal", car["Id"], True)
        cam = one(db, "Data_Motor", "MotorID", motor["MotorID"])
        inertia, step, start = cam["MomentInertia"], 100, 0
    row = one(db, "List_TorqueCurve", "TorqueCurveID", cam["TorqueCurveFullThrottleID"])
    # Base cam curves precede forced induction and motor blending. Normalize the
    # shape to the stock assembly peak, retaining its power envelope separately.
    values = curve(row, "NumTorqueValues")
    if engine:
        motor = db.execute(
            "SELECT MotorID FROM List_UpgradeMotor WHERE Ordinal=? AND IsStock",
            (car["Id"],),
        ).fetchone()
        if motor:
            motor_spec = one(db, "Data_Motor", "MotorID", motor[0])
            motor_curve = one(
                db,
                "List_TorqueCurve",
                "TorqueCurveID",
                motor_spec["TorqueCurveFullThrottleID"],
            )
            motor_values = curve(motor_curve, "NumTorqueValues")
            values = [
                v * row["TorqueScale"] + motor_values[i] * motor_curve["TorqueScale"]
                for i, v in enumerate(values[: len(motor_values)])
            ]
    redline = car["SimRedlineAngVel"] * 60 / math.tau
    peak = car["SimPeakTorque"] * 100 / max(values[: 1 + round(redline / step)])
    return [[i * step, max(0, v * peak)] for i, v in enumerate(values)], start, inertia


def profile(db, car):
    ordinal = car["Id"]

    def stock(name):
        return one(db, "List_Upgrade" + name, "Ordinal", ordinal, True)

    body = one(db, "Data_CarBody", "Id", stock("CarBody")["CarBodyID"])
    drive = stock("Drivetrain")["DrivetrainID"]
    gearbox = one(db, "List_UpgradeDrivetrainTransmission", "DrivetrainID", drive, True)
    diff = one(db, "List_UpgradeDrivetrainDifferential", "DrivetrainID", drive, True)
    compound_id = stock("TireCompound")["TireCompoundID"]
    tire = one(db, "List_TireCompound", "TireCompoundID", compound_id)
    springs = stock("SpringDamper")
    split = {1: 1, 2: 0, 3: 1 - diff["RearToqueSplit"]}[car["DriveTypeID"]]
    gears = [gearbox[f"GearRatio{i}"] for i in range(1, gearbox["NumGears"])]
    torque, start, inertia = engine_curve(db, car)
    spin_up = None
    if start > 0:
        engine = stock("Engine")["EngineID"]
        cam = one(db, "List_UpgradeEngineCamshaft", "EngineID", engine, True)
        wheel = one(db, "List_UpgradeEngineFlywheel", "EngineID", engine, True)
        spin_up = {
            "idle_rpm": cam["StallRPM"],
            # Estimated from closed-throttle coast in the HL360 458 capture.
            "overrun_scale": 0.15,
            "free_inertia_kg_m2": inertia + wheel["MomentInertia"],
        }
    geom = {
        axis: body["PristineBoundingBoxMax" + axis]
        - body["PristineBoundingBoxMin" + axis]
        for axis in "XYZ"
    }
    rpm = 60 / math.tau
    # Interpret the authored aero forces as N at 50 mph (area conversion is estimated).
    q = 0.5 * 1.225 * (50 * 0.44704) ** 2
    bumper = one(db, "List_UpgradeCarBodyFrontBumper", "CarBodyID", body["Id"], True)
    parts = [
        one(db, "List_AeroPhysics", "AeroPhysicsID", part["AeroPhysicsID"])
        for part in (bumper, stock("RearWing"))
    ]

    def force(part, field):
        return part[field + "0"] + part["DefaultTuneSlider"] * (
            part[field + "1"] - part[field + "0"]
        )

    drag = car["BodyAeroLongitudinalDrag"] + sum(force(p, "Drag") for p in parts)
    downforce = [
        (car["BodyAeroForwardDownforce" + a] + force(p, "Downforce")) / q
        for a, p in zip(("Front", "Rear"), parts)
    ]
    hubs = {
        i: (x, z)
        for i, x, z in db.execute(
            "SELECT PartID,PartPosX,PartPosZ FROM CarPartPositions WHERE Ordinal=? AND PartID BETWEEN 5 AND 8",
            (ordinal,),
        )
    }
    # The preview uses the authored hubs. ModelWheelbase can differ by 80 mm.
    front = (hubs[5][1] + hubs[6][1]) / 2
    rear = (hubs[7][1] + hubs[8][1]) / 2
    fields = {
        "length_m": geom["Z"],
        "width_m": geom["X"],
        "height_m": geom["Y"],
        "height_source": "FM4 body bounds",
        "wheelbase_m": front - rear,
        "front_track_m": hubs[6][0] - hubs[5][0],
        "rear_track_m": hubs[7][0] - hubs[8][0],
        "mass_kg": car["CurbWeight"] * 100,
        "front_weight": car["WeightDistribution"],
        "front_drive_fraction": split,
        "steering_lock_rad": math.radians(car["SteerMaxAngle"]),
        "power_kw": car["SimPeakPower"] / 10,
        "torque_nm": car["SimPeakTorque"] * 100,
        "power_rpm": car["SimPeakAngVel"] * rpm,
        "torque_rpm": car["SimPeakTorqueAngVel"] * rpm,
        "redline_rpm": car["SimRedlineAngVel"] * rpm,
        "torque_curve": torque,
        "electric_drive": len(gears) == 1,
        "gears": gears,
        "final_drive": gearbox["FinalDriveRatio"],
        "reverse_ratio": abs(gearbox["GearRatio0"]),
        "drag_area_m2": drag * car["GameDragScale"] / q,
        "axle_lift_area_m2": downforce,
        "drivetrain_inertia": {
            "front_wheel_kg_m2": tire["MomentInertia"],
            "rear_wheel_kg_m2": tire["MomentInertia"],
            "flywheel_kg_m2": inertia,
            "engine_brake_scale": 0.08,
        },
        "tire_mu": 1,
        "lateral_mu": 0.925,
        "service_brake_mu": 0.86 * stock("Brakes")["GameFrictionScaleBraking"],
    }
    if gearbox["CVTShiftTime"] > 0:
        fields["cvt"] = {"min_ratio": min(gears), "max_ratio": max(gears)}
    tires = {
        "wet_grip_scale": tire["WetFrictionModFrictionScale"],
        "grass_grip_scale": 0.53,
    }
    suspension = {}
    for axle in ("Front", "Rear"):
        a = axle.lower()
        width = car[axle + "TireWidthMM"] / 1000
        tires[a + "_width_m"] = width
        tires[a + "_radius_m"] = (
            car[axle + "WheelDiameterIN"] * 0.0127
            + width * car[axle + "TireAspect"] / 100
        )
        damper = one(
            db,
            "List_SpringDamperPhysics",
            "SpringDamperPhysicsID",
            springs[axle + "SpringDamperPhysicsID"],
        )
        bar = one(
            db,
            "List_AntiSwayPhysics",
            "AntiSwayPhysicsID",
            stock("AntiSway" + axle)["AntiSwayPhysicsID"],
        )
        suspension.update(
            {
                a + "_spring_rate_n_m": damper["DefSpringRate"] * 1000,
                a + "_stabilizer": bar["DefSwaybarStiffness"] / 5,
                "damper_bound_" + a: damper["DefDampenBumpRate"],
                "damper_rebound_" + a: damper["DefDampenReboundRate"],
                "camber_" + a + "_deg": -damper["StaticCamber"],
                "toe_" + a + "_rad": math.radians(damper["StaticToe"]),
                "ride_height_" + a + "_m": damper["DefRideHeight"],
            }
        )
        fields[a + "_diff"] = {
            "kind": "mechanical",
            "initial": 0,
            "accel": diff[axle + "LimitedSlipTorqueAccel"] * 0.03,
            "decel": diff[axle + "LimitedSlipTorqueDecel"] * 0.03,
        }
    fields.update(
        tires=tires,
        suspension=suspension,
        tire_radius_m=split * tires["front_radius_m"]
        + (1 - split) * tires["rear_radius_m"],
    )
    center = None
    if car["DriveTypeID"] == 3 and diff["CenterLimitedSlipTorqueAccel"] > 0:
        center = {
            "capacity_nm": diff["CenterLimitedSlipTorqueAccel"],
            "relative_limit": diff["CenterLimitedSlipRelVelClamp"],
            "reference_nm": diff["CenterLimitedSlipAccelDefInputTorque"],
        }
    return {
        "fields": fields,
        "center": center,
        "compound": compound_id,
        "clutch": 0.78,
        "launch_rpm": start,
        "spin_up": spin_up,
        "shift_s": gearbox["GearShiftTime"],
        "efficiency": 0.955 * car["GameTorqueScale"],
        "steering": {
            "filtered": math.radians(car["SteerMaxAngleFiltered"]),
            "minimum": math.radians(car["SteerSpeedSensitiveMinMaxAngle"]),
            "max_g": car["SteerSpeedSensitiveMaxGees"],
        },
        "steer_rate": math.radians(car["SteerMaxAngVelTurning"]),
        "targets": [car[key] for key in BENCHMARKS],
    }


def aero_settings(settings):
    """Retain the two authored endpoints for each speed and wake curve."""
    draft = {
        key.removeprefix("Drafting\\Draft"): value
        for key, value in settings.items()
        if key.startswith("Drafting\\Draft")
    }

    def pair(name):
        return [draft[name + i] for i in "01"]

    def scales(role, i):
        drag = [
            draft[role + panel + "DragScale" + i] for panel in ("Front", "Body", "Rear")
        ]
        if len(set(drag)) != 1:
            raise ValueError("Separate panel drag scales require separate drag areas")
        return {
            "drag": drag[0],
            "front": draft[role + "FrontDownforceScale" + i],
            "rear": draft[role + "RearDownforceScale" + i],
        }

    return {
        "drag_speed": [settings[f"HighSpeedDragSpeed{i}MetersSec"] for i in "01"],
        "drag_scale": [settings[f"HighSpeedDragScale{i}"] for i in "01"],
        "speed": pair("Speed"),
        "start": pair("StartZBox"),
        "fade": pair("StartZFade"),
        "end": pair("EndZFadeBox"),
        "lateral_start": pair("StartXFadeCarWidthScale"),
        "lateral_end": pair("EndXFadeCarWidthScale"),
        "downforce_weight": draft["FollowingFormulaDownforceWeight"],
        "drag_weight": draft["FollowingFormulaDragWeight"],
        "load": pair("FollowingFormulaResult"),
        "following": [scales("Following", i) for i in "01"],
        "leading": scales("Leading", ""),
    }


def extract(db, directory, settings):
    db.row_factory = sqlite3.Row
    compounds = {
        row["TireCompoundID"]: compound(db, row)
        for row in db.execute("SELECT * FROM List_TireCompound")
    }
    stock = {
        row["Id"]: row
        for row in db.execute(
            "SELECT * FROM Data_Car WHERE IsDrivable AND lower(MediaName)!='nul_car_00'"
        )
    }
    profiles = {key: profile(db, row) for key, row in stock.items()}
    cars, identities = [], {}
    for item in json.loads((directory / "index.json").read_text())["cars"]:
        _, meta = preview(directory, item)
        key = meta["native_id"]
        if key not in stock:
            continue
        code = item["code"]
        row = stock[key]
        if code.removesuffix("_slod") != row["MediaName"].lower():
            raise ValueError(f"Media mismatch for {code}")
        fields = profiles[key]["fields"]
        name = item["display_name"]
        if not name.startswith(meta["manufacturer"]):
            name = meta["manufacturer"] + " " + name
        length, width = fields["length_m"], fields["width_m"]
        canvas = max(length, width * 2) * 1.1
        x, z = length / (2 * canvas), width / (2 * canvas)
        colors = meta["factory_colors"]
        color = colors[0]["srgb8"] if colors else [180] * 3
        model_id = "forza-4/" + code
        cars.append(
            dict(
                id=model_id,
                code="FM4_" + code.upper(),
                name=name,
                game="forza-4",
                game_short="FM4",
                year=str(row["Year"]),
                **{"class": "car"},
                file="",
                length_m=length,
                width_m=width,
                canvas_m=canvas,
                nose_x=x,
                tail_x=-x,
                half_w=z,
                headlamps=[[x, z * 0.7], [x, -z * 0.7]],
                taillamps=[[-x, z * 0.7], [-x, -z * 0.7]],
                accent_hex="#{:02x}{:02x}{:02x}".format(*tuple(color)),
                thumb_sheet=0,
                thumb_idx=0,
            )
        )
        identities[model_id] = key
    if len(identities) != len(cars) or set(identities.values()) != set(stock):
        raise ValueError("Incomplete or duplicated model inventory")
    return {
        "cars": cars,
        "identities": identities,
        "profiles": profiles,
        "compounds": compounds,
        "aero": aero_settings(settings),
        "hz": settings["CarPhysicsUpdateHz"],
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("carmodels", type=Path)
    parser.add_argument("--output", type=Path, default=Path("assets3d"))
    parser.add_argument("--workers", type=int, default=4)
    parser.add_argument("--reuse-models", action="store_true")
    args = parser.parse_args()
    sys.path.insert(0, str(args.carmodels / "tools"))
    from xdvdfs import XdvdfsDisc

    directory = args.carmodels / "dealership/public/forza-4"
    raw = args.carmodels / "games/forza-4/raw"
    discs = json.loads((directory / "index.json").read_text())["discs"]
    if sorted(d["name"] for d in discs) != ["fm4-disc-1.iso", "fm4-disc-2.iso"]:
        raise ValueError("Expected the two source disc records")
    for disc in discs:
        with (raw / disc["name"]).open("rb") as f:
            if hashlib.file_digest(f, "sha256").hexdigest() != disc["sha256"]:
                raise ValueError("Disc and preview source hashes disagree")
    image = XdvdfsDisc(raw / "fm4-disc-1.iso")
    try:

        def read(name):
            entry = next(e for e in image.entries if e["path"] == name)
            return image.region(entry)(0, entry["size"])

        settings = {
            v[0]: float(v[1])
            for line in read("Media/physics/PhysicsSettings.ini").decode().splitlines()
            if (v := line.split())
            and (
                v[0] == "CarPhysicsUpdateHz"
                or v[0].startswith(("HighSpeedDrag", "Drafting\\Draft"))
            )
        }
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "db"
            path.write_bytes(read("Media/db/gamedb.slt"))
            db = sqlite3.connect(f"{path.as_uri()}?mode=ro", uri=True)
            try:
                pack = extract(db, directory, settings)
            finally:
                db.close()
    finally:
        image.close()
    if not args.reuse_models:
        models(directory, args.output, args.workers, pack["cars"])
    for model_id in pack["identities"]:
        verify_model(args.output / "cars" / f"{model_id}.fr3d")
    dest = args.output / "forza-4.json"
    tmp = dest.with_suffix(".tmp")
    tmp.write_text(json.dumps(pack, allow_nan=False, separators=(",", ":")))
    tmp.replace(dest)
    print(f"{len(pack['cars'])} editions, {len(pack['profiles'])} stock profiles")


if __name__ == "__main__":
    main()
