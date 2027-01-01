"""Local public Roblox ID resolver for Leafshot. No authentication or user URLs."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from bundle import build
PAGE = build().encode()
from urllib.request import urlopen
from functools import lru_cache
import re, json, gzip, base64, xml.etree.ElementTree as ET

@lru_cache(maxsize=32)
def read(url):
    with urlopen(url, timeout=18) as r:
        data = r.read(12000001)
    if len(data)>12000000: raise ValueError('file too large')
    if data.startswith(b'\x1f\x8b'):
        import io
        data=gzip.GzipFile(fileobj=io.BytesIO(data)).read(12000001)
        if len(data)>12000000: raise ValueError('file too large')
    return data

def asset(i):
    return read('https://assetdelivery.roblox.com/v1/asset/?id='+str(int(i)))

def image(i):
    data=asset(i)
    kind='png' if data.startswith(b'\x89PNG') else 'jpeg' if data.startswith(b'\xff\xd8') else None
    if not kind: raise ValueError('texture unavailable')
    return 'data:image/'+kind+';base64,'+base64.b64encode(data).decode()

def item(i):
    data=asset(i)
    if b'<!' in data or not data.lstrip().startswith(b'<roblox '):
        raise ValueError('requires an avatar ZIP or Studio export')
    root=ET.fromstring(data)
    def ref(key):
        s=root.findtext('.//*[@name="'+key+'"]/url','')
        return re.search(r'(?:id=|rbxassetid://)([0-9]+)',s).group(1) if s else None
    for key in ('ShirtTemplate','PantsTemplate','Graphic','Texture'):
        if ref(key): return dict(kind=key,img=image(ref(key)))
    if ref('MeshId'):
        mesh=asset(ref('MeshId'))
        if not mesh.startswith(b'version 1.'): raise ValueError('use Studio for this mesh version')
        raw=re.findall(rb'\[([^\]]+)\]',mesh)
        if len(raw)>450000 or not raw or len(raw)%9: raise ValueError('invalid mesh')
        vectors=[list(map(float,x.split(b','))) for x in raw]
        return dict(kind='hat',points=vectors[::3],uv=[v[:2] for v in vectors[2::3]],img=image(ref('TextureId')))
    raise ValueError('unsupported accessory')

def resolve(kind,i):
    if kind=='item':return item(i)
    a=json.loads(read('https://avatar.roblox.com/v1/users/'+i+'/avatar'))
    return dict(colors=a['bodyColors'],rig=a['playerAvatarType'],assets=[dict(id=str(x['id']),type=x['assetType']['name'],name=x['name']) for x in a['assets']])

class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.headers.get('Host') not in ('localhost:8765','127.0.0.1:8765'):
            return self.send_error(403)
        m=re.fullmatch(r'/(user|item)/([1-9][0-9]{0,17})',self.path)
        if self.path=='/':
            data=PAGE
            mime='text/html'
        elif m:
            try: data=json.dumps(resolve(*m.groups()),allow_nan=False).encode()
            except Exception as e:data=json.dumps(dict(error=str(e))).encode()
            mime='application/json'
        else:return self.send_error(404)
        self.send_response(200)
        self.send_header('Content-Type',mime)
        self.send_header('Content-Length',str(len(data)))
        self.end_headers()
        self.wfile.write(data)
if __name__=='__main__':
    print('Open http://127.0.0.1:8765/',flush=True)
    ThreadingHTTPServer(('127.0.0.1',8765),Handler).serve_forever()
