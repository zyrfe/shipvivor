"""Turns game models into Blender objects and back, and tells edited models from seeded ones.

Conventions (see models/README.md):
- An object's `shipvivor_key` custom property names the model it is; the object name is
  only a label.
- The object's origin is the model's origin (a gun's trunnion, a ship's midships). Its
  location is layout only, so tidy the shelf freely; its rotation and scale are applied.
- Colour comes from the active colour attribute (linear). Materials are for looking at;
  the game draws with its own.
- Blender is Z up; the game is Y up. Game (x, y, z) is Blender (x, -z, y).
"""

import hashlib

import bmesh
import bpy
from mathutils import Matrix, Vector

from shipvivor_glb import Model

KEY = "shipvivor_key"
SEEDED = "shipvivor_seeded"
CODE_HASH = "shipvivor_code_hash"
REFERENCE = "shipvivor_reference"
MATERIAL = "Shipvivor vertex colour"
COLOR_LAYER = "Col"
UV_LAYER = "UVMap"


def to_blender(v):
    return Vector((v[0], -v[2], v[1]))


def to_game(v):
    return (v.x, v.z, -v.y)


def vertex_colour_material():
    mat = bpy.data.materials.get(MATERIAL)
    if mat:
        return mat
    mat = bpy.data.materials.new(MATERIAL)
    mat.use_nodes = True
    nodes = mat.node_tree.nodes
    shader = nodes.get("Principled BSDF")
    attr = nodes.new("ShaderNodeVertexColor")
    attr.layer_name = COLOR_LAYER
    attr.location = (-300, 200)
    mat.node_tree.links.new(attr.outputs["Color"], shader.inputs["Base Color"])
    shader.inputs["Roughness"].default_value = 0.8
    return mat


def _is_flat(model):
    if not model.normals:
        return True
    p, n = model.positions, model.normals
    for i in range(0, len(p), 3):
        a, b, c = (Vector(p[i + k]) for k in range(3))
        face = (b - a).cross(c - a)
        if face.length < 1e-12:
            continue
        face.normalize()
        for k in range(3):
            if Vector(n[i + k]).dot(face) < 0.9995:
                return False
    return True


def _solid_triangles(model):
    p, count = model.positions, 0
    for i in range(0, len(p) - 2, 3):
        a, b, c = (Vector(p[i + k]) for k in range(3))
        if (b - a).cross(c - a).length > 1e-9:
            count += 1
    return count


def build_mesh(model, name):
    """A Blender mesh from a game model. Flat-shaded models are welded and their coplanar
    triangle pairs joined into quads so they edit like normal geometry; models with
    smooth normals keep their triangles and normals exactly. If welding or joining would
    lose a triangle (overlapping faces), it falls back to doing less."""
    flat = _is_flat(model)
    want = _solid_triangles(model)
    for weld, join in ((True, True), (True, False), (False, False)) if flat else ((False, False),):
        bm = _bmesh(model, flat, weld, join)
        if sum(len(f.verts) - 2 for f in bm.faces) >= want or not weld:
            break
        bm.free()
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    if not flat and model.normals and len(mesh.loops) == len(model.positions):
        mesh.normals_split_custom_set([to_blender(n).normalized() for n in model.normals])
    colors = mesh.color_attributes.get(COLOR_LAYER)
    if colors:
        mesh.color_attributes.active_color = colors
        mesh.color_attributes.render_color_index = mesh.color_attributes.active_color_index
    mesh.materials.append(vertex_colour_material())
    return mesh


def _bmesh(model, flat, weld, join):
    bm = bmesh.new()
    col = bm.loops.layers.float_color.new(COLOR_LAYER)
    uv = bm.loops.layers.uv.new(UV_LAYER) if model.uvs else None
    p = model.positions

    def add(i):
        verts = [bm.verts.new(to_blender(p[i + k])) for k in range(3)]
        face = bm.faces.new(verts)
        for k, loop in enumerate(face.loops):
            j = i + k
            loop[col] = model.colors[j] if model.colors else (1.0, 1.0, 1.0, 1.0)
            if uv:
                u, v = model.uvs[j]
                loop[uv].uv = (u, 1.0 - v)
        face.smooth = not flat
        return face

    triangles = range(0, len(p) - 2, 3)
    if not weld:
        for i in triangles:
            add(i)
    else:
        # Welding would make a triangle drawn twice (a plate's back face, say) share its
        # vertices with the first, and Blender keeps only one face per vertex set. Weld
        # the first of each and leave the rest standing apart.
        seen, apart = set(), []
        for i in triangles:
            corners = tuple(sorted(tuple(round(x, 5) for x in p[i + k]) for k in range(3)))
            (apart if corners in seen else seen.add(corners) or []).append(i)
        welded = [add(i) for i in triangles if i not in set(apart)]
        bmesh.ops.remove_doubles(bm, verts=list(bm.verts), dist=1e-5)
        welded = [f for f in welded if f.is_valid]
        for i in apart:
            add(i)
        if join:
            bmesh.ops.join_triangles(
                bm,
                faces=welded,
                cmp_vcols=True,
                cmp_uvs=True,
                angle_face_threshold=0.002,
                angle_shape_threshold=3.14159,
            )
    return bm


