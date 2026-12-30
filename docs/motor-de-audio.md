# Motor de audio

```text
Project ──> Mix ──> Plan ──> Sequencer ──> Player ──> parlantes
                                 └───────> exportar
```

- **`Mix`** (`engine/mix.rs`): copia congelada de lo que debe sonar: qué toca cada
  pista y sus ajustes de mezcla.
- **`Desk`** (`engine/desk.rs`): la consola. Pasa cada pista por sus efectos, su
  volumen y su paneo, y reparte al eco y a la reverb.
- **`Plan`** (`engine/sequencer.rs`): la mezcla más lo que solo existe al
  reproducir: metrónomo y bucle.
- **`Sequencer`**: decide qué parte de la canción va en cada bloque y aplica el
  limitador. Es el último paso, para escuchar y para exportar: el archivo es
  idéntico a oír la canción desde el inicio.
- **`Player`** (`engine/player.rs`): lleva los bloques a la tarjeta de sonido.

Hasta `Sequencer` todo es cálculo puro y se prueba sin tarjeta de sonido.

## Las dos mitades

**El resultado nunca depende del tamaño del bloque.** Eso vale para todo. Pero hay
dos clases de sonido:

| | Fuentes | Consola |
| --- | --- | --- |
| Qué es | Clips, golpes, notas | Efectos, volumen, eco, reverb, limitador |
| De qué depende | Solo de la posición en la canción | De lo que ya pasó por ella |
| Al repetir el bucle | Saltan al inicio | Siguen, sin enterarse |
| Al empezar en otro lugar | Se calculan ahí mismo | Empiezan limpias |

Las fuentes reciben `(position, span, out)` y calculan esas muestras sin recordar
nada. De ahí salen gratis los golpes exactos y empezar en cualquier lugar.

Una nota del sintetizador sí tiene memoria: un filtro recuerda lo anterior. Su
estado va aparte, en `Voices` (`engine/note_part.rs`), y es solo un atajo:

- Si el bloque continúa donde quedó la nota, usa su voz.
- Si no (salto, bucle, cambio de sonido), la nota empieza de cero y se adelanta en
  silencio hasta su sitio. El resultado es idéntico, muestra a muestra.

Adelantar una nota de 10 s tarda menos de 30 ms.

Un `Head` es un punto de lectura de las fuentes. Normalmente hay uno; cuando el
bucle vuelve, el que termina se apaga con el suyo mientras el nuevo ya suena. Los
dos se suman **antes** de los efectos.

## Efectos

Cada uno, en `effects/`, tiene dos partes: lo que se calcula una vez desde los
ajustes y su `Memory`, lo que recuerda. El orden es fijo: ecualizador, compresor,
volumen y paneo, y de ahí a la mezcla, al eco y a la reverb.

- **Ecualizador**: filtros de segundo orden. `curve` calcula el dibujo de la
  interfaz con los mismos filtros que suenan.
- **Compresor**: `amount` baja el umbral y devuelve parte del volumen perdido. Los
  dos lados se mueven juntos.
- **Eco**: el tiempo está en ticks y sigue al tempo.
- **Reverb**: ocho retardos que se alimentan entre sí. El lugar decide su tamaño.
- **Limitador**: oye 3 ms antes y baja el volumen con una rampa. Lo que no llega al
  máximo sale intacto, bit a bit.

El limitador atrasaría todo esos 3 ms. Por eso el `Sequencer` lee por adelantado al
crearse, y la primera muestra que sale ya es la primera de la canción: grabar sigue
alineado. Las posiciones de los saltos se cuentan al leer, no al salir. El
metrónomo no pasa por el limitador, pero espera lo mismo.

La canción termina cuando se apagan el eco y la reverb: `Desk::tail` calcula cuánto
tardan y `Mix::length` lo incluye.

## Reglas del callback

Los closures de `build_output_stream` y `build_input_stream` no reservan memoria,
no usan mutex, no tocan el disco y no escriben logs. Solo copian entre una cola
`rtrb` y el dispositivo, y leen o escriben atómicos. El ritmo nunca depende de un
temporizador ni de la interfaz.

