// Optional offline conversion. The renderer itself has no Blender dependency.
use std::{env, path::PathBuf, process::Command};
fn main() {
    let args: Vec<_> = env::args_os().skip(1).map(PathBuf::from).collect();
    assert_eq!(args.len(), 2, "fbx input.fbx output.glb");
    let input = args[0].canonicalize().expect("input FBX");
    let output = env::current_dir().unwrap().join(&args[1]);
    assert!(
        !output.exists() && output.extension().unwrap() == "glb",
        "choose a new .glb path"
    );
    let script = r#"import bpy, sys
src, dst = sys.argv[-2:]
bpy.ops.wm.read_factory_settings(use_empty=True)
assert 'FINISHED' in bpy.ops.import_scene.fbx(filepath=src)
assert 'FINISHED' in bpy.ops.export_scene.gltf(filepath=dst, export_format='GLB')
"#;
    let result = Command::new("blender")
        .args([
            "--background",
            "--factory-startup",
            "--disable-autoexec",
            "--python-exit-code",
            "1",
            "--python-expr",
            script,
            "--",
        ])
        .arg(input)
        .arg(&output)
        .status()
        .expect("install Blender to convert FBX");
    assert!(
        result.success() && output.is_file(),
        "FBX conversion failed"
    );
}
