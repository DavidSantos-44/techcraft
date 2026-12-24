"""Peças geométricas sintéticas, sem dados do Minecraft, para testar o lançador."""
import argparse
import gzip
import struct
import zipfile


PIECES = (
    "base_floor", "base_roof", "bridge_end", "bridge_gentle_stairs", "bridge_piece",
    "bridge_steep_stairs", "fat_tower_base", "fat_tower_middle", "fat_tower_top",
    "second_floor_1", "second_floor_2", "second_roof", "ship", "third_floor_1",
    "third_floor_2", "third_roof", "tower_base", "tower_floor", "tower_piece", "tower_top",
)


def integer(value):
    return struct.pack(">i", value)


def string(value):
    data = value.encode()
    return struct.pack(">H", len(data)) + data


def field(kind, name, payload):
    return bytes((kind,)) + string(name) + payload


def compound(*fields):
    return b"".join(fields) + b"\x00"


def row(name, kind, payloads):
    return field(9, name, bytes((kind,)) + integer(len(payloads)) + b"".join(payloads))


def position(name, coords):
    return row(name, 3, [integer(n) for n in coords])


def palette(name, **props):
    return compound(
        field(8, "Name", string("minecraft:" + name)),
        field(10, "Properties", compound(*(field(8, key, string(value)) for key, value in props.items()))),
    )


def block(coords, state=0, marker=None):
    extra = () if marker is None else (field(10, "nbt", compound(field(8, "metadata", string(marker)))),)
    return compound(position("pos", coords), field(3, "state", integer(state)), *extra)


def make_piece(name):
    dimensions = (1, 1, 1)
    cells = []
    if name == "base_floor":
        dimensions = (10, 1, 10)
        cells = [block((x, 0, z)) for x in range(10) for z in range(10)]
    elif name == "bridge_piece":
        dimensions = (5, 1, 4)
        cells = [block((x, 0, z)) for x in range(5) for z in range(4)]
    elif name == "ship":
        dimensions = (13, 11, 29)
        def ship_block(x, y, z, state=0, marker=None):
            # O layout usa a variante girada duas vezes antes de orientar
            # o cais. Escreva a maqueta no sistema de origem do molde.
            return block((12 - x, y, 28 - z), state, marker)
        cells = [ship_block(x, 8, z) for x in range(13) for z in range(29)]
        cells += [ship_block(6, 10, 26, 2, "Elytra"), ship_block(6, 10, 27)]
        for x in (4, 8):
            cells += [ship_block(x, 9, 23, 1), ship_block(x, 10, 23, 2, "Chest")]
        for x in (1, 5, 11):
            cells.append(ship_block(x, 9, 14, 2, "Sentry"))
    return gzip.compress(field(10, "", compound(
        position("size", dimensions),
        row("palette", 10, [palette("purpur_block"), palette("chest", facing="north", type="single"),
                             palette("structure_block", mode="data")]),
        row("blocks", 10, cells),
        row("entities", 10, []),
    )), mtime=0)


def main():
    cli = argparse.ArgumentParser()
    cli.add_argument("jar")
    args = cli.parse_args()
    with zipfile.ZipFile(args.jar, "x", zipfile.ZIP_STORED) as jar:
        for name in PIECES:
            jar.writestr(f"data/minecraft/structure/end_city/{name}.nbt", make_piece(name))


if __name__ == "__main__":
    main()
