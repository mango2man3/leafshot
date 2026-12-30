"""Unpack a Leafshot project or render a scene beside its own assets."""
import argparse
import json
from pathlib import Path
import subprocess
import tarfile
import tempfile

ROOT = Path(__file__).resolve().parents[1]

def initialize(dst):
    dst.mkdir(parents=True, exist_ok=False)
    with tarfile.open(ROOT / "assets/leafshot.tar.xz") as bundle:
        for entry in bundle:
            if entry.isdir():
                continue
            if not entry.isfile() or not entry.name.startswith("Leafshot/"):
                raise ValueError(entry.name)
            entry.name = entry.name[len("Leafshot/"):]
            bundle.extract(entry, dst, filter="data")
    print("Project ready", dst)

def run(*args):
    return subprocess.run(args, check=True)

def render(a):
    scene, pack, out = [p.resolve() for p in (a.scene, a.pack, a.output)]
    root = next((p for p in scene.parents if (p/"Cargo.toml").is_file() and (p/"src/main.rs").exists()), None)
    if root is None:
        raise SystemExit("Place the scene inside the project created by init.")
    if not pack.is_file():
        raise FileNotFoundError(pack)
    if out.exists() or (a.zfight and Path(str(out)+".zfight.json").exists()):
        raise SystemExit("Choose a fresh output filename.")
    out.parent.mkdir(parents=True, exist_ok=True)
    data = json.loads(scene.read_text())
    target = root/"target"
    run("cargo","build","--locked","--release","--target-dir",target,"--manifest-path",root/"Cargo.toml")
    with tempfile.NamedTemporaryFile(dir=scene.parent,suffix=".json",mode="w") as tmp:
        if a.preview:
            ratio=min(1,480/max(data["width"],data["height"]))
            for k in ("width","height"):
                data[k]=max(2,round(data[k]*ratio/2)*2)
            data["fps"]=min(8,data.get("fps",30))
            data["seconds"]=max(data["seconds"],1/data["fps"])
            tmp.write(json.dumps(data))
            tmp.flush()
        run(target/"release/leafshot",tmp.name if a.preview else scene,pack,out,*(["--zfight"] if a.zfight else []))
    info=json.loads(subprocess.check_output(["ffprobe","-v","error","-select_streams","v:0","-show_entries","stream=width,height,nb_frames,duration","-of","json",out]))["streams"][0]
    if (info["width"],info["height"]) != (data["width"],data["height"]) or abs(int(info["nb_frames"])-data["seconds"]*data.get("fps",30))>0.51:
        raise RuntimeError(info)
    print(out,info)

if __name__=="__main__":
    cli=argparse.ArgumentParser(description=__doc__)
    cmds=cli.add_subparsers(dest="action",required=True)
    cmds.add_parser("init").add_argument("folder",type=Path)
    shot=cmds.add_parser("render")
    for key in ("scene","pack","output"):
        shot.add_argument(key,type=Path)
    shot.add_argument("--preview",action="store_true")
    shot.add_argument("--zfight",action="store_true")
    opts=cli.parse_args()
    if opts.action=="init":
        initialize(opts.folder)
    else:
        render(opts)
