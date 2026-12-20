"""Moves `from __future__ import annotations` to the top of each file Kiota generated, where Python requires it.

Kiota 1.40.0's Python writer puts `import datetime` above it in every file that uses a date or a time, which Python
refuses with a SyntaxError when the module is imported. Run by generate.sh, with the standard library only, after
Kiota and before anything reads the output: python3 future_imports.py <generated dir>. It changes nothing else, and
fails when it finds a `__future__` import it does not expect, so that a new Kiota's output is looked at again.
"""

import pathlib
import sys

FUTURE = "from __future__ import annotations\n"


def main(root: str) -> None:
    moved = 0
    for path in sorted(pathlib.Path(root).rglob("*.py")):
        lines = path.read_text(encoding="utf-8").splitlines(keepends=True)
        future = [i for i, line in enumerate(lines) if line.startswith("from __future__")]
        if not future or future == [0]:
            continue
        if len(future) != 1 or lines[future[0]] != FUTURE or any(
            not line.startswith(("import ", "from ")) for line in lines[: future[0]]
        ):
            raise SystemExit(f"future_imports: {path}: a __future__ import this script does not know how to move")
        del lines[future[0]]
        path.write_text(FUTURE + "".join(lines), encoding="utf-8", newline="\n")
        moved += 1
    print(f"future_imports: moved the __future__ import to the top of {moved} files", file=sys.stderr)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("usage: future_imports.py <generated dir>")
    main(sys.argv[1])
