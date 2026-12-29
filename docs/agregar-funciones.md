# Cómo agregar cosas

Antes de crear un trait, una carpeta o un sistema, busca la segunda función que lo
necesita. Un `enum` con `match` basta hasta entonces, y el compilador señala todos
los lugares que faltan.

## Una edición

1. Variante en `Edit` y su `match` en `model/edit/mod.rs`. Si hace más que
   asignar un campo, el trabajo va en el archivo del tema.
2. ¿Viene de un deslizador? Agrégala a `merge_key`. ¿Es segura al grabar? A
   `allowed_while_recording`.
3. Tipo en `src/lib/types.ts` y llamada con `studio.edit(…)`.
4. Prueba: aplicar, comprobar y un caso inválido.

No hace falta un comando nuevo: todas pasan por `edit`.

## Un comando

Solo si no es una edición (transporte, archivos, dispositivos): método en
`Studio`, función delgada en `commands.rs`, registro en `src-tauri/src/lib.rs` y
función en `api.ts`.

## Una preferencia de la app

Campo en `Settings` con su valor por defecto, límites en su validación y el tipo
en `types.ts`. No se deshace ni va en el proyecto.

## Un sonido de batería

1. Variante en `DrumSound`, con su nota General MIDI y qué corta (`cuts`).
2. Síntesis en `instruments/drums.rs`.
3. Fila en `src/lib/drums.ts` y tipo en `types.ts`.

Los proyectos anteriores lo reciben con los ajustes por defecto.

## Un sonido del sintetizador

Variante en `SynthPreset` con sus ajustes (`model/synth.rs`), tipo en `types.ts` y
nombre en `src/lib/synth.ts`.

## Un instrumento

1. Ajustes: variante en `Instrument` (`model/instrument.rs`).
2. Sonido: archivo en `instruments/`. Lo que ocupe memoria (muestras, tablas) se
   comparte desde `SoundBank`.
3. Notas a sonido: variante en `Part` (`engine/mix.rs`), con un archivo como
   `drum_part.rs` o `note_part.rs`. Debe poder calcular cualquier posición y
   respetar `Span`.
4. Edición para crear la pista, y su editor en una carpeta de componentes.
5. Las pruebas de `note_part.rs` y `sequencer.rs` sirven de modelo.

Los patrones ya guardan altura, duración e intensidad: un piano roll puede editar
los mismos `Pattern`.

## Efectos

Todavía no hay. Cuando llegue el primero:

- Sus ajustes van en `Track` como lista ordenada, y se cambian con ediciones.
- Se aplican por pista en `Mix`, así se oyen y se exportan igual. Hoy cada pista
  suma directo a la salida: hará falta un búfer por pista.
- Los que tienen memoria rompen la regla principal del motor. Lee
  [Motor de audio](motor-de-audio.md) antes de empezar.

## Lista final

- Se deshace, se rehace, se guarda, se abre y se exporta.
- Funciona mientras suena y se comporta bien mientras se graba.
- Se puede usar con teclado.
- Si cambió el formato, hay migración y prueba.
- Las comprobaciones de [Pruebas](pruebas.md) pasan.
- Estos documentos siguen siendo ciertos.
