"""What a change costs a frame: two builds run in turns, since the laptop slows as it warms and one run misleads.

    python tools/cost.py <old sandbox.exe> <new sandbox.exe> [gore|town|sliced|fight] [turns]

Each turn runs `sandbox --cost <scene>` on the old build and then the new (three turns unless said), windows
hidden, and the averages and worst frames are set side by side. `fight` is `sandbox --fight` played the same every
run (seed 1), its pictures thrown away; how many frames went over 17 and 33 ms and how many pieces the one cut at
ended in are shown with it, the last to see that both builds played the same fight. Run it with nothing else going.
"""

import re
import subprocess
import sys
import tempfile
from pathlib import Path


def run(exe, scene):
    info = subprocess.STARTUPINFO()
    info.dwFlags |= subprocess.STARTF_USESHOWWINDOW
    info.wShowWindow = 0
    with tempfile.TemporaryDirectory() as pictures:
        command = [exe, "--fight", pictures, "1"] if scene == "fight" else [exe, "--cost", scene]
        try:
            said = subprocess.run(command, capture_output=True, text=True, timeout=900, startupinfo=info, creationflags=subprocess.CREATE_NO_WINDOW).stdout
        except subprocess.TimeoutExpired:
            return None
    found = re.search(r"average ([\d.]+) ms, worst ([\d.]+) ms", said)
    if not found:
        return None
    parts = re.search(r"a frame: (.*)", said)
    told = parts[1] if parts else ""
    over = re.search(r"; (over 17 ms.*)", said)
    pieces = re.search(r"^(\d+ pieces);", said, re.MULTILINE)
    if over and pieces:
        told += f"; {over[1]}; {pieces[1]}"
    return float(found[1]), float(found[2]), told


def main():
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    builds = [("old", str(Path(sys.argv[1]).resolve())), ("new", str(Path(sys.argv[2]).resolve()))]
    scene = sys.argv[3] if len(sys.argv) > 3 else "gore"
    turns = int(sys.argv[4]) if len(sys.argv) > 4 else 3
    took = {"old": [], "new": []}
    for turn in range(turns):
        for which, exe in builds:
            result = run(exe, scene)
            if result is None:
                print(f"turn {turn + 1} {which}: no result")
                continue
            took[which].append(result)
            print(f"turn {turn + 1} {which}: average {result[0]:.1f} ms, worst {result[1]:.1f} ms  ({result[2]})", flush=True)
    if not took["old"] or not took["new"]:
        sys.exit("a build gave no result")
    mean = {which: sum(r[0] for r in runs) / len(runs) for which, runs in took.items()}
    for which, runs in took.items():
        averages = [r[0] for r in runs]
        print(f"{which}: average {mean[which]:.1f} ms a frame ({min(averages):.1f} to {max(averages):.1f}), worst frame {max(r[1] for r in runs):.1f} ms")
    spread = max(max(r[0] for r in runs) - min(r[0] for r in runs) for runs in took.values())
    print(f"{scene}: new is {mean['new'] - mean['old']:+.1f} ms a frame; runs of one build differ by up to {spread:.1f} ms")


if __name__ == "__main__":
    main()
