#!/usr/bin/env python3
"""Valida e renderiza a biblioteca original, só com Python padrão."""
from __future__ import annotations

import argparse
import hashlib
import json
import re
import struct
import zlib
from pathlib import Path

BASE = Path(__file__).resolve().parent
MATERIALS = ("aco", "ferro", "cobre", "latao", "madeira", "borracha", "energia")
RANGES = ("12345", "abcde", "fghij", "klmno")
MACHINES = ("motor", "gerador", "controlador", "celula_dados")
REQUIRED = ("engrenagem", "eixo", "correia", "roda_dagua", "manivela", "placa",
            "bobina", "conduite", "terminal", *MACHINES)
# Pequenos algarismos de autoria própria, usados somente na folha de contato.
NUMBERS = ("111101101101111", "010110010010111", "111001111100111",
           "111001111001111", "101101111001001", "111100111001111",
           "111100111101111", "111001010010010", "111101111101111",
           "111101111001111")


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def color(s: str) -> tuple[int, int, int, int]:
    require(isinstance(s, str) and bool(re.fullmatch(r"[0-9A-F]{6}", s)),
            f"Cor inválida: {s!r}")
    return (*bytes.fromhex(s), 255)


def load() -> tuple[dict, list]:
    materials = json.loads((BASE / "dados/materiais.json").read_text(encoding="utf-8"))
    icons = json.loads((BASE / "dados/icones.json").read_text(encoding="utf-8"))
    return materials, icons


def occupied(grid: list[str]) -> set[tuple[int, int]]:
    return {(x, y) for y, row in enumerate(grid) for x, p in enumerate(row) if p != "."}


def connected(pixels: set[tuple[int, int]]) -> bool:
    if not pixels:
        return False
    pending = [min(pixels)]
    seen = set()
    while pending:
        p = pending.pop()
        if p not in pixels or p in seen:
            continue
        x, y = p
        seen.add(p)
        pending.extend(((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)))
    return seen == pixels


def holes(pixels: set[tuple[int, int]]) -> list[int]:
    remaining = {(x,y) for x in range(16) for y in range(16)} - pixels
    sizes = []
    while remaining:
        pending = [min(remaining)]
        count = 0
        exterior = False
        while pending:
            x,y = pending.pop()
            if (x,y) not in remaining:
                continue
            remaining.remove((x,y))
            count += 1
            exterior |= x in (0,15) or y in (0,15)
            pending.extend(((x-1,y),(x+1,y),(x,y-1),(x,y+1)))
        if not exterior:
            sizes.append(count)
    return sorted(sizes)


