# Interfaz

Svelte 5 en modo SPA. Rust es la fuente de verdad: la interfaz muestra lo que
recibe y pide cambios. No guarda una copia editable del proyecto.

## Archivos

| Archivo | Para qué |
| --- | --- |
| `src/lib/api.ts` | El único que llama a Rust |
| `src/lib/types.ts` | Reflejo de los tipos de Rust |
| `src/lib/i18n/` | Todos los textos, en español (`es.ts`) y en inglés (`en.ts`) |
| `src/lib/problems.ts` | De los códigos de error y de aviso de Rust a frases |
| `src/lib/studio.svelte.ts` | Estado de la pantalla y acciones |
| `src/lib/assistant.svelte.ts` | Qué está haciendo el asistente |
| `src/lib/music.ts`, `grid.ts`, `time.ts` | Tiempo musical, líneas de la regla y cómo se escribe |
| `src/lib/clip-drag.svelte.ts` | Seguir el puntero al arrastrar cualquier clip |
| `src/lib/dragging.ts` | Cómo queda cada tipo de clip y qué edición le corresponde |
| `src/lib/notes.ts` | Escalas y cómo se mueve un grupo de notas |
| `src/lib/note-editor.svelte.ts` | Selección y acciones del piano roll |
| `src/lib/pen.svelte.ts` | Cuadrícula, duración e intensidad de las notas nuevas |
| `src/lib/keyboard.svelte.ts` | Tocar con el ratón o con las letras |
| `src/lib/chords.ts` | Nombre de un acorde |
| `src/lib/melodic.ts`, `drums.ts` | Ejemplos para empezar, y las piezas de la batería |
| `src/lib/units.ts` | Volumen, frecuencia y otras cantidades: cómo se escriben y su lugar en un control |
| `src/lib/mixer.ts`, `voice.ts` | Límites de los efectos |
| `src/lib/panels.ts` | Lugares de los paneles, su tamaño y la distribución normal |
| `src/lib/shortcuts.ts` | Atajos. La lista de ayuda está en `i18n`, en `shortcuts` |

## Idiomas

- Un texto se escribe `t.sección.clave`, y cambia solo al cambiar de idioma. Por eso
  se lee en la plantilla, en un `$derived` o dentro de una función; guardado en una
  constante se quedaría en el idioma anterior.
- Una frase con datos es una función: `t.common.mute(track.name)`. Así cada idioma
  ordena sus palabras y forma sus plurales.
- `en.ts` tiene el tipo de `es.ts`: si falta una traducción, `npm run check` falla.
- Rust no tiene frases: manda un código (`{ code: "device", … }`) y `problems.ts` lo
  convierte. Una prueba (`src-tauri/tests/phrases.rs`) comprueba que ninguno quede sin
  frase.
- Lo que se crea nace con un nombre en el idioma actual, que la interfaz manda en la
  edición. Desde entonces es del usuario y no se traduce.
- Las notas se escriben con `language.notes`: Do Re Mi o C D E, según la preferencia.

## Componentes

| Carpeta | Contiene |
| --- | --- |
| `ui/` | Piezas sin conocimiento de la canción: botones, deslizadores, menús |
| `shell/` | Marco de la app: barra superior, paneles, barra de estado, bienvenida, avisos |
| `transport/` | Reproducir, grabar, tempo, metrónomo, micrófono |
| `timeline/` | Regla, bucle, pistas y clips |
| `pattern/` | Barra común de los editores de patrones |
| `drums/` | Caja de ritmos: batería, con su crédito, piezas y pasos |
| `chords/` | Editor de acordes: dónde va cada uno y el rasgueo |
| `piano/` | Piano roll: teclado, notas y sus herramientas |
| `melodic/` | Editor de lo que toca notas: melodía, sonido, barra de «Tocar» y ajustes de lo grabado (piano y guitarra), con su crédito |
| `synth/` | Ajustes del sintetizador |
| `settings/` | Ventana de configuración, con un componente por sección |
| `assistant/` | Panel para pedir una base o un cambio, oírlo y conservarlo o quitarlo |
| `mixer/` | Columnas de volumen, efectos de una pista, eco, reverb y general |

La música ocupa la pantalla; los controles, lo mínimo:

- **Barra superior** (`TopBar`): una sola fila, que también es la barra de título. Un lugar
  vacío mueve la ventana (`data-tauri-drag-region`) y un doble clic la maximiza. Lo que se
  usa poco va dentro de un menú. Sin proyecto solo quedan el menú y los botones de la
  ventana.
