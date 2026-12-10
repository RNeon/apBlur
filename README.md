# apBlur — Blur (2010) × Archipelago Randomizer

*(English summary & credits below)*

Integración y randomizer multiworld del videojuego **Blur (PC, v1.2)** para **[Archipelago](https://archipelago.gg/)**.

## Mecánicas de la Integración

- **Objetivo Final:** Reunir la cantidad configurada de **Luces** en el multiworld para desbloquear y derrotar al rival final en el duelo **Uno contra uno** de la última serie (*The Showdown*).
- **Sistema de Progresión:**
  - **Pool Global de Luces:** Las luces obtenidas en carrera envían comprobaciones (*checks*) al multiworld; las series del modo Carrera y el duelo final se desbloquean conforme recibes ítems de *Luz* desde el multiworld.
  - **Garaje Randomizado:** Comienzas con un vehículo inicial y desbloqueas el resto de los autos individualmente como ítems recibidos, habilitando eventos con restricciones de clase o modelo.
  - **Potenciadores, Slots y Modificadores:** Los 8 potenciadores de pista (*Nitro, Proyectil, Empujón, Descarga, Escudo, Reparación, Mina y Rayo*), la capacidad de slots de inventario (1 → 2 → 3) y los modificadores de jefe forman parte del pool de desbloqueos.
- **Ubicaciones (Checks):**
  - Luces 1 a 5 de cada evento, **Objetivo de Fans** (*Fan Par*) y **Carrera de Fans** (*Fan Run*).
  - Las **Exigencias de Enfrentamiento** (*Boss Demands*) de cada serie y las victorias en duelos **Uno contra uno**.
- **Trampas, DeathLink y Avisos en el HUD:**
  - Efectos adversos en tiempo real durante la carrera (*Speed Brake, Campo de Rayo, Mina Sorpresa, Phantom Ram y Daño Crítico 1-Hit*), además de soporte bidireccional para **DeathLink**.
  - Notificaciones visuales integradas de forma nativa en el HUD de *Blur* al enviar o recibir objetos.

## Estructura Técnica

```text
apBlur/
├── .github/workflows/release.yml   # Compilación y publicación automática en GitHub Releases
├── worlds/blur/                    # Definición del APWorld (opciones, ítems, ubicaciones, lógica y guías EN/ES)
│   └── docs/                       # Tutoriales de instalación (setup_es.md / setup_en.md)
├── game_mod/
│   ├── lua/                        # Plugin en Lua 5.1 para control de menús, checks y notificaciones HUD
│   └── native/                     # Módulo nativo x86 (Rust) para hooks de memoria, potenciadores, trampas y red
└── tools/
    ├── pak_reader.py               # Lector de contenedores 2KAP (.pak) y localización OLTX (.loc)
    ├── extract_gamedata.py         # Extractor local de catálogos (no incluye activos del juego en Git)
    ├── deploy_local.py             # Despliegue rápido a Archipelago/custom_worlds y carpeta local de Blur
    └── build_release.py            # Generador de dist/blur.apworld y dist/Blur_Archipelago_Mod.zip
```

---

## English Overview

**apBlur** integrates **Blur (PC, v1.2)** into the **[Archipelago](https://archipelago.gg/)** multiworld randomizer ecosystem:

- **Goal:** Collect enough **Lights** from the multiworld item pool to unlock and win the final **One-on-One** event in *The Showdown*.
- **Randomized Progression:** Career Series unlocks via a multiworld Light pool, individual vehicle unlocks, randomized race power-ups, progressive inventory slots (1 to 3), boss passes, and boss mods.
- **Locations:** Primary Event Lights (1–5), Fan Par, Fan Run, Boss Demands, and Rival One-on-One victories.
- **In-Game Integration:** Real-time HUD notification banners, in-race traps (Speed Brake, Shock Field, Mine Blast, Phantom Ram, Critical 1-Hit HP), and bidirectional **DeathLink**.

Setup guides (work in progress, finalized prior to v1.0 release):
- Español: [worlds/blur/docs/setup_es.md](worlds/blur/docs/setup_es.md)
- English: [worlds/blur/docs/setup_en.md](worlds/blur/docs/setup_en.md)

---

## Créditos y Agradecimientos / Credits & Acknowledgements

Este proyecto es posible gracias al trabajo abierto y la investigación previa de la comunidad:

- **[Archipelago Multiworld](https://github.com/ArchipelagoMW/Archipelago):** Por el framework, protocolo y herramientas del randomizer multiworld.
- **[Amax-Emu](https://github.com/Amax-Emu) y [tobii-dev](https://github.com/tobii-dev):** Por la arquitectura de carga de plugins para *Blur* en PC (`blur-hooks-rs`, `blur-lua-loader`, `blur-plugins-core` y `blur-fps-unlocker`), en la cual se apoya nuestra integración en tiempo de ejecución con Lua 5.1 y Direct3D9.
- **[Ov3r-MAG1STR4L](https://github.com/Ov3r-MAG1STR4L/blur-music-pack) y Gongas:** Por su investigación documentada en *Blur Music Pack* sobre la clonación de *gadgets* nativos del HUD para banners de notificación en carrera y la estructura de archivos `.pak` / `.loc`.

*Proyecto hecho por fans sin afiliación con Activision ni Bizarre Creations. No se incluye ni distribuye ningún archivo original del juego.*
