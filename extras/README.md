# Herramientas opcionales para DEM

## Preparación

Con Node.js 22 o posterior y npm, desde la raíz de la revisión de DEM que incluye estos complementos, ejecuta en Bash:

```bash
(
  set -eu
  umask 077
  destino="$HOME/.local/share/dem-tools"
  mkdir -p "$destino"
  cp extras/{client.mjs,blender.mjs,export_scene.py,package.json,package-lock.json} "$destino/"
  npm ci --ignore-scripts --prefix "$destino"
)
```

La primera instalación descarga dependencias. Las vistas siguientes leen las bibliotecas del equipo. Los proyectos que ya contienen una carpeta `_dem` conservan su carpeta y tienen prioridad sobre los recursos opcionales.

## Vista privada del proyecto

Pide a DEM que cree un proyecto web y abra Vista. Ejemplo de petición:

> Haz una maqueta tridimensional de un jardín en este proyecto con Three.js. Permite girarla con un dedo. Si falta WebGL2, muestra una vista plana.

El archivo de entrada es `index.html`. Para Phaser 3 usa `<script src="./_dem/phaser.js"></script>`. Para Three.js, carga el mapa de importaciones antes de los módulos:

```html
<script type="importmap">{"imports":{"three":"./_dem/three.js"}}</script>
<script type="module">
  import * as THREE from 'three';
  import { GLTFLoader } from './_dem/loaders/GLTFLoader.js';
</script>
```

Las rutas virtuales corresponden a la vista privada. Para exportar o publicar un proyecto, incluye sus dependencias y licencias en el destino. Los módulos gráficos se ejecutan dentro del marco aislado del proyecto.

## Herramientas MCP por entrada y salida estándar

En DEM, `:mcp` enumera los servidores configurados. `:mcp blender` consulta las herramientas de Blender si el ejecutable está en PATH. Cada invocación pasa por la revisión del comando. Revisa la carpeta de trabajo, los argumentos y el nombre del servidor antes de aprobar. El proceso local se ejecuta con los permisos de tu cuenta.

Para agregar un servidor local de confianza, crea `~/.local/share/dem-tools/servers.json` con una ruta absoluta y la lista de herramientas habilitadas. Ejemplo de estructura:

```json
{
  "modelos": {
    "command": "/ruta/absoluta/al/servidor",
    "args": ["--stdio"],
    "tools": ["catalogo"]
  }
}
```

Consulta el catálogo con `:mcp modelos` e invoca la herramienta con `:mcp modelos catalogo {}`. Cada llamada abre una sesión independiente. La respuesta visible incluye texto. Los secretos se administran fuera de las órdenes del chat.

## Exportar desde Blender

Se requiere Blender local con exportación glTF. En el proyecto de destino, con el directorio de trabajo en la raíz del proyecto, prueba:

```text
:mcp blender export_glb {"name":"escena","objects":[{"shape":"cube","color":"#00ACCF"},{"shape":"torus","position":[0,0,2],"color":"#8234BB"}]}
```

Se crea `escena.glb` si el nombre está libre. Se admiten hasta 128 objetos de tipo `cube`, `sphere`, `torus`, `cone` o `cylinder`, posición XYZ, escala XYZ y color RGB hexadecimal. El límite por GLB es 8 MiB. Puedes copiar un GLB exportado en otro equipo al proyecto de Android y abrirlo con GLTFLoader.

## Comprobación reproducible

Desde la raíz del repositorio utiliza `npm ci --prefix extras --ignore-scripts`, `cargo build --locked` y `python3 tests/graphics.py`. La prueba requiere Blender, Node.js y Playwright con Chromium y WebGL2. Se admite `DEM_CHROMIUM` para especificar el ejecutable. El ensayo crea una carpeta temporal, comprueba la aprobación, exporta dos objetos, verifica las llamadas de dibujo de Three.js y comprueba un píxel generado por Phaser.
