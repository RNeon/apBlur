from dataclasses import dataclass
from Options import Choice, DeathLink, PerGameCommonOptions, Range, Toggle


class LightsForShowdown(Range):
    """Number of Lights from the multiworld pool required to unlock the final Showdown 1-on-1."""
    display_name = "Lights for Showdown"
    range_start = 50
    range_end = 450
    default = 250


class RandomizeEvents(Toggle):
    """Shuffle non-boss events across the 9 Career series."""
    display_name = "Randomize Series Events"
    default = False


class RandomizePowerups(Toggle):
    """Shuffle the 8 race power-ups (Nitro, Bolt, Shunt, Barge, Shield, Repair, Mine, Shock) into the item pool."""
    display_name = "Randomize Power-ups"
    default = True


class RandomizeItemSlots(Toggle):
    """Start with 1 item slot and add Progressive Item Slot upgrades (up to 3 slots) to the multiworld."""
    display_name = "Randomize Item Slots"
    default = True


class IncludeBossDemands(Toggle):
    """Include the 36 Boss Demands (4 per series) as location checks."""
    display_name = "Include Boss Demands"
    default = True


class IncludeFanRanks(Toggle):
    """Include reaching SinglePlayer Fan Status Ranks 2 through 25 (player level-ups) as 24 location checks."""
    display_name = "Include Fan Status Ranks"
    default = True


class IncludeFanDemands(Toggle):
    """Include mid-race Track Fan Demand completion milestones (1 through 30) as extra location checks."""
    display_name = "Include Track Fan Demands"
    default = True


class StarterCarClass(Choice):
    """Class of the randomly chosen starting car."""
    display_name = "Starter Car Class"
    option_class_d = 0
    option_any_class = 1
    default = 0


class TrapChance(Range):
    """Percentage probability that a filler item is replaced with a race trap (Speed Brake, Shock Field, Mine Blast, Phantom Ram, or Critical 1-Hit HP)."""
    display_name = "Trap Chance"
    range_start = 0
    range_end = 100
    default = 20


@dataclass
class BlurOptions(PerGameCommonOptions):
    lights_for_showdown: LightsForShowdown
    randomize_events: RandomizeEvents
    randomize_powerups: RandomizePowerups
    randomize_item_slots: RandomizeItemSlots
    include_boss_demands: IncludeBossDemands
    include_fan_ranks: IncludeFanRanks
    include_fan_demands: IncludeFanDemands
    starter_car_class: StarterCarClass
    trap_chance: TrapChance
    death_link: DeathLink
