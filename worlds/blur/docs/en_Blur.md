# Blur

## How do I configure my YAML options?

Because **Blur** is a custom `.apworld`, its options are configured locally after placing `blur.apworld` into your Archipelago `custom_worlds` folder:

- Open **Archipelago Launcher** and use **Options Creator** (selecting **Blur**) or **Generate Template Settings** (which outputs `Players/Templates/Blur.yaml`).
- See the [Setup & Usage Guide](setup_en.md) for a step-by-step walkthrough of every option, or inspect [`options.py`](../options.py) directly.

## What does randomization do to this game?

In **apBlur**, Career progression in **Blur (PC v1.2)** is linked directly in memory to an Archipelago multiworld session:

- **Progressive Series & Final Showdown Goal:** Career Series 1–9 unlock across 9 progressive steps as you receive **Lights** (`Light`, `Light Pack (x3)`, `Light Pack (x5)`) from the multiworld. Collecting `lights_for_showdown` Lights (and optionally defeating `bosses_for_showdown` Rival Bosses) unlocks the final One-on-One showdown in Series 9.
- **Vehicles, Power-ups, Item Slots, Boss Passes & Boss Mods:** You begin with 1 precollected car and unlock the remaining 69 Career vehicles, the 8 track power-ups, progressive inventory slots (1 to 3), Series 1–8 One-on-One Boss Passes, and passive Boss Modifications from the multiworld item pool.
- **Optional Series Event Shuffle & Shuffling Random Pads:** Non-boss Career events can be shuffled across all 9 Series in memory (`randomize_events`), and static track power-up pads can optionally be replaced with multiplayer-style shuffling random pads (`mystery_pickups`, experimental).
- **Live Helpers, Traps & DeathLink:** Receive live Fan packages (`+50` to `+1000 Fans`), instant race helpers (`Instant Boost`, `Instant Shield`, `Instant Repair`, `Random Power-up`), 5 physical in-race traps (`Speed Brake`, `Shock Field`, `Mine Blast`, `Phantom Ram`, `Critical 1-Hit HP`), and bidirectional `DeathLink`.

## What counts as a location check?

Depending on your YAML settings (up to **532** locations, **492** by default):

- **Primary Lights 1–5**, **Fan Par**, and **Fan Run** across all 54 standard Career events (378 checks).
- **3 or 8 checks per Rival Boss One-on-One** across Series 1–8 (24 or 64 checks).
- **36 Boss Demands** (4 demands per Series across Series 1–9).
- **24 Fan Status Ranks** (Ranks 2–25) and **30 Track Fan Demand** milestones.
