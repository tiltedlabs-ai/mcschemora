import sys

from . import _core


def main() -> int:
    return _core.cli(["mcschemora", *sys.argv[1:]])


if __name__ == "__main__":
    raise SystemExit(main())
