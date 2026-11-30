"""The small glTF-binary subset the game and these scripts trade models in.

One mesh per model, named by its key. Each mesh is a triangle list with POSITION, and
optionally NORMAL, COLOR_0 (linear RGBA floats) and TEXCOORD_0. Coordinates are the
game's: Y up, metres. Nodes, materials and transforms are not used: the game draws every
model with its own material, and a model's origin is its pivot.

The reader takes any tightly or loosely packed float/normalized-integer accessors, so a
file from Blender's own glTF exporter reads too, though the export script is the way in.
"""

import json
import struct

GLB_MAGIC = 0x46546C67
JSON_CHUNK = 0x4E4F534A
BIN_CHUNK = 0x004E4942

FLOAT = 5126
U8 = 5121
U16 = 5123
U32 = 5125
WIDTH = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}
COMPONENT = {FLOAT: ("f", 4), U8: ("B", 1), U16: ("H", 2), U32: ("I", 4), 5120: ("b", 1), 5122: ("h", 2)}
NORMALIZE = {U8: 255.0, U16: 65535.0, 5120: 127.0, 5122: 32767.0}

LFS_POINTER = b"version https://git-lfs"


class Model:
    """One model: flat per-corner arrays (three entries make a triangle)."""

    def __init__(self, key, positions, normals=None, colors=None, uvs=None, extras=None):
        self.key = key
        self.positions = positions  # [(x, y, z)]
        self.normals = normals  # [(x, y, z)] or None
        self.colors = colors  # [(r, g, b, a)] linear, or None
        self.uvs = uvs  # [(u, v)] or None
        self.extras = extras or {}


def read(path):
    with open(path, "rb") as f:
        data = f.read()
    if data.startswith(LFS_POINTER):
        raise RuntimeError(f"{path} is a Git LFS pointer: run `git lfs pull` first")
    magic, _version, _length = struct.unpack_from("<III", data, 0)
    if magic != GLB_MAGIC:
        raise RuntimeError(f"{path} is not a binary glTF file")
    offset, doc, blob = 12, None, b""
    while offset < len(data):
        size, kind = struct.unpack_from("<II", data, offset)
        chunk = data[offset + 8 : offset + 8 + size]
        if kind == JSON_CHUNK:
            doc = json.loads(chunk.decode("utf-8"))
        elif kind == BIN_CHUNK:
            blob = chunk
        offset += 8 + size
    if doc is None:
        raise RuntimeError(f"{path} has no JSON chunk")

    def accessor(index):
        acc = doc["accessors"][index]
        view = doc["bufferViews"][acc["bufferView"]]
        fmt, size = COMPONENT[acc["componentType"]]
        width = WIDTH[acc["type"]]
        stride = view.get("byteStride", size * width)
        start = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
        scale = NORMALIZE.get(acc["componentType"]) if acc.get("normalized") else None
        out = []
        for i in range(acc["count"]):
            values = struct.unpack_from("<" + fmt * width, blob, start + i * stride)
            if scale:
                values = tuple(max(v / scale, -1.0) for v in values)
            out.append(values)
        return out

    models = []
    for mesh in doc.get("meshes", []):
        positions, normals, colors, uvs = [], [], [], []
        has = {"n": True, "c": True, "t": True}
        for prim in mesh["primitives"]:
            if prim.get("mode", 4) != 4:
                continue
            attrs = prim["attributes"]
            p = accessor(attrs["POSITION"])
            n = accessor(attrs["NORMAL"]) if "NORMAL" in attrs else None
            c = accessor(attrs["COLOR_0"]) if "COLOR_0" in attrs else None
            t = accessor(attrs["TEXCOORD_0"]) if "TEXCOORD_0" in attrs else None
            if c is not None and c and len(c[0]) == 3:
                c = [(r, g, b, 1.0) for r, g, b in c]
            order = (
                [i[0] for i in accessor(prim["indices"])] if "indices" in prim else range(len(p))
            )
            for i in order:
                positions.append(p[i])
                if n is None:
                    has["n"] = False
                else:
                    normals.append(n[i])
                if c is None:
                    has["c"] = False
                else:
                    colors.append(c[i])
                if t is None:
                    has["t"] = False
                else:
                    uvs.append(t[i])
        models.append(
            Model(
                mesh.get("name", f"mesh{len(models)}"),
                positions,
                normals if has["n"] and normals else None,
                colors if has["c"] and colors else None,
                uvs if has["t"] and uvs else None,
                mesh.get("extras"),
            )
        )
    return models


def write(path, models, generator="shipvivor models/blender"):
    blob = bytearray()
    views, accessors, meshes, nodes = [], [], [], []

    def push(values, kind, bounds=False):
        width = WIDTH[kind]
        while len(blob) % 4:
            blob.append(0)
        start = len(blob)
        flat = [float(x) for v in values for x in v]
        blob.extend(struct.pack(f"<{len(flat)}f", *flat))
        views.append({"buffer": 0, "byteOffset": start, "byteLength": len(blob) - start})
        acc = {"bufferView": len(views) - 1, "componentType": FLOAT, "count": len(values), "type": kind}
        if bounds and values:
            acc["min"] = [min(v[i] for v in values) for i in range(width)]
            acc["max"] = [max(v[i] for v in values) for i in range(width)]
        accessors.append(acc)
        return len(accessors) - 1

    for model in models:
        attrs = {"POSITION": push(model.positions, "VEC3", bounds=True)}
        if model.normals:
            attrs["NORMAL"] = push(model.normals, "VEC3")
        if model.colors:
            attrs["COLOR_0"] = push(model.colors, "VEC4")
        if model.uvs:
            attrs["TEXCOORD_0"] = push(model.uvs, "VEC2")
        mesh = {"name": model.key, "primitives": [{"attributes": attrs, "mode": 4}]}
        if model.extras:
            mesh["extras"] = model.extras
        meshes.append(mesh)
        nodes.append({"name": model.key, "mesh": len(meshes) - 1})

    doc = {"asset": {"version": "2.0", "generator": generator}}
    if meshes:
        doc.update(
            {
                "scene": 0,
                "scenes": [{"nodes": list(range(len(nodes)))}],
                "nodes": nodes,
                "meshes": meshes,
                "accessors": accessors,
                "bufferViews": views,
                "buffers": [{"byteLength": len(blob)}],
            }
        )
    text = json.dumps(doc, separators=(",", ":")).encode("utf-8")
    text += b" " * (-len(text) % 4)
    while len(blob) % 4:
        blob.append(0)
    body = struct.pack("<II", len(text), JSON_CHUNK) + text
    if meshes:
        body += struct.pack("<II", len(blob), BIN_CHUNK) + bytes(blob)
    with open(path, "wb") as f:
        f.write(struct.pack("<III", GLB_MAGIC, 2, 12 + len(body)) + body)
