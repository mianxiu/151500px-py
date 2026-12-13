import json
import unittest
from unittest.mock import Mock

from Modules.exportBounds import classify_bounds, measure_main, shrink_main, BoundaryError


class BoundaryTests(unittest.TestCase):
    def test_edge_subject_is_not_full(self):
        for bounds in ([0, 50, 300, 150], [0, 0, 300, 150], [0, 50, 400, 150]):
            self.assertEqual(classify_bounds(bounds, 400, 200, 0), "edge_subject")
        self.assertEqual(classify_bounds([20, 30, 180, 350], 200, 400, 0), "subject")

    def test_full_requires_alpha_coverage_and_four_borders(self):
        for width, height in ((400, 200), (200, 400), (200, 201)):
            bounds = [0, 0, width, height]
            self.assertEqual(classify_bounds(bounds, width, height, 0), "full_canvas")
            for missing in (None, -1, 1, 5000):
                self.assertEqual(classify_bounds(bounds, width, height, missing), "edge_subject")

    def test_tolerance_and_off_canvas_bounds(self):
        self.assertEqual(classify_bounds([1, 1, 399, 199], 400, 200, 0), "full_canvas")
        self.assertEqual(classify_bounds([2, 2, 398, 198], 400, 200, 0), "subject")
        self.assertEqual(classify_bounds([-100, -50, 600, 250], 400, 200, 0), "full_canvas")
        with self.assertRaises(BoundaryError):
            classify_bounds([-200, 0, -100, 50], 400, 200, 0)

    def test_empty_nonfinite_and_invalid_measurements_fail_explicitly(self):
        for bounds in ([], [0, 0, 0, 0], [5, 5, 3, 3], [0, 0, float("nan"), 10]):
            with self.assertRaises(BoundaryError):
                classify_bounds(bounds, 400, 200, 0)
        for value in ("not json", "[]", "[0,0,400,200,400,200,-5]", "[0,0,400,200,400,200,NaN]"):
            with self.assertRaises(BoundaryError):
                measure_main(Mock(doJavaScript=Mock(return_value=value)))

    def test_shrink_remeasures_actual_bounds_at_configured_target(self):
        for bounds, target, after in (([100, 100, 3100, 2100], 1500, [475, 350, 2725, 1850]),
                                      ([0, 0, 4000, 4000], 2500, [750, 750, 3250, 3250])):
            app = Mock()
            app.doJavaScript.side_effect = [None, json.dumps(after + [5000, 5000, -1])]
            result = shrink_main(app, {"bounds": bounds, "kind": "subject"}, target)
            self.assertEqual(result["bounds"], after)
            self.assertEqual(min(after[2] - after[0], after[3] - after[1]), target)
            self.assertEqual(app.doJavaScript.call_count, 2)

    def test_full_canvas_and_small_subject_are_not_source_shrunk(self):
        app = Mock()
        for measurement in ({"bounds": [0, 0, 4000, 2000], "kind": "full_canvas"},
                            {"bounds": [0, 0, 600, 400], "kind": "edge_subject"}):
            self.assertIs(shrink_main(app, measurement, 1500), measurement)
        app.doJavaScript.assert_not_called()

    def test_shrink_failure_is_reported_as_boundary_error(self):
        app = Mock(doJavaScript=Mock(side_effect=RuntimeError("transform failed")))
        with self.assertRaisesRegex(BoundaryError, "缩小失败"):
            shrink_main(app, {"bounds": [0, 0, 4000, 3000], "kind": "edge_subject"}, 1500)


if __name__ == "__main__":
    unittest.main()
