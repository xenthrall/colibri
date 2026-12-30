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

1. Campo en `Settings` (`settings.rs`) con su valor por defecto y, si es un número,
   sus límites en `cleaned`. No hace falta migrar: lo que falte usa ese valor.
2. Tipo en `types.ts` y nombres de sus opciones en `t.settings` (`src/lib/i18n/`).
3. Una fila (`SettingRow`) en su sección de `components/settings/`. Una sección nueva es
   un componente y una línea en `SettingsDialog`, y llega con su primera preferencia.

No se deshace ni va en el proyecto.

## Un texto, un error o un idioma

- **Texto**: la misma clave en `src/lib/i18n/es.ts` y en `en.ts`.
- **Error o aviso**: variante en `Error` o `Notice` (`error.rs`), sin frases; su frase en
  `problems` o `notices` de cada idioma. Si lleva datos, también en `types.ts` y
  `problems.ts`.
- **Idioma**: un archivo como `en.ts`, su lugar en `i18n/index.svelte.ts`, una variante
  en `Language` (`settings.rs` y `types.ts`) y su opción en `GeneralSettings`.

## Un proveedor del asistente

Variante en `Provider` (`settings.rs` y `types.ts`), sus modelos y cómo conectarse en
`provider.rs`, y su nombre, su nota y dónde se crea la clave en `t.assistant`.

## Un sonido de batería

1. Variante en `DrumSound`, con su nota General MIDI y qué corta (`cuts`).
2. Síntesis en `instruments/drums.rs`.
3. Grabaciones en `assets/drums/`, si las baterías reales lo tienen. Sin ellas suena el
   electrónico.
4. Fila en `src/lib/drums.ts`, nombre en `t.drums.sounds` y tipo en `types.ts`.

Los proyectos anteriores lo reciben con los ajustes por defecto.

## Un sonido del sintetizador

Variante en `SynthPreset` con sus ajustes (`model/synth.rs`), tipo en `types.ts` y
nombre en `src/lib/melodic.ts`.

## Un instrumento

1. Ajustes: variante en `Instrument` (`model/instrument.rs`).
2. Sonido: archivo en `instruments/`. Lo que ocupe memoria (muestras, tablas) se
   comparte desde `SoundBank`.
3. Notas a sonido: variante en `Part` (`engine/mix.rs`), con un archivo como
   `drum_part.rs` o `note_part.rs`. Debe poder calcular cualquier posición y
   respetar `Span`.
4. Edición para crear la pista, y su editor en una carpeta de componentes.
5. Las pruebas de `note_part.rs` y `sequencer.rs` sirven de modelo.

Si toca melodías es más corto: variante en `Melodic` y `Tone`
(`instruments/melodic.rs`) y sus ajustes en `components/melodic/`. Si son grabaciones,
`guitar.rs` sirve de modelo. El piano roll y «Tocar» le sirven tal como están.

## Un efecto

1. Ajustes en `model/effects.rs`, con valor por defecto que no cambie el sonido y
   `limited()`. Cambia el formato: hace falta una migración.
2. Sonido: archivo en `effects/`, con lo calculado por un lado y su `Memory` por
   otro. `Memory` debe poder copiarse: así se cambia de ajustes sin chasquidos.
3. Su lugar en `engine/desk.rs`. Si deja una cola, súmala en `Desk::tail`.
4. Ediciones, y sus controles en `components/mixer/`.
5. Pruebas: que hace lo que dice (`effects/mod.rs` tiene tonos, ruido y
   `assert_any_block`) y que moverlo no produce chasquidos (`sequencer.rs`).

## Lista final

- Se deshace, se rehace, se guarda, se abre y se exporta.
- Funciona mientras suena y se comporta bien mientras se graba.
- Se puede usar con teclado.
- Si cambió el formato, hay migración y prueba.
- Las comprobaciones de [Pruebas](pruebas.md) pasan.
- Estos documentos siguen siendo ciertos.
