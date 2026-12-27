from typing import Any, TextIO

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
from .options import BLUR_OPTION_GROUPS, BlurOptions

# Boss Demands that require specific Power-ups when RandomizePowerups is enabled
DEMAND_REQUIRED_POWERUP: dict[str, str] = {
    "shield-powerups": "Power-up: Shield",
    "shield-mines": "Power-up: Shield",
    "use-weapon-defence": "Power-up: Shield",
    "barge-hits": "Power-up: Barge",
    "multiple-barge-hits": "Power-up: Barge",
    "ram-into-sea": "Power-up: Barge",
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

SCORING_POWERUPS: tuple[str, ...] = (
    "Power-up: Bolt",
    "Power-up: Shunt",
    "Power-up: Barge",
    "Power-up: Shock",
    "Power-up: Mine",
    "Power-up: Nitro",
)

COMBAT_POWERUPS: tuple[str, ...] = (
    "Power-up: Bolt",
    "Power-up: Shunt",
    "Power-up: Barge",
    "Power-up: Shock",
    "Power-up: Mine",
)

DIRECT_OFFENSE_POWERUPS: tuple[str, ...] = (
    "Power-up: Bolt",
    "Power-up: Shunt",
    "Power-up: Barge",
)

WEIGHTED_FILLER_ITEMS: tuple[tuple[str, int], ...] = (
    ("Fan Bonus (+50 Fans)", 10),
    ("Fan Bonus (+250 Fans)", 18),
    ("Fan Bonus (+500 Fans)", 22),
    ("Fan Bonus (+1000 Fans)", 10),
    ("Helper: Instant Boost", 11),
    ("Helper: Instant Shield", 9),
    ("Helper: Instant Repair", 10),
    ("Helper: Random Power-up", 10),
)


class BlurWebWorld(WebWorld):
    theme = "ocean"
    option_groups = BLUR_OPTION_GROUPS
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
    ut_can_gen_without_yaml = True

    item_name_to_id = ITEM_NAME_TO_ID
    location_name_to_id = LOCATION_NAME_TO_ID

    starter_car_name: str = ""
    shuffled_event_ids: list[int]
    event_tier_by_sp_id: dict[int, int]
    event_slot_by_sp_id: dict[int, tuple[int, int]]
    tier_event_classes: dict[int, set[str]]
    tier_events: dict[int, list[dict]]
    boss_event_by_tier: dict[int, dict]
    location_id_to_alias: dict[int, str]
    _ut_sort_keys: dict[str, str]
    _ut_passthrough_applied: bool = False

    def _required_lights_for_tier(self, tier: int) -> int:
        if tier <= 1:
            return 0
        return int(self.options.lights_for_showdown.value * (tier - 1) / 9)

    def generate_early(self) -> None:
        self._ut_passthrough_applied = False
        re_gen_passthrough = getattr(self.multiworld, "re_gen_passthrough", None)
        ut_slot_data: dict[str, Any] | None = None
        if isinstance(re_gen_passthrough, dict) and self.game in re_gen_passthrough:
            raw_sd = re_gen_passthrough[self.game]
            if isinstance(raw_sd, dict):
                ut_slot_data = raw_sd
                self._ut_passthrough_applied = True
                for int_opt in (
                    "lights_for_showdown",
                    "bosses_for_showdown",
                    "boss_check_count",
                    "mystery_pickups",
                ):
                    if int_opt in ut_slot_data and hasattr(self.options, int_opt):
                        getattr(self.options, int_opt).value = int(ut_slot_data[int_opt])
                for bool_opt in (
                    "skip_tutorials",
                    "randomize_events",
                    "randomize_powerups",
                    "randomize_item_slots",
                    "include_boss_demands",
                    "include_fan_ranks",
                    "include_fan_demands",
                    "death_link",
                ):
                    if bool_opt in ut_slot_data and hasattr(self.options, bool_opt):
                        getattr(self.options, bool_opt).value = int(bool(ut_slot_data[bool_opt]))

        non_boss_events = [ev for ev in EVENTS if ev["kind"] != "boss"]
        non_boss_by_id = {ev["sp_event_id"]: ev for ev in non_boss_events}

        ut_starter = (
            str(ut_slot_data.get("starter_car", ""))
            if ut_slot_data is not None
            else ""
        )
        if ut_starter and ut_starter in ITEM_TABLE:
            self.starter_car_name = ut_starter
        else:
            # If Series events are not shuffled, Tier 1 only contains Class D events, so starter must be Class D.
            if self.options.starter_car_class.value == 0 or not self.options.randomize_events:
                candidates = list(CARS_BY_CLASS["D"])
            else:
                candidates = [v.name for v in VEHICLE_ITEMS]
            self.starter_car_name = self.random.choice(candidates)
        self.multiworld.push_precollected(self.create_item(self.starter_car_name))

        starter_class = "D"
        for cls, names in CARS_BY_CLASS.items():
            if self.starter_car_name in names:
                starter_class = cls
                break

        ordered_non_boss = list(non_boss_events)
        restored_from_ut = False
        if ut_slot_data is not None and isinstance(ut_slot_data.get("event_order"), list):
            ut_order = [
                non_boss_by_id[int(sp_id)]
                for sp_id in ut_slot_data["event_order"]
                if int(sp_id) in non_boss_by_id
            ]
            if len(ut_order) == len(non_boss_events):
                ordered_non_boss = ut_order
                restored_from_ut = True

        if self.options.randomize_events and not restored_from_ut:
            # Guarantee at least 3 immediately playable `race` events matching `starter_class` in Tier 1
            # so Sphere 0 never bottlenecks on a single playable race or power-up-gated Destruction/Checkpoint!
            starter_races = [
                ev
                for ev in non_boss_events
                if ev["kind"] == "race"
                and ev["restriction"] == "class"
                and ev["car_class"] == starter_class
            ]
            self.random.shuffle(starter_races)
            guaranteed_t1 = starter_races[: min(3, len(starter_races))]
            guaranteed_ids = {ev["sp_event_id"] for ev in guaranteed_t1}

            remaining_pool = [ev for ev in non_boss_events if ev["sp_event_id"] not in guaranteed_ids]
            self.random.shuffle(remaining_pool)

            tier1_events = guaranteed_t1 + remaining_pool[: 6 - len(guaranteed_t1)]
            self.random.shuffle(tier1_events)
            rest_events = remaining_pool[6 - len(guaranteed_t1) :]
            ordered_non_boss = tier1_events + rest_events

        self.shuffled_event_ids = [ev["sp_event_id"] for ev in ordered_non_boss]
        self.boss_event_by_tier = {ev["tier"]: ev for ev in EVENTS if ev["kind"] == "boss"}
        self.event_tier_by_sp_id = {}
        self.event_slot_by_sp_id = {}
        self.tier_event_classes = {t: set() for t in range(1, 10)}
        self.tier_events = {t: [] for t in range(1, 10)}
        for idx, ev in enumerate(ordered_non_boss):
            assigned_tier = (idx // 6) + 1
            assigned_slot = (idx % 6) + 1
            self.event_tier_by_sp_id[ev["sp_event_id"]] = assigned_tier
            self.event_slot_by_sp_id[ev["sp_event_id"]] = (assigned_tier, assigned_slot)
            self.tier_events[assigned_tier].append(ev)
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

    def _can_play_event_dict(self, state: CollectionState, ev: dict) -> bool:
        restr = ev.get("restriction")
        cls = ev.get("car_class")
        if restr == "class" and cls and not self._has_car_for_class(state, cls):
            return False
        if restr == "set" and ev.get("car_list"):
            if not self._has_car_in_set(state, tuple(ev["car_list"])):
                return False
        if self.options.randomize_powerups:
            if ev.get("kind") == "destruction":
                if not state.has("Power-up: Bolt", self.player):
                    return False
                if self.options.mystery_pickups.value == 2:
                    if state.count_from_list(DIRECT_OFFENSE_POWERUPS, self.player) < 2:
                        return False
                    if self.options.randomize_item_slots and not state.has("Progressive Item Slot", self.player):
                        return False
            if ev.get("kind") == "checkpoint" and not state.has("Power-up: Nitro", self.player):
                return False
        return True

    def _can_defeat_rival_boss(self, state: CollectionState, tier: int) -> bool:
        if self._count_lights(state) < self._required_lights_for_tier(tier):
            return False
        pass_name = BOSS_PASS_BY_TIER.get(tier)
        if pass_name and not state.has(pass_name, self.player):
            return False
        boss_ev = self.boss_event_by_tier.get(tier)
        if boss_ev and not self._can_play_event_dict(state, boss_ev):
            return False
        return True

    def _can_clear_location(self, state: CollectionState, loc_data: BlurLocationData) -> bool:
        # Vehicle restriction checks
        if loc_data.car_restriction == "class" and loc_data.car_class:
            if not self._has_car_for_class(state, loc_data.car_class):
                return False
        elif loc_data.car_restriction == "set" and loc_data.car_list:
            if not self._has_car_in_set(state, loc_data.car_list):
                return False

        # Event mode & Fan Par power-up checks
        if self.options.randomize_powerups:
            if loc_data.event_kind == "destruction":
                if not state.has("Power-up: Bolt", self.player):
                    return False
                if self.options.mystery_pickups.value == 2:
                    if state.count_from_list(DIRECT_OFFENSE_POWERUPS, self.player) < 2:
                        return False
                    if self.options.randomize_item_slots and not state.has("Progressive Item Slot", self.player):
                        return False
            if loc_data.event_kind == "checkpoint" and not state.has("Power-up: Nitro", self.player):
                return False
            # Achieving Fan Par (1,100-2,500 Fans) in a Race realistically requires direct offense + scoring power-ups
            # (and extra capacity for high Tier 5-9 Fan Pars so critical items never bottleneck behind 1-slot passive runs).
            if loc_data.category == "fan_par":
                if not state.has_any(DIRECT_OFFENSE_POWERUPS, self.player):
                    return False
                min_scoring = 3 if loc_data.tier >= 5 else 2
                if state.count_from_list(SCORING_POWERUPS, self.player) < min_scoring:
                    return False
                if loc_data.tier >= 5 and self.options.randomize_item_slots:
                    if not state.has("Progressive Item Slot", self.player):
                        return False

        # Boss One-on-One requires that tier's Boss Pass
        if loc_data.category == "boss_defeated":
            pass_name = BOSS_PASS_BY_TIER.get(loc_data.tier)
            if pass_name and not state.has(pass_name, self.player):
                return False

        # Boss Demands require playable events in that tier + specific demand items
        if loc_data.category == "boss_demand":
            t_events = self.tier_events.get(loc_data.tier) or []
            playable_events = [ev for ev in t_events if self._can_play_event_dict(state, ev)]
            if not playable_events:
                return False

            if loc_data.demand_kind in ("finish-events", "get-all-lights", "win-all-events"):
                if len(playable_events) < len(t_events):
                    return False
                if loc_data.demand_kind == "get-all-lights" and self.options.randomize_powerups:
                    if state.count_from_list(SCORING_POWERUPS, self.player) < 2:
                        return False

            if loc_data.demand_kind == "finish-in-different-car":
                playable_classes = {ev["car_class"] for ev in playable_events if ev.get("car_class")}
                eligible_cars = list({c for cls in playable_classes for c in CARS_BY_CLASS[cls]})
                if state.count_from_list(eligible_cars, self.player) < 4:
                    return False

            if loc_data.demand_kind == "earn-fans":
                # Avoid forcing single-tier fan grinding without extra tiers or power-ups
                if self._count_lights(state) < self._required_lights_for_tier(2):
                    return False
                if self.options.randomize_powerups and state.count_from_list(SCORING_POWERUPS, self.player) < 1:
                    return False

            if loc_data.demand_kind == "use-powerups" and self.options.randomize_powerups:
                if state.count_from_list(SCORING_POWERUPS, self.player) < 2:
                    return False

            if loc_data.demand_kind in ("wreck", "Wreck-and-win") and self.options.randomize_powerups:
                if state.count_from_list(COMBAT_POWERUPS, self.player) < 2:
                    return False

            if loc_data.demand_kind in ("complete-fan-pars", "complete-fan-demands", "get-5x-combo"):
                if self.options.randomize_powerups and state.count_from_list(SCORING_POWERUPS, self.player) < 2:
                    return False

            # Event-specific / track-specific Boss Demands ("in Event X", coastal sea track, stopwatches, etc.)
            # reference a specific `C_SpEventDef` originally from `loc_data.tier`. When `randomize_events` is True,
            # ensure all original non-boss events of `loc_data.tier` are reachable and playable in their shuffled tiers!
            if self.options.randomize_events and loc_data.demand_kind in (
                "collect-stopwatches",
                "time-remaining",
                "get-5x-combo",
                "ram-into-sea",
                "complete-fan-run",
                "destruction-bonus-hits",
                "Wreck-and-win",
                "finish-in-nats-bmw",
            ):
                cur_lights = self._count_lights(state)
                orig_tier_events = [
                    ev for ev in EVENTS if ev["tier"] == loc_data.tier and ev["kind"] != "boss"
                ]
                for orig_ev in orig_tier_events:
                    dest_tier = self.event_tier_by_sp_id.get(orig_ev["sp_event_id"], loc_data.tier)
                    if cur_lights < self._required_lights_for_tier(dest_tier):
                        return False
                    if not self._can_play_event_dict(state, orig_ev):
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

        # Fan Status Ranks (2..25): Rank 2 is natural in Tier 1; Rank 3+ scales across tiers & power-ups (no grinding!)
        if loc_data.category == "fan_rank":
            t_events = self.tier_events.get(loc_data.tier) or []
            if t_events and not any(self._can_play_event_dict(state, ev) for ev in t_events):
                return False
            rank_num = loc_data.milestone_index or 2
            if rank_num >= 3 and self._count_lights(state) < self._required_lights_for_tier(2):
                return False
            if self.options.randomize_powerups:
                if rank_num >= 4 and state.count_from_list(SCORING_POWERUPS, self.player) < 1:
                    return False
                if rank_num >= 10 and state.count_from_list(SCORING_POWERUPS, self.player) < 3:
                    return False

        # Track Fan Demands (#1..#30): require multiple open tiers + power-ups since demands ask for specific items!
        if loc_data.category == "fan_demand":
            t_events = self.tier_events.get(loc_data.tier) or []
            if t_events and not any(self._can_play_event_dict(state, ev) for ev in t_events):
                return False
            fd_num = loc_data.milestone_index or 1
            if self._count_lights(state) < self._required_lights_for_tier(2):
                return False
            if self.options.randomize_powerups:
                if fd_num <= 8 and state.count_from_list(SCORING_POWERUPS, self.player) < 2:
                    return False
                if 9 <= fd_num <= 18 and state.count_from_list(SCORING_POWERUPS, self.player) < 4:
                    return False
                if fd_num >= 19 and state.count_from_list(SCORING_POWERUPS, self.player) < len(SCORING_POWERUPS):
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

            required_lights = self._required_lights_for_tier(tier)
            menu.connect(
                reg,
                f"Unlock {label}",
                (lambda state, req=required_lights: self._count_lights(state) >= req),
            )

        self.location_id_to_alias = {}
        self._ut_sort_keys = {}

        for loc_data in LOCATION_TABLE.values():
            if loc_data.category == "boss_defeated" and loc_data.boss_mode != self.options.boss_check_count.value:
                continue
            if loc_data.category == "boss_demand" and not self.options.include_boss_demands:
                continue
            if loc_data.category == "fan_rank" and not self.options.include_fan_ranks:
                continue
            if loc_data.category == "fan_demand" and not self.options.include_fan_demands:
                continue
            assigned_tier = loc_data.tier
            assigned_slot = loc_data.event_slot or 0
            if loc_data.sp_event_id is not None and loc_data.sp_event_id in self.event_slot_by_sp_id:
                assigned_tier, assigned_slot = self.event_slot_by_sp_id[loc_data.sp_event_id]
                if self.options.randomize_events:
                    self.location_id_to_alias[loc_data.code] = (
                        f"@ {SERIES_NAMES[assigned_tier]} - Event {assigned_slot}"
                    )

            if loc_data.category in ("light", "fan_par", "fan_run"):
                cat_ord, sub_ord = 1, loc_data.code % 20
            elif loc_data.category == "boss_demand":
                cat_ord, sub_ord = 2, loc_data.code % 100
            elif loc_data.category == "boss_defeated":
                cat_ord, sub_ord = 3, loc_data.code % 20
            elif loc_data.category == "fan_rank":
                cat_ord, sub_ord = 4, loc_data.milestone_index or 0
            else:
                cat_ord, sub_ord = 5, loc_data.milestone_index or 0

            sort_tier = 90 if cat_ord >= 4 else assigned_tier
            sort_key = f"{sort_tier:02d}:{cat_ord:02d}:{assigned_slot:02d}:{sub_ord:03d}:{loc_data.name}"
            self._ut_sort_keys[loc_data.name] = sort_key
            if loc_data.code in self.location_id_to_alias:
                aliased_label = f"{loc_data.name} ({self.location_id_to_alias[loc_data.code]})"
                self._ut_sort_keys[aliased_label] = sort_key

            reg = tier_regions[assigned_tier]
            loc = BlurLocation(self.player, loc_data.name, loc_data.code, reg)
            loc.access_rule = lambda state, ld=loc_data: self._can_clear_location(state, ld)
            reg.locations.append(loc)

        # Final Goal: Tier 9 Showdown One-on-One (requires full lights_for_showdown + bosses_for_showdown + Opel Astra Extreme)
        showdown_ev = next(ev for ev in EVENTS if ev["tier"] == 9 and ev["kind"] == "boss")
        showdown_cars = tuple(showdown_ev["car_list"])
        req_bosses = self.options.bosses_for_showdown.value
        showdown_region = tier_regions[9]
        goal_loc = BlurLocation(self.player, "Showdown Champion", None, showdown_region)
        goal_loc.access_rule = (
            lambda state, sc=showdown_cars, gl=target_lights, rb=req_bosses: self._count_lights(state) >= gl
            and self._has_car_in_set(state, sc)
            and (rb <= 0 or sum(1 for t in range(1, 9) if self._can_defeat_rival_boss(state, t)) >= rb)
        )
        goal_loc.place_locked_item(
            BlurItem("Showdown Victory", ItemClassification.progression, None, self.player)
        )
        showdown_region.locations.append(goal_loc)
        self.multiworld.completion_condition[self.player] = lambda state: state.has(
            "Showdown Victory", self.player
        )

    def get_filler_item_name(self) -> str:
        trap_names = [i.name for i in ITEM_TABLE.values() if i.category == "trap"]
        if (
            trap_names
            and self.options.trap_chance.value > 0
            and self.random.randint(1, 100) <= self.options.trap_chance.value
        ):
            return self.random.choice(trap_names)
        names = [entry[0] for entry in WEIGHTED_FILLER_ITEMS]
        weights = [entry[1] for entry in WEIGHTED_FILLER_ITEMS]
        return self.random.choices(names, weights=weights, k=1)[0]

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

        # Multiworld Light Pool: balanced mix of `Light Pack (x5)`, `Light Pack (x3)`, and `Light` (+1)
        # with a generous ~35% buffer above `lights_for_showdown`, guaranteeing all 3 item types exist
        # in the multiworld (so `!hint Light`, `!hint Light Pack (x3)`, and `!hint Light Pack (x5)` all work)
        # while always leaving plenty of room for varied fillers & traps even at 450 Lights!
        lights_needed = self.options.lights_for_showdown.value
        remaining_slots = max(0, unfilled_count - len(pool))
        filler_reserve = min(45, remaining_slots // 5)
        light_slot_budget = max(1, remaining_slots - filler_reserve)
        target_lights = max(lights_needed + 30, int(round(lights_needed * 1.35)))

        n5 = max(2, int(round((target_lights * 0.35) / 5)))
        n3 = max(2, int(round((target_lights * 0.50) / 3)))
        cur_lights = n5 * 5 + n3 * 3
        n1 = max(2, target_lights - cur_lights)

        while (n5 + n3 + n1) > light_slot_budget:
            if n1 >= 5:
                # 3x single Light (3 lights, 3 slots) -> 1x Light Pack (x3) (3 lights, 1 slot)
                n1 -= 3
                n3 += 1
            elif n1 > 2:
                n1 -= 1
                n3 += 1
            elif n3 >= 5:
                # 3x Light Pack (x3) (9 lights, 3 slots) -> 2x Light Pack (x5) (10 lights, 2 slots)
                n3 -= 3
                n5 += 2
            elif n5 > 1:
                break
            else:
                break

        while (n5 + n3 + n1) > remaining_slots:
            if n1 > 0:
                n1 -= 1
            elif n3 > 0:
                n3 -= 1
            elif n5 > 0:
                n5 -= 1
            else:
                break

        for _ in range(n5):
            pool.append(self.create_item("Light Pack (x5)"))
        for _ in range(n3):
            pool.append(self.create_item("Light Pack (x3)"))
        for _ in range(n1):
            pool.append(self.create_item("Light"))

        # Fill remainder with varied Fan Packages (+50/+250/+500/+1000), Live Race Helpers, and Traps
        while len(pool) < unfilled_count:
            pool.append(self.create_item(self.get_filler_item_name()))

        self.multiworld.itempool.extend(pool[:unfilled_count])

    def interpret_slot_data(self, slot_data: dict[str, Any]) -> dict[str, Any] | None:
        if not getattr(self, "_ut_passthrough_applied", False):
            return slot_data
        return None

    def custom_ut_sort(self, region_label: str, location_label: str) -> str:
        return self._ut_sort_keys.get(location_label, f"99:{region_label}:{location_label}")

    def extend_hint_information(self, hint_data: dict[int, dict[int, str]]) -> None:
        if not self.options.randomize_events:
            return
        player_hints: dict[int, str] = {}
        for loc_data in LOCATION_TABLE.values():
            if loc_data.sp_event_id is not None and loc_data.sp_event_id in self.event_slot_by_sp_id:
                assigned_tier, assigned_slot = self.event_slot_by_sp_id[loc_data.sp_event_id]
                player_hints[loc_data.code] = f"{SERIES_NAMES[assigned_tier]} - Event {assigned_slot}"
        if player_hints:
            hint_data[self.player] = player_hints

    def write_spoiler(self, spoiler_handle: TextIO) -> None:
        if not self.options.randomize_events:
            return
        ev_by_id = {ev["sp_event_id"]: ev for ev in EVENTS if ev["kind"] != "boss"}
        player_name = self.multiworld.get_player_name(self.player)
        spoiler_handle.write(f"\n\nBlur Shuffled Series Events ({player_name}):\n")
        for idx, sp_id in enumerate(self.shuffled_event_ids):
            assigned_tier = (idx // 6) + 1
            assigned_slot = (idx % 6) + 1
            ev = ev_by_id[sp_id]
            orig_label = f"{SERIES_NAMES[ev['tier']]} - Event {ev['slot']} ({ev['kind'].title()}, Class {ev['car_class']})"
            spoiler_handle.write(
                f"  {SERIES_NAMES[assigned_tier]} - Event {assigned_slot} <= {orig_label}\n"
            )

    def fill_slot_data(self) -> dict[str, object]:
        return {
            "lights_for_showdown": self.options.lights_for_showdown.value,
            "tier_step_divisor": 9,
            "bosses_for_showdown": int(self.options.bosses_for_showdown.value),
            "boss_check_count": int(self.options.boss_check_count.value),
            "skip_tutorials": bool(self.options.skip_tutorials.value),
            "mystery_pickups": int(self.options.mystery_pickups.value),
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
