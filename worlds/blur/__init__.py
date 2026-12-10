from BaseClasses import CollectionState, ItemClassification, Region, Tutorial
from worlds.AutoWorld import WebWorld, World

from .data import EVENTS
from .items import (
    BOSS_PASS_BY_TIER,
    BlurItem,
    CARS_BY_CLASS,
    ITEM_NAME_TO_ID,
    ITEM_TABLE,
    VEHICLE_ID_TO_ITEM_NAME,
    VEHICLE_ITEMS,
)
from .locations import (
    BlurLocation,
    BlurLocationData,
    LOCATION_NAME_TO_ID,
    LOCATION_TABLE,
    SERIES_NAMES,
)
from .options import BlurOptions

# Boss Demands that require specific Power-ups when RandomizePowerups is enabled
DEMAND_REQUIRED_POWERUP: dict[str, str] = {
    "shield-powerups": "Power-up: Shield",
    "shield-mines": "Power-up: Shield",
    "use-weapon-defence": "Power-up: Shield",
    "barge-hits": "Power-up: Barge",
    "multiple-barge-hits": "Power-up: Barge",
    "shunt-hits": "Power-up: Shunt",
    "shock-opponents": "Power-up: Shock",
    "clean-triple-nitros": "Power-up: Nitro",
    "nitro-ram": "Power-up: Nitro",
    "forward-mine-hits": "Power-up: Mine",
    "mine-hits": "Power-up: Mine",
    "three-bolt-hits": "Power-up: Bolt",
    "reverse-bolt-hits": "Power-up: Bolt",
    "destruction-bonus-hits": "Power-up: Bolt",
}

NATALYA_BMW_VEHICLE_ID = -162452404


class BlurWebWorld(WebWorld):
    theme = "ocean"
    tutorials = [
        Tutorial(
            tutorial_name="Blur Archipelago Setup Guide",
            description="A guide to setting up Blur (PC v1.2) for Archipelago multiworld.",
            language="English",
            file_name="setup_en.md",
            link="setup/en",
            authors=["Neon"],
        ),
        Tutorial(
            tutorial_name="Guía de Instalación de Blur para Archipelago",
            description="Guía paso a paso para configurar Blur (PC v1.2) con Archipelago.",
            language="Español",
            file_name="setup_es.md",
            link="setup/es",
            authors=["Neon"],
        ),
    ]


