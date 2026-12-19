from dataclasses import dataclass
from BaseClasses import Item, ItemClassification

from .data import VEHICLES

BASE_ID = 21100000


class BlurItem(Item):
    game: str = "Blur"


@dataclass(frozen=True)
class BlurItemData:
    code: int
    name: str
    classification: ItemClassification
    category: str
    meta_id: int | None = None
    car_class: str | None = None


STATIC_ITEMS: list[BlurItemData] = [
    # Multiworld Light Pool
    BlurItemData(BASE_ID + 1, "Light", ItemClassification.progression_skip_balancing, "light"),
    BlurItemData(BASE_ID + 2, "Light Pack (x3)", ItemClassification.progression_skip_balancing, "light"),
    BlurItemData(BASE_ID + 3, "Light Pack (x5)", ItemClassification.progression_skip_balancing, "light"),

    # Inventory Slots (1 -> 2 -> 3)
    BlurItemData(BASE_ID + 10, "Progressive Item Slot", ItemClassification.progression, "slot"),

    # 8 Core Race Power-ups
    BlurItemData(BASE_ID + 20, "Power-up: Nitro", ItemClassification.progression, "powerup"),
    BlurItemData(BASE_ID + 21, "Power-up: Bolt", ItemClassification.progression, "powerup"),
    BlurItemData(BASE_ID + 22, "Power-up: Shunt", ItemClassification.progression, "powerup"),
    BlurItemData(BASE_ID + 23, "Power-up: Barge", ItemClassification.progression, "powerup"),
    BlurItemData(BASE_ID + 24, "Power-up: Shield", ItemClassification.progression, "powerup"),
    BlurItemData(BASE_ID + 25, "Power-up: Repair", ItemClassification.useful, "powerup"),
    BlurItemData(BASE_ID + 26, "Power-up: Mine", ItemClassification.progression, "powerup"),
    BlurItemData(BASE_ID + 27, "Power-up: Shock", ItemClassification.progression, "powerup"),

    # Boss One-on-One Passes (Tiers 1-8; Tier 9 Showdown unlocks via Lights)
    BlurItemData(BASE_ID + 40, "Boss Pass: Shannon (Proving Grounds)", ItemClassification.progression, "boss_pass", meta_id=1),
    BlurItemData(BASE_ID + 41, "Boss Pass: Khan (City Slickers)", ItemClassification.progression, "boss_pass", meta_id=2),
    BlurItemData(BASE_ID + 42, "Boss Pass: Rhymer (Fan Favorite)", ItemClassification.progression, "boss_pass", meta_id=3),
    BlurItemData(BASE_ID + 43, "Boss Pass: Drayke (Crash and Burn)", ItemClassification.progression, "boss_pass", meta_id=4),
    BlurItemData(BASE_ID + 44, "Boss Pass: Natalya (Ruthless Aggression)", ItemClassification.progression, "boss_pass", meta_id=5),
    BlurItemData(BASE_ID + 45, "Boss Pass: Talon (Midas Touch)", ItemClassification.progression, "boss_pass", meta_id=6),
    BlurItemData(BASE_ID + 46, "Boss Pass: Ayumi & Harumi (Double Damage)", ItemClassification.progression, "boss_pass", meta_id=7),
    BlurItemData(BASE_ID + 47, "Boss Pass: Carver (Loose Cannon)", ItemClassification.progression, "boss_pass", meta_id=8),

    # 8 Rival Boss Mods (abilities 24..31)
    BlurItemData(BASE_ID + 60, "Boss Mod: Overbolt", ItemClassification.useful, "boss_mod", meta_id=25),
    BlurItemData(BASE_ID + 61, "Boss Mod: Titanium Shield", ItemClassification.useful, "boss_mod", meta_id=26),
    BlurItemData(BASE_ID + 62, "Boss Mod: Fan Nitro", ItemClassification.useful, "boss_mod", meta_id=27),
    BlurItemData(BASE_ID + 63, "Boss Mod: Scatter Shot", ItemClassification.useful, "boss_mod", meta_id=30),
    BlurItemData(BASE_ID + 64, "Boss Mod: Quadshock", ItemClassification.useful, "boss_mod", meta_id=24),
    BlurItemData(BASE_ID + 65, "Boss Mod: Nitro Rift", ItemClassification.useful, "boss_mod", meta_id=28),
    BlurItemData(BASE_ID + 66, "Boss Mod: Super Shunt", ItemClassification.useful, "boss_mod", meta_id=31),
    BlurItemData(BASE_ID + 67, "Boss Mod: Armor Plating", ItemClassification.useful, "boss_mod", meta_id=29),

    # Filler (Fan Packages & Live Race Assists) & Traps
    BlurItemData(BASE_ID + 500, "Fan Bonus (+500 Fans)", ItemClassification.filler, "filler"),
    BlurItemData(BASE_ID + 501, "Fan Bonus (+50 Fans)", ItemClassification.filler, "filler"),
    BlurItemData(BASE_ID + 502, "Fan Bonus (+250 Fans)", ItemClassification.filler, "filler"),
    BlurItemData(BASE_ID + 503, "Fan Bonus (+1000 Fans)", ItemClassification.filler, "filler"),
    BlurItemData(BASE_ID + 510, "Helper: Instant Boost", ItemClassification.filler, "assist"),
    BlurItemData(BASE_ID + 511, "Helper: Instant Shield", ItemClassification.filler, "assist"),
    BlurItemData(BASE_ID + 512, "Helper: Instant Repair", ItemClassification.filler, "assist"),
    BlurItemData(BASE_ID + 513, "Helper: Random Power-up", ItemClassification.filler, "assist"),
    BlurItemData(BASE_ID + 600, "Trap: Speed Brake", ItemClassification.trap, "trap"),
    BlurItemData(BASE_ID + 601, "Trap: Shock Field", ItemClassification.trap, "trap"),
    BlurItemData(BASE_ID + 602, "Trap: Mine Blast", ItemClassification.trap, "trap"),
    BlurItemData(BASE_ID + 603, "Trap: Critical 1-Hit HP", ItemClassification.trap, "trap"),
    BlurItemData(BASE_ID + 604, "Trap: Phantom Ram", ItemClassification.trap, "trap"),
]

VEHICLE_ITEMS: list[BlurItemData] = [
    BlurItemData(
        code=BASE_ID + 100 + idx,
        name=f"Car: {veh['name']} [Class {veh['class']}]",
        classification=ItemClassification.progression,
        category="car",
        meta_id=veh["id"],
        car_class=veh["class"],
    )
    for idx, veh in enumerate(VEHICLES)
]

ALL_ITEMS: list[BlurItemData] = STATIC_ITEMS + VEHICLE_ITEMS
ITEM_TABLE: dict[str, BlurItemData] = {item.name: item for item in ALL_ITEMS}
ITEM_NAME_TO_ID: dict[str, int] = {item.name: item.code for item in ALL_ITEMS}

VEHICLE_ID_TO_ITEM_NAME: dict[int, str] = {
    item.meta_id: item.name for item in VEHICLE_ITEMS if item.meta_id is not None
}
CARS_BY_CLASS: dict[str, list[str]] = {
    cls: [item.name for item in VEHICLE_ITEMS if item.car_class == cls]
    for cls in ("D", "C", "B", "A")
}
BOSS_PASS_BY_TIER: dict[int, str] = {
    item.meta_id: item.name
    for item in STATIC_ITEMS
    if item.category == "boss_pass" and item.meta_id is not None
}
