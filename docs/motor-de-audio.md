# Motor de audio

```text
Project ──> Mix ──> Plan ──> Sequencer ──> Player ──> parlantes
             └────> exportar
```

- **`Mix`** (`engine/mix.rs`): copia congelada de lo que debe sonar. Volumen,
  paneo, silencio y fundidos se aplican aquí y en ningún otro lado, por eso lo que
  se exporta es lo que se oye.
- **`Plan`** (`engine/sequencer.rs`): la mezcla más lo que solo existe al
  reproducir: metrónomo y bucle. El metrónomo no puede exportarse porque no está
  en `Mix`.
- **`Sequencer`**: decide qué parte de la canción va en cada bloque.
- **`Player`** (`engine/player.rs`): lleva los bloques a la tarjeta de sonido.

Hasta `Sequencer` todo es cálculo puro y se prueba sin tarjeta de sonido.

## La regla principal

**El sonido depende solo de la posición, no del tamaño del bloque.** Cada parte
recibe `(position, span, out)` y calcula esas muestras sin recordar nada del bloque
anterior. De ahí salen gratis los golpes exactos a la muestra, empezar en
cualquier lugar y el mismo resultado con bloques de 64 o de 1024.

Un instrumento o efecto con memoria (un filtro, una reverberación) no cumple esto
por sí solo. Cuando llegue el primero, su estado va en el `Sequencer` y hay que
decidir qué pasa al saltar y al repetir el bucle.

## Reglas del callback

Los closures de `build_output_stream` y `build_input_stream` no reservan memoria,
no usan mutex, no tocan el disco y no escriben logs. Solo copian entre una cola
`rtrb` y el dispositivo, y leen o escriben atómicos. El ritmo nunca depende de un
temporizador ni de la interfaz.

## Cambios mientras suena

Cada edición manda un `Plan` completo por una cola sin bloqueos. El hilo de mezcla
usa el más reciente. Se oye en unos 0,12 s, que es lo que hay en la cola de
audio. Si cambió el tempo, la posición se conserva en ticks.

## Sin chasquidos

Todo corte lleva una rampa corta:

| Momento | Dónde |
| --- | --- |
| Editar mientras suena: el plan viejo sale y el nuevo entra | `Sequencer::update` |
| El bucle vuelve al inicio: la cola sale, el golpe nuevo entra entero | `return_to_loop_start` |
| Empezar en medio de una grabación | `Span::since` en `mix.rs` |
| Un platillo corta a otro, o un golpe a sí mismo | `engine/drum_part.rs` |
| Detener: rampa en el callback, y se espera a que se oiga | `player.rs` |

`Span` dice qué parte de la canción puede sonar: `since` es donde empezó la vuelta
y `until` donde nada nuevo comienza. Es lo que evita perder o duplicar un golpe en
el borde del bucle.

## Posición del cursor

La tarjeta suena más tarde de lo que se calcula. `Player::position` cuenta lo que
ya se oyó y usa la lista de saltos (`Jump`) para saber a qué punto de la canción
corresponde. El mutex de esa lista está entre el hilo de mezcla y la interfaz; el
callback no lo toca.

## Grabar

El micrófono se abre al armar la pista. La toma se alinea sola comparando cuándo se
oyó la posición inicial con cuándo entró la primera muestra (`align` en
`studio/recording.rs`). El sobrante queda escondido en el clip, no se borra. La
cuenta de entrada dura un compás y al grabar se ignora el bucle.

## Batería

`instruments/drums.rs` genera cada sonido una vez, al abrir el proyecto y a su
frecuencia. `engine/drum_part.rs` decide cuándo suena, con qué volumen y qué lo
corta. El swing atrasa la segunda semicorchea de cada corchea; en 100 % queda como
tresillo.