class BlurWorld(World):
    """Blur is a 2010 arcade combat-racing game by Bizarre Creations where drivers battle with licensed cars and power-ups to earn Lights, Fans, and defeat Rival Bosses."""

    game = "Blur"
    web = BlurWebWorld()
    options_dataclass = BlurOptions
    options: BlurOptions

    item_name_to_id = ITEM_NAME_TO_ID
    location_name_to_id = LOCATION_NAME_TO_ID

    starter_car_name: str = ""
    shuffled_event_ids: list[int]
    event_tier_by_sp_id: dict[int, int]
    tier_event_classes: dict[int, set[str]]

    def generate_early(self) -> None:
        if self.options.starter_car_class.value == 0:
            candidates = list(CARS_BY_CLASS["D"])
        else:
            candidates = [v.name for v in VEHICLE_ITEMS]
        self.starter_car_name = self.random.choice(candidates)
        self.multiworld.push_precollected(self.create_item(self.starter_car_name))

        non_boss_events = [ev for ev in EVENTS if ev["kind"] != "boss"]
        ordered_non_boss = list(non_boss_events)
        if self.options.randomize_events:
            self.random.shuffle(ordered_non_boss)

        self.shuffled_event_ids = [ev["sp_event_id"] for ev in ordered_non_boss]
        self.event_tier_by_sp_id = {}
        self.tier_event_classes = {t: set() for t in range(1, 10)}
        for idx, ev in enumerate(ordered_non_boss):
            assigned_tier = (idx // 6) + 1
            self.event_tier_by_sp_id[ev["sp_event_id"]] = assigned_tier
            if ev["car_class"]:
                self.tier_event_classes[assigned_tier].add(ev["car_class"])

    def create_item(self, name: str) -> BlurItem:
        data = ITEM_TABLE[name]
        return BlurItem(data.name, data.classification, data.code, self.player)

    def _count_lights(self, state: CollectionState) -> int:
        return (
            state.count("Light", self.player)
            + state.count("Light Pack (x3)", self.player) * 3
            + state.count("Light Pack (x5)", self.player) * 5
        )

    def _has_car_for_class(self, state: CollectionState, car_class: str) -> bool:
        return state.has_any(CARS_BY_CLASS[car_class], self.player)

    def _has_car_in_set(self, state: CollectionState, car_ids: tuple[int, ...]) -> bool:
        eligible_names = [
            VEHICLE_ID_TO_ITEM_NAME[cid]
            for cid in car_ids
            if cid in VEHICLE_ID_TO_ITEM_NAME
        ]
        return state.has_any(eligible_names, self.player) if eligible_names else True

    def _can_clear_location(self, state: CollectionState, loc_data: BlurLocationData) -> bool:
        # Vehicle restriction checks
        if loc_data.car_restriction == "class" and loc_data.car_class:
            if not self._has_car_for_class(state, loc_data.car_class):
                return False
        elif loc_data.car_restriction == "set" and loc_data.car_list:
            if not self._has_car_in_set(state, loc_data.car_list):
                return False

        # Event mode power-up checks
        if self.options.randomize_powerups:
            if loc_data.event_kind == "destruction" and not state.has("Power-up: Bolt", self.player):
                return False
            if loc_data.event_kind == "checkpoint" and not state.has("Power-up: Nitro", self.player):
                return False

        # Boss One-on-One requires that tier's Boss Pass
        if loc_data.category == "boss_defeated":
            pass_name = BOSS_PASS_BY_TIER.get(loc_data.tier)
            if pass_name and not state.has(pass_name, self.player):
                return False

        # Boss Demands require an eligible car in that tier + specific demand items
        if loc_data.category == "boss_demand":
            tier_classes = self.tier_event_classes.get(loc_data.tier) or {"D"}
            if not all(self._has_car_for_class(state, cls) for cls in tier_classes) and loc_data.demand_kind in (
                "finish-events",
                "get-all-lights",
                "win-all-events",
            ):
                return False
            if not any(self._has_car_for_class(state, cls) for cls in tier_classes):
                return False
            if loc_data.demand_kind == "finish-in-different-car":
                eligible_cars = list({c for cls in tier_classes for c in CARS_BY_CLASS[cls]})
                if state.count_from_list(eligible_cars, self.player) < 4:
                    return False
            if loc_data.demand_kind == "use-powerups" and self.options.randomize_powerups:
                all_powerups = [i.name for i in ITEM_TABLE.values() if i.category == "powerup"]
                if not state.has_any(all_powerups, self.player):
                    return False
            if loc_data.demand_kind == "finish-in-nats-bmw":
                nat_car = VEHICLE_ID_TO_ITEM_NAME[NATALYA_BMW_VEHICLE_ID]
                if not state.has(nat_car, self.player):
                    return False
            if loc_data.demand_kind in ("collect-stopwatches", "time-remaining") and self.options.randomize_powerups:
                if not state.has("Power-up: Nitro", self.player):
                    return False
            if self.options.randomize_powerups and loc_data.demand_kind in DEMAND_REQUIRED_POWERUP:
                req_item = DEMAND_REQUIRED_POWERUP[loc_data.demand_kind]
                if not state.has(req_item, self.player):
                    return False

        # Fan Status Ranks & Track Fan Demands require cars in accessible tiers (+ power-ups for later demands)
        if loc_data.category in ("fan_rank", "fan_demand"):
            tier_classes = self.tier_event_classes.get(loc_data.tier) or {"D"}
            if not any(self._has_car_for_class(state, cls) for cls in tier_classes):
                return False
            if (
                loc_data.category == "fan_demand"
                and self.options.randomize_powerups
                and (loc_data.milestone_index or 1) > 3
            ):
                offensive = ("Power-up: Bolt", "Power-up: Shunt", "Power-up: Barge", "Power-up: Nitro", "Power-up: Mine")
                if not state.has_any(offensive, self.player):
                    return False

        return True

    def create_regions(self) -> None:
        menu = Region("Menu", self.player, self.multiworld)
        self.multiworld.regions.append(menu)

        tier_regions: dict[int, Region] = {}
        target_lights = self.options.lights_for_showdown.value
        for tier, label in SERIES_NAMES.items():
            reg = Region(label, self.player, self.multiworld)
            self.multiworld.regions.append(reg)
            tier_regions[tier] = reg

            required_lights = 0 if tier == 1 else int(target_lights * (tier - 1) / 8)
            menu.connect(
                reg,
                f"Unlock {label}",
                (lambda state, req=required_lights: self._count_lights(state) >= req),
            )

        for loc_data in LOCATION_TABLE.values():
            if loc_data.category == "boss_demand" and not self.options.include_boss_demands:
                continue
            if loc_data.category == "fan_rank" and not self.options.include_fan_ranks:
                continue
            if loc_data.category == "fan_demand" and not self.options.include_fan_demands:
                continue
            assigned_tier = loc_data.tier
            if loc_data.sp_event_id is not None and loc_data.sp_event_id in self.event_tier_by_sp_id:
                assigned_tier = self.event_tier_by_sp_id[loc_data.sp_event_id]
            reg = tier_regions[assigned_tier]
            loc = BlurLocation(self.player, loc_data.name, loc_data.code, reg)
            loc.access_rule = lambda state, ld=loc_data: self._can_clear_location(state, ld)
            reg.locations.append(loc)

        # Final Goal: Tier 9 Showdown One-on-One (requires lights_for_showdown + Opel Astra Extreme variant)
        showdown_ev = next(ev for ev in EVENTS if ev["tier"] == 9 and ev["kind"] == "boss")
        showdown_cars = tuple(showdown_ev["car_list"])
        showdown_region = tier_regions[9]
        goal_loc = BlurLocation(self.player, "Showdown Champion", None, showdown_region)
        goal_loc.access_rule = lambda state, sc=showdown_cars: self._has_car_in_set(state, sc)
        goal_loc.place_locked_item(
            BlurItem("Showdown Victory", ItemClassification.progression, None, self.player)
        )
        showdown_region.locations.append(goal_loc)
        self.multiworld.completion_condition[self.player] = lambda state: state.has(
            "Showdown Victory", self.player
        )

    def create_items(self) -> None:
        unfilled_count = len(self.multiworld.get_unfilled_locations(self.player))
        pool: list[BlurItem] = []

        # All 69 non-starter Vehicles
        for veh_item in VEHICLE_ITEMS:
            if veh_item.name != self.starter_car_name:
                pool.append(self.create_item(veh_item.name))

        # 8 Core Race Power-ups
        if self.options.randomize_powerups:
            for item_data in ITEM_TABLE.values():
                if item_data.category == "powerup":
                    pool.append(self.create_item(item_data.name))

        # 2 Progressive Item Slots (1 -> 2 -> 3)
        if self.options.randomize_item_slots:
            pool.append(self.create_item("Progressive Item Slot"))
            pool.append(self.create_item("Progressive Item Slot"))

        # 8 Boss Passes & 8 Boss Mods
        for item_data in ITEM_TABLE.values():
            if item_data.category in ("boss_pass", "boss_mod"):
                pool.append(self.create_item(item_data.name))

        # Multiworld Light Pool (comfortably above lights_for_showdown)
        lights_needed = self.options.lights_for_showdown.value
        remaining_slots = max(0, unfilled_count - len(pool))
        packs_of_3 = min((lights_needed // 3) + 15, remaining_slots)
        for _ in range(packs_of_3):
            pool.append(self.create_item("Light Pack (x3)"))

        # Fill remainder with Fan Bonuses and Traps
        trap_names = [i.name for i in ITEM_TABLE.values() if i.category == "trap"]
        while len(pool) < unfilled_count:
            if self.options.trap_chance.value > 0 and (
                self.random.randint(1, 100) <= self.options.trap_chance.value
            ):
                pool.append(self.create_item(self.random.choice(trap_names)))
            else:
                pool.append(self.create_item("Fan Bonus (+500 Fans)"))

        self.multiworld.itempool.extend(pool[:unfilled_count])

    def fill_slot_data(self) -> dict[str, object]:
        return {
            "lights_for_showdown": self.options.lights_for_showdown.value,
            "randomize_events": bool(self.options.randomize_events.value),
            "randomize_powerups": bool(self.options.randomize_powerups.value),
            "randomize_item_slots": bool(self.options.randomize_item_slots.value),
            "include_boss_demands": bool(self.options.include_boss_demands.value),
            "include_fan_ranks": bool(self.options.include_fan_ranks.value),
            "include_fan_demands": bool(self.options.include_fan_demands.value),
            "starter_car": self.starter_car_name,
            "death_link": bool(self.options.death_link.value),
            "event_order": list(self.shuffled_event_ids),
        }