- **Avisos** (`Toasts`): abajo a la derecha, lejos de los controles de las pistas.
- **Paneles** (`Panel`): el editor (E) y el mezclador (X). Cada uno va abajo, a la
  derecha o a pantalla completa (F). Se estiran por su borde y recuerdan lugar y
  tamaño. También puede ir en su propia ventana. Un editor nuevo es una carpeta nueva y llena el espacio que el panel le da.
- **Barra de estado**: preferencias de la vista y datos del clip seleccionado, sin
  empujar nada al aparecer.
- **Exportar** (`ExportDialog`): qué (la canción, una pista o todas separadas) y en qué
  formato. El menú de cada pista la abre con esa pista elegida.
- **Configuración** (`SettingsDialog`, Ctrl + ,): todas las preferencias. Se aplican y se
  guardan al instante. `changeSettings` manda solo lo que cambia. Lo que se usa a menudo
  tiene además un acceso en las barras. Mientras está abierta, los atajos no actúan.
- **Asistente** (`AssistantPanel`, A): una columna fija a la derecha de los paneles. Si se
  cierra mientras compone, sigue, y se abre al terminar. El proveedor, el modelo y las
  claves se eligen en la configuración (`studio.openSettings("assistant")`). «Cambiar mi
  canción» solo aparece si ya hay música. Un cambio (`ChangeCard`) se compara con «Antes» y
  «Después» sin detener la canción.
- **Menú del clip** (`ClipMenu`, clic derecho): lo que se puede hacer con él. Las de
  siempre tienen también su atajo.
- **Tempo y tono de una grabación** (`FitDialog`, desde el menú de un clip de audio): lo que
  se detectó, sobre la onda. Se corrige con ½ y ×2, arrastrando el compás 1 o moviéndolo un
  tiempo, y se oye con el metrónomo. Nada cambia hasta «Usar en el proyecto».
- **Pasar a notas de piano** (`NotesDialog`, en el mismo menú): las notas que se oyeron, sobre
  la onda. Se piden más o menos, se ajustan al ritmo y se comparan con la grabación, que sigue
  en el mismo lugar al cambiar. «Crear pista de piano» las agrega y abre el piano roll.
- **Tomas** (`TakeRows`): una fila por toma debajo de su pista, que se abre y se cierra
  desde la cabecera. Arrastrar sobre una elige ese trozo; un clic, la parte hasta donde algo
  empieza o termina (`partAt`, en `takes.ts`); Enter, la parte donde está el cursor. No usa
  el imán: las palabras no caen en la rejilla.
- **Pistas** en tres alturas (`trackSize`). En la normal, los valores de volumen y
  paneo se ven al usarlos; en la compacta no hay deslizadores.

`studio.editor` dice qué pista y qué patrón se editan. `+page.svelte` elige el
componente.

## Paneles

- `studio.editorShown` y `mixerShown` dicen qué se ve. En lugares distintos, los dos; en
  el mismo, el mezclador va delante y el editor espera.
- Mover un panel al lugar del otro los intercambia si ambos se ven.
- Cambiar de lugar solo cambia el CSS: el panel no se vuelve a crear y conserva su
  desplazamiento. A pantalla completa, las pistas quedan detrás por la misma razón.
- Lo que va dentro se adapta al ancho **del panel**, no al de la ventana: variantes
  `@wide:` (la barra cabe en una fila) y `@3xl:`. Prueba un editor nuevo también con 340 píxeles.
- `PanelControls` aparece en la primera fila del contenido si el panel es ancho, y en
  una fila propia si no.

### En su propia ventana

- `studio.detached` dice qué paneles tienen la suya. `PanelWindow` la abre vacía
  (`about:blank#mixer`) y dibuja en ella el mismo `PanelContent` cuando Rust avisa de que
  está lista (`panel-ready`). Rust solo permite esas direcciones.
- Hay un solo `studio` para todas: no hay nada que sincronizar.
- Cerrarla con su X devuelve el panel a su lugar. Con E, X o el botón de cerrar, el panel
  se cierra y la próxima vez se abre otra vez en su ventana.
- Dentro de un panel, `document` y `window` son los de la ventana **principal**. Usa
  `elemento.ownerDocument` y su `defaultView`, y no compares con `instanceof HTMLElement`.
- Los atajos y las teclas para tocar son los mismos (`listeners`, en `shortcuts.ts`). Los
  avisos salen en todas; la configuración, en la principal.

