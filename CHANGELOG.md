# Historial de cambios

## Beta privada 1 · V42 · 2026-12-30

Consulta compartida de batería y preparación anticipada del modelo. [Resultados y límites / Results and limitations](docs/V42.md). Los datos históricos siguientes corresponden a sus respectivas versiones.

## En desarrollo · cambios posteriores a v2.0.0

- Se amplía la compatibilidad de OpenRouter con modelos gratuitos que no admiten salida JSON y se añade NVIDIA NIM. Google AI Studio se configura mediante Gemini; Hugging Face conserva su autorización explícita de facturación.
- La defensa bloquea solo la acción fuera de alcance, explica el motivo al modelo y permite replanificar sin pausar los proveedores. La protección de integridad y las aprobaciones siguen siendo independientes.
- El contexto de continuidad incluye hasta 12 turnos. Una tarea bloqueada puede retomarse sin perder su hilo.
- La verificación del paquete reconoce tanto la descarga estable como el ZIP beta pública ya publicado sin aceptar enlaces de descarga desconocidos.
- Se añade una compilación manual en GitHub Actions que prepara un candidato Android ARM64 para V42 Beta 2 sin publicarlo automáticamente.
- Studio comprueba los cambios visuales en el navegador y permite deshacerlos. Los efectos decorativos 3D se aplican al fondo por defecto.
- La agenda conserva tareas y dependencias por proyecto. El [planificador experimental](docs/COGNICION.md) registra cómo se relacionan los pasos.
- El [cliente MCP](docs/MCP.md) descubre la herramienta de lectura de Filesystem y consulta archivos Markdown y TXT desde la terminal.
- El [Gateway y el daemon](docs/GATEWAY.md) permiten probar la continuidad del servicio local y la recuperación tras un reinicio.

## v2.0.0 Release · 12 de diciembre de 2026

### Auditoría funcional · 13 de diciembre de 2026

- Si falla el lanzador del navegador, `dem --open` indica que se puede abrir el enlace manualmente.
- El inicio y la creación de proyectos se coordinan entre procesos. `:source` recupera una carpeta de núcleo vacía de la entrega anterior.
- Las consultas locales reconocen las fórmulas de cortesía. Un destino explícito se resuelve antes de consultar la agenda, los plugins o la biblioteca. Se respetan las tareas que dependen de la carga.
- Studio protege los borradores al recibir respuestas tardías, cierra el panel de Drive al abrir la biblioteca y cancela el envío de mediciones al salir de la página.
- La confirmación de borrado detalla el efecto en las conexiones de cada proyecto. La [auditoría](docs/AUDITORIA.md) incluye los pasos de verificación.

### Plugins · 13 de diciembre de 2026

- Se incorporan conexiones de lectura por proyecto para Gmail, Drive, Google Calendar, Outlook, OneDrive, el calendario de Microsoft y GitHub.
- El chat, la terminal y el panel móvil usan las mismas consultas. Google Search, Maps y Rutas preparan enlaces.
- Se puede estudiar un libro de Drive, cancelar una autorización en curso y desconectar cada servicio desde Studio. El [manual de plugins](docs/PLUGINS.md) incluye los requisitos de cada proveedor.

### Reacciones locales

- Studio muestra un emoji sobre los mensajes sociales reconocidos. Termux imprime solo la reacción. El historial conserva el turno sin ocupar espacio en el contexto del proveedor.

### Biblioteca de estudio

- Se pueden importar PDF con texto, EPUB, TXT y Markdown en lote. Se admiten carpetas vinculadas desde la terminal.
- Se conservan referencias por proyecto, preguntas pendientes y síntesis con citas textuales comprobadas.
- El contraste oficial cubre temas del libro de Rust y conserva copias al perder la conexión.
- Se agregan pruebas táctiles y diez comprobaciones de lectura para el teléfono.


### Continuidad visual · 13 de diciembre de 2026

- La terminal y Studio recuperan el destino de la conversación en cada proyecto. Los cambios de fondo, efectos y cristal se interpretan de forma independiente.
- El lienzo dibuja un arcoíris y el navegador comprueba las siete franjas antes de confirmar. El tema puede añadir acentos sin imponer un menú de apariencia.
- Las correcciones comparan el motivo solicitado con la imagen guardada. Las consultas repetidas se responden sin nuevas ediciones.
- Los comprobantes de diseño se pueden desplegar desde el chat. El kit de aceptación incorpora cuatro pruebas de continuidad, hasta 72 casos automáticos.

