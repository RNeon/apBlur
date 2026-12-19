# Blur

## ¿Cómo configuro mis opciones (YAML)?

Al ser un `.apworld` personalizado, las opciones de **Blur** se generan localmente tras copiar `blur.apworld` en tu carpeta `custom_worlds` de Archipelago:

- Abre **Archipelago Launcher** y usa **Options Creator** (eligiendo **Blur**) o **Generate Template Settings** (que genera `Players/Templates/Blur.yaml`).
- Consulta la [Guía de Instalación y Uso](setup_es.md) para ver el detalle de cada opción, o revisa directamente [`options.py`](../options.py).

## ¿Qué cambia el randomizer en el juego?

En **apBlur**, la progresión del modo Un Jugador de **Blur (PC v1.2)** se enlaza directamente en memoria con una sesión multiworld de Archipelago:

- **Series Progresivas y Meta en The Showdown:** Las Series 1 a 9 se desbloquean en 9 escalones progresivos conforme recibes **Luces** (`Light`, `Light Pack (x3)`, `Light Pack (x5)`) desde el multiworld. Reunir `lights_for_showdown` Luces (y opcionalmente vencer a `bosses_for_showdown` Jefes Rivales) abre el duelo final Uno contra uno de la Serie 9.
- **Vehículos, Potenciadores, Slots, Pases y Mods de Jefe:** Inicias con 1 auto preasignado y obtienes del multiworld los otros 69 autos del modo Carrera, los 8 potenciadores de pista, la capacidad de slots de inventario (1 a 3), los Pases de Jefe de las Series 1 a 8 y los Modificadores pasivos de jefe.
- **Randomización de Pruebas y Paneles Giratorios Opcionales:** Puedes permutar en memoria las 54 pruebas estándar entre las 9 Series (`randomize_events`) y activar de forma experimental paneles giratorios aleatorios estilo multijugador (`mystery_pickups`).
- **Ayudas en Vivo, Trampas y DeathLink:** Recibe paquetes de Fans en tiempo real (`+50` a `+1000 Fans`), ayudas instantáneas (`Instant Boost`, `Instant Shield`, `Instant Repair`, `Random Power-up`), 5 trampas físicas en carrera (`Speed Brake`, `Shock Field`, `Mine Blast`, `Phantom Ram`, `Critical 1-Hit HP`) y `DeathLink` bidireccional.

## ¿Qué cuenta como ubicación (check)?

Según las opciones de tu YAML (hasta **532** ubicaciones, **492** por defecto):

- **Luces primarias 1 a 5**, **Objetivo de Fans** (*Fan Par*) y **Carrera de Fans** (*Fan Run*) en las 54 pruebas estándar (378 checks).
- **3 u 8 checks por Uno contra uno de Jefe Rival** en las Series 1 a 8 (24 o 64 checks).
- **36 Exigencias de Enfrentamiento** (4 por serie en las Series 1 a 9).
- **24 Rangos de Estatus de Fans** (Rangos 2 al 25) y **30 Hitos de Exigencias de Fans de Pista**.
