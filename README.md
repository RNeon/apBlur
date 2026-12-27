# apBlur — Blur (PC v1.2) × Archipelago Multiworld Randomizer

*[Español](#español) · [English](#english) · [Changelog](CHANGELOG.md) · [Uso de IA / AI Usage](#nota-sobre-uso-de-ia--ai-usage) · [Créditos / Credits](#créditos-y-agradecimientos--credits--acknowledgements)*

---

## Español

> [!WARNING]
> **Estado del Proyecto: Alpha Pública (`Pre-release`)**  
> Esta integración ha sido completada de principio a fin en partidas individuales (locales y en `archipelago.gg`), pero aún cuenta con pruebas limitadas en sesiones *multiworld / async* con varios jugadores. Si encuentras algún error, abre un *Issue* adjuntando `amax/log/apblur.log`.

**apBlur** integra **Blur (PC, Parche 1.2)** con **[Archipelago](https://archipelago.gg/)** mediante un módulo nativo en Rust (`blur_ap.dll`) y un plugin en Lua 5.1.

> [!IMPORTANT]
> **Uso Exclusivo en Un Jugador (Offline) — No usar con Amax-Emu Online:**  
> Aunque **apBlur** emplea el cargador offline de plugins Lua de **Amax-Emu**, este mod está diseñado **exclusivamente para el modo Carrera de Un Jugador** conectado a salas de Archipelago. **No debe instalarse ni utilizarse junto con el cliente multijugador online de Amax-Emu** ni en partidas multijugador en línea de *Blur*; sus modificaciones de memoria en vehículos, potenciadores y ayudas no están hechas para juego competitivo online y su uso en partidas en línea se consideraría trampa.

### Resumen de Características

- **Meta de Victoria (*The Showdown*):** Reúne las **Luces** configuradas (`lights_for_showdown`) —y opcionalmente vence a `bosses_for_showdown` (`0..8`) **Jefes Rivales**— para desbloquear y ganar el Uno contra uno final de la Serie 9. Las Series 1 a 9 se abren progresivamente en 9 escalones.
- **Pool de Objetos (`111` objetos distintos):**
  - **Luces** (`x1`, `x3`, `x5`), los **70 vehículos** del modo Carrera, los **8 potenciadores**, **Slots de Inventario Progresivos** (`1` a `3`), **8 Pases de Jefe** y **8 Modificadores de Jefe**.
  - **Relleno y Ayudas en Carrera:** Paquetes de `+50` a `+1000 Fans` (sumados en vivo si estás en carrera) y ayudas instantáneas (`Instant Boost`, `Instant Shield`, `Instant Repair`, `Random Power-up`).
- **Opciones Adicionales y Extras:** Randomización de las 54 pruebas entre series (`randomize_events`), salto automático de tutoriales y videos demostrativos (`skip_tutorials`) y modo experimental de paneles de potenciadores aleatorios en pista (`mystery_pickups`).
- **Hasta `532` Ubicaciones (*Checks*, `492` por defecto):**
  - **378** en las 54 pruebas estándar (Luces `1–5`, *Objetivo de Fans* y *Carrera de Fans*).
  - **24 o 64** en Uno contra uno de Jefes (`3` u `8` checks por jefe según `boss_check_count`).
  - **36** Exigencias de Jefe, **24** Rangos de Fans (`2–25`) y **30** hitos de Exigencias de Fans en pista.
- **Trampas, DeathLink y Cliente Integrado:**
  - **5 Trampas en carrera:** `Speed Brake`, `Shock Field`, `Mine Blast`, `Phantom Ram` y `Critical 1-Hit HP`, además de **DeathLink** bidireccional.
  - Conexión directa (`ws://` y `wss://`) desde `connection.cfg` (`F4`) o desde la pantalla de login del juego (`Slot@servidor:puerto`), con notificaciones en menús y en carrera.
  - Soporte nativo para **Universal Tracker** (sin requerir YAML local) y columna **`Entrance`** en Hints para pruebas mezcladas.

### Instalación y Uso (Español)

Guía paso a paso: **[worlds/blur/docs/setup_es.md](worlds/blur/docs/setup_es.md)**

---

## English

> [!WARNING]
> **Project Status: Public Alpha (`Pre-release`)**  
> This integration has been completed start-to-finish in solo runs (locally and on `archipelago.gg`), but has had limited testing in multi-player synchronous or async sessions. If you encounter bugs, please open an *Issue* and attach `amax/log/apblur.log`.

**apBlur** connects **Blur (PC, Patch 1.2)** to **[Archipelago](https://archipelago.gg/)** using a 32-bit Rust module (`blur_ap.dll`) and a Lua 5.1 plugin.

> [!IMPORTANT]
> **Offline Single Player Only — Do Not Combine with Amax-Emu Online:**  
> Although **apBlur** uses **Amax-Emu**'s offline Lua plugin loader, this mod is built **strictly for offline Single Player Career** connected to Archipelago multiworld sessions. **Do not install or use it alongside the Amax-Emu online multiplayer client** or in online *Blur* matches; its gameplay memory hooks (vehicles, power-ups, and race helpers) are not intended for online play and using them in multiplayer matches would constitute cheating.

### Feature Summary

- **Victory Goal (*The Showdown*):** Collect `lights_for_showdown` **Lights** —and optionally defeat `bosses_for_showdown` (`0..8`) **Rival Bosses**— to unlock and win the final Series 9 One-on-One. Series 1–9 unlock across 9 progressive steps.
- **Item Pool (`111` distinct items):**
  - **Lights** (`x1`, `x3`, `x5`), all **70 Career vehicles**, the **8 race power-ups**, **Progressive Item Slots** (`1` to `3`), **8 Boss Passes**, and **8 Boss Mods**.
  - **Filler & Race Helpers:** `+50` to `+1000 Fans` packages (banked live when in a race) plus `Instant Boost`, `Instant Shield`, `Instant Repair`, and `Random Power-up`.
- **Extra Options:** Non-boss event shuffling across Series 1–9 (`randomize_events`), automatic skipping of tutorial and mode demo videos (`skip_tutorials`), and experimental cycling random power-up pads on track (`mystery_pickups`).
- **Up to `532` Location Checks (`492` by default):**
  - **378** across the 54 standard events (Primary Lights `1–5`, *Fan Par*, and *Fan Run*).
  - **24 or 64** across Rival Boss One-on-Ones (`3` or `8` checks per boss via `boss_check_count`).
  - **36** Boss Demands, **24** Fan Status Ranks (`2–25`), and **30** Track Fan Demand milestones.
- **Traps, DeathLink & Built-in Client:**
  - **5 In-Race Traps:** `Speed Brake`, `Shock Field`, `Mine Blast`, `Phantom Ram`, and `Critical 1-Hit HP`, plus bidirectional **DeathLink**.
  - Direct `ws://` and `wss://` connection via `connection.cfg` (`F4`) or Blur's in-game login screen (`Slot@host:port`), with notifications in menus and during races.
  - Built-in **Universal Tracker** support (YAML-less tracking) and shuffled event **`Entrance`** info in Archipelago Hints.

### Setup Guide (English)

Step-by-step instructions: **[worlds/blur/docs/setup_en.md](worlds/blur/docs/setup_en.md)**

---

## Estructura del Repositorio / Repository Layout

```text
apBlur/
├── .github/workflows/release.yml   # Automated Windows x86 Rust + APWorld release workflow
├── graphics/                       # Custom Archipelago notification icons
├── worlds/blur/                    # Archipelago World package & EN/ES setup guides
├── game_mod/
│   ├── installer/                  # Install_apBlur.bat / Uninstall_apBlur.bat
│   ├── lua/                        # Lua 5.1 plugin (progression sync, checks, notifications)
│   └── native/                     # 32-bit Rust DLL (engine hooks, traps, WebSocket client)
└── tools/                          # Packaging & local deployment scripts
```

### Compilación / Building from Source

```powershell
cargo build --release --target i686-pc-windows-msvc --manifest-path game_mod/native/Cargo.toml
python tools/build_release.py
```

---

## Nota sobre Uso de IA / AI Usage

- **Español:** **apBlur** nació como un proyecto experimental. El diseño general del randomizer, las reglas de progresión y opciones del YAML, los iconos personalizados de notificación, los ajustes de balance y todas las pruebas dentro del juego fueron dirigidos y validados manualmente por el autor (**Neon**). Para hacer viable la integración, se utilizó de forma extensiva asistencia de IA (**Google Gemini**) tanto en el análisis e ingeniería inversa de `Blur.exe` (tablas virtuales C++, estructuras de memoria y enlaces Lua 5.1) como en la escritura de código en Rust (`blur_ap.dll`), Lua y Python (`worlds/blur`).
- **English:** **apBlur** started as an experimental project. The overall randomizer design, progression rules and YAML options, custom notification icons, balance tuning, and all in-game playtesting were directed and verified manually by the author (**Neon**). AI assistance (**Google Gemini**) was used extensively throughout development to analyze and reverse-engineer `Blur.exe` (C++ vtables, memory structures, and Lua 5.1 bindings) and to write code across the Rust (`blur_ap.dll`), Lua, and Python (`worlds/blur`) components.

---

## Créditos y Agradecimientos / Credits & Acknowledgements

- **[Archipelago Multiworld](https://github.com/ArchipelagoMW/Archipelago):** Ecosistema, protocolo de red y generador multiworld / *Multiworld randomizer framework, network protocol, and generator.*
- **[Amax-Emu](https://github.com/Amax-Emu) & [tobii-dev](https://github.com/tobii-dev):** Arquitectura de carga de plugins Direct3D9 / Lua 5.1 para *Blur* en PC (`blur-hooks-rs`, `blur-lua-loader`, `blur-plugins-core`, `blur-fps-unlocker`) / *Direct3D9 and Lua 5.1 plugin loader architecture for PC Blur.*
- **[Ov3r-MAG1STR4L](https://github.com/Ov3r-MAG1STR4L/blur-music-pack) & Gongas:** Referencia de clonación de *gadgets* del HUD y formato de contenedores `.pak`/`.loc` en *Blur Music Pack* / *HUD gadget techniques and archive format research from Blur Music Pack.*

*Proyecto comunitario sin fines de lucro y sin afiliación con Activision ni Bizarre Creations. Este repositorio no contiene ni distribuye ejecutables ni activos originales del juego.*  
*Non-profit fan project not affiliated with Activision or Bizarre Creations. No copyrighted game binaries or assets are included or distributed in this repository.*
