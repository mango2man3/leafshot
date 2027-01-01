# Leafshot Cast

Cast writes animated GLBs for Leafshot’s existing models array. It includes the In This Town character builder, expressions, R6 and R15 ZIP importer, and Pip's R15 rig. The outfit on Pip is a stylized preview. The Studio script uses catalog IDs.

## Start here

Run `python3 cast/server.py` from the repository root and open http://127.0.0.1:8765/ in a WebGL2 browser. To build a standalone HTML file for offline use, run `python3 cast/bundle.py` and open `cast/Leafshot-Cast.html`. Both commands use the Python standard library.

Pip starts in the R15 preset. Toggle Cap and Shades independently before exporting. Unchecked pieces are omitted from the GLB. Select the **remove** clip to lift the cap and slide the shades away from the head over four seconds. This animation moves the items without a hand grab. Changing the appearance fields switches to the blocky character builder. The Pip button restores the R15 preset.

Render the included example from the project root using a fresh output filename.

    cargo run --release --locked -- Pip-R15.json moon.zip pip.mp4

Rotate by dragging, change a preset or colors and select a motion. Save GLB and Save scene with the same name. Place both in the project root beside moon.zip. With Leafshot's dependencies installed, run the example from that folder.

    cargo run --release --locked -- Cast.json moon.zip Cast.mp4

Replace Cast.json with your scene name to render one character. The example pairs Scout with Jet and Rivet. Jet and Rivet are original blocky interpretations of the outfits found via user IDs 1 and 156. Their look files record the catalog IDs. Open Project files to reload a look.

## Public Roblox IDs

For live lookups, run the following from the project root with Python 3 and internet access. On Android a Python environment capable of hosting localhost also works.

    python3 cast/server.py

Open http://127.0.0.1:8765/ in your browser. No login or cookie is needed. The helper sends numeric IDs to public Roblox services. Private, unavailable and unsupported assets can be skipped. Check the status below the controls. The standalone HTML works offline with local looks and avatar ZIPs.

Load user reads body colors and classic clothing and accessory IDs. Apply items uses a comma-separated list of up to 12 catalog IDs. Try 607702162, 607785314 and 301811432 for a baseball cap, jacket and pants. Try 1080951 for a hard hat. The preview adapts the outfit to a blocky body. It supports publicly readable XML classic shirts, pants, graphics, face decals and one legacy v1 textured hat mesh. Fitting is approximate. The last successful item per slot wins. Some known items have clearly labeled local substitutes.

## Whole models

Open avatar ZIP accepts an R6 or R15 OBJ character with named parts, MTL and images. The ZIP limit is 32 MiB. Imported avatars retain their own geometry and use the supplied motion clips. Appearance edits return to the procedural builder. Keep the ZIP to reopen the model.

Studio script generates optional Luau for Roblox Studio with the entered user and item IDs. Run in the command bar in edit mode. Export the selected model as OBJ, then ZIP the OBJ, MTL and pictures together. This path needs Studio and was not tested in this environment. Some modern accessories and layered clothing may not transfer.

## Editing

Edit app.js for the main interface, pip.js for the R15 preset, and template.html for the page layout. Restart the helper or rebuild the HTML after editing. The gzip file contains JSON keyed by the source rig and clip paths. The invalid R6 climb download is excluded. Three.js and GLTFExporter are r170. See THREE_LICENSE.txt.

## Pip's face and stage

The Pip Studio script sets HumanoidDescription.Face to Roblox Smile (144075659). A user ID loads that user's face instead. An explicit classic face ID overrides the preset. Studio resolves the asset at runtime. The repo does not include a copy of the catalog texture.

In the browser, select Pip and use **Load Pip face PNG** with a transparent face decal to replace the procedural features in the preview and exported GLB. Select Pip again to reset. The included sample uses the procedural face.

The floor starts at its minimum corner. The 8 by 8 stage is centered around the actor, and the camera leaves room for the cap to rise.
