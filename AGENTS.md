# Guía para trabajar en Colibrí

Estudio de producción musical de escritorio: grabar con el micrófono y editar
audio por capas.

El código debe ser simple, legible y fácil de ampliar. Cada abstracción llega
cuando una función real la necesita.

## Stack

- Tauri 2, SvelteKit (Svelte 5, modo SPA), TypeScript, Tailwind CSS 4, npm.
- Audio en Rust: cpal (dispositivos), hound (WAV), rtrb (paso de muestras entre
  hilos), rubato (cambio de frecuencia), symphonia (importar MP3, FLAC, OGG,
  M4A, AIFF y WAV) y serde. Cada dependencia se agrega cuando una función la usa.
- Iconos: solo Lucide. Fuentes incluidas: Outfit (títulos),
  Instrument Sans (texto) y Martian Mono (números).

## Estructura

- `src/`: interfaz.
  - `lib/api.ts`: único archivo que llama a Rust.
  - `lib/studio.svelte.ts`: estado de la interfaz.
  - `lib/dragging.ts`: cómo se ve un clip mientras se arrastra.
  - `lib/shortcuts.ts`: atajos de teclado.
  - `lib/time.ts`: conversión de muestras a texto y cuadrícula.
  - `lib/styles/tokens.css`: colores, espacios, radios y tipografía.
- `src-tauri/`: comandos delgados, sin lógica de audio.
- `src-tauri/crates/colibri-audio/`: motor y modelo, sin depender de Tauri.
  - `studio.rs`: lo que la app puede hacer; une todo lo demás.
  - `project.rs`, `edit.rs`, `history.rs`: modelo, ediciones y deshacer.
  - `session.rs`: carpeta del proyecto, autoguardado, recuperación e importar.
  - `mix.rs`, `export.rs`: la mezcla, igual para escuchar y para exportar.
  - `player.rs`, `input.rs`, `devices.rs`: salida, micrófono y dispositivos.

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
- Muestras internas en `f32`. Posiciones y duraciones en muestras enteras; los
  segundos solo existen para mostrarlos.
- Se usa la configuración que soporte el dispositivo, sin asumir frecuencia ni
  número de canales.

Modelo:

- Edición no destructiva: solo cambia el clip, nunca el WAV original.
- Toda edición se puede deshacer y rehacer.

Código:

- Textos para el usuario en español; código y comentarios en inglés.
- Errores con `Result` y mensajes claros. Sin `unwrap()` fuera de las pruebas.
- Los colores salen de `tokens.css`. Violeta es acción, magenta es selección y
  rojo es grabar o saturación, nada más (la ilustración es la excepción).
- No hacer commit ni push sin aprobación.

Fuera de alcance por ahora: plugins, MIDI, piano roll, efectos, afinación, nube, cuentas.

## Identidad

- Un colibrí de plumas de colores sobre una noche violeta, dentro de un anillo
  que va del azul violeta al magenta.
- `src/lib/assets/colibri-illustration.svg`: bienvenida y README.
- `src/lib/assets/colibri-mark.svg`: versión simple para tamaños pequeños
  (`static/favicon.svg` es una copia).
- `src-tauri/icons/icon.svg`: icono de la app. Al cambiarlo se regeneran los
  demás con `npx tauri icon src-tauri/icons/icon.svg -o <carpeta temporal>` y
  se copian solo los que ya están en `icons/`.
- Los colores de las pistas son los de las plumas. Ninguno se acerca al rojo,
  al magenta ni al violeta, porque esos tres ya significan algo.

## Decisiones

- **Rust es la fuente de verdad.** La interfaz pide el proyecto y lo muestra;
  no guarda su propia copia editable.
- **Picos por niveles.** `peaks.rs` resume la onda cada 64, 256, 1024 y 4096
  muestras. Cada nivel sale del anterior. Viajan como bytes (`i16` mín, máx),
  no como JSON. Los niveles están repetidos en `src/lib/peaks.ts`.
- **Solo se dibuja lo visible.** El canvas de un clip nunca mide más que la
  pantalla y un margen, aunque el clip dure una hora.
- **Los colores de pista se guardan por nombre**, y la interfaz decide el tono.
- **Cuadrícula en segundos.** No hay tempo ni compases en el alcance.
- **Fundidos lineales.** La onda dibujada ya los refleja. Al dividir un clip en
  medio de un fundido, `skipped` guarda la parte que quedó en el otro lado, para
  que suene idéntico.
- **Los clips que se cruzan se suman.** Los cortos se dibujan encima.
- **El paneo solo baja el lado contrario**; en el centro no cambia el volumen.
- **Deshacer guarda copias del proyecto**, que son pequeñas porque el audio va
  aparte. Los movimientos seguidos de un control cuentan como uno.
- **El audio se carga en memoria** a la frecuencia del proyecto. Los archivos de
  `audio/` conservan la suya.
- **La pista armada no es parte del proyecto**: no se guarda ni se deshace, y al
  abrir un proyecto el micrófono sigue apagado. Se arma una sola a la vez.
- **Las tomas se alinean solas** con las marcas de tiempo de los dispositivos
  (`align` en `studio.rs`). La corrección manual se suma a eso.
- **Nada de lo grabado se borra**: el sobrante del inicio queda escondido en el
  clip.

## Carpeta de un proyecto

- `project.json`: lo guardado por el usuario, con número de versión.
- `audio/`: grabaciones y copias de lo importado.
- `autosave.json`: solo existe si hay cambios sin guardar.
- `recording.json`: solo existe mientras se graba. Permite recuperar la toma si
  la app se cierra de golpe.

## Probar el audio

Las pruebas no necesitan tarjeta de sonido. Para probar grabación sin abrir el
micrófono sirve un cable virtual de PipeWire (`pw-loopback`), comprobando con
`pw-link -l` que la app quedó conectada a él antes de grabar.
- **`colibri-audio` se compila con optimización también en desarrollo**, porque
  el audio sin optimizar es demasiado lento.
- **Movimiento reducido quita las transiciones** en lugar de acortarlas: una
  duración corta sobre `*` termina animando `width` y `left`.