def validate(materials: dict, icons: list) -> list[dict]:
    require(set(materials) == set(MATERIALS), "Biblioteca de materiais incompleta.")
    for name, ramp in materials.items():
        require(isinstance(ramp, list) and len(ramp) == 5 and len(set(ramp)) == 5,
                f"{name}: a rampa deve ter cinco cores distintas.")
        values = [sum(f * c for f, c in zip((2126, 7152, 722), color(s)[:3])) for s in ramp]
        require(all(a < b for a, b in zip(values, values[1:])), f"{name}: ordem de valor inválida.")
        require("000000" not in ramp, f"{name}: preto puro reservado à prova de silhueta.")
    require(len({s for r in materials.values() for s in r}) == 35, "Cores coincidentes entre rampas.")
    require(len(icons) == len(REQUIRED) and tuple(i["id"] for i in icons) == REQUIRED, "IDs/ordem divergentes.")
    out = []
    for i in icons:
        id_, grid, legend, used = i["id"], i["grade"], i["legenda"], i["materiais"]
        require(len(grid) == 16 and all(len(r) == 16 for r in grid), f"{id_}: não é 16×16.")
        require(1 <= len(used) <= 4 and len(set(used)) == len(used)
                and all(m in materials for m in used), f"{id_}: materiais inválidos.")
        expected = {c: [m, n] for symbols, m in zip(RANGES, used) for n, c in enumerate(symbols, 1)}
        require(legend == expected, f"{id_}: legenda fora do contrato.")
        valid = set(legend) | {"."}
        require(all(set(row) <= valid for row in grid), f"{id_}: símbolo sem legenda.")
        p = occupied(grid)
        require(bool(p) and all(1 <= x <= 14 and 1 <= y <= 14 for x, y in p), f"{id_}: margem ou conteúdo inválido.")
        dim = (max(x for x, _ in p)-min(x for x, _ in p)+1, max(y for _, y in p)-min(y for _, y in p)+1)
        require(12 <= max(dim) <= 14, f"{id_}: dimensão dominante não é 12–14.")
        require(connected(p), f"{id_}: pixels separados do objeto.")
        require(len(i["detalhes"]) == 3 and len(set(i["detalhes"])) == 3, f"{id_}: inventário de detalhes incompleto.")
        used_symbols = {grid[y][x] for x, y in p}
        require({legend[s][0] for s in used_symbols} == set(used), f"{id_}: material declarado sem uso.")
        # Os pixels de face podem tocar a borda em highlights e componentes.
        border = [(x, y) for x, y in p
                  if any(n not in p for n in ((x-1,y),(x+1,y),(x,y-1),(x,y+1)))]
        dark = sum(legend[grid[y][x]][1] <= 2 for x, y in border)
        regions = holes(p)
        if id_ == "engrenagem":
            require(regions == [4], "engrenagem: furo 2×2 deve ficar aberto.")
            require({(7,7),(7,8),(8,7),(8,8)}.isdisjoint(p), "engrenagem: furo central deslocado.")
            # Pontas do desenho original com flancos/notches separados.
            tips = {(7,1),(3,2),(1,7),(3,13),(7,14),(12,13),(14,7),(12,2)}
            gaps = {(5,2),(2,5),(2,10),(5,13),(10,13),(13,10),(13,5),(10,2)}
            require(tips <= p and gaps.isdisjoint(p), "engrenagem: geometria dos oito dentes alterada.")
        if id_ == "correia":
            require(len(regions) == 1 and regions[0] >= 24, "correia: abertura interna pequena ou fragmentada.")
        if id_ == "roda_dagua":
            require(len(regions) == 8, "roda_dagua: preservar oito vãos entre pás.")
        out.append(dict(id=id_,largura=dim[0],altura=dim[1],opacos=len(p),
                        transparentes=256-len(p),cores=len(used_symbols),
                        borda_pixels=len(border),borda_tons_1_2=dark,furos_em_pixels=regions))
        if id_ == "conduite":
            points = [(x,y) for x,y in p if legend[grid[y][x]][0] == "energia"]
            require(len(points) > 2 and len({y for _,y in points}) == len(points),
                    "conduite: linha de energia não tem 1 px por linha.")
            ordered = sorted(points,key=lambda xy: xy[1])
            require(all(v[1]-u[1]==1 and abs(v[0]-u[0])<=1 for u,v in zip(ordered,ordered[1:])),
                    "conduite: linha de energia não é contínua.")
    family = [next(i["grade"] for i in icons if i["id"] == id_) for id_ in MACHINES]
    def outside(g):
        return tuple(g[y][x] for y in range(16) for x in range(16) if not (6 <= x <= 10 and 5 <= y <= 9))
    require(len({outside(g) for g in family}) == 1, "As quatro carcaças não são iguais fora da área 5×5.")
    require(len({tuple(g[y][x] != "1" for y in range(5,10) for x in range(6,11))
                 for g in family}) == 4, "Mecanismos precisam mudar a geometria 5×5.")
    return out


def png(width: int, height: int, rgba: bytes) -> bytes:
    require(len(rgba) == width*height*4, "Dados de raster inválidos.")
    def chunk(kind: bytes, content: bytes) -> bytes:
        return struct.pack(">I",len(content))+kind+content+struct.pack(">I",zlib.crc32(kind+content))
    rows = b"".join(b"\0"+rgba[y*width*4:(y+1)*width*4] for y in range(height))
    return (b"\x89PNG\r\n\x1a\n"+chunk(b"IHDR",struct.pack(">2I5B",width,height,8,6,0,0,0))
            +chunk(b"IDAT",zlib.compress(rows,9))+chunk(b"IEND",b""))


