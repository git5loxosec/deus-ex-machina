# Deus Ex Machina

**Autonomous Cognitive Presence**

[![Visitas al repositorio](https://hits.dwyl.com/git5loxosec/deus-ex-machina.svg)](https://hits.dwyl.com/git5loxosec/deus-ex-machina)

**[Descargar v2.0.0 original para Termux](https://github.com/git5loxosec/deus-ex-machina/releases/download/v2.0.0/DEM-v2.0.0-Termux.zip)** · [Ver publicación](https://github.com/git5loxosec/deus-ex-machina/releases/tag/v2.0.0) · [Manual](docs/GUIA.md) · [Arquitectura](docs/ARQUITECTURA.md)

DEM es un entorno local para trabajar con código y proyectos desde Android con Termux o desde Linux. Un núcleo Rust coordina la terminal, el historial de trabajo y Studio, una interfaz web diseñada primero para pantallas móviles y adaptable a tabletas y escritorio.

El proyecto llama **presencia** a la capacidad de mantener un objetivo entre sesiones: recordar qué tarea quedó pendiente, sobre qué proyecto o interfaz debe actuar y cómo comprobar si el cambio se aplicó. DEM conserva ese estado localmente para que puedas retomar el trabajo al volver a abrirlo.

## Qué puedes hacer

| Función | Qué ofrece |
| --- | --- |
| **Terminal y proyectos** | Inspeccionar archivos, revisar propuestas de código y ejecutar comandos con los permisos del proceso. |
| **Studio web** | Crear o modificar componentes, estilos y módulos de la interfaz. Probar los cambios y volver a una revisión anterior si hace falta. |
| **Agenda de proyectos** | Organizar pasos, dependencias, bloqueos y recordatorios por proyecto. Revisar el resultado antes de marcar un paso como completado. |
| **Memoria local** | Consultar conversaciones, notas, decisiones y tareas pendientes por proyecto. |
| **Laboratorio** | Probar cambios en copias de trabajo, incluido el núcleo Rust, antes de activar una versión candidata. |
| **Protección y recuperación** | Interrumpir tareas gestionadas, suspender accesos de Studio y recuperar la interfaz integrada. |

## Instalar

### Android ARM64 · Termux

**Nota sobre la descarga:** el ZIP de la publicación original no incluye Termux:API. La integración Android está en el código de esta rama. Si necesitas la integración antes de que se publique el instalador actualizado, compila desde el código fuente siguiendo el [manual](docs/GUIA.md#instalación-y-actualización).

1. Descarga [`DEM-v2.0.0-Termux.zip`](https://github.com/git5loxosec/deus-ex-machina/releases/download/v2.0.0/DEM-v2.0.0-Termux.zip) y **extrae** el ZIP. El paquete incluye el ejecutable precompilado.
2. Si Termux no puede abrir Descargas, ejecuta `termux-setup-storage` y concede el acceso cuando Android lo solicite.
3. En Termux, entra en la carpeta extraída que contiene `abrir.sh` y ejecuta:

   ```bash
   bash abrir.sh
   ```

Sal de cualquier instancia anterior antes de actualizar y conserva tu espacio de trabajo. Para comprobar la versión o abrir Studio de nuevo, usa `dem --version` y `dem --open`.

### Linux · Compilar desde el código fuente

Con Rust y un compilador C instalados:

```bash
git clone https://github.com/git5loxosec/deus-ex-machina.git
cd deus-ex-machina
bash install.sh --build
"$HOME/.local/bin/dem" --open
```

## Integración con Android

Esta compilación incorpora Termux:API para consultar batería y carga y, tras activar las opciones del proyecto, enviar avisos o vibración. También puede usar dictado y síntesis de voz con los permisos del dispositivo. Instala el complemento Android compatible con tu instalación de Termux y ejecuta `pkg install termux-api` en Bash. Dentro de DEM, abre `:android` o **Studio → + → Android y archivos** para comprobar qué funciones están disponibles. Los avisos requieren que DEM siga ejecutándose; Android puede suspenderlo en reposo.

- [Agenda DOT](docs/DOT.md) · [Guía de Android y pruebas en el teléfono](docs/PLAN-ANDROID.md).

## Cómo funciona

La terminal y Studio comparten el mismo motor. Cuando recibe una petición, DEM identifica el objetivo y el entorno al que pertenece: la interfaz activa, un proyecto o su propio núcleo. Puede resolver operaciones conocidas sin un proveedor externo; para tareas abiertas puede consultar un modelo configurado. Después contrasta el resultado con el estado de los archivos, las pruebas o la interfaz, según la tarea. La evidencia disponible determina si el resultado se confirma o queda parcial.

El historial se guarda en SQLite. Las llamadas a un modelo remoto pueden incluir contexto del proyecto; que el núcleo se ejecute en tu equipo no significa que todas las consultas sean locales. Consulta [privacidad y recuperación](SECURITY.md) antes de conectar un proveedor. No compartas claves, bases de datos del espacio de trabajo ni el enlace privado de una sesión de Studio.

## Documentación y desarrollo

- [Manual de usuario](docs/GUIA.md): instalación, modelos, Studio y actualización.
- [Arquitectura](docs/ARQUITECTURA.md): motor de tareas, memoria y ciclo de activación de módulos.
- [Verificación](VERIFICACION.md): pruebas del núcleo, del navegador y de instalación. El ejecutable ARM64 está compilado; la validación en Android físico sigue pendiente.
- [Contribuir](CONTRIBUTING.md) · [Historial de cambios](CHANGELOG.md) · [Licencia MIT](LICENSE).