def model_from_object(obj, depsgraph, key=None):
    """The game model an object exports as: modifiers applied, triangulated, rotated and
    scaled by the object but not moved."""
    evaluated = obj.evaluated_get(depsgraph)
    mesh = evaluated.to_mesh()
    try:
        bm = bmesh.new()
        bm.from_mesh(mesh)
        bmesh.ops.triangulate(bm, faces=bm.faces, quad_method="BEAUTY", ngon_method="BEAUTY")
        bm.to_mesh(mesh)
        bm.free()
        linear = obj.matrix_world.to_3x3()
        mirrored = linear.determinant() < 0
        normal_matrix = linear.inverted_safe().transposed()
        colors = _corner_colors(mesh)
        uv_layer = mesh.uv_layers.active
        normals = mesh.corner_normals
        positions, out_normals, out_colors, uvs = [], [], [], []
        for tri in mesh.polygons:
            loops = list(tri.loop_indices)
            if mirrored:
                loops.reverse()
            for li in loops:
                vi = mesh.loops[li].vertex_index
                positions.append(to_game(linear @ mesh.vertices[vi].co))
                out_normals.append(to_game((normal_matrix @ normals[li].vector).normalized()))
                out_colors.append(colors[li] if colors else (1.0, 1.0, 1.0, 1.0))
                if uv_layer:
                    u, v = uv_layer.data[li].uv
                    uvs.append((u, 1.0 - v))
        return Model(
            key or obj.get(KEY) or obj.name,
            positions,
            out_normals,
            out_colors,
            uvs if uv_layer else None,
        )
    finally:
        evaluated.to_mesh_clear()


def _corner_colors(mesh):
    attr = mesh.color_attributes.active_color
    if attr is None and len(mesh.color_attributes):
        attr = mesh.color_attributes[0]
    if attr is None:
        return None
    if attr.domain == "CORNER":
        return [tuple(d.color) for d in attr.data]
    if attr.domain == "POINT":
        per_vertex = [tuple(d.color) for d in attr.data]
        return [per_vertex[l.vertex_index] for l in mesh.loops]
    return None


def fingerprint(model):
    """A digest of what the game would get, rounded so a save and reload doesn't count as
    an edit."""
    h = hashlib.sha1()

    def put(values, places):
        for v in values:
            h.update(",".join(f"{round(x, places) + 0.0:.{places}f}" for x in v).encode())
            h.update(b";")
        h.update(b"|")

    put(model.positions, 4)
    put(model.normals or [], 3)
    put(model.colors or [], 3)
    put(model.uvs or [], 4)
    return h.hexdigest()


def keyed_objects():
    """Every model object in the file by key; a key on two objects keeps the first and
    reports the rest."""
    found = {}
    for obj in bpy.data.objects:
        key = obj.get(KEY)
        if obj.type != "MESH" or not key:
            continue
        if key in found:
            print(f"warning: {obj.name!r} and {found[key].name!r} both claim {key!r}; using {found[key].name!r}")
            continue
        found[key] = obj
    return found


def collection_path(path, root=None):
    """The nested collection for a group path like "Fleet/Guns", made if missing. Each
    level is named by its full path, since collection names are file-wide."""
    parent = root or bpy.context.scene.collection
    so_far = []
    for part in path.split("/"):
        so_far.append(part)
        name = "/".join(so_far)
        coll = bpy.data.collections.get(name)
        if coll is None:
            coll = bpy.data.collections.new(name)
        if coll.name not in parent.children:
            parent.children.link(coll)
        parent = coll
    return parent


def vertex_colour_viewports():
    for screen in bpy.data.screens:
        for area in screen.areas:
            for space in area.spaces:
                if space.type == "VIEW_3D":
                    space.shading.type = "SOLID"
                    space.shading.color_type = "VERTEX"
                    space.clip_end = max(space.clip_end, 5000.0)
