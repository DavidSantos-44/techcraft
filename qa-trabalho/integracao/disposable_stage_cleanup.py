"""Bounded Windows handle-release wait for test-owned temp directories.

A completed process can leave a brief sharing violation while Windows
scans or releases the copied executable. Never ignore a persistent
cleanup failure, delete outside the specific directory, or rerun the
actual proof to conceal an assertion failure.
"""
import contextlib
import shutil
import tempfile
import time
from pathlib import Path

@contextlib.contextmanager
def owned_stage_dir(prefix):
    folder=Path(tempfile.mkdtemp(prefix=prefix))
    try:
        yield folder
    finally:
        for attempt in range(41):
            try:
                shutil.rmtree(folder)
                break
            except PermissionError as exc:
                if getattr(exc,"winerror",None) not in (5,32) or attempt==40:
                    raise
                time.sleep(0.25)