### Integración con Android · 13 de diciembre de 2026

- DEM incorpora un adaptador local para batería, avisos, voz, vibración y fondo de inicio. Las acciones sensibles se revisan en la interfaz integrada.
- DOT guarda condiciones de carga por tarea y las vuelve a comprobar antes de aprobar. Cada aviso usa un identificador privado. Se conservan los intentos al reiniciar.
- Studio permite importar texto con revisión del destino, exportar copias y guardar informes con una foto elegida. El dictado se añade al borrador del proyecto de origen.
- Se distinguen errores de autorización, cuota, demora e interrupción. El kit incorpora un registro independiente para doce ensayos en Android.

### Revisión de la distribución

- El enlace de descarga conserva el nombre público del ZIP para Termux. Las pruebas de empaquetado verifican la versión de Cargo, la etiqueta, el recurso, el contador de visitas y los enlaces internos.
- La agenda carga las tareas completas al abrir un plan. Las consultas periódicas conservan el resumen de todos los proyectos.
- Los avisos distinguen am y pm y rechazan horas inválidas. Las notas literales se verifican completas. Una comprobación por frase sigue admitiendo más contenido en el archivo.
- Las actualizaciones de DOT Plus distinguen las copias originales de las personalizadas. Se mantiene la licencia MIT del repositorio.

### Conversación y ejecución en DOT Plus

- DEM recupera una pregunta pendiente después de una cortesía o una consulta de agenda. Distingue el fondo, los efectos y los dos acentos de la interfaz.
- La creación de notas de texto literal ofrece una vista previa, evita sobrescribir y permite abrir el resultado desde la conversación.
- Los pasos conservan su número al cambiar de prioridad. Los nuevos recordatorios se excluyen de la ejecución de tareas.
- El núcleo reutiliza el inventario del proyecto y evita repetir lecturas equivalentes en la misma ejecución. Comprueba los archivos después de los cambios y avisa si se modifican antes del cierre.
- Studio verifica la visibilidad de la capa de efectos y el brillo. Al alternar entre proyectos conserva el texto sin enviar dentro de la pestaña actual.

### Agenda y continuidad entre proyectos

- Añadimos planes con dependencias, prioridades, próximos pasos, fechas, motivos de bloqueo y verificación de archivos.
- El selector reúne el progreso de todos los proyectos. El chat y la terminal permiten crear y retomar proyectos por nombre.
- Los recordatorios se guardan en SQLite y se incluyen en el respaldo de memoria. Los avisos se actualizan en Studio al vencer un plazo y al volver al navegador.

### Conversación y destino

- Los autorretratos se muestran en la conversación. Las respuestas de seguimiento pueden generar variantes e interpretar cambios de paleta, incluso después de reiniciar.
- Cuando una propuesta visual no tiene un destino claro, DEM puede preguntar si corresponde al chat o al proyecto. La respuesta se enlaza al objetivo pendiente.
- Una aceptación aislada después de cambiar de tema puede pedir precisión. Se evita atribuirla automáticamente al retrato anterior.

### Studio y actualización

- La bienvenida muestra **Deus Ex Machina - Autonomous Cognitive Presence**. Terminal, título de la pestaña y Ajustes comparten la versión del programa.
- Se reconoce el rótulo predeterminado antiguo al cargar la apariencia. Se respetan los subtítulos personalizados.
- El autorretrato local se dibuja a partir de una semilla y una paleta. Se puede ampliar y guardar en PNG de 1080 × 1080.
- Se amplió el reconocimiento de bases anteriores del código editable y la comprobación del ejecutable abierto tras instalar.

### Pruebas y mantenimiento

- Se añadieron ensayos del diálogo, el reinicio, el destino, la descarga y la identidad visual.
- El kit de pruebas reúne 68 casos para el ejecutable y 100 casos manuales con un cuaderno sin conexión.
- Se incorporaron una guía de arquitectura, una lista explícita de distribución y un flujo de GitHub Actions.

### Funciones de la versión

La publicación incluye el terminal local, el servidor de Studio, la edición de módulos, la memoria por proyecto, los ensayos en copia y la preparación de actualizaciones del núcleo. La numeración pública de esta entrega pertenece a la serie v2. Los identificadores de desarrollo anteriores se mantienen donde son necesarios para reconocer bases antiguas.
