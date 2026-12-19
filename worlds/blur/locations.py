from dataclasses import dataclass
from BaseClasses import Location

from .data import EVENTS, TIERS

BASE_LOC_ID = 21110000


class BlurLocation(Location):
    game: str = "Blur"


@dataclass(frozen=True)
class BlurLocationData:
    code: int
    name: str
    tier: int
    category: str
    event_slot: int | None = None
    sp_event_id: int | None = None
    event_kind: str | None = None
    car_restriction: str | None = None
    car_class: str | None = None
    car_list: tuple[int, ...] = ()
    demand_kind: str | None = None
    milestone_index: int | None = None
    boss_mode: int | None = None


KIND_LABELS: dict[str, str] = {
    "race": "Race",
    "destruction": "Destruction",
    "checkpoint": "Checkpoint",
    "boss": "One-on-One",
}

SERIES_NAMES: dict[int, str] = {
    t["tier"]: f"T{t['tier']} {t['name_en']}" for t in TIERS
}


def build_locations() -> list[BlurLocationData]:
    locs: list[BlurLocationData] = []

    for ev in EVENTS:
        tier = ev["tier"]
        slot = ev["slot"]
        series_label = SERIES_NAMES[tier]
        kind = ev["kind"]
        kind_label = KIND_LABELS.get(kind, kind.title())
        base_ev_code = BASE_LOC_ID + (tier * 1000) + (slot * 20)

        if kind != "boss":
            prefix = f"{series_label} - Event {slot} ({kind_label}, Class {ev['car_class']})"
            for light_idx in range(1, 6):
                locs.append(
                    BlurLocationData(
                        code=base_ev_code + light_idx,
                        name=f"{prefix}: Light {light_idx}",
                        tier=tier,
                        category="light",
                        event_slot=slot,
                        sp_event_id=ev["sp_event_id"],
                        event_kind=kind,
                        car_restriction=ev["restriction"],
                        car_class=ev["car_class"],
                        car_list=tuple(ev["car_list"]),
                    )
                )
            locs.append(
                BlurLocationData(
                    code=base_ev_code + 6,
                    name=f"{prefix}: Fan Par ({ev['fan_par_target']} Fans)",
                    tier=tier,
                    category="fan_par",
                    event_slot=slot,
                    sp_event_id=ev["sp_event_id"],
                    event_kind=kind,
                    car_restriction=ev["restriction"],
                    car_class=ev["car_class"],
                    car_list=tuple(ev["car_list"]),
                )
            )
            locs.append(
                BlurLocationData(
                    code=base_ev_code + 7,
                    name=f"{prefix}: Fan Run",
                    tier=tier,
                    category="fan_run",
                    event_slot=slot,
                    sp_event_id=ev["sp_event_id"],
                    event_kind=kind,
                    car_restriction=ev["restriction"],
                    car_class=ev["car_class"],
                    car_list=tuple(ev["car_list"]),
                )
            )
        elif tier < 9:
            boss_name = TIERS[tier - 1]["boss_name"]
            three_reward_suffixes = (
                (1, f"{series_label} - One-on-One vs {boss_name} Defeated"),
                (2, f"{series_label} - One-on-One vs {boss_name}: Boss Car Prize"),
                (3, f"{series_label} - One-on-One vs {boss_name}: Boss Mod Prize"),
            )
            for offset, loc_name in three_reward_suffixes:
                locs.append(
                    BlurLocationData(
                        code=base_ev_code + offset,
                        name=loc_name,
                        tier=tier,
                        category="boss_defeated",
                        event_slot=slot,
                        sp_event_id=ev["sp_event_id"],
                        event_kind=kind,
                        car_restriction=ev["restriction"],
                        car_class=ev["car_class"],
                        car_list=tuple(ev["car_list"]),
                        boss_mode=3,
                    )
                )
            for light_idx in range(1, 9):
                locs.append(
                    BlurLocationData(
                        code=base_ev_code + 10 + light_idx,
                        name=f"{series_label} - One-on-One vs {boss_name}: Light {light_idx}",
                        tier=tier,
                        category="boss_defeated",
                        event_slot=slot,
                        sp_event_id=ev["sp_event_id"],
                        event_kind=kind,
                        car_restriction=ev["restriction"],
                        car_class=ev["car_class"],
                        car_list=tuple(ev["car_list"]),
                        boss_mode=8,
                    )
                )

    for tier_info in TIERS:
        tier = tier_info["tier"]
        series_label = SERIES_NAMES[tier]
        base_demand_code = BASE_LOC_ID + (tier * 1000) + 500
        for demand in tier_info["demands"]:
            d_idx = demand["index"]
            d_kind = demand["kind"]
            d_target = demand["target"]
            locs.append(
                BlurLocationData(
                    code=base_demand_code + d_idx,
                    name=f"{series_label} - Boss Demand {d_idx} ({d_kind} x{d_target})",
                    tier=tier,
                    category="boss_demand",
                    demand_kind=d_kind,
                )
            )

    # Player Fan Status Ranks 2..25 (24 checks across Series 1..9)
    for rank in range(2, 26):
        approx_tier = min(9, max(1, ((rank - 2) * 9) // 24 + 1))
        locs.append(
            BlurLocationData(
                code=BASE_LOC_ID + 600 + rank,
                name=f"Career - Fan Status Rank {rank}",
                tier=approx_tier,
                category="fan_rank",
                milestone_index=rank,
            )
        )

    # Mid-Race Track Fan Demand Milestones 1..30 (30 checks across Series 1..9)
    for fd_num in range(1, 31):
        approx_tier = min(9, max(1, ((fd_num - 1) * 9) // 30 + 1))
        locs.append(
            BlurLocationData(
                code=BASE_LOC_ID + 700 + fd_num,
                name=f"Career - Track Fan Demand #{fd_num}",
                tier=approx_tier,
                category="fan_demand",
                milestone_index=fd_num,
            )
        )

    return locs


ALL_LOCATIONS: list[BlurLocationData] = build_locations()
LOCATION_TABLE: dict[str, BlurLocationData] = {loc.name: loc for loc in ALL_LOCATIONS}
LOCATION_NAME_TO_ID: dict[str, int] = {loc.name: loc.code for loc in ALL_LOCATIONS}
