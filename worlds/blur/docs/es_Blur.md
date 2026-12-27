# Blur

## ¿Cómo configuro mis opciones (YAML)?

Copia `blur.apworld` en la carpeta `custom_worlds` de Archipelago, abre **Archipelago Launcher** y usa **Options Creator** (eligiendo **Blur**) o **Generate Template Settings** (`Players/Templates/Blur.yaml`). Consulta la [Guía de Instalación y Uso](setup_es.md) u [`options.py`](../options.py) para más detalles.

## ¿Qué cambia el randomizer en el juego?

- **Series Progresivas y Meta en The Showdown:** Las Series 1 a 9 se abren en 9 escalones conforme recibes **Luces** (`x1`, `x3`, `x5`) del multiworld. Alcanzar `lights_for_showdown` (y opcionalmente derrotar a `bosses_for_showdown` Jefes Rivales) desbloquea el Uno contra uno final de la Serie 9.
- **Vehículos, Potenciadores, Slots, Pases y Mods de Jefe:** Inicias con 1 auto preasignado y obtienes del multiworld los otros 69 vehículos, los 8 potenciadores, capacidad de slots (`1–3`), Pases de Jefe (Series 1–8) y Modificadores pasivos.
- **Opciones Extra:** Mezcla las 54 pruebas estándar entre las 9 Series (`randomize_events`), omite tutoriales y videos demostrativos (`skip_tutorials`) o activa de forma experimental paneles de potenciadores aleatorios en pista (`mystery_pickups`).
- **Ayudas, Trampas, DeathLink y Universal Tracker:** Paquetes de Fans (`+50` a `+1000 Fans`), ayudas instantáneas en carrera, 5 trampas físicas, `DeathLink` bidireccional, soporte de `Entrance` en Hints y **Universal Tracker** integrado sin requerir YAML local.

## ¿Qué cuenta como ubicación (check)?

Hasta **532** ubicaciones (**492** por defecto):

- **Luces primarias 1 a 5**, **Objetivo de Fans** (*Fan Par*) y **Carrera de Fans** (*Fan Run*) en las 54 pruebas estándar (378 checks).
- **3 u 8 checks por Jefe Rival** en las Series 1 a 8 (24 o 64 checks).
- **36 Exigencias de Enfrentamiento**, **24 Rangos de Fans** (`2–25`) y **30** hitos de Exigencias de Fans de pista.
