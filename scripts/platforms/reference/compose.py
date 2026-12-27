"""Pair release JVM descriptors with Kotlin metadata, keeping the public API list separate."""
from hashlib import sha256
import os
from pathlib import Path
import re
import subprocess

from . import fact

# This reader uses the matching compiler distribution's own metadata API.
# Both dependencies are tool-only. Do not load SDK classes or resolve project types.
COMPILER = "16f389272d6bfd2a02dde9b2f5b99048de8a55ffa03877accb45ec46fba15b81"
STDLIB = "6163cdd7e635d01bf9f0329f9b4e7f67bb46454497c235e82d129fee470183a7"


def metadata(java, compiler, stdlib, archives):
    for file, digest in ((compiler, COMPILER), (stdlib, STDLIB)):
        if sha256(file.read_bytes()).hexdigest() != digest:
            raise ValueError("Expected kotlin-compiler-embeddable and kotlin-stdlib 2.5.0")
    cp = os.pathsep.join(map(str, [compiler, stdlib]))
    source = Path(__file__).with_name("KotlinInventory.java")
    data = subprocess.check_output([
        java, "-Xmx256m", "-XX:+UseSerialGC", "-XX:ActiveProcessorCount=2",
        "-cp", cp, str(source), *archives,
    ], timeout=180, encoding="utf-8")
    return members(data, [p.name for p in archives])


def public_owner(owner, access, classes):
    if access == "PACKAGE":
        return True
    if access != "PUBLIC":
        return False
    while "$" in owner:
        owner = owner.rsplit("$", 1)[0]
        if classes.get(owner) != "PUBLIC":
            return False
    return True


def members(data, expected):
    groups = {}
    classes = {}
    name = None
    for line in data.splitlines():
        fields = line.split("\t")
        if fields[0] == "archive":
            _, name = fields
            if name in groups:
                raise ValueError("Duplicate archive")
            groups[name] = []
            classes[name] = {}
        elif name is None:
            raise ValueError("No archive for Kotlin metadata")
        elif fields[0] == "class":
            _, owner, access = fields
            if owner in classes[name]:
                raise ValueError("Duplicate class " + owner)
            classes[name][owner] = access
        else:
            if len(fields) < 8 or (len(fields) - 8) % 3:
                raise ValueError("Invalid Kotlin member")
            groups[name].append(fields)
    if list(groups) != expected or not all(groups.values()):
        raise ValueError("Missing or unexpected Kotlin archive")
    return {name: by_signature(rows, classes[name]) for name, rows in groups.items()}


def by_signature(rows, classes):
    records = {}
    for line in rows:
        owner, visible, kind, name, access, signature, receiver, result, *args = line
        arguments = []
        for index in range(0, len(args), 3):
            key, value, default = args[index:index + 3]
            if default not in ("optional", "required") or not key or not value:
                raise ValueError("Invalid parameter")
            arguments.append(dict(name=key, type=value, optional=default == "optional"))
        if not signature:
            # Metadata can expose a field without a getter. Give it an identity
            # that cannot accidentally match a getter found in another class.
            signature = "kotlin/" + sha256("\t".join(line).encode()).hexdigest()
        key = owner + "#" + signature
        if key in records:
            raise ValueError("Ambiguous Kotlin metadata " + key)
        records[key] = dict(
            owner=owner.replace("$", "."), ownerVisibility=visible, member=name, role=kind,
            visibility=access, public=access == "PUBLIC" and public_owner(owner, visible, classes),
            receiver=receiver, result=result, arguments=arguments)
    return records


def decorate(abi, kotlin):
    remaining = kotlin.copy()
    for row in abi:
        detail = remaining.pop(row.identity, None)
        if detail is not None:
            row.attributes["kotlin"] = detail
        yield row
    for identity, detail in sorted(remaining.items()):
        if detail["public"]:
            yield fact("kotlin-member", detail["owner"] + "." + detail["member"],
                       identity, kotlin=detail)


# Match only explicit, unambiguous Kotlin source shapes in the public
# declaration index. Unrecognized language constructs stay open.
PRIMITIVES = {
    "boolean": "Boolean", "byte": "Byte", "char": "Char", "short": "Short",
    "int": "Int", "long": "Long", "double": "Double", "float": "Float", "void": "Unit",
    "String": "String", "java.lang.String": "String", "java.lang.CharSequence": "CharSequence",
}


def simple_type(raw):
    name = raw.removesuffix("?")
    if not re.fullmatch(r"[\w.]+", name):
        return None
    if name in PRIMITIVES:
        name = "kotlin." + PRIMITIVES[name]
    if "." not in name:
        return None
    return name + ("?" if raw.endswith("?") else "")


def signature(line):
    if "@BytecodeOnly" in line or not line.endswith(");") or " public " not in line:
        return None
    clean = re.sub(r"@[\w.]+(?:\([^()]*\))?\s*", "", line)
    prefix, sep, args = clean[:-2].partition("(")
    if not sep or "(" in args or ")" in args:
        return None
    result = "" if line.startswith("    ctor ") else simple_type(prefix.split()[-2])
    if result is None:
        return None
    receiver = ""
    arguments = []
    for pos, item in enumerate(args.split(",") if args.strip() else []):
        tokens = item.split()
        if len(tokens) == 2 and tokens[0] == "receiver" and pos == 0:
            receiver = simple_type(tokens[1])
            if receiver is None:
                return None
            continue
        optional = len(tokens) == 3 and tokens[0] == "optional"
        if len(tokens) != 2 + optional:
            return None
        ty = simple_type(tokens[-2])
        if ty is None or not tokens[-1].isidentifier():
            return None
        arguments.append(dict(name=tokens[-1], type=ty, optional=optional))
    return dict(arguments=arguments, receiver=receiver, result=result)


def catalog_attributes(snapshots):
    signatures = {}
    for source in sorted(snapshots.glob("compose*.txt")):
        for line in source.read_text().splitlines():
            if line.startswith(("    method ", "    ctor ")):
                parsed = signature(line)
                if parsed is not None:
                    signatures[source.name, sha256(line.encode()).hexdigest()] = {"signature": parsed}
    return signatures
