# Decisiones

Por qué las cosas son como son. Si cambias una, cambia también esta lista.

## Proyecto y edición

- **Rust es la fuente de verdad.** La interfaz pide el proyecto y lo muestra;
  no guarda su propia copia editable.
- **Picos por niveles.** `peaks.rs` resume la onda cada 64, 256, 1024 y 4096
  muestras. Cada nivel sale del anterior. Viajan como bytes (`i16` mín, máx),
  no como JSON. Los niveles están repetidos en `src/lib/peaks.ts`.
- **Solo se dibuja lo visible.** El canvas de un clip nunca mide más que la
  pantalla y un margen, aunque el clip dure una hora.
- **Los colores de pista se guardan por nombre**, y la interfaz decide el tono.
- **Regla en compases o en segundos.** Los patrones y el bucle siempre se ajustan
  a valores musicales; el audio, a lo que muestre la regla.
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
  (`align` en `studio/recording.rs`). La corrección manual se suma a eso.
- **La ventana no tiene la barra del sistema**: había dos barras seguidas. En Linux se
  pone una barra vacía de GTK en vez de quitar la decoración, porque así quedan la
  sombra y los bordes para estirarla (`keep_shadow`, en `window.rs`). En Mac siguen sus
  botones. Las ventanas de los paneles sí tienen la del sistema.
- **Grabar encima reemplaza, no suma.** Antes se oían las dos voces a la vez. Para sumar
  una voz se usa otra pista. Lo anterior queda guardado como toma.
- **Nada de lo grabado se borra**: el sobrante del inicio queda escondido en el
  clip.

## Ritmo

- **Los patrones se comparten.** Editar uno cambia todos sus clips; para una
  variación se duplica.
- **El swing es del patrón; volumen, silencio y solo de cada sonido son de la
  pista.** El mismo patrón puede sonar distinto en dos pistas.
- **Un paso es siempre una semicorchea.** Un compás de 3/4 tiene 12 pasos. Lo más
  rápido se escribe como redoble: hasta 4 golpes dentro de un paso.
- **El tempo se guarda en centésimas de BPM**, como entero, para que las cuentas
  sean exactas.
- **BPM son negras por minuto**, también en 6/8.
- **Cambiar el tempo no estira las grabaciones.** Mueve patrones, bucle y cursor.
- **El metrónomo es una preferencia de la app**: no se guarda en el proyecto, no
  se deshace y nunca se exporta.
- **El clip decide qué notas empiezan; cada nota conserva su duración.** Por eso
  dividir un clip no cambia el sonido, y recortarlo no apaga una nota ya empezada.
- **Una nota larga se oye aunque se empiece en medio de ella**; un golpe de batería,
  no.
- **Cada sintetizador nuevo trae su melodía**, para que escribir en él no cambie la
  de otra pista.
- **«Solo sus notas» mueve por grados de la escala**, no por semitonos: un acorde
  conserva su forma sin salirse de la tonalidad.
- **Al escribir se oye cada nota solo si nada más suena.** Si suena la canción, la
  nota se oye en su lugar.
- **Repetir una tecla suelta la anterior**, como en un piano.
- **Con deslizamiento suena una nota a la vez.** Entre dos acordes no se sabría qué
  nota viene de cuál.
- **Los sonidos se generan con código, menos el piano, la guitarra y las baterías reales.** Naturales no se
  logran con fórmulas sencillas. Para el piano se usan grabaciones de Salamander Grand Piano (Alexander
  Holm, CC BY 3.0), y su crédito debe verse en la app.
- **El piano va dentro del programa**, 12 MB, para que suene sin descargar nada.
- **Las guitarras van en archivos aparte.** La de acero es GPL 3 con una excepción que
  cubre las canciones, no los programas. Separada, con su licencia, Colibrí sigue siendo
  MIT; por eso nunca debe compilarse dentro del programa.
- **La batería real es otro sonido de la misma caja de ritmos.** Cambiarla no toca el ritmo
  ni el volumen de cada pieza. Las tres se pueden usar con crédito (CC BY 4.0) o sin él
  (CC0), y también van aparte.
- **«Humanizar» es de la pista, no del patrón**: describe a quien toca, y vale para todo lo
  que toque. Empieza apagado.
- **Acordes y melodía son dos clases de patrón, no dos instrumentos.** Una misma guitarra
  toca ambos, y cualquier sonido melódico también.
- **El rasgueo es de un compás y se repite.** Para variarlo se duplica el patrón.
- **La cejilla no cambia los acordes**, solo las posiciones: el nombre escrito es siempre
  el que se oye.
- **Tocar usa su propia salida de sonido.** Acortar la reserva de la canción la haría
  frágil.
- **Las letras tocan solo con «Tocar» encendido.** Si no, dejarían de ser atajos.
  Espacio y R funcionan siempre.
- **Las teclas van por su lugar, no por su letra**: el dibujo del piano se conserva en
  cualquier idioma del teclado.
- **El tempo de una grabación se propone, no se aplica.** La mitad y el doble suenan igual de
  bien para una cuenta: en las pruebas, una canción de 144 sale como 72. Por eso ½ y ×2 están a
  la vista y se escucha con metrónomo antes de aceptar.
- **Una grabación se oye sin internet**: no sale del computador. Para el tempo y el tono
  basta con cuentas.
- **Las notas las encuentra una red, Basic Pitch.** Hacerlo con cuentas se probó y acertaba
  bastante menos con un piano distinto al nuestro. Pesa 230 KB, es libre (Apache 2.0) y corre
  con `rten`, que es solo Rust: no hay que instalar nada más.
