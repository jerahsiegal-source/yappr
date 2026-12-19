import json
import os
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

from report import compare, report, stats


class Reporting(unittest.TestCase):
    def test_nearest_rank_and_mad(self):
        self.assertEqual(stats([1, 5, 9, 10, 80]), (9, 80, 4))

    def test_gate(self):
        a = [99, 100, 101, 100, 102]
        self.assertEqual(compare(a, a, False)[2], "no-worse")
        self.assertIn("unmet", compare(a, a, True)[2])
        self.assertEqual(compare(a, [80]*5, True)[2], "better")
        self.assertEqual(compare(a, [80]*4+[110], False)[2], "worse")
        self.assertEqual(compare(a[:1], [1], True)[2], "insufficient")

    def test_unmatched_inputs_and_failure(self):
        with tempfile.TemporaryDirectory() as tmp:
            a, b = Path(tmp)/"a", Path(tmp)/"b"
            for folder in (a,b):
                folder.mkdir()
                for i in range(5):
                    row = dict(app=folder.name,suite="rules",iteration=i,
                               settings={},load={},metrics={"paste_s":1},input_sha256=folder.name)
                    (folder/f"{i}.json").write_text(json.dumps(row))
            self.assertIn("inputs differ",report(a,b))
            self.assertIn("incomplete",report(a,b))
            (b/"0.json").write_text(json.dumps(dict(suite="rules",iteration=0,error="timeout")))
            self.assertIn("0.json failed",report(a,b))


@unittest.skipUnless(os.name=="nt","Windows process jobs")
class Windows(unittest.TestCase):
    def test_tree(self):
        from run import Tree, wait
        row = dict(origin=time.perf_counter(),suite="test")
        proc = subprocess.Popen([sys.executable,"-c",
            "import time, subprocess, sys; time.sleep(.4); "
            "subprocess.run([sys.executable,'-c','import time; time.sleep(20)'])"])
        job = Tree(proc,row)
        try:
            wait(lambda: len(row["processes"])>=2, 10)
            self.assertTrue(all(x>0 for x in job.ram()))
            self.assertGreaterEqual(job.cpu(),0)
        finally:
            job.close()
            proc.wait(10)
        self.assertNotEqual(proc.returncode,0)


if __name__=="__main__":
    unittest.main()
