# Guía para trabajar en Colibrí

Estudio de producción musical de escritorio: grabar con el micrófono y editar
audio por capas.

El código debe ser simple, legible y fácil de ampliar. Cada abstracción llega
cuando una función real la necesita.

## Stack

- Tauri 2, SvelteKit (Svelte 5, modo SPA), TypeScript, Tailwind CSS 4, npm.
- Audio en Rust: cpal (dispositivos), hound (WAV), rtrb (paso de muestras entre
  hilos), rubato (cambio de frecuencia), realfft (separar frecuencias),
  rten (la red que oye las notas), symphonia (importar MP3, FLAC, OGG, M4A, AIFF y WAV), mp3lame-encoder y flacenc
  (exportar MP3 y FLAC) y serde. Cada dependencia se agrega cuando una función la usa.
- Asistente en Rust: genai (modelos de varios proveedores) y keyring (llavero del
  sistema, donde van las claves).
- Iconos: solo Lucide. Fuentes incluidas: Outfit (títulos),
  Instrument Sans (texto) y Martian Mono (números).

## Estructura

- `docs/`: arquitectura, motor, modelo, interfaz y guías. **Lee
  [`docs/README.md`](docs/README.md) antes de una función nueva**; dice qué
  documento corresponde a cada tarea.
- `demos/`: canciones de ejemplo que la app crea con código (ver
  `demos/README.md`).
- `src/`: interfaz.
  - `lib/api.ts`: único archivo que llama a Rust.
  - `lib/i18n/`: todos los textos, en español e inglés.
  - `lib/studio.svelte.ts`: estado de la interfaz.
  - `lib/assistant.svelte.ts`: estado del asistente.
  - `lib/components/`: `ui`, `shell`, `transport`, `timeline`, `pattern`,
    `drums`, `piano`, `chords`, `melodic`, `synth`, `mixer`, `assistant` y
    `settings`.
- `src-tauri/`: comandos delgados, sin lógica de audio.
- `src-tauri/crates/colibri-assistant/`: pide música o cambios a un modelo y los
  convierte en ediciones. Es lo único que usa internet.
- `src-tauri/crates/colibri-audio/src/`: todo lo demás, sin depender de Tauri.
  - `model/`: qué es una canción, ediciones y deshacer.
  - `instruments/`: cómo suena cada instrumento.
  - `effects/`: cómo suena cada efecto.
  - `engine/`: mezcla, secuenciador, reproducción y micrófono.
  - `hearing/`: averiguar el tempo, los compases, el tono y las notas de una
    grabación.
  - `files/`: carpeta del proyecto, migraciones, importar y exportar.
  - `studio/`: lo que la app puede hacer; une todo lo anterior.

## Comandos

- App: `npm run tauri dev`
- En `src-tauri`: `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace`
- En la raíz: `npm run check`, `npm run build`

## Reglas

Audio:

- Todo el audio vive en Rust. Nada de getUserMedia ni Web Audio.
- En el callback de audio no se reserva memoria, no se usan mutex, no se toca
  el disco y no se escriben logs. La grabación pasa por rtrb a otro hilo.
- Muestras internas en `f32`. El audio se mide en muestras enteras y la música en
  ticks (960 por negra). Solo `Clock` convierte entre las dos; los segundos
  existen para mostrarlos.
- El ritmo lo decide Rust, muestra a muestra. Nunca un temporizador ni la interfaz.
- El resultado no depende del tamaño del bloque, y ningún corte produce chasquidos.
- Se usa la configuración que soporte el dispositivo, sin asumir frecuencia ni
  número de canales.

Modelo:

- Edición no destructiva: solo cambia el clip, nunca el WAV original.
- Toda edición se puede deshacer y rehacer.
- Si cambia `project.json`, sube su versión, migra los anteriores y agrega una
  prueba (ver `docs/modelo.md`).

Asistente:

- La nube se usa solo aquí, con la clave del usuario y si lo encendió.
- Se envía lo que el usuario escribe y datos de la canción (tempo, compás, tono). Al pedir
  un cambio, también las notas, los nombres y los ajustes de las pistas. Nunca sus
  grabaciones.
- Las claves viven en el llavero del sistema. No van a archivos, al proyecto, a los
  mensajes de error ni de vuelta a la interfaz.
- El modelo no toca el proyecto: lo que escribe se comprueba y espera a que el usuario lo
  agregue. Se deshace en un paso.

Código:

- Los textos para el usuario viven en `src/lib/i18n/`, en español y en inglés; ninguno
  se escribe en un componente ni en Rust. Código y comentarios en inglés.
- Errores con `Result`: Rust manda un código y la interfaz pone una frase clara. Sin `unwrap()` fuera de las pruebas.
- Los colores salen de `tokens.css`, con un valor para cada tema. Violeta es
  acción, magenta es selección y rojo es grabar o saturación, nada más (la
  ilustración es la excepción).
- Un cambio que contradiga `docs/` lo actualiza en el mismo commit.
- No hacer commit ni push sin aprobación.

Fuera de alcance por ahora: plugins, MIDI, SoundFont, automatización,
cuentas, y la nube para algo que no sea el asistente.

## Identidad

- Un colibrí de plumas de colores sobre una noche violeta, dentro de un anillo
  que va del azul violeta al magenta. El tema claro es el mismo violeta, de día.
- `src/lib/assets/colibri-illustration.svg`: bienvenida y README.
- `src/lib/assets/colibri-mark.svg`: versión simple para tamaños pequeños
  (`static/favicon.svg` es una copia).
- `src-tauri/icons/icon.svg`: icono de la app. Al cambiarlo se regeneran los
  demás con `npx tauri icon src-tauri/icons/icon.svg -o <carpeta temporal>` y
  se copian solo los que ya están en `icons/`.
- Los colores de las pistas son los de las plumas. Ninguno se acerca al rojo,
  al magenta ni al violeta, porque esos tres ya significan algo.