- **Las notas quedan donde se tocaron.** Ajustarlas al ritmo es opcional, porque solo sirve si
  el tempo del proyecto es el de la grabación.

## Mezcla

- **El orden de los efectos es fijo**: ecualizador, compresor, volumen, eco y
  reverb. Es más fácil de aprender; armar cadenas llegará con los plugins.
- **Un eco y una reverb para toda la canción.** Las pistas parecen estar en el mismo
  lugar y el equipo trabaja menos.
- **Empezar en otro punto comienza sin eco ni reverb**; repetir el bucle conserva los
  de la vuelta anterior.
- **El limitador no se puede apagar.** Sin él, lo que pasa del máximo se corta; y si
  nada llega ahí, no cambia ni una muestra. Avisar de la saturación al exportar ya
  no hizo falta: se avisa si el limitador trabaja demasiado.
- **El compresor tiene un solo control a la vista**, la cantidad. Lo demás está en
  «Ajustes finos».
- **Los puntos de partida no tocan el eco ni la reverb**: eso depende de la canción,
  no del instrumento.
- **La cantidad que se envía va al cuadrado**, porque el oído casi no nota
  diferencias cerca del máximo.

## Aspecto

- **Los controles ocupan lo mínimo**: una barra superior de una fila, dos paneles
  y las acciones del clip en su menú.
- **El lugar y el tamaño de los paneles y la altura de las pistas son preferencias de la
  app**, no del proyecto.
- **Los paneles tienen lugares fijos**, abajo y a la derecha. Sueltos sobre la ventana se
  tapan entre sí, y habría que ordenarlos en vez de hacer música. Para otra pantalla,
  cada uno puede ir en su propia ventana.
- **La ventana de un panel no tiene estado propio**: la dibuja la interfaz de la ventana
  principal. Con dos interfaces habría que ponerlas de acuerdo en la pista abierta, los
  avisos, los medidores y las teclas.
- **La app recuerda el tamaño de esas ventanas, no su sitio**: Wayland no deja que una
  aplicación lo elija.

- **El tema es una preferencia de la app**, y empieza en oscuro. También puede
  seguir al sistema.
- **Las frases viven solo en la interfaz.** Rust manda códigos, así que otro idioma no
  toca el audio, y las frases no se repiten en dos lugares.
- **Los nombres de las notas son otra preferencia**: hay quien usa la app en español y
  lee los acordes como Am o C.
- **Sin una biblioteca de traducción**: dos archivos con el mismo tipo bastan, y el
  compilador avisa de lo que falta.
- **Las pistas tienen otro tono en el tema claro**, más oscuro, porque los del
  tema oscuro no se distinguen sobre un fondo claro. Por eso el nombre del clip
  se mezcla ahí con el color del texto.

## Rendimiento

- **`colibri-audio` se compila con optimización también en desarrollo**, porque
  el audio sin optimizar es demasiado lento.
- **Movimiento reducido quita las transiciones** en lugar de acortarlas: una
  duración corta sobre `*` termina animando `width` y `left`.

## Asistente

- **Escribe notas, no audio.** Todo lo que hace se puede editar, y suena con los
  instrumentos de Colibrí.
- **`genai` para hablar con los cuatro proveedores.** Es de la comunidad y todavía cambia,
  así que su versión va fija y solo `provider.rs` lo conoce.
- **Cada usuario pone su clave.** Colibrí no tiene servidor ni cuentas.
- **Las claves, en el llavero del sistema.** `settings.json` es texto que cualquiera puede
  leer o compartir.
- **«Rápida» apaga el razonamiento del modelo**: tarda la mitad o menos. Los errores que
  comete de más son de contar, y esos los corrige `tidy.rs`.
- **Se arregla lo que está casi bien.** Un compás al que le falta o le sobra hasta un
  cuarto se completa o se recorta; pedirlo otra vez tarda más y a menudo vuelve igual.
- **Si la canción ya tiene música, manda ella**: la base usa su tempo, compás y tono.
- **Su volumen lo decide Colibrí**, midiendo la mezcla. El modelo no la oye.
- **Los cambios se muestran como diferencias medidas por Colibrí.** Lo que el modelo dice que
  hizo no siempre es lo que hizo: en las pruebas dijo que tocó el coro y tocó también la
  estrofa.
- **Subir o bajar toda la canción lo calcula Colibrí** (`transpose`). Es una cuenta exacta, y
  el modelo solo cambiaba el nombre del tono.
- **Los errores de forma los arregla Colibrí** si solo tienen una lectura: una llave que falta
  o un lugar escrito dentro del patrón. El modelo los repite aunque se le digan.
- **El volumen se pide como diferencia**, no como valor: con valores, «más suave» salía más
  fuerte.
- **El asistente tiene su propia columna**, no es un tercer panel móvil: se usa junto al
  editor y al mezclador.

## Exportar

- **MP3 con LAME y FLAC con `flacenc`.** LAME es LGPL: se usa sin modificar, se cita en
  «Acerca de» y su licencia va con la app (`src-tauri/licenses/`). El código abierto de
  Colibrí permite compilarla con otra versión de LAME.
- **Las pistas separadas llevan sus efectos y el volumen general**, para que al juntarlas
  suenen como la canción.
- **Nunca se reemplaza lo que el usuario no eligió**: la carpeta de las pistas siempre es nueva.
