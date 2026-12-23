"""python3 bench/latency/test_measure.py: what the results are compared with, and that rows are only added (#274)."""
import csv, pathlib, sys, tempfile, unittest

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).parent))
import measure


def row(median, p95, action="STOP lane", host="nuc", path="monitor"):
    return dict(zip(measure.COLUMNS, ["2026-12-23", "abc1234", host, path, action, str(median), str(p95), str(p95), "50", "256"]))


class Compare(unittest.TestCase):
    def test_worse_by_a_fifth_or_by_5_ms_is_said(self):
        self.assertEqual(measure.compare([row(11.9, 12)], [row(10, 12)]), [])
        self.assertIn("median 10.0 → 12.5", measure.compare([row(12.5, 13)], [row(10, 13)])[0])
        self.assertIn("p95 200.0 → 205.5", measure.compare([row(190, 205.5)], [row(190, 200)])[0])
        self.assertEqual(measure.compare([row(5, 5)], [row(190, 200)]), [])

    def test_the_last_run_on_the_same_host_and_path_counts(self):
        before = [row(10, 10), row(30, 30), row(1, 1, host="pi"), row(1, 1, path="cable"), row(1, 1, action="PLAY lane")]
        self.assertEqual(measure.compare([row(30, 30)], before), [])
        self.assertEqual(measure.compare([row(99, 99, host="laptop")], before), [])

    def test_rows_are_only_added(self):
        with tempfile.TemporaryDirectory() as d:
            measure.RESULTS = pathlib.Path(d) / "results.csv"
            measure.add_results([row(1, 2)])
            first = measure.RESULTS.read_text()
            measure.add_results([row(3, 4, action="a, b")])
            self.assertTrue(measure.RESULTS.read_text().startswith(first))
            self.assertEqual([r["action"] for r in measure.read_results()], ["STOP lane", "a, b"])

    def test_the_rows_on_record_are_whole(self):
        with open(measure.ROOT / "bench/latency/results.csv", newline="") as f:
            rows = list(csv.reader(f))
        self.assertEqual(rows[0], measure.COLUMNS)
        self.assertTrue(all(len(r) == len(measure.COLUMNS) for r in rows))


if __name__ == "__main__":
    unittest.main()
