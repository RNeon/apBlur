from dataclasses import dataclass
from Options import Choice, DeathLink, OptionGroup, PerGameCommonOptions, Range, Toggle


class LightsForShowdown(Range):
    """Number of Lights required to unlock the final Showdown 1-on-1.
    Series 1-9 unlock progressively across 9 steps (0/9 through 8/9 of this value)."""
    display_name = "Lights for Showdown"
    range_start = 50
    range_end = 450
    default = 250


class BossesForShowdown(Range):
    """Number of Rival Bosses (Series 1-8) that must also be defeated to unlock the final Showdown."""
    display_name = "Bosses Required for Showdown"
    range_start = 0
    range_end = 8
    default = 0


class BossCheckCount(Choice):
    """Checks awarded for defeating each Rival Boss (Series 1-8).
    - three_rewards: 3 checks per boss (Victory, Car, Mod).
    - eight_lights: 8 checks per boss (matching the 8 UI lights)."""
    display_name = "Boss One-on-One Checks"
    option_three_rewards = 3
    option_eight_lights = 8
    default = 3


class RandomizeEvents(Toggle):
    """Shuffle the 54 non-boss events across Series 1-9."""
    display_name = "Randomize Series Events"
    default = False


class RandomizePowerups(Toggle):
    """Add the 8 race power-ups to the multiworld item pool."""
    display_name = "Randomize Power-ups"
    default = True


class RandomizeItemSlots(Toggle):
    """Start with 1 item slot and unlock up to 3 slots via Progressive Item Slot."""
    display_name = "Randomize Item Slots"
    default = True


class IncludeBossDemands(Toggle):
    """Include the 36 Boss Demands (4 per series) as checks."""
    display_name = "Include Boss Demands"
    default = True


class IncludeFanRanks(Toggle):
    """Include Fan Status Ranks 2-25 as 24 checks."""
    display_name = "Include Fan Status Ranks"
    default = True


class IncludeFanDemands(Toggle):
    """Include up to 30 mid-race Track Fan Demand milestones as checks."""
    display_name = "Include Track Fan Demands"
    default = True


class StarterCarClass(Choice):
    """Class pool for the randomly assigned starting car."""
    display_name = "Starter Car Class"
    option_class_d = 0
    option_any_class = 1
    default = 0


class TrapChance(Range):
    """Percentage chance for filler items to be replaced by in-race traps."""
    display_name = "Trap Chance"
    range_start = 0
    range_end = 100
    default = 20


class SkipTutorials(Toggle):
    """Skip Career tutorial and event demonstration videos when selecting events."""
    display_name = "Skip Tutorials & Demo Videos"
    default = True


class MysteryPickups(Choice):
    """[Experimental] Replace static track power-up pads with cycling random power-up pads.
    Checkpoint events always keep their fixed Stopwatches and Nitros.
    - off: Static power-up pads in all events.
    - races_only: Cycling random pads in Races and Boss One-on-Ones.
    - races_and_destruction: WARNING - Also randomizes pads in Destruction events, making score targets much harder."""
    display_name = "Random Power-up Pads (Experimental)"
    option_off = 0
    option_races_only = 1
    option_races_and_destruction = 2
    default = 0


BLUR_OPTION_GROUPS = [
    OptionGroup("Extras", [
        SkipTutorials,
        MysteryPickups,
    ]),
]


@dataclass
class BlurOptions(PerGameCommonOptions):
    lights_for_showdown: LightsForShowdown
    bosses_for_showdown: BossesForShowdown
    boss_check_count: BossCheckCount
    randomize_events: RandomizeEvents
    randomize_powerups: RandomizePowerups
    randomize_item_slots: RandomizeItemSlots
    include_boss_demands: IncludeBossDemands
    include_fan_ranks: IncludeFanRanks
    include_fan_demands: IncludeFanDemands
    starter_car_class: StarterCarClass
    trap_chance: TrapChance
    death_link: DeathLink
    skip_tutorials: SkipTutorials
    mystery_pickups: MysteryPickups
