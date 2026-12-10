# Guía de Instalación y Uso de Blur para Archipelago

Esta guía explica paso a paso cómo configurar **Blur (PC, Parche 1.2)** para jugar una sesión multiworld de **[Archipelago](https://archipelago.gg/)** usando **apBlur**.

---

## 1. Requisitos Previos

- **Blur para PC (Parche 1.2 / ejecutable sin DRM):**
  - El módulo nativo `blur_ap.dll` está calibrado para el binario oficial de PC v1.2 (`Blur.exe` de `13,738,496` bytes).
  - Se recomienda utilizar un perfil o guardado limpio para cada multiworld (o respaldar tu carpeta de guardado original antes de iniciar).
- **Archipelago `0.6.6` o superior** instalado en tu equipo (solo necesario para generar partidas, alojar un servidor local o abrir el *Text Client*).
- Los dos archivos de la sección **[Releases](../../releases)** de este repositorio:
  1. `blur.apworld`
  2. `Blur_Archipelago_Mod.zip`
- Los archivos base del cargador Lua offline de **Amax-Emu** (`amax_client_files.zip` desde [Amax-Emu/amax_emu_files](https://github.com/Amax-Emu/amax_emu_files)).

---

## 2. Instalar el APWorld y Generar tu Configuración (YAML)

1. Copia `blur.apworld` dentro de la carpeta `custom_worlds` de tu instalación de Archipelago (por ejemplo, `C:\ProgramData\Archipelago\custom_worlds\blur.apworld`).
2. Abre **Archipelago Launcher** y haz clic en **Generate Template Settings**.
3. Se abrirá la carpeta `Players/Templates`. Copia `Blur.yaml` a tu carpeta `Players/`, cámbiale el nombre y edita tus preferencias:
   - `name`: Tu alias de jugador en el multiworld (por ejemplo, `Neon`).
   - `lights_for_showdown`: Cantidad de Luces recibidas necesarias para desbloquear el duelo final Uno contra Uno de la Serie 9 (*The Showdown*). Las Series 2 a 9 se desbloquean de forma escalonada proporcional a esta meta.
   - `randomize_events`: Mezcla las 54 pruebas estándar entre las 9 series del modo Un Jugador (manteniendo fijo el duelo de jefe de cada serie).
   - `randomize_powerups`: Añade los 8 potenciadores de pista al pool de objetos del multiworld (inicias sin poder recoger potenciadores bloqueados hasta recibirlos).
   - `randomize_item_slots`: Inicias con **1 slot** de inventario en carrera y desbloqueas hasta **3 slots** mediante `Progressive Item Slot`.
   - `include_boss_demands`: Activa las 36 Exigencias de Enfrentamiento (4 por serie) como ubicaciones (*checks*).
   - `include_fan_ranks`: Activa los niveles de Estatus de Fans del jugador (Rangos 2 al 25) como 24 ubicaciones adicionales.
   - `include_fan_demands`: Activa hasta 30 hitos por completar Exigencias de Fans únicas dentro de las pistas.
   - `starter_car_class`: Define si tu vehículo inicial preasignado se elige entre Clase D (`class_d`) o cualquier clase (`any_class`).
   - `trap_chance`: Porcentaje de objetos de relleno reemplazados por trampas en carrera.
   - `death_link`: Sincroniza destrucciones del vehículo con el resto de jugadores con DeathLink activo.

---

## 3. Instalar el Cargador Lua y el Mod en la Carpeta de Blur

### Opción A — Instalación automática (si clonaste este repositorio con Python 3.10+)

Ejecuta desde la raíz del repositorio (ajustando la ruta si tu instalación de Blur está en otra carpeta):

```powershell
$env:BLUR_PATH = "D:\Ruta\A\Tu\Blur"
python tools/setup_loader.py --install
```

Después extrae `Blur_Archipelago_Mod.zip` directamente en la carpeta raíz donde está `Blur.exe` (sobrescribiendo `amax/plugins/plugins.lua` cuando Windows lo pregunte).

### Opción B — Instalación manual (sin Python)

1. Desde `amax_client_files.zip` de **Amax-Emu**, copia únicamente los archivos del cargador Lua offline en la raíz donde está `Blur.exe`:
   - `d3d9.dll`
   - `lua5.1.dll`
   - `amax/dlls/lua_hooks.asi`
   - `amax/init.luac`
   - `amax/init.lua`
   - `amax/loader.lua`
   - `amax/plugins/fps/fps.lua`
2. Extrae todo el contenido de **`Blur_Archipelago_Mod.zip`** en esa misma carpeta raíz de `Blur` y confirma reemplazar `amax/plugins/plugins.lua`.
3. Verifica que exista la estructura:
   - `amax/plugins/plugins.lua`
   - `amax/plugins/archipelago/init.lua`
   - `amax/plugins/archipelago/hud_banner.lua`
   - `amax/plugins/archipelago/catalog.lua`
   - `amax/plugins/archipelago/blur_ap.dll`

---

## 4. Conectarse al Servidor de Archipelago

**apBlur** incluye su propio cliente WebSocket nativo dentro de `blur_ap.dll` (soporta `ws://` local y `wss://` para salas de `archipelago.gg`), por lo que no necesitas un programa puente externo. Tienes **dos formas** de conectarte:

### Método 1 — Archivo `connection.cfg` + Tecla `F4`

Al iniciar el juego por primera vez (o creándolo manualmente), se genera el archivo:

`amax/plugins/archipelago/connection.cfg`

```ini
# apBlur — Archipelago Connection Config
server=archipelago.gg:38281
slot=Neon
password=
auto_connect=1
debug_hotkeys=0
```

- Con `auto_connect=1`, *Blur* se conectará automáticamente al entrar al menú principal o pantalla de inicio.
- Si cambias el puerto o servidor con el juego abierto, guarda `connection.cfg` y presiona **`F4`** dentro del juego para reconectar al instante.

### Método 2 — Desde la Pantalla de Inicio de Sesión dentro del Juego

1. En la pantalla de login de cuenta dentro de *Blur*, escribe tu conexión en el campo **Nombre de usuario** con el formato:
   ```text
   Slot@servidor:puerto
   ```
   Ejemplo local: `Neon@localhost:38281`  
   Ejemplo online: `Neon@archipelago.gg:51234`
2. Si la sala tiene contraseña, escríbela en el campo **Contraseña**; si no usa contraseña, escribe `-` o `none`.
3. Al confirmar, `apBlur` interceptará el inicio de sesión, guardará los datos en `connection.cfg`, conectará con Archipelago y te llevará directo al menú de Un Jugador.

---

## 5. Cómo Funciona la Partida Dentro del Juego

- **Notificaciones en Menús y en Carrera:** Verás avisos integrados tanto en los menús y pantallas de premios post-carrera como en el HUD 3D durante la carrera cada vez que envíes ubicaciones o recibas objetos y trampas.
- **Garaje y Series:** Tu garaje mostrará desbloqueados únicamente tu auto inicial y los vehículos recibidos desde el multiworld. El contador superior de luces mostrará `Luces recibidas / Meta Showdown`.
- **Jefes Uno contra Uno:** Para enfrentar al jefe de las Series 1 a 8 necesitas tener esa serie desbloqueada por Luces y haber recibido su `Boss Pass` correspondiente. La carrera final de la Serie 9 (*The Showdown*) se desbloquea al alcanzar `lights_for_showdown` y al ganarla envía automáticamente la meta de victoria al servidor.
- **Trampas en Cola:** Si recibes trampas mientras estás en los menús, quedan guardadas en cola y se activan durante tu siguiente carrera activa (con un margen de seguridad tras la largada y enfriamiento entre trampas).

---

## 6. Solución de Problemas y Desinstalación

- **Registro de diagnóstico:** Revisa `amax/log/apblur.log` dentro de la carpeta del juego para ver el estado exacto de conexión WebSocket, configuración recibida del slot y checks enviados.
- **Progreso de sesión:** Los índices de objetos consumidos (bonos de fans y trampas) y el registro de demandas de pista únicas completadas por sala se guardan automáticamente en `amax/plugins/archipelago/sessions/`, evitando que las trampas viejas vuelvan a dispararse al reconectar.
- **Desinstalación limpia:** Si usaste `setup_loader.py`, ejecuta `python tools/setup_loader.py --uninstall` (o elimina `d3d9.dll`, `lua5.1.dll` y la carpeta `amax/`) para restaurar la instalación original del juego.
