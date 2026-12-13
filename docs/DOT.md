# DEM v2.0.0 Release · Agenda de proyectos

La agenda reúne los pendientes, la ejecución de pasos y los avisos de todos tus proyectos de DEM. Está integrada en Presencia y en la terminal. La edición DOT funciona de manera independiente de Astra.

## Conversaciones con continuidad

La agenda DOT Plus forma parte de **DEM v2.0.0 Release**. En un proyecto de demostración, prueba una petición con dos cambios visuales independientes. Después ajusta solo uno y comprueba que el otro se mantiene. Para probar una entrega de proyecto, usa un archivo temporal y verifica su contenido después de aprobar la vista previa.

La conversación ofrece accesos para aclarar el destino, abrir el archivo generado y continuar el plan cuando corresponde. Al cambiar manualmente de proyecto se conserva el borrador por proyecto en la pestaña actual. Al recargar o cerrar la pestaña se pierde el texto sin enviar.

Las expresiones como «la segunda» usan el número estable de la tarea (#2), aunque cambie el orden de prioridad. «Recuérdame qué hicimos» recupera contexto. «Recuérdame revisar la web mañana» crea un aviso local. Los avisos nuevos no se ejecutan con `:paso`. Los anteriores conservan su tipo original. Al solicitar ejecución asistida, el modelo recibe el objetivo, la tarea elegida y su criterio de comprobación aunque otras tareas tengan mayor prioridad.

En modo Agente se agrupan las lecturas repetidas y se limita el texto de observaciones por ronda. DEM comprueba cada archivo editado después de su última escritura y compara las versiones al cerrar la tarea. Si falta una comprobación o el contenido vuelve a cambiar, el resultado queda parcial. Una comprobación de archivo acredita el contenido inspeccionado. La experiencia visual se verifica en Studio abierto.

Para una nota creada con «con el texto», la verificación exige el contenido completo. Si eliges un criterio del tipo `archivo.txt :: frase`, basta con encontrar esa frase en el archivo. Un cambio que invalida un paso devuelve sus dependientes a revisión.

## Tu primer plan

Prueba en un proyecto nuevo para que los números empiecen en 1. Envía cada línea por separado. Puedes usar el chat de Studio o la terminal interactiva de DEM.

1. **Crea un proyecto llamado Faro**. DEM lo abre y muestra su nombre en la cabecera.
2. **Planifica crear el archivo nota.txt con el texto Hola DEM**. La agenda propone inspeccionar los archivos, preparar la nota y comprobarla. Puedes ver los pasos en **Ver plan**.
3. **Ejecuta el siguiente paso**. DEM cuenta los archivos. En un proyecto vacío el resultado es cero.
4. **Ejecuta el siguiente paso**. Revisa el nombre y el contenido de la propuesta. Toca **Aprobar** si coinciden o escribe `:approve` con el código indicado en la terminal. El ejecutor guarda una versión y lee el texto guardado. Si descartas, el paso regresa a pendientes.
5. **Ejecuta el siguiente paso**. DEM vuelve a leer la nota. La agenda debe mostrar 3 de 3.
6. **Recuérdame revisar la portada mañana a las 10:30**. Ya puedes ir a otro proyecto. Para volver, escribe **Retoma el proyecto Faro**.

Esta prueba funciona sin proveedor de IA. El ejemplo supone que `nota.txt` no existe. Si el archivo ya tiene un contenido distinto, la receta se detiene para que decidas cómo editarlo.

## Cambiar de proyecto y retomar

Toca el nombre del proyecto en la parte superior o escribe **Mis proyectos**. Los proyectos con avisos aparecen primero. Toca uno para abrirlo y consultar su plan. En el chat puedes preguntar **¿Qué tengo pendiente?** o **Retoma donde lo dejamos**. El resumen combina el plan y la memoria del proyecto seleccionado. Si dos proyectos tienen el mismo nombre, usa el identificador único que muestra `:agenda` en la terminal o elige el proyecto desde Studio.

Los números pertenecen al proyecto activo. El siguiente paso se elige entre tareas pendientes con dependencias satisfechas. Tienen preferencia los plazos cumplidos, después la prioridad, la fecha más cercana y el orden de creación. Los elementos en revisión, bloqueados, completados o a la espera de aprobación quedan fuera de la selección.

## Guía de órdenes

| Quiero | Mensaje o comando |
|---|---|
| Ver el conjunto de proyectos | `:agenda` |
| Abrir el plan del proyecto activo | `:tareas` |
| Registrar un pendiente | `Añade una tarea Revisar el menú \| alta \| mañana 10:30` |
| Subir la prioridad | `Prioriza la tarea 4` |
| Cambiar la prioridad | `:prioridad 4 baja` |
| Programar un aviso | `Recuérdame en 15 minutos revisar la portada` |
| Cambiar la fecha | `:vence 4 2027-04-18 16:30` |
| Quitar la fecha | `:vence 4 quitar` |
| Señalar un impedimento | `Bloquea la tarea 4 por falta de imágenes` |
| Desbloquear o repetir | `:reabrir 4` |
| Ejecutar el próximo paso disponible | `:paso` |
| Ejecutar un paso concreto | `Ejecuta la tarea 4` |
| Revisar otra vez un archivo | `:verifica 2` |
| Confirmar trabajo manual | `:hecha 4` |
| Buscar una decisión antigua | `:recordar portada` |

## Planificar y verificar

Con un modelo configurado, **Planifica mejorar la página de inicio** solicita entre dos y ocho pasos. El proveedor recibe el objetivo y contexto acotado del proyecto activo. Al planificar se descartan propuestas que incluyan acciones. El modelo puede equivocarse al elegir los pasos o los archivos. Lee el plan antes de iniciarlo. Si falta un proveedor o el plan resulta inválido, DEM ofrece una secuencia local de inspección, trabajo y revisión. La programación abierta puede necesitar un modelo configurado. Puedes completar manualmente los pasos que hayas realizado fuera del chat.

También puedes dar de dos a doce pasos en el orden que prefieras.

```text
:plan Lanzar la portada | Definir el título | Crear la portada => index.html :: Faro | Revisar la portada en el móvil
```

El signo `|` separa los pasos. Después de `=>` escribe una ruta relativa al proyecto. Si añades `::`, DEM debe encontrar ese texto literal con las mismas mayúsculas. El archivo debe ser texto legible de hasta 1 MiB y tener contenido. DEM puede comprobar archivos creados fuera del chat con `:verifica`. Si cambia el contenido, pide otra verificación. Una comprobación fallida bloquea la tarea y reabre las tareas completadas que dependían de ella. No hay vigilancia continua del sistema de archivos.

El texto esperado demuestra que esa parte del archivo existe. Para comprobar un diseño o un comportamiento, abre **Vista** y pruébalo en los tamaños necesarios. Una respuesta del modelo sin evidencia queda en revisión. El botón **Marcar hecha** permite confirmar los pasos sin entregable. Los pasos con entregable exigen la comprobación. Los cambios de archivos y las operaciones de terminal conservan el flujo de revisión de DEM.

## Avisos y continuidad

Puedes indicar la hora en formato de 24 horas o con am y pm. «Recuérdame mañana a las 4 pm llamar a Ana» programa las 16:00 en la zona horaria del dispositivo. Si la hora es inválida, corrígela antes de guardar el aviso.

Los avisos aparecen encima del campo de mensaje mientras Studio está conectado y visible. Una marca junto al nombre del proyecto señala que hay algo que atender. Al volver al navegador se actualizan los vencimientos. La terminal interactiva muestra al arrancar los proyectos con avisos. Escribe `:agenda` para consultar el resumen en cualquier momento. Los plazos usan la hora local del servidor de DEM y por defecto las 09:00 si solo indicas el día. Las fechas pasadas generan un aviso inmediato.

En Android puedes activar avisos del sistema en **+ → Android y archivos → Avisos de DOT**. Cada proyecto tiene su propio código. La pantalla bloqueada muestra el código, número de tarea y tipo de evento. Abre Mis proyectos y busca ese código para ver el detalle dentro de la sesión. Los avisos del sistema dependen del proceso abierto y de Android. El navegador y Android pueden pausar las actualizaciones al cambiar de aplicación o apagar la pantalla. Si cierras Termux, podrás consultar los avisos pendientes al volver. Un vencimiento por sí solo nunca ejecuta un paso.

La agenda, con un límite de 300 tareas por proyecto, comparte la base SQLite de la memoria. Cada cambio se guarda en la misma transacción que el turno. `:respaldo-memoria` incluye la agenda y el historial sin propuestas ejecutables. Para restaurar usa `:restaurar-memoria ID` en un proyecto vacío del mismo identificador, con la copia en su carpeta de memoria. Guarda también los archivos del proyecto por separado. Vaciar la memoria elimina la agenda y sus avisos.

## Trabajar con el cargador

En un proyecto de prueba vacío, envía estos mensajes por separado.

```text
:carga Crea el archivo prueba.txt con el texto Listo
:paso 1
```

Si no hay alimentación, la tarea continúa pendiente. Conecta el cargador y repite `:paso 1`. Revisa el cambio propuesto. Si desconectas el equipo antes de aprobar, DOT conserva la propuesta mientras esté vigente. Vuelve a conectar y aprueba para verificar el contenido. `:energia 1 quitar` retira la condición de una tarea pendiente. Si ya existe una propuesta, descártala antes de cambiar sus condiciones.

| Petición | Qué comprueba DEM |
| --- | --- |
| `:tarea cargo build \| cargador` | La alimentación está conectada, incluso al 100 %. |
| `:tarea cargo test \| cargando` | La batería está recibiendo carga activa. |
| `:energia 2 cargando` | Actualiza la tarea pendiente número 2. |
| `En Faro, prepara la compilación cuando conecte el cargador. Avísame cuando termine.` | Busca el proyecto existente. Conserva la condición y respeta la preferencia de avisos de Faro. |

En la raíz de un proyecto Rust con `Cargo.toml` se ofrecen órdenes de Cargo con `--locked` y un trabajo a la vez. DEM Core mantiene su propio procedimiento. Otros proyectos pueden necesitar un modelo para preparar su plan. Ninguna condición sustituye la revisión del usuario.

En la terminal de DEM, `:android avisos si` habilita notificaciones. `:android vigilar si` comprueba las esperas mientras está abierto. `:android vibracion si` añade una señal breve. Sustituye `si` por `no` para desactivar una opción o usa `:android apagar` para las tres. Si desactivas la vigilancia, puedes seguir pidiendo una comprobación puntual con `:bateria`. El teléfono podría suspender el proceso durante el reposo.

## Actualizar otra instalación v2.0.0

La versión pública permanece en `2.0.0`. Comprueba que tienes esta edición escribiendo `:android`. La actualización reconoce las copias sin modificar de Studio y DEM Core y mantiene los módulos propios. Si tienes cambios manuales, conserva los borradores y revisa las diferencias antes de sustituirlos. Para abrir la interfaz integrada temporalmente, usa `dem --safe-ui --open`. La interfaz de una sesión antigua puede seguir abierta en otra pestaña. Cierra esa sesión con `exit` y usa el nuevo enlace privado.