## Cambios mientras suena

Cada edición manda un `Plan` completo por una cola sin bloqueos. El hilo de mezcla
usa el más reciente. Se oye en unos 0,12 s, que es lo que hay en la cola de
audio. Si cambió el tempo, la posición se conserva en ticks.

El `Sequencer` guarda cada plan con todo lo que recuerda (`Performance`). El nuevo
empieza con una copia de la memoria del anterior, así el eco no se corta, y durante
5 ms suenan los dos mientras uno da paso al otro. Vale para cualquier ajuste: un
efecto nuevo no necesita suavizar sus controles.

## Sin chasquidos

Todo corte lleva una rampa corta:

| Momento | Dónde |
| --- | --- |
| Editar mientras suena: el plan viejo da paso al nuevo | `Sequencer::update` |
| El bucle vuelve al inicio: la cola sale, el golpe nuevo entra entero | `return_to_loop_start` |
| Empezar en medio de una grabación o de una nota | `Span::since` en `mix.rs` y `note_part.rs` |
| Un platillo corta a otro, o un golpe a sí mismo | `engine/drum_part.rs` |
| Detener: rampa en el callback, y se espera a que se oiga | `player.rs` |

`Span` dice qué parte de la canción puede sonar: `since` es donde empezó la vuelta
y `until` donde nada nuevo comienza. Es lo que evita perder o duplicar un golpe en
el borde del bucle.

## Cursor y medidores

La tarjeta suena más tarde de lo que se calcula. `Player::position` cuenta lo que
ya se oyó y usa la lista de saltos (`Jump`) para saber a qué punto de la canción
corresponde. Los niveles de cada bloque esperan igual (`take_levels`), así los
medidores muestran lo que se oye. El mutex de esas listas está entre el hilo de mezcla y la interfaz; el
callback no lo toca.

## Grabar

El micrófono se abre al armar la pista. La toma se alinea sola comparando cuándo se
oyó la posición inicial con cuándo entró la primera muestra (`align` en
`studio/recording.rs`). El sobrante queda escondido en el clip, no se borra. La
cuenta de entrada dura un compás y al grabar se ignora el bucle. La pista que se graba
calla desde donde empieza la toma, para no oír la anterior debajo.

## Limpiar la voz

Una pista de audio puede sonar más limpia (`Cleaning`, en `model/cleaning.rs`). El WAV no
cambia: se limpia al mezclar, en `engine/cleaning.rs`, antes de cambiar la voz.

- **Ruido.** Los momentos más callados de la grabación enseñan cómo suena el cuarto. Se
  resta frecuencia por frecuencia, también debajo de la voz. Si no hay silencios al menos
  12 dB por debajo de la voz, no se aprende nada y no se quita nada.
- **Pausas.** Lo que queda 24 dB por debajo de la voz se baja. Abre un poco antes de cada
  frase y cierra un poco después, para no cortarla.
- **Eses.** Solo baja la banda aguda, y solo cuando sobresale.
- **Emparejar.** Acerca cada frase al volumen usual de la toma, 9 dB como máximo.
- `Listened` hace lo lento una sola vez por grabación: guarda la toma sin ruido y su banda
  aguda, así que ocupa dos veces más memoria. Queda en su `Source`.
- `CleanVoice` decide cuánto se oye de cada cosa con cada edición, en un instante. Cada
  muestra se calcula sola, como en el cambio de voz.
- La forma de onda de la línea de tiempo sigue mostrando la grabación original.

## Afinar la voz

Una pista de audio puede ir a las notas de la canción (`Tuning`, en `model/tuning.rs`). El
WAV no cambia: `engine/tuning.rs` decide cuánto mover y `engine/voice.rs` mueve la voz, con
los mismos granos que el cambio de voz.

- Usa la altura que mide `engine/pitch.rs`, una vez por grabación.
- `notes` reparte cada frase en notas de `Project.key`: las más cercanas que cambien menos
  veces. Así el vibrato es una sola nota. Sin tonalidad vale cualquier semitono.
