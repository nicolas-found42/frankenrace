"""Synthetic input fixtures for the offline inspector and loopback packet format."""

import sqlite3
import struct
import tempfile
import unittest
from contextlib import closing
from pathlib import Path

from forza_telemetry import HEADER, decode, packets, replay
from physics_inspector import sessions, stock_records


def packet(stamp=0, driving=1):
    data = bytearray(311)
    struct.pack_into("<iIfff", data, 0, driving, stamp, 7000, 800, 1234.5)
    struct.pack_into("<4f", data, 100, 1, 2, 3, 4)
    struct.pack_into("<BBBBBb", data, 303, 255, 0, 0, 0, 1, -127)
    return bytes(data)


class InspectorTests(unittest.TestCase):
    def test_reset_and_lossless_storage(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "sample"
            raw = [packet(0), packet(17), packet(1)]
            path.write_bytes(
                b"".join(HEADER.pack(t, 311) + p for t, p in enumerate(raw))
            )
            rows = list(packets(path))
            self.assertEqual([p for _, p in rows], raw)
            self.assertEqual(
                [(r["run"], r["frame"]) for r, _ in rows], [(0, 0), (0, 1), (1, 0)]
            )
            for n in (1, 13, 322):
                path.write_bytes((HEADER.pack(0, 311) + raw[0])[:n])
                with self.assertRaises(ValueError):
                    list(packets(path))

    def test_sessions_preserve_file_boundaries(self):
        with tempfile.TemporaryDirectory() as folder:
            paths = [Path(folder) / str(i) for i in range(2)]
            for n, path in enumerate(paths):
                path.write_bytes(HEADER.pack(1, 311) + packet(10 + n))
            rows = [(r["capture"], r["run"], r["frame"]) for r, _ in sessions(paths)]
            self.assertEqual(rows, [(0, 0, 0), (1, 1, 0)])

    def test_only_report_written_channels(self):
        row = decode(packet())
        self.assertEqual(row["rpm"], 1234.5)
        self.assertEqual(row["rr_rad_s"], 4)
        self.assertNotIn("yaw_rad_s", row)
        self.assertNotIn("fl_surface_rumble", row)
        self.assertIsNone(decode(packet(driving=0))["rpm"])
        with self.assertRaises(ValueError):
            decode(packet() + bytes(13))
        invalid = bytearray(packet())
        struct.pack_into("<f", invalid, 244, float("nan"))
        with self.assertRaises(ValueError):
            decode(invalid)

    def test_replay_uses_end_of_interval_observations(self):
        first = decode(packet())
        second = decode(packet(17))
        second.update(speed_mps=1.5, throttle=0, frame=1)
        sample = replay([first, second], "a", "fixture")["samples"][0]
        self.assertEqual(sample["throttle"], 1)
        self.assertEqual(sample["steer"], 1)
        self.assertEqual(sample["speed_mps"], 1.5)
        self.assertEqual(sample["wheel_rad_s"], [1, 2, 3, 4])
        for change in (
            {"timestamp_ms": 33},
            {"gear": 0},
            {"driving": 0},
            {"handbrake": 1},
            {"clutch": 1},
        ):
            with self.subTest(change=change), self.assertRaises(ValueError):
                replay([first, second | change], "a", "fixture")
        with self.assertRaises(ValueError):
            replay([first | {"speed_mps": 5}, second], "a", "fixture")

    def test_resolve_only_stock_parts(self):
        with closing(sqlite3.connect(":memory:")) as db:
            db.executescript("""
                CREATE TABLE Data_Car(Id);
                INSERT INTO Data_Car VALUES (5),(6);
                CREATE TABLE List_UpgradeEngine(Ordinal,EngineID,IsStock);
                INSERT INTO List_UpgradeEngine VALUES (5,22,1),(5,23,0);
                CREATE TABLE List_UpgradeEngineFlywheel(EngineID,MomentInertia,IsStock);
                INSERT INTO List_UpgradeEngineFlywheel VALUES (22,0.1,1),(23,0.2,1);
                CREATE TABLE Data_Engine(EngineID);
                INSERT INTO Data_Engine VALUES(22),(23);
                CREATE TABLE Data_Motor(MotorID);
                CREATE TABLE Data_Drivetrain(DrivetrainID);
                CREATE TABLE Data_CarBody(Id);
                CREATE TABLE List_TireCompound(TireCompoundID);
                CREATE TABLE List_TireFrictionMultiCurve(FrictionMultiCurveID);
                CREATE TABLE List_TireFrictionCurve(FrictionCurveID);
                CREATE TABLE List_TireAffectCurve(AffectCurveID);
                CREATE TABLE List_AntiSwayPhysics(AntiSwayPhysicsID);
                CREATE TABLE List_SpringDamperPhysics(SpringDamperPhysicsID);
                CREATE TABLE List_AeroPhysics(AeroPhysicsID);
                CREATE TABLE List_TorqueCurve(TorqueCurveID);
            """)
            records = stock_records(db)
            self.assertEqual(records[5]["Data_Engine"]["EngineID"], 22)
            self.assertEqual(
                records[5]["List_UpgradeEngineFlywheel"][0]["MomentInertia"], 0.1
            )
            self.assertNotIn("Data_Engine", records[6])


if __name__ == "__main__":
    unittest.main()
