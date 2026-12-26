"""Writes src/app/server_paths.txt, the server's methods and paths the Rust tests are checked against.

usage: server-paths.py <openapi.json> <push-be commit>"""
import json
import pathlib
import sys

METHODS = ("get", "post", "put", "patch", "delete")


def lines(document):
    for path, operations in sorted(document["paths"].items()):
        if "/admin" not in path:
            yield from (f"{method.upper()} {path}" for method in METHODS if method in operations)


def main(args):
    if len(args) != 2:
        sys.exit(__doc__)
    source, commit = args
    document = json.loads(pathlib.Path(source).read_text())
    target = pathlib.Path(__file__).resolve().parent.parent / "src/app/server_paths.txt"
    target.write_text("\n".join([f"# push-be {commit}", *lines(document)]) + "\n")


if __name__ == "__main__":
    main(sys.argv[1:])
