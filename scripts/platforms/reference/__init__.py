"""Read pinned, local SDK declarations without evaluating any input."""
from dataclasses import dataclass


@dataclass(frozen=True)
class Observation:
    kind: str
    path: str
    identity: str
    attributes: dict


def fact(kind, path, identity, **fields):
    if not kind or not path or not identity:
        raise ValueError(f"Incomplete declaration {kind} {path} {identity}")
    return Observation(kind, path, identity, fields)


def member(package, path):
    files = [item for item in package if item.name == path]
    if len(files) != 1 or not files[0].isfile():
        raise ValueError(f"Expected exactly one regular file {path}")
    with package.extractfile(files[0]) as stream:
        return stream.read()
