"""Link Webref production names, without treating grammar reachability as value support."""
import re


# Unit vocabularies at grammar leaves. A reference to a unit family does
# not make every member legal at every position of the enclosing grammar.
UNITS = {
    "length": {
        "absolute": "px cm mm Q in pc pt",
        "font": "em rem ex rex cap rcap ch rch ic ric lh rlh",
        "viewport": " ".join(p + "v" + a for p in ("", "s", "l", "d")
                             for a in ("w", "h", "i", "b", "min", "max")),
        "container": "cqw cqh cqi cqb cqmin cqmax",
    },
    "angle": {"angle": "deg grad rad turn"},
    "percentage": {"percentage": "%"},
    "time": {"time": "s ms"},
    "frequency": {"frequency": "Hz kHz"},
    "resolution": {"resolution": "dpi dpcm dppx x"},
    "flex": {"track": "fr"},
}
REFERENCES = {
    "container": "https://drafts.csswg.org/css-conditional-5/#container-lengths",
}


def production(item):
    # Preserve the declared grammar and its use site, especially when two
    # functions have the same name in different grammars (e.g. repeat()).
    fields = {k: item[k] for k in ("for", "syntax", "extended") if item.get(k)}
    if item.get("prose"):
        fields["requiresProse"] = True
    if item.get("syntax"):
        terms = sorted(set(re.findall(r"<([-\w]+(?:\(\))?)(?:\s+\[[^<>]*\])?>", item["syntax"])))
        props = sorted(set(re.findall(r"<'([-\w]+)'>", item["syntax"])))
        if terms:
            fields["terms"] = terms
        if props:
            fields["propertyTerms"] = props
    return fields


def definitions(db):
    from . import fact
    for kind, group in [("css-type", "types"), ("css-function", "functions"), ("css-at-rule", "atrules")]:
        for item in db[group]:
            name = item["name"]
            fields = production(item)
            if kind == "css-type" and name in UNITS:
                fields["unitFamilies"] = [
                    {"basis": basis, "units": units.split(), "definition": REFERENCES.get(basis, item["href"])}
                    for basis, units in UNITS[name].items()
                ]
            yield fact(kind, name, item["href"], **fields)
