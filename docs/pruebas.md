# Pruebas

## Comprobaciones

En `src-tauri`:

```bash
cargo fmt --all --check
```

```bash
cargo clippy --workspace --all-targets -- -D warnings
```

```bash
cargo test --workspace
```

En la raíz:

```bash
npm run check
```

```bash
npm run build
```

## Qué está probado

Las pruebas no necesitan tarjeta de sonido y van en el mismo archivo que el código.
`testing.rs` tiene proyectos pequeños para reutilizar.

| Tema | Archivo |
| --- | --- |
| Ticks a muestras, sin deriva | `model/tempo.rs` |
| Golpes exactos, bucle, tamaño de bloque, chasquidos, metrónomo | `engine/sequencer.rs` |
| Repetición, corte de platillos, mezcla de sonidos, humanizar | `engine/drum_part.rs` |
| Notas en cualquier posición, clips divididos, voces | `engine/note_part.rs` |
| Afinación, notas falsas, principio y fin sin saltos | `instruments/synth.rs` |
| Piano: afinación, fuerzas, soltar sin saltos | `instruments/piano.rs` |
| Baterías reales: piezas, tomas distintas, fuerzas | `instruments/drum_kit.rs` |
| Guitarra: afinación, fuerzas, repeticiones distintas | `instruments/guitar.rs` |
| Posiciones de los acordes, rasgueos, cuerdas que siguen sonando | `engine/strum.rs` |
| Teclas y pedal en vivo | `engine/keys.rs` |
| Dónde queda lo que se toca | `studio/playing.rs` |
| Altura de una voz | `engine/pitch.rs` |
| Limpiar la voz: ruido, pausas, eses, volumen | `engine/cleaning.rs` |
| Afinar la voz: notas, vibrato, tonalidad | `engine/tuning.rs` |
| Cambiar la voz: tono, timbre, volumen, consonantes | `engine/voice.rs` |
| Coros: notas de cada uno, lados, consonantes | `engine/choir.rs` |
| Tempo, compás y tono de una grabación | `hearing/mod.rs` |
| Notas de una grabación | `hearing/notes.rs`, `studio/mod.rs` |
| Volumen, paneo, fundidos | `engine/mix.rs` |
| Eco y reverb sobre ediciones y bucles, final de la canción | `engine/sequencer.rs` |
| Cada efecto: lo que dice, y su dibujo | `effects/` |
| Exportar: que cada formato se lea y suene igual, pistas separadas | `files/export.rs` |
| Guardar, recuperar, abrir versiones anteriores | `files/session.rs` |
| Códigos de error y nombres que da la interfaz | `error.rs`, `model/edit/patterns.rs` |
| Que cada código tenga su frase | `src-tauri/tests/phrases.rs` |
| Varias tomas: elegir partes, uniones sin chasquidos | `model/edit/takes.rs` |
| Asistente: lo que escribe el modelo, sus errores y su lugar en la canción | `colibri-assistant/src/base.rs`, `tidy.rs` |
| Asistente: que un cambio toque solo lo pedido y diga lo que hizo | `colibri-assistant/src/change.rs` |
| Alineación de tomas | `studio/recording.rs` |

Todo lo nuevo que suene se prueba también con bloques de 64, 256 y 1024 muestras.

## Probar grabación sin micrófono

Un cable virtual de PipeWire (`pw-loopback`) conecta la salida con la entrada. Antes
de grabar, comprueba con `pw-link -l` que la app quedó conectada al cable y no al
micrófono real.

La alineación medida así varía entre 0 y unos 11 ms de una grabación a otra. Es
una medida del cable virtual, no de una tarjeta real.

## Probar el asistente

Las pruebas no usan internet. Para pedir una base de verdad, en `src-tauri` y con la clave
en `CLAVE`:

```bash
cargo run -p colibri-assistant --example componer -- xiaomi mimo-v2.6-flash quick "un bolero triste" bolero.mp3
```

Con la carpeta de un proyecto al final, pide un cambio a esa canción. El resultado va al MP3
y a un `.json`, para ver qué quedó distinto; el proyecto no se toca.

Muestra cada intento con sus errores: dicen qué explicar mejor en `prompts/` o qué
corregir en `tidy.rs`. Tiene un costo, en la cuenta de la clave.

## Lo que requiere a una persona

- Tocar: si se siente inmediato, y cuántas teclas a la vez admite el teclado.
- Exportar: elegir el archivo en la ventana del sistema y abrirlo en otro programa.
- Tempo y tono de canciones de verdad: `cargo run -p colibri-audio --example escuchar --
  cancion.mp3` dice lo que detecta, y en la app se oye con el metrónomo.
- Notas de un piano de verdad: compararlas de oído en su ventana.
- Cómo suena: baterías, piano, guitarra, sintetizador, efectos, metrónomo, chasquidos.
- Micrófono real, monitoreo y desconectarlo mientras se graba.
- Diálogos de archivos y arrastrar archivos a la ventana.
- Un panel en otra pantalla: llevarlo, y arrastrar faders, notas y pasos allí.
