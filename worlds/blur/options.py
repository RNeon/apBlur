from dataclasses import dataclass
from Options import Choice, DeathLink, PerGameCommonOptions, Range, Toggle


class LightsForShowdown(Range):
    """Number of Lights from the multiworld pool required to unlock the final Showdown 1-on-1.
    Series 1 through 9 unlock progressively at 0/9 through 8/9 of this goal, leaving a final Light step between opening Series 9 and challenging the Showdown Boss."""
    display_name = "Lights for Showdown"
    range_start = 50
    range_end = 450
    default = 250


class BossesForShowdown(Range):
    """Number of Rival Bosses (Series 1 through 8 One-on-Ones) that must be defeated, in addition to reaching Lights for Showdown, to unlock the final Showdown race.
    Set to 8 to require defeating all Rival Bosses before the Showdown, or 0 to only require Lights."""
    display_name = "Bosses Required for Showdown"
    range_start = 0
    range_end = 8
    default = 0


class BossCheckCount(Choice):
    """Number of location checks awarded when defeating each Rival Boss One-on-One (Series 1 through 8).
    - three_rewards: 3 checks per Boss matching vanilla Blur's 3 boss rewards (Boss Defeated, Boss Car Prize, Boss Mod Prize).
    - eight_lights: 8 checks per Boss matching the 8 Light icons displayed on the One-on-One event card."""
    display_name = "Boss One-on-One Checks"
    option_three_rewards = 3
    option_eight_lights = 8
    default = 3


class MysteryPickups(Choice):
    """[EXPERIMENTAL] Replace static track power-up pads with Blur's multiplayer-style shuffling random pads (cycling across all 8 power-ups; you can still only pick up power-ups you have unlocked in Archipelago).
    Checkpoint events always keep their vanilla Stopwatch and Nitro pads.
    - off: Vanilla static power-up pads in all events.
    - races_only: [Experimental] Enable shuffling random power-up pads in Races and Boss One-on-Ones.
    - races_and_destruction: [Experimental] WARNING - Also replaces static Bolt pads in Destruction events with shuffling random pads! Destruction targets become much harder and chaotic when pads roll non-offensive items."""
    display_name = "Mystery Power-up Pads (Experimental)"
    option_off = 0
    option_races_only = 1
    option_races_and_destruction = 2
    default = 0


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
    bosses_for_showdown: BossesForShowdown
    boss_check_count: BossCheckCount
    mystery_pickups: MysteryPickups
    randomize_events: RandomizeEvents
    randomize_powerups: RandomizePowerups
    randomize_item_slots: RandomizeItemSlots
    include_boss_demands: IncludeBossDemands
    include_fan_ranks: IncludeFanRanks
    include_fan_demands: IncludeFanDemands
    starter_car_class: StarterCarClass
    trap_chance: TrapChance
    death_link: DeathLink