## Cambios continuos

- **Deslizadores**: `studio.editContinuously`. Rust los junta en un solo deshacer.
- **Arrastres y trazos**: se muestra una vista previa local y se manda **una**
  edición al soltar. La vista previa se quita cuando Rust responde, para que nada
  salte.

Mientras algo suena, la interfaz consulta `status` en cada cuadro para mover el
cursor e iluminar el paso. Eso solo dibuja: nunca decide cuándo suena algo.

Las respuestas de Rust pueden llegar en desorden. Cada una trae un número,
`answer`, y `studio` descarta las viejas para que ninguna borre algo más nuevo.

## Mezclador

- `Fader` lleva el volumen y su medidor en la misma escala, `volumeHeight`.
- `studio.levels` sube de golpe y baja despacio. Solo se mueve mientras algo suena.
- La curva del ecualizador la calcula Rust (`equalizer_curve`): no se repite aquí la
  cuenta de los filtros.
- `track-sound.ts` sabe qué está encendido en una pista. Lo usan las luces de arriba del
  panel y el botón de efectos de cada pista.
- Cada ajuste es un `EffectSection`: apagado solo muestra su nombre y sus puntos de partida.
- El punto de partida elegido queda marcado mientras nada cambie. Rust dice qué contiene
  cada uno (`presets`), así los valores no se repiten aquí.
- Limpiar, afinar, cambiar la voz y los coros van primero, solo en las pistas de audio.
- Con la afinación encendida, `SungNotes` dibuja en el clip lo cantado y sus notas.

## Piano roll

`NoteGrid` traduce el ratón y el teclado a acciones de `NoteEditor`; las cuentas
están en `notes.ts`. Un cambio manda todas las notas del patrón con `setNotes`.
Si se mantiene una tecla, `continuous` los junta en un solo deshacer.

## Acordes

`strumming.ts` sabe los nombres, qué acordes son de la tonalidad, y las progresiones y
ritmos para empezar. Cada cambio manda todo el `strumming`. Las posiciones de los dedos
solo las conoce Rust.

## Teclas y «Tocar»

- `keyboard` lleva qué presiona cada dedo; el ratón es uno más. Manda un mensaje a la
  vez y junta lo que pasa mientras tanto, para que nada llegue en desorden.
- Una tecla se ilumina con el color de la pista, la toque la canción o una persona. Si
  está fuera de la vista, una marca arriba o abajo lo dice.
- Las teclas blancas ocupan media fila de cada negra vecina. `PianoKeys` hace la misma
  cuenta para dibujar y para saber cuál se presiona.
- Al cerrar el instrumento o salir de la ventana se sueltan todas.

La app corre en WebKit y se ve distinta de Chrome en los detalles: los fondos
repetidos se redondean y se separan de lo que está encima. Las líneas se dibujan
una por una.

## Aspecto

- Los colores salen de `styles/tokens.css`. Violeta es acción, magenta es
  selección y rojo es grabar o saturación.
- Hay tema claro y oscuro. `tokens.css` da a cada color un valor por tema, y los
  componentes usan el nombre (`canvas`, `ink`, `on-violet`) sin preguntar cuál
  está puesto. Un color nuevo necesita los dos valores.
- En ambos temas el texto tiene un contraste de al menos 4,5 con su fondo; los
  controles y las ondas, de al menos 3.
- `lib/theme.svelte.ts` dice qué tema se ve. Un canvas no se entera solo del
  cambio: su `$effect` debe leer `theme.current` para volver a dibujarse.
- `src-tauri/src/window.rs` abre la ventana ya con el tema elegido y repite el
  color `canvas` de cada uno. Si cambia en `tokens.css`, cambia también ahí.
- Lo que comparten todos los clips está en `app.css` (`.clip`, `.clip-name`,
  `.clip-content`, `.clip-edge`).
- Solo iconos de Lucide.

## Teclado y accesibilidad

- Todo botón tiene `title` con su función y su atajo, y foco visible.
- Los atajos no actúan mientras se escribe.
- La cuadrícula de pasos es un solo punto de tabulación: flechas para moverse,
  Enter para activar, `+` y `−` para la intensidad, 1 a 4 para los redobles.
- Los acordes y el rasgueo son, cada uno, un solo punto de tabulación: flechas para
  moverse y Supr para borrar.
- Con movimiento reducido no hay transiciones.
- Tamaño mínimo de la ventana: el de `tauri.conf.json`. Nada debe cortarse ahí.
