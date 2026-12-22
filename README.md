# DEM · Deus Ex Machina

<p align="center">
  <img src="docs/media/dem.svg" alt="Deus Ex Machina · Autonomous Cognitive Presence" width="100%">
  <br>
  <a href="https://hits.dwyl.com/git5loxosec/deus-ex-machina"><img src="https://hits.dwyl.com/git5loxosec/deus-ex-machina.svg" alt="Visitas al repositorio"></a>
</p>

**Autonomous Cognitive Presence** · Android con Termux y Linux

DEM reúne una terminal, un espacio de trabajo y una interfaz web en un núcleo escrito en Rust. Puedes abrir un proyecto desde el teléfono, pedir un cambio en Studio, comprobar el resultado y retomar la tarea en otra sesión. Cada proyecto conserva su historial, sus decisiones y sus pendientes en SQLite.

**[Descargar v2.0.0 para Termux ARM64](https://github.com/git5loxosec/deus-ex-machina/releases/download/v2.0.0/DEM-v2.0.0-Termux-Android.zip)** · [Ver publicación](https://github.com/git5loxosec/deus-ex-machina/releases/tag/v2.0.0) · [Instalación](#instalar) · [Manual](docs/GUIA.md) · [Videos](#dem-en-acción)

> El ZIP corresponde a la publicación v2.0.0. Para probar los cambios posteriores, compila las fuentes de `main`. Consulta el [historial](CHANGELOG.md) y las [pruebas](VERIFICACION.md).

## Qué puedes hacer

| Función | Qué ofrece |
| --- | --- |
| **Terminal y proyectos** | Inspeccionar archivos, revisar propuestas de código y ejecutar comandos con los permisos del proceso. |
| **Studio web** | Crear o modificar componentes, estilos y módulos de la interfaz. Probar los cambios y volver a una revisión anterior si hace falta. |
| **Agenda de proyectos** | Organizar pasos, dependencias, bloqueos y recordatorios por proyecto. Revisar el resultado antes de marcar un paso como completado. |
| **[Plugins](docs/PLUGINS.md)** | Buscar en Gmail, Outlook, Drive y OneDrive, consultar calendarios y GitHub o abrir rutas en Google Maps. |
| **[Biblioteca de estudio](docs/ESTUDIO.md)** | Indexar libros del teléfono, citar páginas y contrastar temas de Rust con capítulos oficiales. |
| **Memoria local** | Consultar conversaciones, notas, decisiones y tareas pendientes por proyecto. |
| **Laboratorio** | Probar cambios en copias de trabajo, incluido el núcleo Rust, antes de activar una versión candidata. |
| **Protección y recuperación** | Interrumpir tareas gestionadas, suspender accesos de Studio y recuperar la interfaz integrada. |
| **[MCP experimental](docs/MCP.md)** | Leer documentos locales de hasta 16 KiB en `mcp-docs` mediante un servidor Filesystem configurado por el usuario. |

## Instalar

### Termux · Si DEM ya está instalado

Si ves **DEM instalado en …/usr/bin/dem**, la compilación terminó. Desde cualquier carpeta de Termux ejecuta lo siguiente.

```bash
"$PREFIX/bin/dem" --open
```

En las próximas sesiones puedes usar `dem --open`. La opción `--open` se escribe después del programa. Si el navegador no se abre automáticamente, abre el enlace privado que imprime DEM en ese mismo teléfono. Comprueba la versión con `"$PREFIX/bin/dem" --version`.

### Termux ARM64 · Instalar el ZIP precompilado

Guarda [`DEM-v2.0.0-Termux-Android.zip`](https://github.com/git5loxosec/deus-ex-machina/releases/download/v2.0.0/DEM-v2.0.0-Termux-Android.zip) en **Descargas**. Esta opción evita compilar Rust en el teléfono. Si ya tienes el ZIP extraído, entra en la carpeta que contiene `abrir.sh` y ejecuta `bash abrir.sh`.

Si conservas el ZIP, instala `unzip` con `pkg install unzip` si hace falta. Si Termux no puede leer Descargas, usa `termux-setup-storage` y concede el acceso. Pega este bloque en Bash. Busca la copia más reciente de la edición Android.

```bash
(
  set -e
  zip=""
  for f in /sdcard/Download/DEM-v2.0.0-Termux-Android*.zip; do
    if [[ -f "$f" && ( -z "$zip" || "$f" -nt "$zip" ) ]]; then zip="$f"; fi
  done
  [[ -n "$zip" ]] || { echo "Falta DEM-v2.0.0-Termux-Android.zip en Descargas"; exit 1; }
  dir=$(mktemp -d "$HOME/dem-v200.XXXXXX")
  unzip -q "$zip" -d "$dir"
  bash "$dir/abrir.sh"
)
```

### Termux · Compilar desde GitHub

Para una primera instalación desde las fuentes, ejecuta el bloque completo en Termux. La primera compilación descarga dependencias y puede tardar varios minutos.

```bash
(
  set -e
  cd "$HOME"
  pkg install git rust clang
  git clone https://github.com/git5loxosec/deus-ex-machina.git
  cd deus-ex-machina
  bash install.sh --build
  "$PREFIX/bin/dem" --version
  "$PREFIX/bin/dem" --open
)
```

Si ya clonaste el repositorio, conserva esa carpeta. Para compilar cambios, entra en ella y ejecuta `bash install.sh --build`. Si la instalación ya terminó, basta con `dem --open`. Puedes comprobar qué copia se ejecuta con `command -v dem`.

### Linux de escritorio · Compilar desde GitHub

Instala Git, Rust, Cargo y un compilador de C. En Linux de escritorio, DEM se instala en `$HOME/.local/bin` de forma predeterminada.

```bash
(
  set -e
  cd "$HOME"
  git clone https://github.com/git5loxosec/deus-ex-machina.git
  cd deus-ex-machina
  bash install.sh --build
  "$HOME/.local/bin/dem" --version
  "$HOME/.local/bin/dem"
)
```

Abre en el mismo equipo el enlace privado de Studio que aparece en la terminal. Si has definido `DEM_BIN_DIR`, usa el ejecutable `dem` de ese directorio en ambas plataformas.

## DEM en acción

[**▶ Ver la galería de videos**](https://git5loxosec.github.io/es/#videos) · [Anuncio de TV](https://git5loxosec.github.io/es/#tv) · [Anuncio vertical](https://git5loxosec.github.io/es/#vertical)

Los dos anuncios de 30 segundos muestran cómo crear y probar un botón en Studio. Explora las cinco funciones en estos clips.

| Clip | Qué verás | Duración |
| --- | --- | --- |
| [Botón a medida](https://git5loxosec.github.io/es/#boton) | Crea un contador de toques y muévelo junto al logo. | 18 s |
| [Plugins](https://git5loxosec.github.io/es/#plugins) | Busca un repositorio en GitHub y prepara una ruta de San Juan a Ponce. | 18 s |
| [Biblioteca](https://git5loxosec.github.io/es/#biblioteca) | Encuentra la hora del rodaje y la página exacta del PDF. | 14 s |
| [Proyectos](https://git5loxosec.github.io/es/#proyectos) | Revisa el plan y aprueba la creación de `idea.txt`. | 16 s |
| [Studio](https://git5loxosec.github.io/es/#studio) | Cambia el fondo del chat por un arcoíris con estrellas. | 14 s |

## Integración con Android

Esta compilación incorpora Termux:API para consultar batería y carga y, tras activar las opciones del proyecto, enviar avisos o vibración. También puede usar dictado y síntesis de voz con los permisos del dispositivo. Instala el complemento Android compatible con tu instalación de Termux y ejecuta `pkg install termux-api` en Bash. Dentro de DEM, abre `:android` o **Studio → + → Android y archivos** para comprobar qué funciones están disponibles. Los avisos requieren que DEM siga ejecutándose. Android puede suspenderlo en reposo.

- [Agenda DOT](docs/DOT.md) · [Guía de Android y pruebas en el teléfono](docs/PLAN-ANDROID.md).

## De tus libros al proyecto

En Termux instala los lectores con `pkg install poppler python`. En **Memoria → Biblioteca de estudio → Añadir libros**, abre uno o varios PDF con texto, EPUB, TXT o Markdown. Prueba **¿Qué dice mi PDF sobre préstamos en Rust?**. DEM indica el pasaje, la página y cuándo consultó el capítulo oficial. Si trabaja sin conexión, conserva las fuentes y deja pendiente lo que necesite revisar.

Para una colección completa, vincula una carpeta accesible desde Termux. Escribe dentro de DEM lo siguiente y adapta la primera ruta.

```text
:biblioteca vincular ~/storage/shared/Books
:investigar préstamos en Rust
:biblioteca sincronizar
:biblioteca actualizar
```

La búsqueda en libros es local. La verificación en línea usa una selección de capítulos del libro oficial de Rust. **Explicar con IA** pide permiso para enviar la pregunta y hasta cuatro extractos al proveedor. También puedes habilitar el uso de lecturas relevantes en futuras tareas del mismo proyecto.

[Formatos, comandos, privacidad y pruebas de estudio](docs/ESTUDIO.md)

## De la nube a tu biblioteca

Desde **+ → Plugins**, elige Drive y conecta tu cuenta. Escribe **Busca en Drive Rust**. Pulsa **Estudiar** junto al libro que quieras consultar y confirma la descarga. Al volver al proyecto puedes recuperar pasajes del índice local incluso si desconectas la cuenta.

| Prueba en Presencia o Termux | Qué ocurre |
| --- | --- |
| `Busca en GitHub rust-lang/rust` | Consulta el repositorio público directamente. |
| `Busca en Gmail is:unread` | Muestra los encabezados de hasta cinco mensajes. |
| `En el proyecto Faro, busca en mi Drive el manual de Rust` | Abre Faro y usa la conexión de ese proyecto. |
| `En el proyecto Faro, busca en mis libros bitácora` | Busca en la biblioteca de Faro, incluso sin modelo. |
| `:onedrive informes` | Busca archivos con el acceso de Microsoft de este proyecto. |
| `Consulta mi calendario de Outlook` | Lista los eventos de los próximos siete días. |
| `¿Cómo llegar a Ponce?` | Prepara un enlace que puedes abrir en Google Maps. |

Las consultas reconocidas usan las API de lectura sin gastar turnos de IA. Los datos privados requieren registrar tu aplicación y autorizar cada servicio. Google Search y Maps se abren mediante enlaces. [Conexión, permisos y límites de los plugins](docs/PLUGINS.md).

<details>
<summary>Ver Plugins en una pantalla de 412 × 915</summary>

<img src="docs/media/DEM-v2.0.0-Plugins.png" width="310" alt="Plugins de Google Workspace, Microsoft 365, GitHub y mapas en una pantalla móvil">

</details>

## Reacciones en el chat

Un «muchas gracias» puede recibir 🙌, un «jajaja» puede recibir 😂 y un «quedó hermoso» puede recibir ❤️. Studio muestra la reacción sobre el mensaje y Termux imprime el emoji. El núcleo reconoce expresiones breves en el dispositivo, sin llamar al proveedor. «Perfecto, cambia el encabezado a verde» conserva su instrucción. Una reacción nunca aprueba un cambio y tampoco sustituye la respuesta a una pregunta pendiente.

## Un mismo hilo de conversación

En un proyecto de demostración, cambia la paleta del chat y ajusta el fondo por separado. Luego consulta el estado: DEM puede comprobar la interfaz activa sin volver a aplicar el cambio. Este recorrido funciona sin conectar un modelo.

Al cambiar de proyecto, DEM consulta el hilo de ese proyecto. Si el destino es ambiguo, puedes aclararlo una vez con **en este chat** o **en mi proyecto**. Los cambios en la apariencia de Studio son compartidos. Las peticiones dirigidas a una web siguen el flujo de archivos del proyecto.

En los cambios confirmados, **Ver comprobación** muestra las medidas del navegador, la revisión y la opción de deshacer. En la terminal sin una pestaña conectada, DEM distingue lo guardado de lo que pudo ver en pantalla.

## Cómo funciona

La terminal y Studio comparten el mismo motor. Cuando recibe una petición, DEM identifica el objetivo y el entorno al que pertenece: la interfaz activa, un proyecto o su propio núcleo. Puede resolver operaciones conocidas sin un proveedor externo; para tareas abiertas puede consultar un modelo configurado. Después contrasta el resultado con el estado de los archivos, las pruebas o la interfaz, según la tarea. La evidencia disponible determina si el resultado se confirma o queda parcial.

El historial se guarda en SQLite. Las llamadas a un modelo remoto pueden incluir contexto del proyecto; que el núcleo se ejecute en tu equipo no significa que todas las consultas sean locales. Consulta [privacidad y recuperación](SECURITY.md) antes de conectar un proveedor. No compartas claves, bases de datos del espacio de trabajo ni el enlace privado de una sesión de Studio.

## Documentación y desarrollo

- [Manual de usuario](docs/GUIA.md): instalación, modelos, Studio y actualización.
- [Arquitectura](docs/ARQUITECTURA.md): motor de tareas, memoria y ciclo de activación de módulos.
- [Cliente MCP experimental](docs/MCP.md) · lectura de documentos con un servidor Filesystem local.
- [Gateway y Daemon (experimental)](docs/GATEWAY.md): API local versionada y ciclo de vida supervisado.
- [Auditoría funcional](docs/AUDITORIA.md) · correcciones, resultados y pruebas pendientes en Android.
- [Verificación](VERIFICACION.md) · pruebas reproducibles del núcleo, del navegador y de instalación.
- [Contribuir](CONTRIBUTING.md) · [Historial de cambios](CHANGELOG.md) · [Licencia PolyForm Noncommercial 1.0.0](LICENSE).

## Licencia

El código propio de DEM a partir de este cambio se ofrece bajo [PolyForm Noncommercial 1.0.0](LICENSE). Puedes usarlo, estudiar su código, modificarlo y compartirlo conforme a la licencia. La licencia no concede permiso para vender DEM o sus derivados ni para ofrecerlos como un servicio de pago. Cualquier permiso comercial adicional debe obtenerse por separado del titular de los derechos.

Las copias y versiones ya distribuidas bajo la [licencia MIT anterior](https://github.com/git5loxosec/deus-ex-machina/blob/d7c6cdc9cb5d10915fff9f0aaf4343b3effeef67/LICENSE) conservan sus permisos. Las dependencias y componentes de terceros mantienen [sus propias licencias y avisos](THIRD_PARTY_NOTICES.txt).
