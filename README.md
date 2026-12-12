<p align="center">
  <img src="docs/media/retrato-dem.png" width="248" height="248" alt="Autorretrato de DEM generado en Studio. Su emblema aparece entre filamentos cian y violeta.">
</p>

<h1 align="center">Deus Ex Machina</h1>
<p align="center"><strong>Autonomous Cognitive Presence</strong><br>DEM v2.0.0 · Rust · Termux · Linux · Studio web</p>
<p align="center">
  <a href="#inicio-rápido">Instalar</a> ·
  <a href="docs/GUIA.md">Manual</a> ·
  <a href="docs/ARQUITECTURA.md">Arquitectura</a> ·
  <a href="VERIFICACION.md">Pruebas</a> ·
  <a href="CHANGELOG.md">Cambios</a>
</p>

**DEM reúne una conversación persistente, una terminal y un entorno de programación en el navegador.** Puedes empezar desde el teléfono, pedir un cambio en lenguaje natural, revisar el código que lo resuelve y probarlo sin salir del proyecto. El núcleo se ejecuta en tu equipo.

## Qué significa presencia

Una presencia necesita recordar qué estabas construyendo y distinguir dónde estás trabajando. Si preguntas por el color del chat y respondes «cian y violeta» después de reiniciar, importa tanto la respuesta como la pregunta que dejaste pendiente. DEM guarda esa relación por proyecto.

También puede trabajar sobre la interfaz que estás usando. El autorretrato de esta página salió del botón **Guardar PNG** de Studio. Puedes pedirle otra interpretación en la conversación. Para añadir una función nueva, DEM prepara código que puedes probar, activar y retirar.

| Espacio | Qué controlas | Ejemplo |
| --- | --- | --- |
| **Presencia** | Conversación, decisiones, tareas, paleta y fondo | «Quita el efecto glass que cubre el wallpaper» |
| **Terminal** | Directorio de trabajo, comandos y resultados | Crear un comando propio y conectarlo a un botón |
| **Código y Vista** | Archivos del proyecto, cambios propuestos, historial y previsualización | Abrir una página y revisar una edición |
| **DEM Studio** | Fuentes de la interfaz y módulos activos | Añadir un contador antes de Enviar |
| **DEM Core** | Copia editable del motor Rust y pruebas | Probar una mejora y preparar el ejecutable del próximo inicio |
| **Memoria** | Notas, conversaciones, búsquedas, decisiones y rutinas | «¿Dónde nos quedamos?» |

## Inicio rápido

### Android ARM64 con Termux

Para instalar desde la publicación de la versión, guarda **DEM-v2.0.0-Termux.zip** en Descargas. Si hay una sesión anterior, sal con `exit` y cierra su pestaña. Si Termux necesita permiso para leer Descargas, ejecuta `termux-setup-storage`. Instala `unzip` con `pkg install unzip` si hace falta.

```bash
(
  set -e
  archivo=/sdcard/Download/DEM-v2.0.0-Termux.zip
  test -f "$archivo" || { echo "Falta el ZIP de Termux en Descargas"; exit 1; }
  carpeta=$(mktemp -d "$HOME/dem-v200.XXXXXX")
  unzip -q "$archivo" -d "$carpeta"
  bash "$carpeta/abrir.sh"
)
```

Si Android ya lo extrajo, entra en la carpeta donde está `abrir.sh` y ejecuta `bash abrir.sh`. El instalador comprueba la versión y conserva el ejecutable anterior cuando cambia. Para volver a entrar, usa `dem --open`. El enlace local que abre la aplicación es privado y cambia entre sesiones.

### Compilar desde el repositorio

Desde la raíz, donde están `Cargo.toml` y `Cargo.lock`, instala Rust y un compilador C. En Termux puedes usar `pkg install rust clang`. La primera compilación descarga dependencias.

```bash
bash install.sh --build
```

