"""Contratos de dados e exportação, sem dependências externas."""
import copy
import hashlib
import json
import struct
import subprocess
import sys
import tempfile
import unittest
import zlib
from pathlib import Path

import laboratorio as lab


def read_rgba(data):
    """Leitor independente para PNG RGBA sem entrelaçar e com filtro zero."""
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError("assinatura")
    at = 8
    idats = []
    kinds = []
    while at < len(data):
        n, typ = struct.unpack_from(">I4s",data,at)
        content = data[at+8:at+8+n]
        if zlib.crc32(typ+content) != struct.unpack_from(">I",data,at+8+n)[0]:
            raise ValueError("CRC")
        kinds.append(typ)
        if typ == b"IHDR":
            w,h,bits,mode,cm,filter_,interlace = struct.unpack(">2I5B",content)
            if (bits,mode,cm,filter_,interlace) != (8,6,0,0,0):
                raise ValueError("formato")
        if typ == b"IDAT": idats.append(content)
        at += n+12
    if kinds != [b"IHDR", b"IDAT", b"IEND"]:
        raise ValueError("chunks")
    rows = zlib.decompress(b"".join(idats))
    stride = 1 + 4*w
    if len(rows) != stride*h or any(rows[y*stride] != 0 for y in range(h)):
        raise ValueError("dados")
    return w,h,b"".join(rows[y*stride+1:(y+1)*stride] for y in range(h))


class Lab(unittest.TestCase):
    def setUp(self):
        self.materials, self.icons = lab.load()

    def test_catalogo_rampas_e_detalhes(self):
        metrics = lab.validate(self.materials,self.icons)
        self.assertEqual(len(metrics),13)
        self.assertEqual(len(self.materials),7)
        self.assertTrue(all(12 <= max(x["altura"],x["largura"]) <= 14 for x in metrics))
        self.assertEqual(metrics[0]["furos_em_pixels"],[4])
        self.assertEqual(metrics[2]["furos_em_pixels"],[32])
        self.assertEqual(metrics[3]["furos_em_pixels"],[3]*8)
        for a,b in zip(self.icons,metrics):
            self.assertEqual(len(a["detalhes"]),3)
            self.assertEqual(b["opacos"]+b["transparentes"],256)

    def test_testa_margem_negativa(self):
        self.icons[0]["grade"][0] = "1"+"."*15
        with self.assertRaisesRegex(ValueError,"margem"):
            lab.validate(self.materials,self.icons)

    def test_testa_escala_negativa(self):
        self.icons[0]["grade"] = ["."*16]*7+[".......11......."]+["."*16]*8
        with self.assertRaisesRegex(ValueError,"dimensão"):
            lab.validate(self.materials,self.icons)

    def test_testa_preto_puro_e_ordenacao(self):
        self.materials["aco"][0] = "000000"
        with self.assertRaisesRegex(ValueError,"preto puro"):
            lab.validate(self.materials,self.icons)
        self.materials,self.icons = lab.load()
        self.materials["aco"] = self.materials["aco"][::-1]
        with self.assertRaisesRegex(ValueError,"ordem de valor"):
            lab.validate(self.materials,self.icons)

    def test_geometria_da_familia_nao_so_cor(self):
        same = copy.deepcopy(self.icons)
        for y in range(5,10):
            original = self.icons[9]["grade"][y]
            r = same[10]["grade"][y]
            same[10]["grade"][y] = r[:6]+original[6:11].replace("c","f").replace("d","g").replace("e","h")+r[11:]
        # Reaproveitar material secundário sem mudar a máscara para isolar a verificação.
        for y in range(5,10):
            r = same[10]["grade"][y]
            if "f" in r:
                same[10]["grade"][y] = r.replace("f","c",1)
                break
        with self.assertRaisesRegex(ValueError,"geometria 5×5"):
            lab.validate(self.materials,same)

    def test_png_16_exato_e_alpha(self):
        for i in self.icons:
            raw = lab.icon_pixels(i,self.materials)
            silhouette = lab.icon_pixels(i,self.materials,silhouette=True)
            data = lab.png(16,16,raw)
            with self.subTest(icon=i["id"]):
                self.assertEqual(read_rgba(data),(16,16,raw))
                self.assertEqual(set(raw[3::4]),{0,255})
                self.assertEqual(raw[3::4],silhouette[3::4])
                self.assertEqual(set(silhouette[0::4]+silhouette[1::4]+silhouette[2::4]),{0})

    def test_folha_tem_nearest_sem_interpolar(self):
        w,h,raw = read_rgba(lab.sheet(self.icons,self.materials))
        self.assertEqual((w,h),(864,576))
        for n,i in enumerate(self.icons):
            start_x = n%4*216 + 8
            start_y = 48+n//4*132+24
            for mode in range(2):
                icon = lab.icon_pixels(i,self.materials,silhouette=bool(mode))
                for p in range(256):
                    x = start_x + mode*100 + (p%16)*6
                    y = start_y + (p//16)*6
                    c = raw[(y*w+x)*4:(y*w+x)*4+4]
                    for span in range(6):
                        index = ((y+span)*w+x)*4
                        self.assertEqual(raw[index:index+24],c*6)
                    rgba = icon[p*4:p*4+4]
                    if rgba[3]: self.assertEqual(rgba,c)

    def test_cli_reproduz_os_artefatos_versionados(self):
        with tempfile.TemporaryDirectory() as temp:
            t = Path(temp)
            subprocess.run([sys.executable,str(lab.BASE/"laboratorio.py"),
                            "--contato",str(t/"contato.png"),"--metricas",str(t/"metricas.json"),
                            "--exportar",str(t/"itens")],check=True,capture_output=True)
            for name in ("contato.png","metricas.json"):
                self.assertEqual((t/name).read_bytes(),(lab.BASE/"resultados"/name).read_bytes())
            for row in json.loads((t/"metricas.json").read_text(encoding="utf-8"))["icones"]:
                b = (t/"itens"/(row["id"]+".png")).read_bytes()
                self.assertEqual(len(read_rgba(b)[2]),1024)
                self.assertEqual(hashlib.sha256(b).hexdigest(),row["png_sha256"])


if __name__ == "__main__":
    unittest.main()
