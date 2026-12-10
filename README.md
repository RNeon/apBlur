# apBlur — Blur (PC v1.2) × Archipelago Multiworld Randomizer

*[Español](#español) · [English](#english) · [Créditos / Credits](#créditos-y-agradecimientos--credits--acknowledgements)*

---

## Español

**apBlur** es una integración nativa y randomizer multiworld para **Blur (PC, Parche 1.2)** dentro del ecosistema **[Archipelago](https://archipelago.gg/)**. Conecta directamente el motor del juego con un servidor de Archipelago mediante un módulo nativo x86 en Rust (`blur_ap.dll`) y un plugin en Lua 5.1, sin modificar ni empaquetar archivos originales `.pak` o `.loc`.

### Características de la Implementación

- **Meta de Victoria (*The Showdown*):**
  - Reúne la cantidad configurada de **Luces** desde el multiworld (`lights_for_showdown`) para desbloquear y vencer el duelo final **Uno contra uno** en la Serie 9 (*Enfrentamiento / The Showdown*).
- **Progresión Controlada por el Multiworld (`104` definiciones de objetos):**
  - **Pool de Luces:** Recibir objetos `Light`, `Light Pack (x3)` y `Light Pack (x5)` desbloquea progresivamente las Series 2 a 9 y la carrera final.
  - **Los 70 Vehículos del Modo Carrera:** Inicias con un auto preasignado y desbloqueas los 69 autos restantes individualmente desde el multiworld para cumplir restricciones de clase o de lista de modelos.
  - **8 Potenciadores de Pista:** *Nitro, Proyectil, Empujón, Descarga, Escudo, Reparación, Mina y Rayo* se bloquean a nivel de inventario nativo en carrera hasta que los recibes.
  - **Slots de Inventario Progresivos:** Opción de iniciar con **1 slot activo** en el HUD de carrera y ampliar la capacidad a **2** y **3 slots** con `Progressive Item Slot`.
  - **8 Pases de Jefe (`Boss Pass`) y 8 Modificadores (`Boss Mod`):** Los duelos Uno contra uno de las Series 1 a 8 y los modificadores pasivos de jefe se desbloquean mediante objetos del multiworld.
  - **Bonos de Fans (`+500 Fans`):** Objetos de apoyo que suman fans directamente a tu perfil de Carrera.
- **Randomización de Pruebas por Serie (`randomize_events`):**
  - Permuta en memoria las **54 pruebas estándar** entre las Series 1 a 9 (respetando pistas, modos de juego, íconos, metas de fans y restricciones de vehículo en los menús y en carrera), manteniendo fijo el evento de jefe de cada serie y adaptando automáticamente las reglas lógicas del generador.
- **Hasta `476` Ubicaciones (*Checks*):**
  - **378 checks de pruebas estándar:** Luces principales `1` a `5`, **Objetivo de Fans** (*Fan Par*) y **Carrera de Fans** (*Fan Run*) en las 54 pruebas.
  - **8 victorias Uno contra uno** contra los jefes de las Series 1 a 8.
  - **36 Exigencias de Enfrentamiento** (*Boss Demands*, 4 misiones por serie).
  - **24 Niveles de Estatus de Fans** del jugador (Rangos `2` al `25`).
  - **30 Hitos de Exigencias de Fans de Pista** por completar misiones únicas dentro de las carreras.
- **Trampas en Tiempo Real y DeathLink:**
  - **5 Trampas en carrera:** `Speed Brake` (frenazo de vórtice sobre el auto), `Shock Field` (campo de rayos delante del jugador), `Mine Blast` (mina 3D plantada al frente), `Phantom Ram` (impacto físico con vuelco) y `Critical 1-Hit HP` (deja el vehículo a 1 punto de vida).
  - **DeathLink bidireccional:** Destruir tu vehículo envía DeathLink al resto de jugadores conectados con la etiqueta, y recibir uno destruye tu auto en pista mostrando quién lo causó.
- **Cliente WebSocket Integrado y Notificaciones In-Game:**
  - Conexión directa `ws://` y `wss://` mediante `amax/plugins/archipelago/connection.cfg` (tecla `F4` para reconectar) o escribiendo `Slot@servidor:puerto` en la pantalla de login dentro del juego.
  - Banners dinámicos de notificación visibles tanto en **menús y pantallas post-carrera** como en el **HUD 3D durante las carreras**.

### Tutorial de Instalación (Español)

Consulta la guía completa paso a paso en **[worlds/blur/docs/setup_es.md](worlds/blur/docs/setup_es.md)**.

---

## English

**apBlur** is a native **[Archipelago](https://archipelago.gg/)** multiworld randomizer integration for **Blur (PC, Patch 1.2)**. It links the game engine directly to an Archipelago server through a 32-bit Rust native module (`blur_ap.dll`) and a Lua 5.1 plugin — requiring zero `.pak` or `.loc` asset repacking.

### Implementation Features

- **Victory Goal (*The Showdown*):**
  - Collect `lights_for_showdown` **Lights** from the multiworld item pool to unlock and win the final **One-on-One** showdown in Series 9 (*The Showdown*).
- **Multiworld Item Pool (`104` distinct item definitions):**
  - **Light Pool:** `Light`, `Light Pack (x3)`, and `Light Pack (x5)` progressively unlock Series 2–9 and the final boss showdown.
  - **All 70 Career Vehicles:** Start with 1 precollected car and unlock the remaining 69 vehicles individually from the multiworld to access class-restricted and model-restricted events.
  - **8 Race Power-ups:** *Nitro, Bolt, Shunt, Barge, Shield, Repair, Mine, and Shock* are gated directly at the native vehicle inventory layer until received.
  - **Progressive Item Slots:** Start with **1 usable item slot** and upgrade capacity to **2** and **3 slots** via `Progressive Item Slot`.
  - **8 Boss Passes & 8 Boss Mods:** Gate Series 1–8 One-on-One boss encounters and unlock passive boss modifications independently.
  - **Fan Bonuses (`+500 Fans`):** Filler items that add fans directly to your Single Player profile.
- **Series Event Randomization (`randomize_events`):**
  - Shuffles all **54 non-boss events** across Series 1–9 directly in memory (updating event cards, track previews, mode icons, vehicle restrictions, and race launches) while keeping each series' One-on-One boss event in place and adjusting logic rules accordingly.
- **Up to `476` Location Checks:**
  - **378 standard event checks:** Primary Lights `1–5`, **Fan Par**, and **Fan Run** across all 54 standard events.
  - **8 One-on-One Rival Boss victories** (Series 1–8).
  - **36 Boss Demands** (4 demands per series across Series 1–9).
  - **24 Fan Status Ranks** (Player Ranks `2` through `25`).
  - **30 Track Fan Demand milestones** awarded for completing unique mid-race Fan Demands on track.
- **Live In-Race Traps & DeathLink:**
  - **5 In-Race Traps:** `Speed Brake`, `Shock Field`, `Mine Blast` (live 3D mine spawned ahead), `Phantom Ram` (physics launch + damage), and `Critical 1-Hit HP`.
  - **Bidirectional DeathLink:** Wrecking your car broadcasts a DeathLink to other DeathLink players, and incoming DeathLinks wreck your car mid-race with sender attribution.
- **Built-in WebSocket Client & Unified Notifications:**
  - Connect directly over `ws://` or `wss://` via `amax/plugins/archipelago/connection.cfg` (`F4` to reconnect live) or by entering `Slot@host:port` on Blur's in-game account login screen.
  - Dynamic notification banners render both across **frontend menus / post-race screens** and on the **3D in-race HUD**.

### Setup Guide (English)

Read the full step-by-step installation and connection tutorial at **[worlds/blur/docs/setup_en.md](worlds/blur/docs/setup_en.md)**.

---

## Estructura del Repositorio / Repository Layout

```text
apBlur/
├── .github/workflows/release.yml   # Automated Windows x86 Rust + APWorld release workflow
├── worlds/blur/                    # Archipelago World package (options, items, locations, rules, EN/ES docs)
│   └── docs/                       # Step-by-step setup guides (setup_es.md / setup_en.md)
├── game_mod/
│   ├── installer/                  # One-click transparent Install_apBlur.bat / Uninstall_apBlur.bat scripts
│   ├── lua/                        # Lua 5.1 plugin (progression sync, check scanner, menu + 3D HUD banners)
│   └── native/                     # 32-bit Rust DLL (vtable hooks, power-up/slot locks, traps, event shuffle, WebSocket client)
└── tools/
    ├── build_lua_catalog.py        # Generates catalog.lua from worlds/blur metadata (zero external dependencies)
    ├── setup_loader.py             # Installs/uninstalls the offline Amax-Emu Lua hook loader
    ├── deploy_local.py             # Builds and deploys blur.apworld + mod files to local Archipelago & Blur
    └── build_release.py            # Packages dist/blur.apworld and dist/Blur_Archipelago_Mod.zip
```

### Compilación desde el Código Fuente / Building from Source

```powershell
# 1. Compile the 32-bit native module (requires Rust with i686-pc-windows-msvc target)
cargo build --release --target i686-pc-windows-msvc --manifest-path game_mod/native/Cargo.toml

# 2. Package dist/blur.apworld and dist/Blur_Archipelago_Mod.zip
python tools/build_release.py
```

---

## Créditos y Agradecimientos / Credits & Acknowledgements

Este proyecto fue desarrollado apoyándose en la investigación técnica y herramientas abiertas creadas por la comunidad:  
This project was built thanks to the open-source research and tooling created by the community:

- **[Archipelago Multiworld](https://github.com/ArchipelagoMW/Archipelago):** Por el ecosistema, protocolo de red, generador lógico y herramientas del randomizer multiworld / *For the multiworld randomizer framework, network protocol, and generator tooling.*
- **[Amax-Emu](https://github.com/Amax-Emu) & [tobii-dev](https://github.com/tobii-dev):** Por la arquitectura de hooking y carga de plugins en Lua 5.1 / Direct3D9 para *Blur* en PC (`blur-hooks-rs`, `blur-lua-loader`, `blur-plugins-core`, `blur-fps-unlocker`), base sobre la que se ejecuta el cargador de `apBlur` / *For the Direct3D9 and Lua 5.1 plugin loader architecture for PC Blur on which our runtime plugin hooks run.*
- **[Ov3r-MAG1STR4L](https://github.com/Ov3r-MAG1STR4L/blur-music-pack) & Gongas:** Por el código y documentación de *Blur Music Pack*, que sirvió de referencia clave para la clonación de *gadgets* nativos del HUD de carrera y el análisis de contenedores `.pak` y `.loc` / *For the Blur Music Pack implementation and HUD gadget cloning techniques that inspired our in-race notification banner and archive tooling.*

*Proyecto comunitario sin fines de lucro y sin afiliación con Activision ni Bizarre Creations. Este repositorio no contiene ni distribuye ejecutables ni activos originales del juego.*  
*Non-profit fan project not affiliated with Activision or Bizarre Creations. No copyrighted game binaries or assets are included or distributed in this repository.*
