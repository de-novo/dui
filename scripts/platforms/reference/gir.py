"""Gtk release declarations. Preserve C symbols, accessor metadata and receiver types."""
import json
from xml.etree import ElementTree as xml

from . import fact

CORE = "{http://www.gtk.org/introspection/core/1.0}"
GLIB = "{http://www.gtk.org/introspection/glib/1.0}"
C = "{http://www.gtk.org/introspection/c/1.0}"
TYPES = ("class", "interface", "record", "enumeration", "bitfield", "alias", "callback", "boxed")


def catalog_attributes(snapshots):
    """Use gi-docgen's C identifier in addition to the API path, when published."""
    symbols = json.loads((snapshots / "gtk.json").read_bytes())["symbols"]
    names = {}
    for row in symbols:
        path = ".".join(filter(None, (row.get("type_name"), row["name"])))
        key = (row["type"], path)
        names.setdefault(key, set()).add(row.get("ident") or row.get("ctype"))
    return {key: {"cSymbol": next(iter(ids))} if len(ids) == 1 else {"ambiguous": True}
            for key, ids in names.items()}


def tag(node):
    return node.tag.removeprefix(CORE).removeprefix(GLIB)


def fields(node, keys):
    return {k: node.attrib[k] for k in keys if k in node.attrib}


def types(node):
    result = []
    for child in node:
        kind = tag(child)
        if kind not in ("type", "array", "varargs"):
            continue
        item = fields(child, ("name", "length", "fixed-size", "zero-terminated"))
        item["kind"] = kind
        if child.get(C + "type"):
            item["cType"] = child.get(C + "type")
        if nested := types(child):
            item["children"] = nested
        result.append(item)
    return result


def argument(node):
    attrs = fields(node, ("name", "nullable", "allow-none", "direction", "optional", "scope",
                          "transfer-ownership", "skip", "closure", "destroy", "caller-allocates"))
    attrs["types"] = types(node)
    return attrs


def call(node):
    data = {}
    if (params := node.find(CORE + "parameters")) is not None:
        data["parameters"] = [argument(p) for p in params if tag(p) == "parameter"]
        if (receiver := params.find(CORE + "instance-parameter")) is not None:
            data["instance"] = argument(receiver)
    if (result := node.find(CORE + "return-value")) is not None:
        data["returns"] = argument(result)
    return data


def detail(node):
    attrs = fields(node, ("version", "deprecated", "deprecated-version", "introspectable", "disguised",
                          "opaque", "abstract", "final", "invoker", "shadowed-by", "shadows",
                          "when", "action", "detailed", "throws", "private"))
    for prefix, lookup, key in (
        (C, "identifier", "identifier"), (C, "type", "cType"),
        (GLIB, "get-property", "getProperty"), (GLIB, "set-property", "setProperty"),
        (GLIB, "is-gtype-struct-for", "classFor"), (GLIB, "error-domain", "errorDomain"),
        (GLIB, "type-name", "gType"),
    ):
        if node.get(prefix + lookup):
            attrs[key] = node.get(prefix + lookup)
    return attrs


def member(node, owner, group, members):
    kind = tag(node)
    name = node.attrib["name"]
    path = owner + "." + name
    attrs = detail(node)
    if members.get("classFor") is not None:
        owner_node = members["classFor"]
        attrs["classFor"] = owner_node
    if kind == "member":
        attrs.update(fields(node, ("value",)))
    elif kind == "property":
        attrs.update(fields(node, ("readable", "writable", "construct", "construct-only", "setter",
                                   "getter", "default-value")))
        if record := types(node):
            attrs["types"] = record
            if record[0].get("name"):
                attrs["type"] = record[0]["name"]
    elif kind == "field":
        attrs.update(fields(node, ("readable", "writable", "bits")))
        attrs["types"] = types(node)
        if (callback := node.find(CORE + "callback")) is not None:
            attrs["callback"] = call(callback)
    else:
        attrs.update(call(node))
        if kind == "method":
            for part, field, counterpart in [("get", "getProperty", "getter"), ("set", "setProperty", "setter")]:
                if target := attrs.get(field):
                    attrs[part + "Pair"] = members["properties"].get(target, {}).get(counterpart) == name
        if kind == "method" and "classFor" in attrs:
            kind = "class-method"
        elif kind == "function":
            kind = "type-function"
    if members.get("parent"):
        attrs["prototype"] = members["parent"]
    return fact("gir-" + kind, path, group + "/" + path, **attrs)


def gtk(data):
    namespace = xml.fromstring(data).find(CORE + "namespace")
    if namespace is None or namespace.get("name") != "Gtk" or namespace.get("version") != "4.0":
        raise ValueError("Unexpected GTK namespace")
    for declaration in namespace:
        group = tag(declaration)
        if group == "docsection":
            continue
        if group not in (*TYPES, "function", "function-macro", "constant"):
            raise ValueError("Unexpected GTK declaration " + group)
        owner = declaration.attrib[GLIB + "name" if group == "boxed" else "name"]
        attrs = detail(declaration)
        if group in ("function", "callback", "function-macro"):
            attrs.update(call(declaration))
        if group in ("alias", "constant"):
            attrs["types"] = types(declaration)
        if group == "constant":
            attrs.update(fields(declaration, ("value",)))
        if group == "enumeration" and "errorDomain" in attrs:
            group = "domain"
        if declaration.get("parent"):
            attrs["parent"] = declaration.get("parent")
        for key in ("implements", "prerequisite"):
            if links := [m.attrib["name"] for m in declaration if tag(m) == key]:
                attrs[key] = links
        yield fact("gir-" + group, owner, group + "/" + owner, **attrs)
        if group not in TYPES and group != "domain":
            continue
        members = {
            "classFor": attrs.get("classFor"), "parent": attrs.get("parent"),
            "properties": {t.attrib["name"]: t.attrib for t in declaration if tag(t) == "property"},
        }
        for node in declaration:
            kind = tag(node)
            if kind in ("doc", "doc-deprecated", "source-position", "implements", "prerequisite",
                        "parameters", "return-value", "type"):
                continue
            if kind not in ("constructor", "method", "function", "virtual-method", "property",
                            "signal", "member", "field"):
                raise ValueError(f"Unexpected {owner} member {kind}")
            yield member(node, owner, group, members)
