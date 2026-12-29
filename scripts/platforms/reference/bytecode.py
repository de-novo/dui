"""Read the JVM surface explicitly documented by the AndroidX signature files.

Only binary descriptors are compared here. A successful match says nothing
about the availability of a declaration from Kotlin source. The generic
arguments of a JVM class do not appear in its descriptor. Type variables,
wildcards in erased positions and unrecognized constructs stay unresolved.
"""
import re

SCALARS = {
    "void": "V", "boolean": "Z", "int": "I", "char": "C", "byte": "B",
    "double": "D", "float": "F", "long": "J", "short": "S",
}
JAVA_LANG = {
    "Object", "Number", "CharSequence", "String", "Integer", "Float", "Boolean",
    "Double", "Long", "Short", "Byte", "Character", "Class", "Throwable", "Void",
}


def erased(line):
    parts = []
    level = 0
    for char in line:
        if char == "<":
            level += 1
        elif char == ">":
            if not level:
                return None
            level -= 1
        elif not level:
            parts.append(char)
    if level:
        return None
    return "".join(parts)


def declared_names(sources):
    """The package boundary in the signature file disambiguates nested types."""
    names = {}
    for source in sources:
        package = None
        for line in source.read_text().splitlines():
            if line.startswith("package "):
                package = line.split()[-2]
            match = re.match(r"  \S.*?\b(?:class|interface|object|enum) ([\w.$]+)", line)
            if match and package:
                cls = match[1]
                name = package + "." + cls
                binary = package.replace(".", "/") + "/" + cls.replace(".", "$")
                if names.setdefault(name, binary) != binary:
                    names[name] = None
    return names


def descriptor(name, names, result=False):
    rank = 0
    if name.endswith("..."):
        if result:
            return None
        name = name[:-3]
        rank += 1
    while name.removesuffix("!").removesuffix("?").endswith("[]"):
        name = name.rstrip("!?")[:-2]
        rank += 1
    if rank > 255:
        return None
    if name == "void" and (rank or not result):
        return None
    if name in SCALARS:
        return "[" * rank + SCALARS[name]
    # A source-level nullable primitive may be boxed. Require its explicit
    # reference type rather than manufacturing a primitive descriptor.
    if name.endswith(("?", "!")):
        name = name[:-1]
    if name in JAVA_LANG:
        name = "java.lang." + name
    if name in names:
        binary = names[name]
    elif re.fullmatch(r"(?:[a-z_][a-z0-9_]*\.)+[A-Z_][\w$]*", name):
        binary = name.replace(".", "/")
    else:
        return None
    return "[" * rank + "L" + binary + ";" if binary else None


def callable_descriptor(line, names):
    head, opening, tail = line.removesuffix(";").partition("(")
    if not opening or not tail.endswith(")") or "(" in tail:
        return None
    head = head.split()
    if len(head) < 3 or head[0] not in ("ctor", "method"):
        return None
    result = "V" if head[0] == "ctor" else descriptor(head[-2], names, result=True)
    if result is None:
        return None
    types = []
    for param in tail[:-1].split(",") if tail[:-1] else ():
        item = descriptor(param.strip(), names)
        if item is None:
            return None
        types.append(item)
    return "(" + "".join(types) + ")" + result


def signature(raw, names):
    if " public " not in raw or "@KotlinOnly" in raw:
        return None
    field = raw.startswith("    field ")
    if not field and "@BytecodeOnly" not in raw and "@InaccessibleFromKotlin" not in raw:
        return None
    text = re.sub(r"@[\w.]+(?:\([^()]*\))?\s*", "", raw)
    if field:
        text = text.split("=", 1)[0].strip().removesuffix(";")
    binary = erased(text)
    if not binary:
        return None
    if field:
        words = binary.split()
        if len(words) < 4 or not words[-1].isidentifier():
            return None
        return descriptor(words[-2], names)
    return callable_descriptor(binary, names)
