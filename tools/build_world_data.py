"""Parse extracted/blur_lua_stdout.log + gamedata.pak .loc files into worlds/blur/data.py."""
from __future__ import annotations

import ast
import pprint
import re
import struct
from pathlib import Path

from pak_reader import BlurPakReader
from paths import REPO_ROOT, get_paths


def lua_table_to_py(lua_str: str):
    """Convert serialized Lua table syntax {[k]=v, ...} into Python dicts."""
    # Replace ["key"]= or [123]= with "key": or 123:
    converted = re.sub(r"\[(\"[^\"]*\"|-?\d+)\]=", r"\1:", lua_str)
    converted = converted.replace("=true", ":True").replace("=false", ":False").replace("=nil", ":None")
    converted = re.sub(r":true\b", ":True", converted)
    converted = re.sub(r":false\b", ":False", converted)
    converted = re.sub(r":nil\b", ":None", converted)
    return ast.literal_eval(converted)


def load_loc_hashes(pak: BlurPakReader, rel_paths: list[str]) -> tuple[dict[int, str], dict[int, str]]:
    en_map: dict[int, str] = {}
    es_map: dict[int, str] = {}
    for rel in rel_paths:
        data = pak.read_by_path(rel)
        num_langs = struct.unpack_from("<I", data, 0x14)[0]
        lang_offsets: dict[str, int] = {}
        for i in range(num_langs):
            off = 0x1C + 24 * i
            code = data[off : off + 4].rstrip(b"\0").decode("ascii")
            lang_offsets[code] = struct.unpack_from("<I", data, off + 16)[0]

        for code, target in (("en", en_map), ("es", es_map)):
            base = lang_offsets.get(code)
            if base is None:
                continue
            cnt = struct.unpack_from("<I", data, base)[0]
            for i in range(cnt):
                h, sofs = struct.unpack_from("<II", data, base + 8 + 8 * i)
                s = e = base + sofs
                while data[e : e + 2] != b"\0\0":
                    e += 2
                target[h] = data[s:e].decode("utf-16-le", errors="replace")
    return en_map, es_map


CLASS_LABELS = {0: "A", 1: "B", 2: "C", 3: "D"}


