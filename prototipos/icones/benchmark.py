"""Mede o laboratório offline; não mede o renderizador do jogo."""
import platform
import statistics
import time

from laboratorio import icon_pixels, load, png, sheet, validate

n = 30
m, icons = load()
jobs = {
    "validacao": lambda: validate(m, icons),
    "exportacao_13": lambda: [png(16,16,icon_pixels(i,m)) for i in icons],
    "contato_6x": lambda: sheet(icons,m),
}
print(f"Python {platform.python_version()} | {platform.system()} {platform.machine()} | n={n} por operação; sem E/S")
for name, job in jobs.items():
    for _ in range(3):
        job()
    t = []
    for _ in range(n):
        start = time.perf_counter_ns()
        job()
        t.append((time.perf_counter_ns() - start) / 1e6)
    t.sort()
    print(f"{name}: p50={statistics.median(t):.3f} ms, p95={t[(n*95+99)//100-1]:.3f} ms, max={t[-1]:.3f} ms")
