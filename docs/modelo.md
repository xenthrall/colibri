# Modelo y archivos

El modelo está en `model/project.rs`, `pattern.rs`, `instrument.rs`, `synth.rs`,
`piano.rs`, `guitar.rs`, `strumming.rs`, `voice.rs`, `effects.rs` y `tempo.rs`.
Los tipos de `src/lib/types.ts` son su reflejo: se cambian juntos.

## Dos unidades de tiempo

| Unidad | Para qué | Por qué |
| --- | --- | --- |
| Muestras | Clips de audio, cursor | Un audio grabado no cambia con el tempo |
| Ticks (960 por negra) | Notas, patrones, clips de patrón, bucle | Se mueven con el tempo |

`Clock` (`model/tempo.rs`) es **el único lugar que convierte** entre ellas. Lo
hace con enteros y siempre desde el inicio de la canción, así que el redondeo no
se acumula. Nunca sumes duraciones ya convertidas: suma ticks y convierte al
final. `src/lib/music.ts` repite la cuenta con decimales solo para dibujar.

## Pistas

`Track.content` dice de qué tipo es la pista:

- `audio`: clips que apuntan a un archivo de `audio/`, cómo se limpia
  (`cleaning`), cómo se afina (`tuning`), cómo cambia su voz (`voice`) y quién la
  acompaña (`choir`).
- `audio` también guarda `takes`: las veces que se grabó una misma parte. **Lo que se oye
  son los clips**, no las tomas.
- `instrument`: un instrumento con sus ajustes y clips que apuntan a un patrón.

Una toma (`KeptTake`) solo dice qué archivo es y dónde va. `model/edit/takes.rs` las usa:

- Grabar encima de algo guarda como tomas lo que había y lo nuevo, y suena lo nuevo. Si
  no hay nada debajo, solo se crea un clip y no hay tomas.
- `UseTake` recorta los clips de esa parte y pone un clip de la toma. Donde se unen dos
  trozos se cruzan durante 10 ms. Los trozos seguidos de una misma toma quedan en un clip.
- Una toma no sabe nada de los clips. Un clip es «de» una toma si usa el mismo archivo en
  el mismo lugar, así que uno que se movió deja de serlo.
- Borrar una toma no cambia lo que suena, y su archivo sigue en `audio/`.

Un clip de patrón guarda `offset`: en qué punto del patrón empieza. Si dura más
que el patrón, este se repite.

Los patrones pertenecen al proyecto, no a la pista: editar uno cambia todos sus
clips. Las notas tienen inicio, duración, altura e intensidad.

`Pattern.kind` dice si es de batería, una melodía o acordes. En una batería la altura
elige el sonido y en una melodía es la nota. `Track::check_plays` impide
poner uno en el instrumento del otro.

`Pattern::set_notes` deja una sola nota por inicio y altura. La interfaz cuenta con
eso para reconocerlas, porque no tienen número propio. Las que quedan fuera al
acortar el patrón se conservan.

Un patrón de acordes no tiene notas sino `strumming` (`model/strumming.rs`): qué acordes y
dónde empiezan, qué hace la mano derecha en cada semicorchea de un compás, y la cejilla.
Las notas salen de ahí al mezclar; nunca se guardan.

`Project.key` es la tonalidad. Guía al editor y decide a qué notas va
una voz que se afina y qué terceras cantan los coros. No cambia nada más de lo que suena.

## Mezcla

`Track.effects` tiene lo propio de una pista: ecualizador, compresor y cuánto manda
al eco y a la reverb. `Project.mixer` tiene lo de toda la canción: el eco, la reverb
y el volumen general. `limited()` encierra cada valor en su rango, al editar y al
abrir un archivo.

## Ediciones

Todo cambio es una variante de `Edit` (`model/edit/mod.rs`); el trabajo está en
el archivo de cada tema.

- `apply` puede dejar el proyecto a medias si falla: siempre se aplica a una copia.
- `FitTempo` le da a la canción el tempo y el tono de una grabación y pone un compás donde
  empieza uno en ella. Mueve todos los audios y las tomas lo mismo, para que una voz grabada
  encima siga en su lugar. Los patrones no se mueven: van en ticks.
- `AddPianoNotes` recibe notas en ticks de la canción y crea un piano con ellas, en patrones
  de hasta 8 compases que empiezan donde empieza un compás. Donde no hay notas no hay patrón.
- `merge_key` junta en un solo paso de deshacer los movimientos seguidos de un
  mismo control.
- `allowed_while_recording` lista lo permitido mientras se graba.

Lo que **no** es edición (metrónomo, ajuste, unidad de la regla, micrófono) es una
preferencia de la app y vive en `settings.rs`. Un valor dañado de `settings.json` vuelve a
su valor por defecto sin perder los demás.

## Carpeta de un proyecto

| Archivo | Cuándo existe |
| --- | --- |
| `project.json` | Siempre. Lo guardado por el usuario, con número de versión |
| `audio/` | Siempre. Grabaciones y copias de lo importado; no se modifican |
| `autosave.json` | Si hay cambios sin guardar |
| `recording.json` | Mientras se graba. Permite recuperar la toma tras un cierre |

## Cambiar el formato

1. Sube `FORMAT_VERSION` en `files/migrate.rs`.
2. Agrega un paso que convierta la versión anterior. Trabaja sobre JSON, no sobre
   los tipos actuales, para que siga sirviendo cuando estos cambien.
3. Guarda un proyecto real de la versión anterior en `tests/fixtures/` y una
   prueba que lo abra.

Un proyecto migrado no se reescribe hasta que el usuario guarda. Uno de una
versión más nueva se rechaza con un error propio.

Un campo opcional con valor por defecto no necesita versión nueva si las versiones
anteriores pueden ignorarlo sin perder nada.