def main() -> None:
    log_file = REPO_ROOT / "extracted" / "blur_lua_stdout.log"
    if not log_file.exists():
        raise SystemExit(f"Missing {log_file} - run tools/run_blur_debug.py first.")

    blur_dir, _ = get_paths()
    with BlurPakReader(blur_dir / "cache" / "gamedata.pak") as pak:
        en_hashes, es_hashes = load_loc_hashes(
            pak,
            [
                r"\gamedata\xt\loc\vehicles.loc",
                r"\gamedata\xt\loc\singleplayer.loc",
                r"\gamedata\xt\loc\racebookcommon.loc",
                r"\gamedata\xt\loc\common.loc",
                r"\gamedata\xt\loc\multiplayer.loc",
            ],
        )

    lines = log_file.read_text(encoding="utf-8").splitlines()

    def parse_line(prefix: str):
        for l in lines:
            if l.startswith(prefix):
                return lua_table_to_py(l[len(prefix) :])
        raise KeyError(prefix)

    tiers_raw = parse_line("[apBlur] CALL SinglePlayer.TierInfo() OK -> ")
    veh_sp_raw = parse_line("[apBlur] CALL SinglePlayer.VehicleInfo() OK -> ")
    bosses_raw = parse_line("[apBlur] CALL SinglePlayer.BossInfo() OK -> ")

    veh_gd: dict[int, dict] = {}
    for l in lines:
        m = re.match(r"^\[apBlur\] CALL GameData\.GetVehicle\((-?\d+)\) OK -> (.*)$", l)
        if m:
            veh_gd[int(m.group(1))] = lua_table_to_py(m.group(2))

    events_list: list[dict] = []
    for l in lines:
        m = re.match(
            r"^\[apBlur\] CALL SinglePlayer\.EventInfo\(T(\d+)E(\d+)=(-?\d+)\) OK -> (.*)$",
            l,
        )
        if m:
            t_idx, e_idx, sp_ev_id = int(m.group(1)), int(m.group(2)), int(m.group(3))
            ev_obj = lua_table_to_py(m.group(4))
            car_list = sorted(ev_obj.get("carList", {}).keys())
            events_list.append(
                {
                    "tier": t_idx,
                    "slot": e_idx,
                    "sp_event_id": sp_ev_id,
                    "gamedata_event_id": ev_obj["eventId"],
                    "kind": ev_obj["kind"],
                    "max_stars": ev_obj["maxStars"],
                    "fan_par_target": ev_obj["fanParTarget"],
                    "restriction": ev_obj["restriction"],
                    "car_class": CLASS_LABELS.get(ev_obj["carClass"], "D"),
                    "car_list": car_list,
                }
            )
    events_list.sort(key=lambda x: (x["tier"], x["slot"]))

    vehicles_list: list[dict] = []
    seen_names: dict[str, int] = {}
    for vid, sp_v in veh_sp_raw.items():
        gd_v = veh_gd[vid]
        man_en = en_hashes.get(gd_v["man_name"] & 0xFFFFFFFF, gd_v["man_tag"])
        mod_en = en_hashes.get(gd_v["name"] & 0xFFFFFFFF, gd_v["tag"])
        full_en = None
        if isinstance(gd_v.get("name_full"), int):
            full_en = en_hashes.get(gd_v["name_full"] & 0xFFFFFFFF)
        display_name = full_en or f"{man_en} {mod_en}".strip()
        cls_letter = CLASS_LABELS.get(gd_v["class"], "D")

        # Disambiguate if two variants share the exact display string
        if display_name in seen_names:
            seen_names[display_name] += 1
            suffix = gd_v["tag"].split("_")[-1]
            display_name = f"{display_name} ({suffix})"
        else:
            seen_names[display_name] = 1

        vehicles_list.append(
            {
                "id": vid,
                "name": display_name,
                "class": cls_letter,
                "tag": gd_v["tag"],
                "method": sp_v["method"],
                "rank": sp_v.get("rank", 0),
                "boss_id": sp_v.get("bossId"),
            }
        )

    vehicles_list.sort(key=lambda v: (v["class"], v["name"]))

    tiers_list: list[dict] = []
    for t_idx in sorted(tiers_raw.keys()):
        tr = tiers_raw[t_idx]
        br = bosses_raw[t_idx]
        t_name_en = en_hashes.get(tr["name"] & 0xFFFFFFFF, f"Tier {t_idx}")
        t_name_es = es_hashes.get(tr["name"] & 0xFFFFFFFF, t_name_en)
        b_name_en = en_hashes.get(br["name"] & 0xFFFFFFFF, f"Boss {t_idx}")
        demands = [
            {
                "index": d_idx,
                "kind": br["demands"][d_idx]["kind"],
                "target": br["demands"][d_idx]["target"],
            }
            for d_idx in sorted(br["demands"].keys())
        ]
        tiers_list.append(
            {
                "tier": t_idx,
                "tier_id": tr["tierId"],
                "name_en": t_name_en,
                "name_es": t_name_es,
                "vanilla_star_req": tr["starRequirement"],
                "boss_id": br["id"],
                "boss_name": b_name_en,
                "boss_vehicle_id": br["vehicle_id"],
                "boss_ability_id": br["vehicle_ability"],
                "demands": demands,
            }
        )

    out_py = REPO_ROOT / "worlds" / "blur" / "data.py"
    header = '"""Auto-generated Blur SinglePlayer metadata (Tiers, 63 Events, 70 Vehicles, 9 Bosses)."""\n\n'
    body = (
        f"TIERS = {pprint.pformat(tiers_list, width=100, sort_dicts=False)}\n\n"
        f"EVENTS = {pprint.pformat(events_list, width=100, sort_dicts=False)}\n\n"
        f"VEHICLES = {pprint.pformat(vehicles_list, width=100, sort_dicts=False)}\n"
    )
    out_py.write_text(header + body, encoding="utf-8")

    print(f"Wrote {out_py} ({out_py.stat().st_size} bytes)")
    print(f"  Tiers: {len(tiers_list)}")
    print(f"  Events: {len(events_list)} -> kinds: " + str({k: sum(1 for e in events_list if e['kind'] == k) for k in sorted({e['kind'] for e in events_list})}))
    print(f"  Vehicles: {len(vehicles_list)} -> classes: " + str({c: sum(1 for v in vehicles_list if v['class'] == c) for c in ('D', 'C', 'B', 'A')}))


if __name__ == "__main__":
    main()
