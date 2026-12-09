# apBlur Native Bridge (`blur_ap.dll`)

Este directorio alojará el crate en **Rust (32-bit `i686-pc-windows-msvc`)** compilado como módulo `cdylib` para Lua 5.1 (`mlua` con feature `lua51` + `module`), siguiendo la arquitectura probada por `blur-lua-discord-rpc` y `blur-fps-unlocker`.

## Responsabilidades de `blur_ap.dll`

1. **Memoria y Tweakables de `Blur.exe` (v1.2):**
   - Interruptores `Perks.PickupActor.Disable<Perk>_NonPersist` para bloquear los potenciadores aún no recibidos del multiworld.
   - Control de slots de inventario (1 → 2 → 3 slots).
   - Ejecución de Trampas (`FirePerk`, `ApplyDamage` para **1-Hit HP**) y **DeathLink** (`FatallyDamage`).
2. **Comunicación con Archipelago:**
   - Hilo asíncrono de red (WebSockets hacia el servidor de Archipelago o IPC local durante depuración) con cola `mpsc` libre de bloqueos para que Lua lea ítems recibidos y envíe *Location Checks* a 60 FPS sin tirones.
