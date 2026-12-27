# Changelog — apBlur

Todos los cambios relevantes de cada versión se documentan en este archivo (Español / English) y se adjuntan automáticamente a cada *Release* de GitHub.  
All notable changes for each release are documented in this file (Español / English) and automatically attached to each GitHub Release.

---

## [v0.2.3-alpha] - 2026-12-27

### Español

- **Integración con Universal Tracker (`blur.apworld`):**
  - Añadido soporte nativo *YAML-less* (`ut_can_gen_without_yaml = True` y reconstrucción vía `re_gen_passthrough`) para conectarse directamente desde **Universal Tracker** (y **AVT**) sin requerir un archivo `.yaml` local.
  - Cuando `randomize_events` está activo, cada ubicación muestra como alias la serie y casilla real donde quedó ubicada dentro del juego (`@ T<Serie> - Event <1..6>`).
  - Ordenamiento lógico personalizado (`custom_ut_sort`) por Serie (`1–9`), casilla de prueba (`1–6`), exigencias, jefes y orden numérico para Rangos de Fans (`2–25`) y Demandas de Fans (`#1–#30`).
- **Hints de `Entrance` y Spoiler Log:**
  - Implementado `extend_hint_information` para que la columna **`Entrance`** en la pestaña *Hints* de Archipelago (y el comando `!hint`) muestre en qué serie y número de prueba cayó realmente un evento randomizado en vez de `Vanilla`.
  - Añadida al `_Spoiler.txt` la tabla completa de equivalencias de pruebas mezcladas cuando `randomize_events` está habilitado.
- **Documentación:**
  - Añadido el código íntegro de `Uninstall_apBlur.bat` en las guías de instalación (`setup_es.md` y `setup_en.md`).

### English

- **Universal Tracker Integration (`blur.apworld`):**
  - Added built-in YAML-less **Universal Tracker** (and **AVT**) support (`ut_can_gen_without_yaml = True` + `re_gen_passthrough` slot reconstruction) with no local `.yaml` file required.
  - When `randomize_events` is enabled, each shuffled event check displays its actual in-game Series and slot alias (`@ T<Series> - Event <1..6>`).
  - Added custom logical ordering (`custom_ut_sort`) matching in-game Series (`1–9`), event slots (`1–6`), demands, bosses, and numeric sorting for Fan Status Ranks (`2–25`) and Track Fan Demands (`#1–#30`).
- **`Entrance` Hints & Spoiler Log:**
  - Implemented `extend_hint_information` so Archipelago's **`Entrance`** column in the *Hints* tab (and `!hint` output) shows the actual Series and slot of shuffled events instead of `Vanilla`.
  - Added the full shuffled Series event mapping table to `_Spoiler.txt` when `randomize_events` is enabled.
- **Documentation:**
  - Added the full verbatim contents of `Uninstall_apBlur.bat` to both setup guides (`setup_es.md` and `setup_en.md`).

---

## [v0.2.2-alpha] - 2026-12-26

### Español

- **Correcciones en Carrera (`blur_ap.dll`):**
  - Corregida la entrega en vivo de **Paquetes de Fans** (`+50` a `+1000 Fans`) para que se sumen de inmediato al marcador del HUD durante una prueba activa.
  - Corregido el ayudante **`Helper: Random Power-up`** para que otorgue correctamente un potenciador aleatorio cuando el jugador inicia con el inventario vacío o con capacidad reducida de slots.
- **Notificaciones e Interfaz:**
  - Unificada la velocidad de notificaciones entre menús (120 FPS) y carreras (60 FPS) mediante `delta-time` real, sincronizando el efecto de sonido con la aparición visual tras asentarse el menú.
  - Corregidos solapamientos visuales con las pantallas post-carrera (`SpFinished` / `SpRaceAwards`) y saturación del almacén interno de textos (`C_StringStore`).
  - Textos de notificaciones más cortos y limpios.
- **Calidad de Vida y Opciones YAML:**
  - Desactivada permanentemente la secuencia *"Anteriormente en Blur"* (*"Previously on Blur"*), incompatible con la progresión randomizada.
  - Añadida la sección **`Extras`** en las opciones del YAML (y *Options Creator*), moviendo ahí `mystery_pickups` e incorporando **`skip_tutorials`** (activo por defecto) para omitir tutoriales y videos demostrativos al seleccionar pruebas.
- **Documentación:**
  - Simplificación de textos redundantes en YAML/guías y aclaración explícita sobre uso exclusivo en modo Un Jugador offline (no compatible con el cliente online de **Amax-Emu**).

### English

- **In-Race Fixes (`blur_ap.dll`):**
  - Fixed live **Fan Bonus packages** (`+50` to `+1000 Fans`) so they add directly to the active HUD Fan score mid-event.
  - Fixed **`Helper: Random Power-up`** failing to grant an item when the player's inventory was completely empty or had fewer than 3 unlocked slots.
- **Notifications & UI:**
  - Matched menu notification speed (120 FPS) to in-race speed (60 FPS) using real wall-clock `delta-time`, synchronizing notification sound effects with visual pop-in after menu transitions settle.
  - Fixed post-race overlay collisions (`SpFinished` / `SpRaceAwards`) and `C_StringStore` buffer exhaustion.
  - Streamlined notification subtexts to remove redundant stat descriptions.
- **Quality of Life & YAML Options:**
  - Permanently disabled the *"Previously on Blur"* recap screen, which does not match randomized progression.
  - Added an **`Extras`** option group in YAML / *Options Creator*, moving `mystery_pickups` there and adding **`skip_tutorials`** (enabled by default) to skip tutorial and mode demonstration videos when selecting events.
- **Documentation:**
  - Trimmed redundant descriptions across docs/YAML and added an explicit Single Player offline-only notice (do not combine with **Amax-Emu** online multiplayer).

---

## [v0.2.1-alpha] - 2026-12-19

### Español

- Lanzamiento inicial en **Alpha Pública** (`blur.apworld` + `Blur_Archipelago_Mod.zip`).
- Integración completa del modo Carrera (Series 1–9 y meta en *The Showdown*) con hasta **532 ubicaciones**, **111 objetos**, **70 vehículos**, **8 potenciadores**, **slots progresivos**, **Pases y Modificadores de Jefe**, **5 trampas en carrera** y **DeathLink** bidireccional.
- Cliente WebSocket nativo integrado (`ws://` y `wss://` con `permessage-deflate`), soporte bilingüe (ES/EN), iconos personalizados de Archipelago, instalador `.bat` transparente y compatibilidad automática con *Blur Music Pack*.

### English

- Initial **Public Alpha** release (`blur.apworld` + `Blur_Archipelago_Mod.zip`).
- Full Career integration (Series 1–9 and *The Showdown* goal) featuring up to **532 location checks**, **111 items**, **70 vehicles**, **8 power-ups**, **progressive item slots**, **Boss Passes & Boss Mods**, **5 in-race traps**, and bidirectional **DeathLink**.
- Built-in native WebSocket client (`ws://` and `wss://` with `permessage-deflate`), bilingual (EN/ES) UI notifications with custom Archipelago icons, transparent `.bat` installer, and automatic *Blur Music Pack* compatibility.
