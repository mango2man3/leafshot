"""Run with python3 cast/test_cast.py from a checkout."""
import json
import unittest
from bundle import ROOT, build


class CastTests(unittest.TestCase):
    def test_bundle(self):
        page = build()
        self.assertIn('id=capToggle', page)
        self.assertIn('id=shadeToggle', page)
        self.assertNotIn('>MODULES<', page)
        self.assertNotIn('>SCRIPT<', page)

    def test_pip_stage_and_controls(self):
        page = build()
        self.assertIn('id=faceFile', page)
        self.assertIn('d.Face = 144075659', page)
        scene = json.loads((ROOT.parent / 'Pip-R15.json').read_text())
        corner, size, _ = scene['groups'][0]['boxes'][0]
        for axis in (0, 2):
            self.assertAlmostEqual(corner[axis] + size[axis] / 2, 0)
        self.assertLessEqual(corner[1] + size[1], 0)

    def test_sample_clips(self):
        for name in ('Pip-R15', 'Cast'):
            scene = json.loads((ROOT.parent / (name + '.json')).read_text())
            for model in scene['models']:
                data = (ROOT.parent / model['file']).read_bytes()
                self.assertEqual(data[:4], b'glTF')
                self.assertEqual(int.from_bytes(data[8:12], 'little'), len(data))
                size = int.from_bytes(data[12:16], 'little')
                gltf = json.loads(data[20:20 + size])
                clips = {a['name']: a for a in gltf['animations']}
                self.assertIn(model['clip'], clips)
                if name == 'Pip-R15':
                    self.assertFalse(model['loop'])
                    targets = {gltf['nodes'][c['target']['node']].get('name')
                               for c in clips['remove']['channels']
                               if c['target']['path'] == 'translation'}
                    self.assertTrue({'Cap', 'Shades'} <= targets)


if __name__ == '__main__':
    unittest.main()