En Termux, ejecuta `dem --version` y `dem --open`. En Linux, la instalación predeterminada se abre con `"$HOME/.local/bin/dem" --open`. Encontrarás la versión en Ajustes y la frase **Deus Ex Machina - Autonomous Cognitive Presence** en la bienvenida. Si el navegador sigue mostrando otra versión, consulta la [guía de actualización](docs/GUIA.md#instalación-y-actualización).

## Primera conversación

Abre **Principal → Presencia**. Envía cada mensaje por separado. Estas secuencias funcionan sin conectar un proveedor.

| Escribe | Comprueba |
| --- | --- |
| ¿Puedes manifestarte de forma virtual? Muéstrame una imagen de cómo te ves. | Aparece un autorretrato simbólico que puedes ampliar y guardar. |
| Eso me gustaría | Obtienes una variante en el mismo hilo. |
| Ahora en dorado | Cambia la paleta del siguiente retrato. |
| Pon un fondo de galaxia con estrellas fugaces | La escena aparece detrás de la conversación. |
| Quita el glass del chat | El fondo queda despejado. Se conservan los mensajes. |
| ¿Puedes cambiar los colores de la UI? | DEM te pregunta por los colores. Puedes cerrar la sesión aquí. |
| Cian y violeta | Al volver al mismo proyecto se aplica la paleta pendiente. |

### Construir una función en vivo

> Crea un botón «Pulso» antes de Enviar que cuente los toques y al llegar a diez muestre «Meta alcanzada».

Abre la propuesta, revisa `modules/pulso.js` y pulsa **Probar y activar**. Toca el botón nueve veces, recarga esa pestaña y vuelve a pulsarlo. El aviso debe aparecer una sola vez, en el décimo toque. Luego prueba «Mueve el botón Pulso a la derecha del logo» y «Elimina el botón Pulso». El [manual de módulos](docs/GUIA.md#crear-funciones-en-vivo) incluye un ejemplo programable.

## Cómo funciona

1. **Interpretación.** DEM busca la pregunta a la que respondes y distingue el chat, los archivos del proyecto, Studio y el núcleo. Si el destino es ambiguo puede pedir una aclaración.
2. **Planificación.** Resuelve localmente las acciones conocidas. Para una petición abierta puede consultar un modelo con una selección de contexto y las herramientas disponibles.
3. **Ejecución.** Un ajuste visual directo puede aplicarse al momento. Las propuestas de código y los comandos que requieren aprobación se presentan para revisión.
4. **Verificación.** Contrasta el resultado con archivos, pruebas o mediciones de la pestaña. Puede informar un resultado parcial si no recibe confirmación visual.
5. **Continuidad.** Guarda el turno, su relación con otros mensajes y las decisiones del proyecto. El historial consultable y el contexto limitado enviado al modelo cumplen funciones distintas.

Lee la [arquitectura](docs/ARQUITECTURA.md) para seguir una petición por el código y conocer los límites de cada parte.

## Modelos y privacidad

Puedes trabajar con funciones locales o configurar Gemini, OpenAI, DeepSeek, MiMo y un servidor local compatible con el adaptador. La disponibilidad de cada modelo depende de tu proveedor. Los modos disponibles son **Automático**, **Un modelo**, **Consenso** y **Agente**.

Desde el intérprete de DEM, `:api set` abre la entrada oculta de Gemini. Para los demás proveedores consulta [Conectar un modelo](docs/GUIA.md#conectar-un-modelo). Las claves se leen del entorno o de la configuración local. El ejemplo distribuido tiene los campos vacíos.

> [!IMPORTANT]
> Si usas un proveedor remoto, puede recibir partes de tus instrucciones, notas, archivos y resultados. Revisa lo que compartes. Las extensiones y las compilaciones ejecutan código real. El laboratorio separa versiones de trabajo y comparte los permisos del proceso. Consulta [Privacidad y recuperación](SECURITY.md).

## Verificar la instalación

```bash
cargo test --locked
cargo build --locked
python3 -B qa/__main__.py --dem ./target/debug/deus-ex-machina
```

| Comprobación | Cobertura |
| --- | --- |
| Núcleo Rust | 51 pruebas de interpretación, memoria, archivos, componentes y recuperación |
| Ejecutable | 51 casos locales con carpetas temporales y sin credenciales |
| Navegador | 13 suites para Chromium, Firefox y WebKit, con tamaños de móvil, tableta y escritorio |
| Cuaderno de aceptación | 87 casos manuales, con un recorrido breve de 20 |

Genera el cuaderno con `python3 -B qa/cuaderno.py` y abre `dist/cuaderno/PRUEBAS.html`. Puedes importar el informe JSON producido por las pruebas locales. Consulta [cómo reproducir los ensayos](VERIFICACION.md) para distinguir las pruebas ejecutadas de las pendientes en dispositivos físicos y proveedores reales.

## Participar y distribuir

- [Manual de usuario](docs/GUIA.md) con terminal, módulos, rutinas, copias y actualización.
- [Guía de contribución](CONTRIBUTING.md) con el entorno de desarrollo y los criterios de revisión.
- [Preparación de la publicación](docs/PUBLICAR.md) con la descripción de GitHub y los paquetes de la versión.
- [Historial de cambios](CHANGELOG.md) y [avisos de dependencias](THIRD_PARTY_NOTICES.txt).

Este paquete no incorpora una licencia nueva para el código de DEM. Al integrarlo, conserva la licencia y los avisos válidos de tu repositorio.