- `amount` dice qué tan cerca queda de la nota. `quickness` dice qué tan rápido llega:
  despacio corrige el promedio y conserva el vibrato; al máximo la deja quieta.
- Si la voz también cambia de tono, primero se decide qué nota cantó y después se busca la
  nota de la canción más cercana a la nueva altura. Por eso +9 semitonos queda afinado,
  pero no siempre a la misma distancia.
- `Singing` es lo que se dibuja sobre el clip: la línea cantada y sus notas.

## Cambiar la voz

Una pista de audio puede sonar con otra voz (`VoiceChange`, en `model/voice.rs`). El WAV
no cambia: la voz nueva se calcula al mezclar, en `engine/voice.rs`.

- Una voz es una fila de pulsos que resuenan en la boca. La grabación se corta en granos,
  uno por pulso. Juntarlos sube el tono; leer cada uno más rápido sube el timbre. Por eso
  se pueden cambiar por separado (método PSOLA).
- `Analysis` encuentra los pulsos con la altura que mide `engine/pitch.rs`. Es lo único
  lento: se hace una vez por grabación, en varios núcleos, y queda en su `Source`.
- `ChangedVoice` coloca los granos con cada edición, en un instante. Cada muestra se
  calcula sola, así que es una fuente como las demás: no depende del bloque ni recuerda.
- Las consonantes no tienen altura: conservan su tono y solo cambian de timbre.
- `Studio::voice_work` dice qué preparar antes de editar, para que la interfaz no espere.
  También sirve para la limpieza.
- Espera una sola voz. Con música o ruido alto de fondo, el resultado se ensucia.
- Mientras se graba, el monitoreo sigue siendo la voz original.

## Coros

Una pista de audio puede tener coros (`Choir`, en `model/choir.rs`). Salen de la misma
grabación: `engine/choir.rs` la canta otra vez con los granos del cambio de voz, y se
suman a la voz principal antes de los efectos de la pista.

- **Dobles**: dos, uno a cada lado. Repiten la voz principal, ya afinada y cambiada.
- **Terceras**: `Key::third` sube o baja dos notas de la escala, así que son de 3 o 4
  semitonos según la nota. Las escalas de cinco notas y el blues usan la de siete de la que
  salen. Sin tonalidad nadie las canta: adivinar sonaría mal.
- **Octava abajo**: la misma nota, 12 semitonos menos.
- Cada cantante llega entre 8 y 35 ms tarde, se desafina un poco y tiene otro timbre. Ese
  vaivén (`wander`) depende del lugar, no del azar: la canción siempre suena igual.
- Un retraso que cambia rápido también desafina. Por eso cambia muy despacio (`PATIENCE`).
- Las consonantes se bajan: varias eses a destiempo ensucian.
- Una tercera sigue la escala, no los acordes. En algún acorde puede chocar.

## Batería

`instruments/drums.rs` genera cada sonido una vez, al abrir el proyecto y a su
frecuencia. `engine/drum_part.rs` decide cuándo suena, con qué volumen y qué lo
corta. El swing atrasa la segunda semicorchea de cada corchea; en 100 % queda como
tresillo.

## Sintetizador

`model/synth.rs` tiene los ajustes y los sonidos de fábrica; `instruments/synth.rs`,
cómo suena una nota: dos osciladores, filtro, vocal, volumen y saturación. `engine/note_part.rs` decide
cuándo empieza y se suelta cada una.

- `Tone` es lo que no cambia durante la nota y `Voice`, lo que recuerda.
- Envolventes y filtro se calculan cada 8 muestras contadas desde el inicio de la
  nota, nunca desde el inicio del bloque.
- Las esquinas de las ondas se redondean y la modulación se limita según la nota,
  para que los agudos no traigan notas falsas.
- `Tone::bend` es la altura en cada instante: golpe, deslizamiento y vibrato.
- El deslizamiento lo prepara `glide` (`note_part.rs`): si una nota toca a la
  siguiente, termina ahí y la otra sale desde su altura (`Tone::coming_from`).
