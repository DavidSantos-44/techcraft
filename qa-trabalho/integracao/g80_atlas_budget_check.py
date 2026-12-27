"""Compare real Gfx stress output to old/new held prefix witness."""
import re,sys
from pathlib import Path
unit=Path(sys.argv[1]).read_text(encoding="utf-8",errors="replace");gpu=Path(sys.argv[2]).read_text(encoding="utf-8",errors="replace")
p=re.search(r"G80_EQUINE_HELD_PREFIX_OK held_ids=(\d+) bytes=(\d+) old_held_min=(\d+) new_held_min=(\d+) authored_pack=1",unit);assert p
ids,bytes_,old,new=map(int,p.groups());assert old+1==new and ids>0 and bytes_==ids*64*64*4
live=re.search(r"FEEDBACK_ATLAS_LIVE parrot=true ocelot=true eggs=true skeleton=true held_min=(\d+) drop_end=(\d+) max=(\d+)",gpu);assert live
mandatory,drop,cap=map(int,live.groups());assert mandatory==new
budget=re.search(r"FEEDBACK_ATLAS_BUDGET wanted=(\d+) reserved=(\d+) desired=(\d+) drop_end=(\d+) max=(\d+)",gpu);assert budget
wanted,reserved,desired,drop_end,actual=map(int,budget.groups());assert wanted==reserved==28 and cap==actual and drop==drop_end
assert drop_end==min(desired,cap-reserved) and drop_end>=mandatory
assert "FEEDBACK_ATLAS_LOCAL_RELEASE_OK" in gpu
print(f"GENERAL80_REAL_GFX_PREFIX_BUDGET_OK old_held_ids={ids} old_held_bytes={bytes_} old_held_min={old} new_held_min={new} old_entity_reservations=28 actual_reserved={reserved} optional_trim={desired-drop_end} mandatory_intact=1 authored_local_pack=1 no_acer_claim=1")
