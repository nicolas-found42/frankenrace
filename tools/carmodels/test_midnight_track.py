import unittest

from tools.carmodels.extract_additional_stock import centered_mcla_tire, centered_track, retain_model_axles


class MidnightTrackTests(unittest.TestCase):
    def test_axle_order_and_centering_are_required(self):
        self.assertEqual(centered_track((-0.7, 0.3, -1.0), (0.7, 0.3, -1.0), front=True), 1.4)
        self.assertEqual(centered_track((-0.8, 0.3, 1.0), (0.8, 0.3, 1.0), front=False), 1.6)
        for left, right in (
            ((-0.7, 0.3, 1.0), (0.7, 0.3, 1.0)),
            ((-0.7, 0.3, -1.0), (0.71, 0.3, -1.0)),
            ((-0.7, 0.3, -1.0), (0.7, 0.3, -1.01)),
            ((-0.7, 0.3, -1.0), (0.7, 0.31, -1.0)),
        ):
            with self.subTest(left=left, right=right):
                self.assertIsNone(centered_track(left, right, front=True))

    def test_mcla_tire_midplane_requires_root_and_lateral_axis(self):
        glb = {
            "meshes": [{"primitives": [{"attributes": {"POSITION": 0}}]}],
            "accessors": [{"min": [-1, -1, -1], "max": [1, 1, 1]}],
        }
        matrix = [-0.2, 0, 0, 0, 0, 0.3, 0, 0, 0, 0, -0.3, 0, 0.7, 0.3, -1, 1]
        tire = (1, {"mesh": 0, "matrix": matrix})
        self.assertTrue(centered_mcla_tire(glb, {1}, tire))
        self.assertFalse(centered_mcla_tire(glb, {0}, tire))
        glb["accessors"][0]["max"][0] = 0.9
        self.assertFalse(centered_mcla_tire(glb, {1}, tire))
        glb["accessors"][0]["max"][0] = 1
        matrix[8] = 0.1
        self.assertFalse(centered_mcla_tire(glb, {1}, tire))

    def test_front_and_rear_precedence_are_independent(self):
        for published, expected in (
            ({"rear_track_m": 1.7}, {"front_track_m": 1.4}),
            ({"front_track_m": 1.5}, {"rear_track_m": 1.6}),
        ):
            with self.subTest(published=published):
                profiles = {}
                retain_model_axles(
                    profiles, "example", published, None, {"front": 1.4, "rear": 1.6},
                    "MCLA", "class estimates", "original model geometry",
                )
                row = profiles["example"]
                self.assertEqual({key: value for key, value in row.items() if key.endswith("_m")}, expected)
                if "front_track_m" in expected:
                    self.assertTrue(row["front_track_source"].endswith("(original rest pose)"))
