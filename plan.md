# Plan de Implementacion YT-Reflect 1.1.0

Este documento detalla el plan tecnico completo para la version 1.1.0 de YT-Reflect, dividido en fases secuenciales verificables.

## Resumen de Funcionalidades

1. Curva de volumen perceptual (logaritmica en decibelios) para que cada cambio porcentual en el control de volumen sea claramente distinguible.
2. Normalizacion de audio en tiempo real (activable y desactivable) basada en medicion de sonoridad K-weighted (ITU-R BS.1770) con objetivo -14 LUFS y limitador de pico verdadero.
3. Motor de audio espacial Dolby Atmos integrado con JOCForge (`https://github.com/chyinan/JOCForge`), activable y desactivable sin cortes ni artefactos.
4. Integracion con Discord:
   - Discord Rich Presence nativo sobre IPC local (activable y desactivable) con estado "Listening", titulo, artista, portada y barra de progreso en tiempo real.
   - Proteccion de audio en transmisiones de Discord (activable y desactivable): deteccion automatica de transmision / pantalla compartida activa en Discord para silenciar la musica durante la transmision y restaurarla al terminar, mas seleccion de dispositivo de salida de audio dedicado.
5. Controles de reproduccion en segundo plano desde el icono de la bandeja del sistema (System Tray): Reproducir/Pausar, Siguiente cancion, Cancion anterior, Abrir y Salir, con estado dinamico del menu y tooltip con la pista actual.
6. Empaquetado, documentacion en `README.md`, compilacion release, git push y despliegue de la version `1.1.0` en GitHub Releases para descarga directa.

---

## Fase 1: Curva de Volumen Perceptual y Normalizacion de Audio (`crates/yt-reflect-audio`)

### 1.1 Curva de Volumen Perceptual
- Archivo: `crates/yt-reflect-audio/src/lib.rs`
- Problema actual: El valor de volumen (`0.0..=1.0`) se multiplica linealmente sobre las muestras PCM. En percepcion auditiva humana, `0.5` lineal equivale solo a `-6 dB`, haciendo que el rango de 40% a 100% suene casi igual y concentrando todo el rango suave por debajo del 15%.
- Solucion:
  - Implementar funcion publica `perceptual_volume_gain(slider: f32) -> f32`:
    - `slider <= 0.0` -> `0.0`
    - `slider >= 1.0` -> `1.0`
    - Rango dinamico de `-40 dB` a `0 dB`: `10_f32.powf(((slider - 1.0) * 40.0) / 20.0)`
    - Rampa suave lineal en el tramo `0.0..0.05` para llegar exactamente a silencio sin saltos bruscos.
  - Aplicar `perceptual_volume_gain` en el callback de salida `cpal` conservando el valor logico del slider (`0.0..=1.0`) en `Snapshot::volume` y `Preferences::volume`.
  - Agregar pruebas unitarias verificando monotonicidad, silencio en 0%, unidad en 100%, y atenuacion aproximada de -10 dB en 75%, -20 dB en 50% y -30 dB en 25%.

### 1.2 Normalizacion de Audio en Tiempo Real (`crates/yt-reflect-audio/src/normalize.rs`)
- Crear modulo `normalize.rs` con `LoudnessNormalizer`:
  - Filtro de ponderacion K (BS.1770: high-shelf +4 dB a ~1681 Hz y high-pass a ~38 Hz) parametrizado por frecuencia de muestreo.
  - Ventana movil de energia RMS momentanea/corta (~400 ms) con compuerta de silencio (-60 LUFS) para evitar amplificar ruido de fondo en pausas o inicios suaves.
  - Ganancia objetivo a `-14.0 LUFS` con limites seguros (`-12 dB` a `+9 dB`).
  - Envolvente suave de ataque rapido (para evitar picos repentinos) y liberacion lenta (para evitar efecto de bombeo).
  - Limitador suave de techo (`-1.0 dBTP` / `0.891` lineal) con bypass limpio al cambiar de pista o desactivar la opcion.
  - Integrar en el worker de `crates/yt-reflect-audio/src/lib.rs` mediante `Command::Normalization(bool)` y `Audio::set_normalization(&self, enabled: bool)`.
  - Resetear estado al cargar o buscar en una pista.
  - Pruebas unitarias verificando que una senal baja y una senal alta convergen hacia niveles consistentes sin saturar.

---

## Fase 2: Motor de Audio Espacial Dolby Atmos con JOCForge (`crates/yt-reflect-audio`)

### 2.1 Dependencia JOCForge
- Archivo: `crates/yt-reflect-audio/Cargo.toml`
- Agregar dependencia `jocforge-domain` desde el repositorio oficial `https://github.com/chyinan/JOCForge` (`default-features = false` para evitar dependencias innecesarias de paralelismo en el hilo de audio en tiempo real).

