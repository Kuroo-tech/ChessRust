"""Compare exact WASM code bodies without estimating semantic or Brotli savings."""
from collections import Counter
from itertools import combinations
from pathlib import Path
import sys


def integer(stream):
    value = 0
    for shift in range(0, 35, 7):
        byte = stream.read(1)[0]
        value |= (byte & 127) << shift
        if byte < 128:
            return value
    raise ValueError("Invalid LEB128 length")


def bodies(path):
    with path.open("rb") as stream:
        assert stream.read(8) == b"\0asm\1\0\0\0"
        while kind := stream.read(1):
            size = integer(stream)
            if kind == b"\x0a":
                end = stream.tell() + size
                functions = Counter(stream.read(integer(stream)) for _ in range(integer(stream)))
                assert stream.tell() == end
                return functions
            stream.seek(size, 1)
    raise ValueError("No code section")


if __name__ == "__main__":
    modules = {p.name: bodies(p) for p in sorted(Path(sys.argv[1]).glob("*.wasm"))}
    assert modules
    for a, b in combinations(modules, 2):
        overlap = modules[a] & modules[b]
        print(a, b, overlap.total(), "matching bodies,", sum(len(k)*n for k, n in overlap.items()), "raw bytes")
