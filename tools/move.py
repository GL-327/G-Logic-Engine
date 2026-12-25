"""How a change moves people: two builds run on the same script, their numbers set side by side.

    python tools/move.py <old sandbox.exe> <new sandbox.exe>

Each build runs `sandbox --move <folder>` into a temporary folder of its own, window hidden. The run is the same
every time, so one run of each is enough. A number a build can't give is shown as it said.
"""

import re
import subprocess
import sys
import tempfile
from pathlib import Path


def run(exe):
    info = subprocess.STARTUPINFO()
    info.dwFlags |= subprocess.STARTF_USESHOWWINDOW
    info.wShowWindow = 0
    with tempfile.TemporaryDirectory() as folder:
        said = subprocess.run([exe, "--move", folder], capture_output=True, text=True, timeout=900, startupinfo=info, creationflags=subprocess.CREATE_NO_WINDOW).stdout
    return [found.groups() for found in map(re.compile(r"^(.+?): (.*)$").match, said.splitlines()) if found]


def number(text):
    try:
        return float(text)
    except ValueError:
        return None


def main():
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    old, new = (dict(run(str(Path(exe).resolve()))) for exe in sys.argv[1:3])
    print(f"{'':70}{'old':>14}{'new':>14}{'change':>12}")
    for label in list(old) + [label for label in new if label not in old]:
        a, b = old.get(label, "-"), new.get(label, "-")
        x, y = number(a), number(b)
        print(f"{label:70}{a[:13]:>14}{b[:13]:>14}{f'{y - x:+.3f}' if x is not None and y is not None else '':>12}")


if __name__ == "__main__":
    main()
