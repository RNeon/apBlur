# apBlur — Blur (PC v1.2) × Archipelago Multiworld Randomizer

*[Español](#español) · [English](#english) · [Uso de IA / AI Disclosure](#transparencia-sobre-uso-de-ia--ai-assistance-disclosure) · [Créditos / Credits](#créditos-y-agradecimientos--credits--acknowledgements)*

---

## Español

> [!WARNING]
> **Estado del Proyecto: Alpha Pública (`Pre-release`)**  
> Esta integración ha sido verificada y completada de principio a fin en partidas individuales (locales y en `archipelago.gg`), pero **aún cuenta con pruebas limitadas en sesiones multiworld / async con múltiples jugadores simultáneos**. Si encuentras algún error de sincronización, balance o interfaz, por favor abre un *Issue* adjuntando tu archivo `amax/log/apblur.log`.

**apBlur** es una integración nativa y randomizer multiworld para **Blur (PC, Parche 1.2)** dentro del ecosistema **[Archipelago](https://archipelago.gg/)**. Conecta directamente el motor del juego con un servidor de Archipelago mediante un módulo nativo x86 en Rust (`blur_ap.dll`) y un plugin en Lua 5.1, sin modificar ni empaquetar archivos originales `.pak` o `.loc`.

### Características de la Implementación

- **Meta de Victoria (*The Showdown*):**
  - Reúne la cantidad configurada de **Luces** desde el multiworld (`lights_for_showdown`) y, opcionalmente, derrota a la cantidad requerida de **Jefes Rivales** (`bosses_for_showdown: 0..8`) para desbloquear y vencer el duelo final **Uno contra uno** en la Serie 9 (*Enfrentamiento / The Showdown*). Las Series 1 a 9 escalan en 9 peldaños (`0/9` a `8/9` de la meta), dejando siempre un último escalón entre abrir la Serie 9 y enfrentar la carrera final.
- **Progresión Controlada por el Multiworld (`111` definiciones de objetos):**
  - **Pool de Luces:** Recibir objetos `Light`, `Light Pack (x3)` y `Light Pack (x5)` desbloquea progresivamente las Series 2 a 9 y la carrera final.
  - **Los 70 Vehículos del Modo Carrera:** Inicias con un auto preasignado y desbloqueas los 69 autos restantes individualmente desde el multiworld para cumplir restricciones de clase o de lista de modelos.
  - **8 Potenciadores de Pista y Paneles Aleatorios Opcionales (`mystery_pickups` — Experimental):** *Nitro, Proyectil, Empujón, Descarga, Escudo, Reparación, Mina y Rayo* se bloquean a nivel de inventario nativo del jugador hasta recibirlos; opcionalmente (de forma **experimental**) puedes reemplazar los paneles fijos de pista por paneles giratorios aleatorios de los 8 potenciadores estilo multijugador en Carreras/Uno contra uno (y opcionalmente en Destrucción bajo advertencia).
  - **Slots de Inventario Progresivos:** Opción de iniciar con **1 slot activo** en el HUD de carrera y ampliar la capacidad a **2** y **3 slots** con `Progressive Item Slot`.
  - **8 Pases de Jefe (`Boss Pass`) y 8 Modificadores (`Boss Mod`):** Los duelos Uno contra uno de las Series 1 a 8 y los modificadores pasivos de jefe se desbloquean de forma independiente mediante objetos del multiworld.
  - **Paquetes de Fans y Ayudas en Vivo:** Paquetes de `+50`, `+250`, `+500` y `+1000 Fans` (que se suman en tiempo real al contador de la prueba si estás corriendo) junto con `Instant Boost`, `Instant Shield`, `Instant Repair` y `Random Power-up`.
- **Randomización de Pruebas por Serie (`randomize_events`):**
  - Permuta en memoria las **54 pruebas estándar** entre las Series 1 a 9 (respetando pistas, modos de juego, íconos, metas de fans y restricciones de vehículo en los menús y en carrera), manteniendo fijo el evento de jefe de cada serie y adaptando automáticamente las reglas lógicas del generador.
- **Hasta `532` Ubicaciones (*Checks*, `492` por defecto):**
  - **378 checks de pruebas estándar:** Luces principales `1` a `5`, **Objetivo de Fans** (*Fan Par*) y **Carrera de Fans** (*Fan Run*) en las 54 pruebas.
  - **24 o 64 checks en Uno contra uno de Jefes** (`boss_check_count`): `3` checks por jefe por defecto (*Victoria*, *Premio de Auto* y *Premio de Mod*), o `8` checks por jefe equivalentes a las `8` luces de la interfaz en las Series 1 a 8.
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

> [!WARNING]
> **Project Status: Public Alpha (`Pre-release`)**  
> This integration has been verified and completed start-to-finish in solo runs (both locally and on `archipelago.gg`), **but has had limited real-world testing in multi-player synchronous or async multiworld sessions**. If you run into any sync, logic, or UI issues, please open an *Issue* and attach `amax/log/apblur.log`.

**apBlur** is a native **[Archipelago](https://archipelago.gg/)** multiworld randomizer integration for **Blur (PC, Patch 1.2)**. It links the game engine directly to an Archipelago server through a 32-bit Rust native module (`blur_ap.dll`) and a Lua 5.1 plugin — requiring zero `.pak` or `.loc` asset repacking.

### Implementation Features

- **Victory Goal (*The Showdown*):**
  - Collect `lights_for_showdown` **Lights** from the multiworld item pool — and optionally defeat `bosses_for_showdown` (`0..8`) **Rival Bosses** — to unlock and win the final **One-on-One** showdown in Series 9 (*The Showdown*). Series 1–9 unlock across 9 progressive steps (`0/9` through `8/9` of the goal), always leaving a final step between opening Series 9 and challenging the Showdown Boss.
- **Multiworld Item Pool (`111` distinct item definitions):**
  - **Light Pool:** `Light`, `Light Pack (x3)`, and `Light Pack (x5)` progressively unlock Series 2–9 and the final boss showdown.
  - **All 70 Career Vehicles:** Start with 1 precollected car and unlock the remaining 69 vehicles individually from the multiworld to access class-restricted and model-restricted events.
  - **8 Race Power-ups & Optional Shuffling Random Pads (`mystery_pickups` — Experimental):** *Nitro, Bolt, Shunt, Barge, Shield, Repair, Mine, and Shock* are gated directly at the native player inventory layer until received; optionally (**experimental**) replace static track pads with multiplayer-style shuffling random pads cycling across all 8 power-ups in Races/One-on-Ones (and optionally Destruction, with warning).
  - **Progressive Item Slots:** Start with **1 usable item slot** and upgrade capacity to **2** and **3 slots** via `Progressive Item Slot`.
  - **8 Boss Passes & 8 Boss Mods:** Gate Series 1–8 One-on-One boss encounters and unlock passive boss modifications independently.
  - **Live Fan Packages & Race Helpers:** `+50`, `+250`, `+500`, and `+1000 Fans` (banked live into your current event's Fan counter when received mid-race) plus `Instant Boost`, `Instant Shield`, `Instant Repair`, and `Random Power-up`.
- **Series Event Randomization (`randomize_events`):**
  - Shuffles all **54 non-boss events** across Series 1–9 directly in memory (updating event cards, track previews, mode icons, vehicle restrictions, and race launches) while keeping each series' One-on-One boss event in place and adjusting logic rules accordingly.
- **Up to `532` Location Checks (`492` by default):**
  - **378 standard event checks:** Primary Lights `1–5`, **Fan Par**, and **Fan Run** across all 54 standard events.
  - **24 or 64 One-on-One Rival Boss checks** (`boss_check_count`): `3` checks per boss by default (*Boss Defeated*, *Boss Car Prize*, *Boss Mod Prize*), or `8` checks per boss matching the `8` Light icons on the One-on-One event card across Series 1–8.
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
├── graphics/                       # Custom Archipelago notification icons embedded into blur_ap.dll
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

## Transparencia sobre Uso de IA / AI Assistance Disclosure

- **Español:** **apBlur** nació como un proyecto experimental. El diseño general del randomizer, las reglas de progresión y opciones del YAML, los iconos personalizados de notificación, los ajustes de balance y todas las pruebas dentro del juego fueron dirigidos y validados manualmente por el autor (**Neon**). Para hacer viable la integración, se utilizó de forma extensiva asistencia de IA (**Google Gemini**) tanto en el análisis e ingeniería inversa de `Blur.exe` (tablas virtuales C++, estructuras de memoria y enlaces Lua 5.1) como en la escritura de código en Rust (`blur_ap.dll`), Lua y Python (`worlds/blur`).
- **English:** **apBlur** started as an experimental project. The overall randomizer design, progression rules and YAML options, custom notification icons, balance tuning, and all in-game playtesting were directed and verified manually by the author (**Neon**). AI assistance (**Google Gemini**) was used extensively throughout development to analyze and reverse-engineer `Blur.exe` (C++ vtables, memory structures, and Lua 5.1 bindings) and to write code across the Rust (`blur_ap.dll`), Lua, and Python (`worlds/blur`) components.

---

## Créditos y Agradecimientos / Credits & Acknowledgements

Este proyecto fue desarrollado apoyándose en la investigación técnica y herramientas abiertas creadas por la comunidad:  
This project was built thanks to the open-source research and tooling created by the community:

- **[Archipelago Multiworld](https://github.com/ArchipelagoMW/Archipelago):** Por el ecosistema, protocolo de red, generador lógico y herramientas del randomizer multiworld / *For the multiworld randomizer framework, network protocol, and generator tooling.*
- **[Amax-Emu](https://github.com/Amax-Emu) & [tobii-dev](https://github.com/tobii-dev):** Por la arquitectura de hooking y carga de plugins en Lua 5.1 / Direct3D9 para *Blur* en PC (`blur-hooks-rs`, `blur-lua-loader`, `blur-plugins-core`, `blur-fps-unlocker`), base sobre la que se ejecuta el cargador de `apBlur` / *For the Direct3D9 and Lua 5.1 plugin loader architecture for PC Blur on which our runtime plugin hooks run.*
- **[Ov3r-MAG1STR4L](https://github.com/Ov3r-MAG1STR4L/blur-music-pack) & Gongas:** Por el código y documentación de *Blur Music Pack*, que sirvió de referencia clave para la clonación de *gadgets* nativos del HUD de carrera y el análisis de contenedores `.pak` y `.loc` / *For the Blur Music Pack implementation and HUD gadget cloning techniques that inspired our in-race notification banner and archive tooling.*

*Proyecto comunitario sin fines de lucro y sin afiliación con Activision ni Bizarre Creations. Este repositorio no contiene ni distribuye ejecutables ni activos originales del juego.*  
*Non-profit fan project not affiliated with Activision or Bizarre Creations. No copyrighted game binaries or assets are included or distributed in this repository.*