### 2.2 Procesador Espacial Atmos (`crates/yt-reflect-audio/src/atmos.rs`)
- Utilizar directamente la geometria de camas 7.1.2 de JOCForge (`jocforge_domain::spatial::bed_source_points::selected_bed_source_points()`) que define las 9 posiciones espaciales normalizadas `(x, y, z)` (L, R, C, Lss, Rss, Lrs, Rrs, Ltf, Rtf) mas canal LFE.
- Pipeline DSP en tiempo real por muestra/bloque:
  1. Descomposicion Mid/Side y separacion multibanda (LFE sub-grave < 90 Hz, presencia central vocal 250 Hz - 4 kHz, aire/altura > 4.5 kHz, ambiente lateral).
  2. Distribucion de senal hacia la matriz de 10 canales 7.1.2 (9 camas JOCForge + LFE) ponderada por las coordenadas `(x, y, z)` de `BedSourcePoint`.
  3. Proyeccion binaural HRTF ligera (ITD mediante lineas de retardo cortas, ILD dependiente de azimut `x`, filtrado de elevacion/pinna dependiente de `z` para los canales Top-Front `Ltf/Rtf`, y cola de difusion espacial sutil de 4 etapas all-pass) para auriculares y parlantes estereo.
  4. Compensacion automatica de sonoridad y limitador suave para evitar clipping al activar Atmos.
  5. Crossfade suave (~20 ms) entre senal seca (bypass) y procesada (Atmos) al activar/desactivar en vivo.
- Integrar en `crates/yt-reflect-audio/src/lib.rs` mediante `Command::DolbyAtmos(bool)` y `Audio::set_dolby_atmos(&self, enabled: bool)`.
- Pruebas unitarias verificando inicializacion con `jocforge-domain`, estabilidad numerica (sin NaN/Inf), respuesta espacial diferencial y bypass limpio.

### 2.3 Seleccion de Dispositivo de Salida de Audio
- Permitir listar dispositivos de salida disponibles via `cpal` (`yt_reflect_audio::list_output_devices() -> Vec<String>`) y seleccionar un dispositivo especifico (`Audio::set_output_device(&self, name: Option<String>)`) con respaldo automatico al dispositivo predeterminado del sistema si el elegido se desconecta.

---

## Fase 3: Integracion con Discord (`apps/yt-reflect-desktop`)

### 3.1 Discord Rich Presence (`apps/yt-reflect-desktop/src/discord.rs`)
- Cliente IPC nativo en Rust sin dependencias externas pesadas:
  - En Windows: conexion sobre named pipes `\\.\pipe\discord-ipc-0` hasta `discord-ipc-9`.
  - Protocolo binario oficial de Discord IPC (cabecera de 8 bytes: opcode u32 LE + longitud u32 LE + payload JSON).
  - Handshake (`opcode 0`) con Client ID de aplicacion Discord para YT-Reflect.
  - Envio de `SET_ACTIVITY` (`opcode 1`) con:
    - `type: 2` (Listening)
    - `details`: titulo de la cancion
    - `state`: artista y album
    - `timestamps`: `start` y `end` calculados desde la posicion y duracion reales cuando esta reproduciendo (omitidos en pausa)
    - `assets`: `large_image` con URL de portada del track y `large_text` con nombre del album / "YT-Reflect"
    - `buttons`: enlace directo "Listen on YouTube Music" (`https://music.youtube.com/watch?v=...`) cuando hay ID de video valido
  - Reconexion automatica con backoff si Discord se abre despues de YT-Reflect o se reinicia.
  - Limpieza inmediata de la actividad (`activity: null`) cuando se desactiva el toggle o al cerrar la aplicacion.

### 3.2 Proteccion de Musica en Transmisiones de Discord (`apps/yt-reflect-desktop/src/discord_stream.rs`)
- En Windows, hilo de monitoreo ligero (cada ~1.5 segundos, solo activo cuando la opcion esta habilitada):
  - Detecta si Discord (`Discord.exe`, `DiscordPTB.exe`, `DiscordCanary.exe`) tiene una transmision o pantalla compartida activa mediante inspeccion no invasiva de ventanas de captura/overlay de Go Live y sesiones de audio de Discord (sin inyeccion de procesos ni hooks invasivos).
  - Cuando detecta transmision activa y `discord_mute_on_stream` esta habilitado:
    - Silencia automaticamente la salida de audio de YT-Reflect (respetando el estado de silencio manual previo del usuario).
    - Al finalizar la transmision, restaura el audio automaticamente.
  - Adicionalmente, en la misma pestana de configuracion de Discord se incluye el selector de dispositivo de salida dedicado para usuarios que deseen enviar YT-Reflect a una salida virtual/secundaria excluida de Discord y seguir escuchando musica privadamente mientras transmiten.