- Una vocal son tres resonancias fijas, como las de una boca. No imita a nadie.

## Baterías reales

`DrumKit.preset` elige entre la electrónica y tres baterías grabadas: acústica, rock y
jazz (`assets/drums/`, con la licencia de cada una en su `LEEME.md`). Como las guitarras,
son archivos junto al programa y `drum_kit::prepare` lee solo la pedida.

- La fuerza elige la grabación: un golpe suave es otro golpe, no el mismo más bajo.
- Los golpes seguidos usan tomas distintas. Se cuentan desde el inicio de la canción, o
  del ciclo si se repite un patrón, así que no dependen de dónde se empiece.
- Un tambor real no se calla al golpearlo otra vez: los golpes se suman. Solo el platillo
  cerrado corta al abierto, en 30 ms.
- `DrumKit.humanize`, también en la electrónica, retrasa cada golpe hasta 12 ms y cambia
  su fuerza hasta un 25 %. Nunca lo adelanta: el primero de una canción o de un bucle se
  perdería. El azar sale del lugar del golpe (`chance`), así que siempre suena igual.
- Lo que una batería no tiene, como las palmas, o cuyos archivos faltan, suena como la
  electrónica.

## Piano

Son grabaciones de un piano de cola: una cada tres semitonos, con cuatro fuerzas
(`assets/piano/`, con su licencia). Van dentro del programa.

- `piano::prepare` las decodifica todas, una sola vez. Toma un momento y unos
  200 MB, así que se llama al abrir un proyecto con piano o al agregar uno, nunca al
  mezclar.
- La fuerza de la nota elige la grabación. Las alturas que no se grabaron usan la más
  cercana, un poco más rápida o más lenta.
- `Recording` (`instruments/recording.rs`) guarda cada nota grabada y la lee en
  cualquier punto. La usan el piano, la guitarra y las baterías reales. `Set::read` lee
  los archivos de las dos últimas.
- `Melodic` (`instruments/melodic.rs`) reúne los instrumentos que tocan notas. Quien
  mezcla no pregunta cuál es.

## Guitarra

Tres guitarras grabadas: acero, nailon y jazz (`assets/guitars/`, con la licencia de
cada una en su `LEEME.md`). No van dentro del programa: son archivos junto a él.

- `src-tauri` dice dónde están con `recording::set_folder`. Sin eso, como en las pruebas,
  se usan las del código fuente.
- `guitar::prepare` lee solo la guitarra pedida. Si falta, el proyecto se abre igual, con
  un aviso, y esa pista queda en silencio.
- Ninguna cuerda suena dos veces igual: `Tone::taken` elige otra toma cada vez que se
  repite una nota. La de jazz tiene varias; en las otras, las notas vecinas prestan la
  suya, más rápida o más lenta.
- En una canción las repeticiones se cuentan desde el inicio (`note_part.rs`), así que una
  nota suena igual se empiece donde se empiece. En vivo las cuenta `Keys`.
- La fuerza elige la grabación si hay varias, y además aclara u opaca el sonido.

## Acordes y rasgueos

`engine/strum.rs` convierte un patrón de acordes en notas sueltas (`Pluck`), y
`note_part.rs` las trata como las de una melodía. Por eso cualquier instrumento
melódico puede tocarlos.

- `voicing` elige la posición de los dedos: entre las formas que aprende todo el mundo
  (`SHAPES`), la que queda más cerca del clavijero. Una prueba revisa las notas de todos
  los acordes con todas las cejillas.
- Hacia abajo suenan todas las cuerdas, una cada 10 ms; hacia arriba, solo cuatro, más
  rápido y más suave.
- Una cuerda suena hasta que se vuelve a tocar, se apaga o cambia el acorde.
- La fuerza depende del lugar en el compás, con una irregularidad de hasta un 6 % que sale
  de una cuenta y no del azar: la canción siempre suena igual.
- El golpe apagado usa `Melodic::muted`: el mismo instrumento, opaco y sin cola.

## Tocar en vivo

