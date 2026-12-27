"""python3 packaging/kit/test_load.py: what the load test makes of its numbers (#146). Nothing is played."""
import pathlib, sys, unittest

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).parent))
import load


class Load(unittest.TestCase):
    def test_cpu_time_is_read_whatever_the_program_is_called(self):
        self.assertEqual(load.ticks("7 (a b) c) S " + " ".join(["0"] * 10) + " 120 30 0 0"), 150)

    def test_cpu_is_of_one_core(self):
        # 100 ticks a second: 50 in the first half second, 25 in the second
        mean, top = load.cpu([(0.0, 0), (0.5, 50), (1.0, 75)], 100)
        self.assertEqual((round(mean), round(top)), (75, 100))
        self.assertEqual(load.cpu([(0.0, 5)], 100), (0, 0))

    def test_gaps_are_of_all_outputs(self):
        info = {"channels": {"1": {"outputs": [{"dropouts": 2}, {}]}, "2": {"outputs": [{"dropouts": 1}]}, "3": {}}}
        self.assertEqual(load.gaps(info), 3)

    def test_p95(self):
        self.assertEqual(load.p95(list(range(1, 101))), 95)
        self.assertEqual(load.p95([7]), 7)

    def test_a_gap_a_slow_answer_and_a_hot_computer_are_said(self):
        good = dict(what="songs", cpu=20.0, top=40.0, gaps=0, p95=3.0, worst=9.0)
        self.assertEqual(load.verdict([good], 4, []), [])
        self.assertIn("2 gaps", load.verdict([dict(good, gaps=2)], 4, [])[0])
        self.assertIn("200 ms", load.verdict([dict(good, p95=200.0)], 4, [])[0])
        self.assertIn("busy", load.verdict([dict(good, cpu=310.0)], 4, [])[0])
        self.assertIn("too hot", load.verdict([good], 4, ["it was too hot, and slowed down"])[0])

    def test_what_the_pi_says_of_its_power(self):
        self.assertEqual(load.throttled("throttled=0x0"), [])
        self.assertEqual(len(load.throttled("throttled=0x50005")), 2)
        self.assertEqual(load.throttled("nonsense"), [])

    def test_the_table_has_a_row_for_each_part(self):
        r = dict(what="songs", cpu=20.4, top=40.6, gaps=0, p95=3.04, worst=9.0)
        self.assertEqual(load.table([r]).splitlines()[-1], "| songs | 20 % | 41 % | 0 | 3 ms | 9 ms |")


unittest.main()
