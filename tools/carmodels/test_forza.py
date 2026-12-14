"""Tiny fixtures exercise the local importer without installing game assets."""

import copy
import hashlib
import json
import sqlite3
import struct
import tempfile
import unittest
from pathlib import Path

from calibrate_forza import corrections
from forza_models import preview, verify_model
from import_forza import aero_settings, engine_curve, one


class TestForza(unittest.TestCase):
    def test_wake_preserves_axle_scales_and_checks_panel_drag(self):
        from collections import defaultdict

        settings = defaultdict(lambda: 1.0)
        for key in (
            "Speed",
            "StartZBox",
            "StartZFade",
            "EndZFadeBox",
            "StartXFadeCarWidthScale",
            "EndXFadeCarWidthScale",
            "FollowingFormulaResult",
        ):
            for i in "01":
                settings[f"Drafting\\Draft{key}{i}"] = float(i)
        for key in ("FollowingFormulaDownforceWeight", "FollowingFormulaDragWeight"):
            settings[f"Drafting\\Draft{key}"] = 1.0
        for role in ("Following", "Leading"):
            for i in ("0", "1") if role == "Following" else ("",):
                for panel in ("Front", "Body", "Rear"):
                    settings[f"Drafting\\Draft{role}{panel}DragScale{i}"] = 0.8
                for panel in ("Front", "Rear"):
                    settings[f"Drafting\\Draft{role}{panel}DownforceScale{i}"] = 0.7
        settings[r"Drafting\DraftFollowingFrontDownforceScale1"] = 0.6
        aero = aero_settings(settings)
        self.assertEqual(aero["following"][1], {"drag": 0.8, "front": 0.6, "rear": 0.7})
        self.assertEqual(aero["speed"], [0.0, 1.0])
        settings[r"Drafting\DraftLeadingBodyDragScale"] = 0.9
        with self.assertRaisesRegex(ValueError, "panel drag"):
            aero_settings(settings)

    def test_duplicate_or_missing_stock_is_not_an_arbitrary_upgrade(self):
        db = sqlite3.connect(":memory:")
        self.addCleanup(db.close)
        db.execute("CREATE TABLE Parts (Ordinal, IsStock)")
        db.execute("INSERT INTO Parts VALUES (1,0)")
        with self.assertRaisesRegex(ValueError, "0 matches"):
            one(db, "Parts", "Ordinal", 1, True)
        db.execute("INSERT INTO Parts VALUES (1,1)")
        self.assertEqual(one(db, "Parts", "Ordinal", 1, True), (1, 1))
        db.execute("INSERT INTO Parts VALUES (1,1)")
        with self.assertRaisesRegex(ValueError, "2 matches"):
            one(db, "Parts", "Ordinal", 1, True)

    def test_hybrid_blends_motor_before_normalizing_only_inside_redline(self):
        db = sqlite3.connect(":memory:")
        self.addCleanup(db.close)
        db.row_factory = sqlite3.Row
        db.executescript("""
        CREATE TABLE List_UpgradeEngine AS SELECT 1 Ordinal, 3 EngineID, 1 IsStock;
        CREATE TABLE List_UpgradeEngineCamshaft AS SELECT 3 EngineID, 1 IsStock,
            300 TorqueCurveMaxRPM, 4 NumRPMEntriesArray, 125 StartRPM, 7 TorqueCurveFullThrottleID;
        CREATE TABLE Data_Engine AS SELECT 3 EngineID, 0.1 MomentInertia;
        CREATE TABLE List_UpgradeMotor AS SELECT 1 Ordinal, 4 MotorID, 1 IsStock;
        CREATE TABLE Data_Motor AS SELECT 4 MotorID, 8 TorqueCurveFullThrottleID;
        CREATE TABLE List_TorqueCurve (TorqueCurveID,TorqueScale,NumTorqueValues,v0,v1,v2,v3);
        INSERT INTO List_TorqueCurve VALUES (7,100,4,0.5,1,0.8,5),(8,100,4,1,0,0,0);
        """)
        points, start, inertia = engine_curve(
            db, {"Id": 1, "SimRedlineAngVel": 20.94, "SimPeakTorque": 3}
        )
        self.assertEqual(points[:3], [[0.0, 300.0], [100.0, 200.0], [200.0, 160.0]])
        self.assertEqual((start, inertia), (125, 0.1))

    def test_rejects_substituted_preview_even_under_the_same_name(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            (folder / "previews").mkdir()
            data = json.dumps(
                {"extras": {"source_code": "car", "native": {"native_id": 1}}}
            ).encode()
            raw = (
                struct.pack("<4s4I", b"glTF", 2, len(data) + 20, len(data), 0x4E4F534A)
                + data
            )
            item = {
                "code": "car",
                "file": "previews/car.glb",
                "sha256": hashlib.sha256(raw).hexdigest(),
            }
            path = folder / item["file"]
            path.write_bytes(raw)
            self.assertEqual(preview(folder, item)[1]["native_id"], 1)
            path.write_bytes(raw + b"x")
            with self.assertRaisesRegex(ValueError, "digest"):
                preview(folder, item)

    def test_rejects_truncated_mesh(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "test.fr3d"
            path.write_bytes(struct.pack("<8s4I", b"FR3DCAR2", 0, 0, 9, 3))
            with self.assertRaisesRegex(ValueError, "geometry"):
                verify_model(path)

    def test_brake_fit_separates_the_extra_interval_from_the_complete_stop(self):
        base = {
            "targets": [0.0] * 4 + [40.0, 110.0],
            "efficiency": 0.8,
            "clutch": 0.7,
            "fields": {
                "drag_area_m2": 1.0,
                "tire_mu": 1.0,
                "lateral_mu": 1.0,
                "service_brake_mu": 1.0,
            },
        }
        # Both distances are 4 m too long. The upper-speed interval is correct.
        errors = {
            "t60": 1.0,
            "trap_mps": 1.0,
            "top_mps": 1.0,
            "g60": 1.0,
            "stop60_m": 44 / 40,
            "stop100_m": 114 / 110,
        }
        row = copy.deepcopy(base)
        corrections(row, base, errors)
        self.assertGreater(row["fields"]["service_brake_mu"], 1.1)
        self.assertLess(row["high_speed_brake_mu"], 1.0)
        self.assertAlmostEqual(row["high_speed_brake_mu"], 1 / 1.1**0.1)
        base["targets"][5] = 40.0
        with self.assertRaisesRegex(ValueError, "strictly increasing"):
            corrections(row, base, errors)

    def test_first_gear_fit_is_bounded_and_skips_cvt_and_direct_drive(self):
        base = {
            "efficiency": 0.8,
            "clutch": 1.0,
            "fields": {
                "gears": [3.0, 1.0],
                "drag_area_m2": 1.0,
                "tire_mu": 1.0,
                "lateral_mu": 1.0,
                "service_brake_mu": 1.0,
            },
        }
        errors = {
            "t60": 2.0,
            "trap_mps": 1.0,
            "top_mps": 1.0,
            "g60": 1.0,
            "stop60_m": 1.0,
        }
        row = copy.deepcopy(base)
        corrections(row, base, errors)
        self.assertNotIn("first_efficiency", row)
        corrections(row, base, errors, refine_launch=True)
        self.assertEqual(row["first_efficiency"], 0.98)
        self.assertEqual(row["efficiency"], 0.8)
        for updates in ({"gears": [1.0]}, {"cvt": {"min_ratio": 1.0}}):
            row = copy.deepcopy(base)
            row["fields"].update(updates)
            corrections(row, base, errors, refine_launch=True)
            self.assertNotIn("first_efficiency", row)

    def test_bounded_fit_preserves_gears_and_ignores_held_out_metrics(self):
        base = {
            "efficiency": 0.8,
            "clutch": 0.78,
            "fields": {
                "gears": [3.0, 2.0, 1.0],
                "drag_area_m2": 1.0,
                "tire_mu": 1.0,
                "service_brake_mu": 1.0,
                "lateral_mu": 1.0,
            },
        }
        sample = copy.deepcopy(base)
        errors = {
            "t60": 2.0,
            "top_mps": 2.0,
            "trap_mps": 0.5,
            "stop60_m": 2.0,
            "g60": 0.5,
        }
        for _ in range(8):
            corrections(sample, base, errors)
        self.assertEqual(sample["fields"]["gears"], base["fields"]["gears"])
        self.assertAlmostEqual(sample["fields"]["tire_mu"], 1.15)
        self.assertAlmostEqual(sample["fields"]["service_brake_mu"], 1.18)
        self.assertAlmostEqual(sample["fields"]["drag_area_m2"], 1.2)
        self.assertEqual(sample["clutch"], 1.0)


if __name__ == "__main__":
    unittest.main()
