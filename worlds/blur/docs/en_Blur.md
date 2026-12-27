# Blur

## How do I configure my YAML options?

Place `blur.apworld` into your Archipelago `custom_worlds` folder, then open **Archipelago Launcher** and run **Options Creator** (selecting **Blur**) or **Generate Template Settings** (`Players/Templates/Blur.yaml`). See the [Setup & Usage Guide](setup_en.md) or [`options.py`](../options.py) for details.

## What does randomization do to this game?

- **Progressive Series & Showdown Goal:** Series 1–9 unlock across 9 steps as you receive **Lights** (`x1`, `x3`, `x5`) from the multiworld. Reaching `lights_for_showdown` (and optionally defeating `bosses_for_showdown` Rival Bosses) unlocks the final One-on-One in Series 9.
- **Vehicles, Power-ups, Slots, Boss Passes & Mods:** Start with 1 precollected car and unlock the remaining 69 Career vehicles, 8 race power-ups, progressive inventory slots (`1–3`), Series 1–8 Boss Passes, and passive Boss Mods from the multiworld.
- **Optional Event Shuffle & Extras:** Shuffle the 54 non-boss events across Series 1–9 (`randomize_events`), skip tutorial and mode demo videos (`skip_tutorials`), or enable experimental cycling random power-up pads on track (`mystery_pickups`).
- **Helpers, Traps, DeathLink & Universal Tracker:** Receive Fan packages (`+50` to `+1000 Fans`), instant race helpers, 5 in-race traps, bidirectional `DeathLink`, shuffled `Entrance` hints, and built-in YAML-less **Universal Tracker** support.

## What counts as a location check?

Up to **532** locations (**492** by default):

- **Primary Lights 1–5**, **Fan Par**, and **Fan Run** across all 54 standard events (378 checks).
- **3 or 8 checks per Rival Boss** across Series 1–8 (24 or 64 checks).
- **36 Boss Demands**, **24 Fan Status Ranks** (`2–25`), and **30 Track Fan Demand** milestones.