La canción lleva 0,12 s de reserva para no cortarse. Es demasiado para tocar, así que
las teclas suenan por una salida aparte, `Keyboard` (`engine/keyboard.rs`), con una
reserva muy corta: unos 25 ms medidos en un portátil. Si el equipo no alcanza, la
reserva crece sola.

- `Keys` (`engine/keys.rs`) sabe qué teclas y qué pedal están presionados. Suena con
  los efectos y el volumen de la pista.
- La salida se abre al encender «Tocar» y se cierra tras dos minutos sin uso.
- `Studio::play_keys` recibe todo lo ocurrido desde la última llamada, en orden.
- Al escribir en el piano roll se manda `tap`: una nota corta. Al elegir un acorde,
  `strum`: el acorde cuerda por cuerda.

## Grabar lo que se toca

`Studio::record_keys` (`studio/playing.rs`) apunta cada nota en el lugar del patrón que
se estaba oyendo.

- Si la canción suena, graba donde está el patrón. Si no, repite solo el patrón, con
  metrónomo.
- Al dar la vuelta se oye lo ya grabado. La toma es **una** edición al terminar.
- El pedal alarga las notas escritas: el patrón no guarda pedal.

## Oír una grabación

`hearing/` propone el tempo, dónde empieza un compás y el tono. Oye hasta 4 minutos y tarda
menos de un segundo:

- **Tempo** (`beat.rs`): mide qué tan fuerte empieza a sonar algo en cada momento y busca la
  rejilla de semicorcheas, siempre iguales, que mejor le queda a toda la grabación. Una
  rejilla también encaja a la mitad o al doble, así que gana la más cercana a 90 BPM.
- **Compás**: de los lugares posibles, el que tiene cambios de acorde y bombo, y la caja en
  los tiempos 2 y 4.
- **Tono** (`harmony.rs`): compara cuánto suena cada una de las doce notas con lo que se
  espera en cada tonalidad mayor y menor.

Supone un tempo fijo: una grabación tocada sin metrónomo se va separando de los compases.
`Studio::play_with_clicks` la hace sonar sola, con los clics del tempo que se le pida.

**Notas** (`notes.rs`): las encuentra Basic Pitch, una red pequeña de Spotify que viene en
`assets/notes/` y corre en el computador con `rten`. Dice, unas 86 veces por segundo, cuáles
de las 88 teclas suenan y cuáles empiezan; `Sounding::notes` lo convierte en notas:

- Una nota empieza donde su comienzo es más fuerte que antes y después, y dura mientras se
  siga oyendo. La cantidad de notas es qué tan segura debe estar la red.
- Oír es lo lento y se hace una vez por grabación (`Source::sounding`). Cambiar la cantidad
  es inmediato.
- No distingue instrumentos. En dos canciones de prueba, con la cantidad en la mitad: del
  piano solo encontró el 90 y el 96 % de las notas; de la canción completa, el 64 y el 83 %,
  y cerca del 92 % de lo que encontró estaba bien.

`Studio::play_heard` hace sonar la grabación o sus notas en el mismo lugar, para compararlas.

## Exportar

`files/export.rs` escribe lo que da `Sequencer` en WAV (24 o 16 bits), FLAC (24 bits) o
MP3 (320 o 192 kbps, con LAME). Primero en un archivo `.parcial`: si algo falla, el
anterior queda intacto.

- **Una pista** es la misma canción con una sola pista (`Project::with_only`), con sus
  efectos, el eco, la reverb y el volumen general. Suena aunque esté silenciada.
- **Todas separadas** van a una carpeta nueva, sin las silenciadas ni las vacías. Todas
  empiezan en el inicio de la canción. Sumadas dan la mezcla, mientras el limitador no actúe.
- Un MP3 llega hasta 48 kHz: una canción con más frecuencia se convierte.
- Un FLAC se codifica bloque a bloque. En los muy fuertes `flacenc` desborda sus cuentas y
  puede pedir gigabytes: si un bloque sale mayor que sin comprimir, se guarda sin comprimir.
