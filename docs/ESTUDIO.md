# Biblioteca de estudio de DEM

La biblioteca pertenece al proyecto activo. Puedes enseñarle a DEM un libro, cerrar Termux y recuperar un pasaje en la misma página al día siguiente. El índice conserva el texto, la procedencia y las preguntas pendientes en el almacenamiento privado del proyecto. Mantén una copia de tus libros originales.

## Primera lectura desde el teléfono

En **Bash de Termux**, instala los lectores de PDF y EPUB. Solo se necesitan para esos formatos.

```bash
pkg install poppler python
dem --open
```

El paquete público de Android usa `bash abrir.sh`. Si tu ZIP se llama **Termux-Ensayo**, usa `bash ensayo.sh` en su lugar; no instala encima de DEM ni comparte su espacio de trabajo. La terminal de DEM muestra `DEM · principal ›`. Los comandos que empiezan por `:` se escriben ahí.

1. Abre **Memoria → Biblioteca de estudio → Añadir libros** en Studio. Selecciona un archivo o varios en el selector de tu dispositivo. En Android, si tu selector solo admite uno, puedes repetir el paso o vincular la carpeta en Termux.
2. Escribe **préstamos en Rust** en el buscador de la biblioteca. En el chat también puedes escribir **¿Qué dice mi PDF sobre préstamos en Rust?**. Las consultas de estudio se guardan en la biblioteca, separadas del historial habitual.
3. Lee el pasaje y compara la página de tu edición con la fecha de consulta del capítulo oficial. El número de página corresponde a la posición física en el PDF, que puede diferir de la numeración impresa.
4. Para obtener una interpretación en español, pulsa **Explicar con IA**. Antes del envío, Studio muestra el proveedor y pide confirmación. Puedes quedarte con las citas y trabajar sin modelo.
5. Cierra DEM, vuelve a abrir el mismo proyecto y despliega **Preguntas de estudio**. Al repetir la pregunta, DEM reutiliza la síntesis si los pasajes se mantienen.

## Muchos libros en una carpeta

Solo la terminal local admite rutas. Si Termux aún no puede leer el almacenamiento compartido, ejecuta una vez `termux-setup-storage` en Bash y concede el permiso de Android. En DEM, elige la carpeta concreta donde tengas tus libros. Esta secuencia supone que se llama `Books`.

```text
:biblioteca vincular ~/storage/shared/Books
:biblioteca
:investigar propiedad en Rust
:biblioteca sincronizar
:biblioteca actualizar
```

**Vincular** recuerda la ruta y comienza la primera lectura. **Sincronizar** vuelve a recorrer las carpetas vinculadas cuando lo pides. Se usan el tamaño y la fecha de modificación para saltar archivos sin cambios. Si un libro cambia conservando esos dos atributos, impórtalo directamente con `:estudiar RUTA`. La firma SHA-256 evita repetir un libro idéntico. Al cambiar un archivo vinculado, se sustituye su índice si la nueva lectura termina correctamente. Las copias independientes se conservan.

**Actualizar** revisa hasta 20 preguntas pendientes y hasta tres capítulos del catálogo por turno. Una entrada nueva también provoca una comprobación local de hasta cinco pendientes. No se mantiene un proceso de vigilancia permanente ni se despierta el teléfono para descargar libros. Si desaparece el archivo de una carpeta, su texto permanece en el índice hasta que lo retires.

| Dentro de DEM | Resultado |
| --- | --- |
| `:estudiar ~/storage/downloads/Manual de Rust.pdf` | Lee un libro. Admite espacios en la ruta. |
| `:estudiar ~/storage/shared/Books` | Recorre una carpeta una vez, sin vincularla. |
| `:biblioteca desvincular 1` | Deja de sincronizar la carpeta 1 y conserva los pasajes. |
| `:biblioteca quitar 3` | Elimina del índice la fuente 3 y sus síntesis relacionadas. Si el archivo sigue en una carpeta vinculada, al sincronizar volverá a entrar. |
| `:biblioteca oficial no` | Desactiva las consultas a la documentación. Puedes seguir buscando en el índice. |
| `:biblioteca oficial si` | Reactiva la comprobación de capítulos al investigar. |
| `:investigar préstamos en Rust, sin conexión` | Muestra citas y pasajes del índice, no síntesis previas de IA. No consulta internet, no envía extractos y no cambia la preferencia del proyecto. |
| `:explicar préstamos en Rust` | Autoriza una explicación con el primer modelo configurado. Envía la pregunta y hasta cuatro extractos si hace falta una lectura nueva. |
| `:biblioteca contexto si` | Permite adjuntar hasta dos lecturas con sus preguntas, citas y títulos a las tareas de IA pertinentes en este proyecto. |
| `:biblioteca contexto no` | Desactiva esa reutilización para tareas futuras. Es el valor inicial. |