---

## Fase 4: Controles en Segundo Plano en el System Tray (`apps/yt-reflect-desktop`)

### 4.1 Extension de `apps/yt-reflect-desktop/src/tray.rs`
- Ampliar `TrayAction`:
  - `Show`
  - `PlayPause`
  - `Next`
  - `Previous`
  - `Exit`
- Estado compartido `TrayStatus` (`playing: bool`, `title: String`, `artist: String`) actualizable desde `main.rs` mediante `SystemTray::update_status(...)`:
  - Actualiza dinamicamente el menu contextual al hacer clic derecho:
    - Encabezado informativo deshabilitado con la pista actual (si existe)
    - `"Pause"` o `"Play"` segun el estado actual
    - `"Next Track"`
    - `"Previous Track"`
    - Separador
    - `"Open Youtube Reflect"`
    - `"Exit"`
  - Actualiza el tooltip del icono en la bandeja (`Shell_NotifyIconW(NIM_MODIFY, ...)`) con el titulo y artista en reproduccion.
- Conectar las nuevas acciones en `apps/yt-reflect-desktop/src/main.rs` llamando a `self.activate(UiAction::TogglePlay)`, `self.activate(UiAction::Next)` y `self.activate(UiAction::Previous)` incluso con la ventana oculta en segundo plano.

---

## Fase 5: Preferencias e Interfaz de Usuario (`crates/yt-reflect-ui`, `apps/yt-reflect-desktop`)

### 5.1 Preferencias (`apps/yt-reflect-desktop/src/prefs.rs`)
- Agregar campos persistentes con valores por defecto seguros (`#[serde(default)]`):
  - `audio_normalization: bool` (default: `false`)
  - `dolby_atmos: bool` (default: `false`)
  - `audio_output_device: Option<String>` (default: `None` -> dispositivo predeterminado)
  - `discord_rpc_enabled: bool` (default: `false`)
  - `discord_mute_on_stream: bool` (default: `false`)
  - `discord_client_id: Option<String>` (default: `None` -> usa Client ID integrado)

### 5.2 UI de Configuracion (`crates/yt-reflect-ui/src/lib.rs`, `crates/yt-reflect-ui/src/ui.rs`)
- Agregar pestana `SettingsTab::Discord` ("Discord") en `SettingsTab::ALL`.
- En `SettingsTab::Equalizer` (Audio & Equalizer):
  - Toggle `Audio Normalization (-14 LUFS)` (`UiAction::ToggleAudioNormalization`)
  - Toggle `Dolby Atmos Spatial Engine (JOCForge)` (`UiAction::ToggleDolbyAtmos`)
  - Selector de dispositivo de salida de audio (`UiAction::SelectAudioOutputDevice`)
- En `SettingsTab::Discord`:
  - Tarjeta de estado de conexion de Discord Rich Presence (Connected / Disconnected / Disabled)
  - Toggle `Enable Discord Rich Presence` (`UiAction::ToggleDiscordRpc`)
  - Toggle `Mute music during Discord streams` (`UiAction::ToggleDiscordMuteOnStream`) con indicador de estado cuando una transmision esta activa
  - Acceso rapido al selector de dispositivo de salida para ruteo separado en transmisiones
- Mantener el estilo visual existente (sin emojis, sin gradientes de color nuevos, tipografia consistente).

---

## Fase 6: Verificacion, Version 1.1.0, Push y Despliegue

1. Actualizar version a `1.1.0`:
   - `Cargo.toml` (`version = "1.1.0"`)
   - `apps/yt-reflect-desktop/build.rs` (`ProductVersion = "1.1.0"`, `FileVersion = "1.1.0.0"`)
   - `crates/yt-reflect-ui/src/lib.rs` (`APP_VERSION = "1.1.0"`)
   - `README.md` (documentar todas las nuevas funcionalidades y arquitectura de modulos nuevos)
2. Ejecutar pruebas completas:
   - `cargo test --workspace`
   - Verificar que todos los tests existentes y nuevos pasen sin errores.
3. Compilar binario de produccion:
   - `cargo build --release -p yt-reflect-desktop`
4. Preparar artefacto de descarga:
   - Copiar `target/release/yt-reflect-desktop.exe` a `YT-Reflect-Windows-x64-1.1.0.exe` (fuera del commit de git o en carpeta temporal que se elimina tras subir la release).
5. Git commit, tag `v1.1.0` y push a `origin main` y `origin v1.1.0`.
6. Crear GitHub Release `v1.1.0` con `gh release create v1.1.0` adjuntando `YT-Reflect-Windows-x64-1.1.0.exe` y notas detalladas de la version.
