"""Build a standalone Leafshot Cast page with the Python standard library."""
import base64
import gzip
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent


def build():
    modules = {}
    for name in ('util','characters','poses','faces','rig','charzip','anim','rigavatars',
                 'three.module','RoundedBoxGeometry','exporter'):
        filename = name + '.js'
        key = {'three.module':'three', 'exporter':'exporter',
               'RoundedBoxGeometry':'three/addons/geometries/RoundedBoxGeometry.js'}.get(name, 'cast/'+filename)
        source = (ROOT / filename).read_bytes()
        if name == 'rigavatars':
            source = b'const data=' + gzip.decompress((ROOT / 'rig-data.json.gz').read_bytes()) + b';\n' + source
        modules[key] = 'data:text/javascript;base64,' + base64.b64encode(source).decode()
    script = '\n'.join((ROOT / file).read_text(encoding='utf8') for file in ('app.js','pip.js'))
    template = (ROOT / 'template.html').read_text(encoding='utf8')
    return template.replace('MODULES', json.dumps({'imports':modules})).replace('SCRIPT', script)


if __name__ == '__main__':
    (ROOT / 'Leafshot-Cast.html').write_text(build(), encoding='utf8')
