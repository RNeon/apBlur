"""Extract clean metadata catalogs (tiers, bosses, vehicles, routes) from local Blur install."""
from __future__ import annotations

import json
from pathlib import Path

from pak_reader import BlurPakReader, parse_oltx_loc
from paths import REPO_ROOT, get_paths


def main() -> None:
    blur_dir, _ = get_paths()
    gamedata_pak = blur_dir / "cache" / "gamedata.pak"
    if not gamedata_pak.exists():
        raise SystemExit(f"Could not find {gamedata_pak}")

    out_dir = REPO_ROOT / "extracted"
    out_dir.mkdir(parents=True, exist_ok=True)

    with BlurPakReader(gamedata_pak) as pak:
        sp_loc = parse_oltx_loc(pak.read_by_path(r"\gamedata\xt\loc\singleplayer.loc"))
        veh_loc = parse_oltx_loc(pak.read_by_path(r"\gamedata\xt\loc\vehicles.loc"))
        routes_loc = parse_oltx_loc(
            pak.read_by_path(r"\gamedata\xt\loc\cityandroutenames.loc")
        )
        events_csvs = sorted(
            e.path for e in pak.files if e.path.lower().startswith("\\gamedata\\events\\")
        )

    en_sp = sp_loc["en"]
    es_sp = sp_loc.get("es", en_sp)
    en_veh = veh_loc["en"]
    es_veh = veh_loc.get("es", en_veh)

    tiers = []
    for tier_num in range(1, 10):
        tiers.append(
            {
                "tier": tier_num,
                "name_en": en_sp.get(f"SP_TIER_{tier_num}", f"Tier {tier_num}"),
                "name_es": es_sp.get(f"SP_TIER_{tier_num}", f"Serie {tier_num}"),
                "boss_en": en_sp.get(f"SP_BOSS_{tier_num}_NAME", ""),
                "boss_es": es_sp.get(f"SP_BOSS_{tier_num}_NAME", ""),
            }
        )

    vehicles = [
        {
            "key": k,
            "name_en": en_veh[k],
            "name_es": es_veh.get(k, en_veh[k]),
        }
        for k in sorted(en_veh)
        if k.startswith("VEH_FULL_")
    ]

    catalog = {
        "tiers": tiers,
        "vehicles_count": len(vehicles),
        "vehicles": vehicles,
        "routes_en": routes_loc["en"],
        "events_csv_count": len(events_csvs),
        "events_csv_files": events_csvs,
    }

    catalog_path = out_dir / "catalog.json"
    catalog_path.write_text(
        json.dumps(catalog, indent=2, ensure_ascii=False), encoding="utf-8"
    )
    print(f"Extracted catalog to {catalog_path}:")
    print(f"  Tiers: {len(tiers)}")
    print(f"  VEH_FULL_* entries: {len(vehicles)}")
    print(f"  Event CSV definitions: {len(events_csvs)}")


if __name__ == "__main__":
    main()