def icon_pixels(i: dict, materials: dict, *, silhouette: bool=False) -> bytes:
    palette = {s: color(materials[m][k-1]) for s,(m,k) in i["legenda"].items()}
    empty = (0,0,0,0)
    return bytes(c for r in i["grade"] for p in r
                 for c in (empty if p == "." else (0,0,0,255) if silhouette else palette[p]))


def sheet(icons: list, materials: dict) -> bytes:
    scale, cols, bw, bh, top = 6, 4, 216, 132, 48
    w,h = cols*bw, top+((len(icons)+cols-1)//cols)*bh
    canvas = bytearray(bytes((25,32,43,255))*w*h)
    def box(x,y,a,b,rgb):
        data=bytes(rgb)*a
        for l in range(y,y+b): canvas[(l*w+x)*4:(l*w+x+a)*4]=data
    def number(x,y,n,s=2):
        for j,ch in enumerate(str(n)):
            for k,d in enumerate(NUMBERS[int(ch)]):
                if d=="1": box(x+(j*4+k%3)*s,y+k//3*s,s,s,(228,237,231,255))
    for j,m in enumerate(MATERIALS):
        x=20+j*119
        number(x,16,j+1)
        for d,c in enumerate(materials[m]): box(x+16+d*16,12,16,18,color(c))
    for n,i in enumerate(icons,1):
        x=(n-1)%cols*bw
        y=top+(n-1)//cols*bh
        box(x+5,y+4,bw-10,bh-10,(42,53,68,255))
        number(x+13,y+10,n)
        for l,sil in enumerate((False,True)):
            u=x+8+l*100
            v=y+24
            raw=icon_pixels(i,materials,silhouette=sil)
            for p in range(256):
                px,py = p%16,p//16
                rgba=raw[p*4:p*4+4]
                bg=((225,223,211,255) if sil else
                    (82,97,111,255) if ((px//4+py//4)%2) else (71,84,98,255))
                box(u+px*scale,v+py*scale,scale,scale,rgba if rgba[3] else bg)
    return png(w,h,bytes(canvas))


def dump_json(data) -> bytes:
    return (json.dumps(data,ensure_ascii=False,indent=2)+"\n").encode("utf-8")


def main() -> None:
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--contato",type=Path,help="Gera a folha de contato PNG ampliada 6×.")
    ap.add_argument("--exportar",type=Path,help="Exporta um PNG RGBA 16×16 para cada ID.")
    ap.add_argument("--metricas",type=Path,help="Salva medidas objetivas e hashes PNG em JSON.")
    args=ap.parse_args()
    m,icons=load()
    metrics=validate(m,icons)
    if args.exportar: args.exportar.mkdir(parents=True,exist_ok=True)
    for png_meta,i in zip(metrics,icons):
        data=png(16,16,icon_pixels(i,m))
        png_meta["png_sha256"]=hashlib.sha256(data).hexdigest()
        if args.exportar: (args.exportar/(i["id"]+".png")).write_bytes(data)
    proof=sheet(icons,m)
    if args.contato:
        args.contato.parent.mkdir(parents=True,exist_ok=True)
        args.contato.write_bytes(proof)
    if args.metricas:
        args.metricas.parent.mkdir(parents=True,exist_ok=True)
        args.metricas.write_bytes(dump_json(dict(
            grade="16x16",alfa="binário",rampas=len(m),cores_paleta=sum(map(len,m.values())),
            contato_sha256=hashlib.sha256(proof).hexdigest(),icones=metrics)))
    print(f"{len(metrics)} ícones válidos; {len(m)} materiais; SHA-256 contato {hashlib.sha256(proof).hexdigest()}.")


if __name__ == "__main__":
    main()
