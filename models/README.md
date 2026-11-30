# Models in Blender

Every model in the game is built in Rust. These files let you edit any of them in Blender and have the game draw your version instead.

| File | What's in it |
|---|---|
| `ships.blend` | Enemy fleet parts (deckwork, upperworks, guns, strakes, mines), Breakwater's fixed fittings, gunhouses and radar, the stock hull, aircraft and ordnance |
| `landscape.blend` | Harbours (slipways, docks, factories, storehouses, shipbuilding, defences), railway, industrial works, airfield, coasts, pines, sea stacks, ice |
| `characters.blend` | Empty for now, ready for when characters arrive |

All three are stored in Git LFS (see `.gitattributes`). Run `git lfs install` once per clone. If a clone lacks LFS, the game notices the pointer files and builds everything in code.

## The loop

```sh
models/pipeline.sh sync            # bring the .blend files up to date with the code
models/pipeline.sh open ships      # edit, save
models/pipeline.sh export          # write your edits to data/models/*.glb, list what the game will use
cargo run --release                # see them
```

- **Code stays the source until you edit a model.** `export` writes only the models whose geometry, colours, UVs, modifiers, rotation or scale differ from what `sync` put there. Every other model keeps being built by code, so code changes to it still show up.
- **Once you edit a model, your version wins.** If the code for that model changes later:
  - `sync` puts the new code version beside yours in the `_Code updates` collection and reports it. Delete that copy once you've dealt with it.
  - The game logs a warning when it loads your version.
- **To see the game with no edits:** set `SHIPVIVOR_CODE_MODELS=1`.
- **To undo an edit:** delete the object and run `sync`. The code version comes back.

## Conventions

- **The custom property `shipvivor_key` names the model** (for example `fleet/gun/Cruiser/2`). The object name is just a label.
  - To give an object a key the game doesn't ask for yet, add the property yourself. The game uses it once code calls `models::authored` with that key.
  - `cargo run --release -- --list-models` flags keys the game doesn't know, which catches typos.
- **The object origin is the model's origin:** a gun's trunnion, a building's footing.
  - **Location is ignored.** It's just where the model sits on the shelf, so tidy freely.
  - **Rotation and scale are applied** to the model.
  - Moving the origin (Set Origin) moves the model in the game.
- **Blender is Z up, the game is Y up.** The scripts convert both ways, so model in Blender as you normally would.
- **Colour is the active colour attribute (`Col`), per face corner, in linear space.** Paint with vertex colours: materials are only for viewing, because the game draws with its own.
  - The files open in Solid shading with Attribute colour.
  - Material Preview shows the same colours through the `Shipvivor vertex colour` material.
- **Shading:**
  - Flat-shaded models are welded and their coplanar triangle pairs joined into quads, so they edit like normal meshes.
  - Faces drawn twice (both sides of a plate) are left unwelded so neither is lost.
  - Smooth-shaded models, such as the stock hull, keep their triangles and custom normals.
  - Exported normals follow Blender: flat faces export flat, smooth faces export smooth.
- **UVs:**
  - Buildings, airfield, coasts, pines and stacks get their tiled weathering UVs re-projected in the game from your faces, so new geometry needs no unwrapping.
  - Other models keep the UVs you give them (only the hull and sponson use a texture).
- **Modifiers are applied on export.** Keep them live if you like.

## What isn't here

- **Geometry the game builds to fit a design or a seed:**
  - Breakwater's hull stretched to her length and beam, her upperworks laid out from her modules, and her bulges.
  - Per-port yard scenery and mainland terrain.
  - Water, spray, trails, glows, flags and other effects.

  Each of these is a recipe rather than a fixed shape. Moving one to Blender would mean authoring parts the code assembles.
- **Enemy hulls:** every enemy class draws the stock hull (`hull/stock`), scaled to its class.
- **Bevy primitives** placed in code (rails, AA tubs, quays) aren't models.

## Under the hood

- `cargo run --release -- --export-models [dir]` writes every code-built model and variant to `work/models/<library>.glb`. The list lives in `src/models/catalogue.rs`, `shelf_scene.rs` and `shelf_battle.rs`.
- `blender/sync.py` shelves that dump into a .blend. It stamps each object with a fingerprint of what it exported as, plus the code version's hash.
- `blender/export.py` writes the objects whose fingerprint changed to `data/models/<library>.glb`. It is also runnable from Blender's Text Editor.
- `src/models.rs` loads those files at launch. Each model function asks `models::authored(key, || code)`, which returns the edited mesh if there is one.
- The .glb files hold one triangle-list mesh per model, named by its key, in game coordinates, with no nodes or materials that matter. Other tools open them too.

To add a new model to the pipeline, route its function through `crate::models::authored` (or `weathered` for tiled-texture buildings) and list its variants in the catalogue.
