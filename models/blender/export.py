"""Writes the models edited in this .blend to the file the game loads.

    blender -b models/ships.blend -P models/blender/export.py [-- <out.glb>]

Or open the .blend, load this file in the Text Editor and press Run Script. Without an
output path it writes `data/models/<blend name>.glb`, beside the `models` folder the
.blend is in.

Only edited models are written: one whose geometry, colours, UVs, modifiers, rotation or
scale differ from what was seeded, or one you tick `shipvivor_force` on. Everything else
stays built by the game's code, so code changes to it keep showing up. A new model is a
mesh object with a `shipvivor_key` custom property; the game uses it once code asks for
that key.
"""

import os
import sys

import bpy

sys.path.insert(0, os.path.dirname(os.path.abspath(bpy.path.abspath("//blender/export.py"))))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import shipvivor_glb  # noqa: E402
from shipvivor_blend import CODE_HASH, SEEDED, fingerprint, keyed_objects, model_from_object  # noqa: E402


def output():
    argv = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    if argv:
        return os.path.abspath(argv[0])
    if not bpy.data.filepath:
        raise SystemExit("save the .blend first, or pass an output path after --")
    folder = os.path.dirname(os.path.dirname(bpy.data.filepath))
    stem = os.path.splitext(os.path.basename(bpy.data.filepath))[0]
    return os.path.join(folder, "data", "models", stem + ".glb")


def main():
    out = output()
    depsgraph = bpy.context.evaluated_depsgraph_get()
    chosen = []
    for key, obj in sorted(keyed_objects().items()):
        model = model_from_object(obj, depsgraph, key)
        if not model.positions:
            print(f"skipped {key}: no faces")
            continue
        if fingerprint(model) == obj.get(SEEDED) and not obj.get("shipvivor_force"):
            continue
        model.extras = {"code_hash": obj.get(CODE_HASH, "")}
        chosen.append(model)
    os.makedirs(os.path.dirname(out), exist_ok=True)
    shipvivor_glb.write(out, chosen)
    print(f"{os.path.relpath(out)}: {len(chosen)} edited model(s)")
    for model in chosen:
        print(f"  {model.key} ({len(model.positions) // 3} triangles)")


main()
