"""The fixed set of pictures a change is judged by, the same every run.

    python tools/shots.py <sandbox.exe> <out dir> [name part] [at once]

Every close-up case (`sandbox --close`, one run each so none depends on another), then `--anatomy`,
`--portraits` and `--views`, into one folder, with the windows hidden. `name part` keeps only what has it in its
name; `at once` is how many run together (1 unless said). The scale of each close-up goes to scale.txt.
Then: python tools/compare.py <before dir> <after dir> <out dir>
"""

import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

WHOLE_TOWN = {"anatomy": 600, "portraits": 600, "views": 600}


def hidden():
    info = subprocess.STARTUPINFO()
    info.dwFlags |= subprocess.STARTF_USESHOWWINDOW
    info.wShowWindow = 0
    return info


def run(exe, mode, out, name, limit):
    start = time.time()
    args = [exe, f"--{mode}", str(out)] + ([name] if mode == "close" else [])
    try:
        done = subprocess.run(args, capture_output=True, text=True, timeout=limit, startupinfo=hidden(), creationflags=subprocess.CREATE_NO_WINDOW)
        said = f"exit {done.returncode}" if done.returncode else "ok"
        lines = done.stdout.splitlines()
    except subprocess.TimeoutExpired:
        said, lines = f"gave up after {limit} s", []
    print(f"{name}: {said}, {time.time() - start:.0f} s", flush=True)
    return [line for line in lines if "px/mm" in line]


def main():
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    exe, out = str(Path(sys.argv[1]).resolve()), Path(sys.argv[2]).resolve()
    part = sys.argv[3] if len(sys.argv) > 3 else ""
    at_once = int(sys.argv[4]) if len(sys.argv) > 4 else 1
    out.mkdir(parents=True, exist_ok=True)
    cases = subprocess.run([exe, "--close"], capture_output=True, text=True, startupinfo=hidden(), creationflags=subprocess.CREATE_NO_WINDOW).stdout.split()
    jobs = [("close", name, 180) for name in cases if part in name]
    jobs += [(mode, mode, limit) for mode, limit in WHOLE_TOWN.items() if part in mode]
    with ThreadPoolExecutor(at_once) as pool:
        scales = list(pool.map(lambda job: run(exe, job[0], out, job[1], job[2]), jobs))
    (out / "scale.txt").write_text("".join(line + "\n" for lines in scales for line in lines))


if __name__ == "__main__":
    main()
