"""What a frame costs as the town grows: `sandbox --town` run hidden, over and over, with one town, three and ten.

    python tools/town.py <out dir> <sandbox.exe> [another sandbox.exe] [--towns 1,3,10] [--runs 3] [--scenes shop,street] [--people 60]

The builds are run in turns, each number of towns in its own folder under <out dir>, and the middle run of each is set out in
<out dir>/table.txt: for every scene, the middle and 99th of a hundred of each thing measured. Each run also says how busy the rest
of the PC was, since somebody else's build or game makes nonsense of it: a run with more than a tenth of the processor taken by
others is done again, up to twice, and marked if it never came out quiet. It waits for 6 GB of memory and 20 GB of disk to be free.
"""

import argparse
import csv
import ctypes
import os
import shutil
import statistics
import subprocess
import sys
import threading
import time
from ctypes import wintypes
from pathlib import Path

kernel = ctypes.WinDLL("kernel32", use_last_error=True)
QUIET = 0.10


def seconds(of):
    return (of.dwHighDateTime << 32 | of.dwLowDateTime) / 1e7


def whole_pc():
    """Processor seconds the PC has been idle for and has been running for, over all its cores."""
    idle, system, user = wintypes.FILETIME(), wintypes.FILETIME(), wintypes.FILETIME()
    kernel.GetSystemTimes(ctypes.byref(idle), ctypes.byref(system), ctypes.byref(user))
    return seconds(idle), seconds(system) + seconds(user)


def spent(process):
    made, ended, system, user = (wintypes.FILETIME() for _ in range(4))
    kernel.GetProcessTimes(wintypes.HANDLE(int(process._handle)), *(ctypes.byref(t) for t in (made, ended, system, user)))
    return seconds(system) + seconds(user)


def in_memory(process):
    """Bytes of main memory it's in. Its private bytes would count what it has on the card as well."""

    class Counters(ctypes.Structure):
        _fields_ = [("size", wintypes.DWORD), ("faults", wintypes.DWORD), ("most", ctypes.c_size_t), ("working_set", ctypes.c_size_t), ("others", ctypes.c_size_t * 6)]

    counters = Counters(size=ctypes.sizeof(Counters))
    kernel.K32GetProcessMemoryInfo(wintypes.HANDLE(int(process._handle)), ctypes.byref(counters), counters.size)
    return counters.working_set


def ask(command):
    try:
        return subprocess.run(command, capture_output=True, text=True, timeout=30, creationflags=subprocess.CREATE_NO_WINDOW).stdout.strip()
    except (OSError, subprocess.TimeoutExpired):
        return ""


def room():
    free = ask(["powershell", "-NoProfile", "-c", "(Get-CimInstance Win32_OperatingSystem).FreeVirtualMemory/1MB"])
    return float(free.replace(",", ".") or 0) >= 6 and shutil.disk_usage("C:/").free >= 20 * 2**30


def run(exe, towns, folder, args):
    while not room():
        time.sleep(20)
    folder.mkdir(parents=True, exist_ok=True)
    env = {**os.environ, "GLENGINE_TOWNS": str(towns), "GLENGINE_CLOCK": "steady pictures"}
    env.pop("GLENGINE_SHOW", None)
    (idle, ran), began = whole_pc(), time.time()
    with open(folder / "said.txt", "w") as said:
        game = subprocess.Popen([exe, "--town", str(folder), str(args.people), args.scenes], stdout=said, stderr=subprocess.STDOUT, env=env, creationflags=subprocess.CREATE_NO_WINDOW)
        card, clocks, main = [], [], []

        def watch():
            counter = f"\\GPU Process Memory(pid_{game.pid}*)\\Dedicated Usage"
            while game.poll() is None:
                time.sleep(8)
                main.append(in_memory(game) / 1e6)
                used = ask(["powershell", "-NoProfile", "-c", f"((Get-Counter '{counter}' -ErrorAction SilentlyContinue).CounterSamples | Measure-Object CookedValue -Sum).Sum"])
                if used:
                    card.append(float(used) / 1e6)
                clock = ask(["nvidia-smi", "--query-gpu=clocks.gr", "--format=csv,noheader,nounits"])
                if clock.isdigit():
                    clocks.append(int(clock))

        watcher = threading.Thread(target=watch)
        watcher.start()
        try:
            game.wait(timeout=1200)
        except subprocess.TimeoutExpired:
            game.kill()
        mine = spent(game)
        watcher.join()
    now_idle, now_ran = whole_pc()
    whole = now_ran - ran
    others = max(whole - (now_idle - idle) - mine, 0) / whole
    note = f"{time.time() - began:.0f} s, {others:.0%} of the PC taken by others, main memory up to {max(main, default=0):.0f} MB, card memory up to {max(card, default=0):.0f} MB, card clock {statistics.median(clocks) if clocks else 0:.0f} MHz"
    (folder / "note.txt").write_text(note)
    print(f"{folder.relative_to(args.out)}: {note}", flush=True)
    return others


def table(args, builds):
    lines = []
    for name, _ in builds:
        found, scenes, whats = {}, [], []
        for towns in args.towns:
            for path in sorted((args.out / name / str(towns)).glob("*/town_*.csv")):
                for row in csv.DictReader(open(path)):
                    scene = (row["towns"], row["scene"])
                    scene in scenes or scenes.append(scene)
                    row["what"] in whats or whats.append(row["what"])
                    found.setdefault((scene, row["what"]), []).append([float(row[k]) for k in ("middle", "99", "worst")])
        lines.append(f"{name}: the middle run's middle frame / 99 in 100 under\n" + " " * 20 + "".join(f"{towns + ' ' + scene:>16}" for towns, scene in scenes))
        for what in whats:
            line = f"{what:20}"
            for scene in scenes:
                runs = found.get((scene, what))
                number = lambda k: statistics.median(run[k] for run in runs)
                short = lambda n: f"{n:.0f}" if n >= 100 else f"{n:.2f}"
                line += f"{short(number(0)) + ' / ' + short(number(1)) if runs else '-':>16}"
            lines.append(line)
        lines.append("")
    text = "\n".join(lines)
    (args.out / "table.txt").write_text(text)
    print(text)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("out", type=Path)
    parser.add_argument("builds", nargs="+")
    parser.add_argument("--towns", type=lambda text: [int(n) for n in text.split(",")], default=[1, 3, 10])
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--scenes", default="")
    parser.add_argument("--people", type=int, default=60)
    args = parser.parse_args()
    args.out = args.out.resolve()
    builds = [(("old", "new")[k] if len(args.builds) > 1 else "now", str(Path(exe).resolve())) for k, exe in enumerate(args.builds)]
    for turn in range(args.runs):
        for towns in args.towns:
            for name, exe in builds:
                folder = args.out / name / str(towns) / f"run{turn + 1}"
                for _ in range(3):
                    if run(exe, towns, folder, args) <= QUIET:
                        break
    table(args, builds)


if __name__ == "__main__":
    sys.exit(main())