## Cómo contrasta la información

DEM divide el texto en pasajes solapados e indexa sus palabras en SQLite FTS5. Busca primero las coincidencias completas, ordenadas por relevancia. Puede traducir términos frecuentes del lenguaje Rust mediante equivalencias como `préstamos` y `borrowing`. Si faltan palabras, identifica resultados parciales. Los extractos son pistas que debes leer en contexto.

Para los temas de Rust reconocidos, DEM puede descargar hasta dos capítulos del [libro oficial del canal estable](https://doc.rust-lang.org/stable/book/) en cada consulta. Se usan direcciones fijas, sin adjuntar los libros ni el texto de tu pregunta al sitio. La petición indica al servidor qué capítulo visitas. El catálogo incluye propiedad, préstamos, lifetimes, traits, tipos, colecciones, errores, concurrencia, async, Cargo y pruebas, entre otros. Especifica **Rust** para distinguirlo de otras materias.

El catálogo adicional reconoce el nombre de la tecnología junto con un concepto. Incluye asyncio y excepciones en Python, concurrencia en Go, narrowing en TypeScript, promesas en JavaScript, corrutinas en Kotlin, transacciones en SQLite, estado en React, reactividad en Vue, consultas de Django y mallas de Blender. Usa por ejemplo `:investigar Python asyncio`. La cobertura se limita a esas guías y a tus documentos importados. Los extractos oficiales pueden estar en inglés.

Una copia oficial se reutiliza durante 24 horas. En la siguiente consulta pertinente DEM intenta revalidarla. Si falla la conexión, conserva la copia anterior y señala la revisión pendiente. Las fechas indican cuándo se leyó el archivo o se consultó la página. Comprueba también `rustc --version` y la edición del proyecto. Las reglas del canal estable pueden diferir de las de una versión antigua.

Otros temas se consultan en tus documentos. Si falta evidencia, añade otra fuente y revisa las preguntas pendientes. La biblioteca hace búsqueda léxica con equivalencias y conserva explicaciones con citas. El modelo base mantiene sus propios parámetros. Una cita comprobada significa que el texto existe en la fuente indicada. La interpretación y la aplicabilidad a otra versión requieren revisión.

## Formatos, límites y privacidad

- PDF con texto seleccionable mediante `pdftotext`. Los escaneos sin capa de texto requieren OCR previo. En libros mixtos se pueden omitir páginas que solo contienen imágenes.
- EPUB sin protección con secciones HTML o XHTML en UTF-8. Se cita la posición en el orden de lectura. TXT y Markdown en UTF-8 se citan por bloque.
- Hasta 64 MiB de archivo y 16 MiB de texto por libro, 10 000 páginas o secciones y 25 000 fragmentos. El límite del lector externo es de 90 segundos. En equipos con poca memoria, divide los tomos grandes. El procesamiento por lotes avanza un libro cada vez.
- El recorrido omite enlaces simbólicos y entradas ocultas. Admite 16 niveles, 50 000 entradas y hasta 100 incidencias por recorrido. Si se alcanza un límite se indica que la lectura fue parcial.
- El índice ocupa espacio local y es legible por procesos con acceso a los datos de Termux. Se guarda en `.presence/memory.db`. No se incluye en la publicación web del proyecto ni en `:respaldo-memoria`. Los resultados del chat normal pueden contener citas si habilitas la reutilización.
- La explicación usa una llamada sin herramientas. DEM rechaza respuestas sin citas textuales válidas o con campos que soliciten acciones. La biblioteca funciona en la interfaz integrada. Si activaste una interfaz de código personalizado, abre `dem --safe-ui --open` para acceder a ella.
- **Vaciar memoria** elimina también el índice, las preguntas, las lecturas, los ajustes y las rutas del proyecto. Se conservan los originales. Para retirar un solo documento, usa **Fuentes guardadas → Quitar**.

## Prueba con una biblioteca temporal

Con el ZIP de pruebas extraído, ejecuta `python lecturas.py` en Bash de Termux. Desde el repositorio puedes usar `python3 tests/lecturas.py --dem target/debug/deus-ex-machina`. Se generan libros sintéticos en una carpeta temporal, con acceso oficial desactivado y sin claves del usuario. Las diez comprobaciones incluyen una pregunta en español sobre una página en inglés, la sincronización y la eliminación del índice de prueba. Si falta Poppler, se indican las tres comprobaciones de PDF pendientes.

En Linux instala `poppler-utils` y Python 3 para leer los dos formatos. `tests/study.py` añade una prueba de rechazo de citas falsas con un proveedor simulado y vistas táctiles en los tres motores.
