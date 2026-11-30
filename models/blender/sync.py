"""Brings a .blend up to date with the models the game builds in code.

    blender -b --factory-startup -P models/blender/sync.py -- <dump.glb> <library.blend>

`<dump.glb>` is what `cargo run --release -- --export-models` writes to work/models. The
.blend is opened, or made if it doesn't exist yet, then for each model in the dump:

- a model the file doesn't have yet is added to the shelf in its group's collection;
- a model nobody has edited in Blender is replaced by the current code version;
- an edited model is left alone. If its code version has changed since, the new code
  version is put beside it in the "_Code updates" collection to compare against, and the
  change is reported. Delete that reference once you've dealt with it.

Models the game no longer builds are deleted if untouched, and reported if edited.
"""

import os
import sys

import bpy

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import shipvivor_glb  # noqa: E402
from shipvivor_blend import (  # noqa: E402
    CODE_HASH,
    KEY,
    REFERENCE,
    SEEDED,
    build_mesh,
    collection_path,
    fingerprint,
    keyed_objects,
    model_from_object,
    to_blender,
    vertex_colour_viewports,
)

UPDATES = "_Code updates"


def args():
    argv = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    if len(argv) != 2:
        raise SystemExit("usage: blender -b --factory-startup -P sync.py -- <dump.glb> <library.blend>")
    return os.path.abspath(argv[0]), os.path.abspath(argv[1])


def open_or_start(path):
    if os.path.exists(path):
        bpy.ops.wm.open_mainfile(filepath=path)
        return False
    # A fresh file: drop the startup cube, light and camera.
    for obj in list(bpy.data.objects):
        bpy.data.objects.remove(obj)
    for mesh in list(bpy.data.meshes):
        bpy.data.meshes.remove(mesh)
    return True


def extent(model):
    xs = [to_blender(p).x for p in model.positions] or [0.0]
    ys = [to_blender(p).y for p in model.positions] or [0.0]
    return min(xs), max(xs), min(ys), max(ys)


class Shelf:
    """Lays new models out in rows, one row per collection, left to right."""

    def __init__(self):
        self.scene = bpy.context.scene

    def place(self, coll, model):
        x0, x1, y0, y1 = extent(model)
        gap = 2.0 + 0.15 * max(x1 - x0, y1 - y0)
        if "shipvivor_row" not in coll:
            coll["shipvivor_row"] = self.scene.get("shipvivor_next_row", 0.0)
            coll["shipvivor_cursor"] = 0.0
            coll["shipvivor_depth"] = 0.0
        x = coll["shipvivor_cursor"] - x0
        coll["shipvivor_cursor"] = x + x1 + gap
        if y1 - y0 > coll["shipvivor_depth"]:
            coll["shipvivor_depth"] = y1 - y0
        return (x, coll["shipvivor_row"] - y1, 0.0)

    def close_rows(self, colls):
        lowest = self.scene.get("shipvivor_next_row", 0.0)
        for coll in colls:
            bottom = coll["shipvivor_row"] - coll["shipvivor_depth"] - 6.0
            lowest = min(lowest, bottom)
        self.scene["shipvivor_next_row"] = lowest


def reference(obj, model, code_hash):
    """Puts the current code version beside an edited model for comparison."""
    name = f"{model.key} (code)"
    old = bpy.data.objects.get(name)
    if old:
        bpy.data.objects.remove(old)
    ref = bpy.data.objects.new(name, build_mesh(model, name))
    ref[REFERENCE] = model.key
    ref[CODE_HASH] = code_hash
    x0, x1, _, _ = extent(model)
    ref.location = obj.location.copy()
    ref.location.x += (x1 - x0) + 2.0
    collection_path(UPDATES).objects.link(ref)


def main():
    dump, blend = args()
    models = shipvivor_glb.read(dump)
    fresh = open_or_start(blend)
    depsgraph = bpy.context.evaluated_depsgraph_get()
    existing = keyed_objects()
    shelf = Shelf()
    touched_colls = set()
    added = refreshed = kept = changed_under = 0
    seen = set()

    for model in models:
        seen.add(model.key)
        group = model.extras.get("group", "Misc")
        code_hash = model.extras.get("code_hash", "")
        obj = existing.get(model.key)
        if obj is None:
            coll = collection_path(group)
            obj = bpy.data.objects.new(model.key, build_mesh(model, model.key))
            obj[KEY] = model.key
            obj[CODE_HASH] = code_hash
            obj.location = shelf.place(coll, model)
            coll.objects.link(obj)
            touched_colls.add(coll)
            depsgraph = bpy.context.evaluated_depsgraph_get()
            obj[SEEDED] = fingerprint(model_from_object(obj, depsgraph))
            added += 1
            continue
        edited = fingerprint(model_from_object(obj, depsgraph)) != obj.get(SEEDED)
        if obj.get(CODE_HASH) == code_hash:
            kept += 1
            continue
        if not edited:
            old = obj.data
            obj.data = build_mesh(model, model.key)
            bpy.data.meshes.remove(old)
            obj[CODE_HASH] = code_hash
            depsgraph = bpy.context.evaluated_depsgraph_get()
            obj[SEEDED] = fingerprint(model_from_object(obj, depsgraph))
            refreshed += 1
        else:
            reference(obj, model, code_hash)
            obj[CODE_HASH] = code_hash
            changed_under += 1
            print(f"CHANGED IN CODE: {model.key} was edited here and its code version has since changed;"
                  f" the new code version is in {UPDATES!r} as {model.key + ' (code)'!r}")

    removed = 0
    for key, obj in keyed_objects().items():
        if key in seen:
            continue
        edited = fingerprint(model_from_object(obj, depsgraph)) != obj.get(SEEDED)
        if edited:
            print(f"NO LONGER IN GAME: {key} is edited here but the game no longer builds it")
        else:
            mesh = obj.data
            bpy.data.objects.remove(obj)
            if mesh.users == 0:
                bpy.data.meshes.remove(mesh)
            removed += 1

    shelf.close_rows(touched_colls)
    vertex_colour_viewports()
    if fresh:
        bpy.context.scene.unit_settings.system = "METRIC"
    bpy.ops.wm.save_as_mainfile(filepath=blend, compress=True)
    print(
        f"{os.path.basename(blend)}: {added} added, {refreshed} refreshed from code, {kept} unchanged,"
        f" {changed_under} edited but changed in code, {removed} removed"
    )


main()
