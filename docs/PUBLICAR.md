# Preparar la publicación de DEM v2.0.0

[Inicio](../README.md) · [Cambios](../CHANGELOG.md) · [Verificación](../VERIFICACION.md)

## Ficha de GitHub

| Campo | Texto sugerido |
| --- | --- |
| Repositorio | Conserva el repositorio que contiene la v1. Para una instalación nueva, el nombre sugerido es `deus-ex-machina`. |
| Descripción corta | DEM es una presencia cognitiva local para Termux y Linux. Combina conversación persistente, terminal y un Studio web que puede modificar, probar y versionar su propia interfaz. |
| Temas | `rust` `termux` `android` `mobile-first` `local-first` `ai-assistant` `developer-tools` `web-ui` `sqlite` `llm` |
| Título de la publicación | DEM v2.0.0 Release · Deus Ex Machina — Autonomous Cognitive Presence |
| Etiqueta | `v2.0.0` |

La imagen que acompaña al README es una exportación real de la función de autorretrato. La descripción corta y los temas se configuran en GitHub.

## Integrar sin sustituir el historial de la v1

El ZIP de GitHub incluye fuentes y archivos de colaboración. Se distribuye sin directorio `.git`. Los comandos siguientes parten de una copia local del repositorio actual con la rama principal actualizada. El paquete se extrae primero en un directorio temporal. La operación conserva archivos que solo existan en la v1. Revísalos antes de publicar para evitar que queden binarios o documentación obsoletos.

1. Haz una copia de seguridad de tu trabajo. Abre la raíz de tu clon. En Termux, comprueba que Git y unzip estén disponibles.
2. Comprueba que `git status --short` esté vacío. Revisa también cualquier archivo ignorado que quieras conservar. Verifica que la licencia y los avisos de la v1 correspondan al proyecto.
3. Cambia la ruta del ZIP si lo guardaste en otra carpeta. Este bloque crea una rama y prepara los archivos del paquete en la copia local.

```bash
(
  set -eu
  paquete=/sdcard/Download/DEM-v2.0.0-GitHub.zip
  test -f "$paquete"
  test -z "$(git status --porcelain)"
  test -z "$(git rev-parse --show-prefix)"
  temporal=$(mktemp -d)
  unzip -q "$paquete" -d "$temporal"
  (cd "$temporal" && sha256sum -c --quiet SHA256SUMS.txt)
  git switch -c release/dem-v2.0.0
  while IFS= read -r ruta; do
    mkdir -p "$(dirname -- "$ruta")"
    cp -p -- "$temporal/$ruta" "$ruta"
  done < "$temporal/packaging/archivos.txt"
  git add --pathspec-from-file="$temporal/packaging/archivos.txt"
  git diff --cached --stat
)
```

4. Comprueba `git diff --cached`. Si tu v1 ya tenía flujos o normas de contribución, compara los dos contenidos y conserva los ajustes propios. Revisa `git ls-files` para identificar archivos antiguos que sigan bajo control de versiones. Las reglas de exclusión no retiran archivos que ya estaban registrados.
5. Ejecuta las [pruebas](../VERIFICACION.md). Cuando hayas verificado los cambios y la licencia, prepara el commit y abre una propuesta para la rama principal. Los comandos siguientes publican la rama en el remoto configurado como `origin`.

```bash
git commit -m "Prepara DEM v2.0.0 con continuidad visual y pruebas móviles"
git push -u origin release/dem-v2.0.0
```

Si prefieres la web, extrae el ZIP y sube el contenido a una rama nueva del mismo repositorio. Comprueba en particular `.github/`, `.gitignore` y `.gitattributes`. El archivo `Cargo.toml` debe quedar en la raíz. Guarda `SHA256SUMS.txt` como comprobante local del paquete.

## Reproducir los paquetes

Usa Python 3.11 o posterior en Linux. El generador trabaja con la lista explícita de `packaging/archivos.txt`. Para reconstruir el repositorio y el kit, ejecuta `python3 -B scripts/empaquetar.py --sin-android`.

Para incluir Android, instala el NDK r27c para Linux x86-64, indica su ruta real y prepara el destino de Rust. La compilación usa API 24 y una alineación de 16 KiB.

```bash
export ANDROID_NDK_HOME="$HOME/android-ndk-r27c"
rustup target add aarch64-linux-android
bash scripts/build-android.sh
python3 -B scripts/empaquetar.py
```

Comprueba los nombres y las sumas impresas. Extrae cada archivo en una carpeta vacía y ejecuta `sha256sum -c --quiet SHA256SUMS.txt` desde allí. Una suma incluida permite detectar daños accidentales. Para comprobar la procedencia, conserva también las sumas obtenidas por el responsable de la publicación.

## Lista de salida

- [ ] El proceso instalado identifica `DEM v2.0.0`. La etiqueta procede del código revisado de la rama principal.
- [ ] El paquete de fuentes contiene `.github` y el manual. La plantilla de proveedores está vacía. Se revisaron archivos, historial y licencia.
- [ ] La actualización desde la v1 se probó con una copia desechable o se declara expresamente que falta esa prueba.
- [ ] Se probó Termux en Android ARM64 y se registraron modelo, navegador y versión, o se indicó que esa prueba queda pendiente.
- [ ] Se revisaron los resultados de CI. El flujo de Android se ejecuta por solicitud manual o en etiquetas que comienzan por v. El flujo prepara artefactos para revisión. Crear una publicación en GitHub sigue siendo una acción manual.
- [ ] Se adjuntaron los tres ZIP identificados a continuación. No adjuntes notas personales, configuraciones ni informes privados.

## Texto sugerido para la publicación

**DEM v2.0.0** lleva la conversación, el terminal y la edición de la interfaz al mismo espacio de trabajo. Esta versión conserva el contexto de los cambios visuales y permite pedirle a DEM un autorretrato directamente en el chat. Cada interpretación se puede ampliar y guardar como PNG.

| Archivo | Para quién |
| --- | --- |
| `DEM-v2.0.0-Termux.zip` | Instalación en Android ARM64 con ejecutable y fuentes |
| `DEM-v2.0.0-GitHub.zip` | Desarrollo, compilación y documentación |
| `DEM-v2.0.0-Pruebas.zip` | Verificación local y cuaderno interactivo |

Se verificaron el motor y la experiencia web sobre Linux con proveedores simulados en los casos que requieren modelo. Consulta el informe de verificación para conocer los límites y el estado de las pruebas con dispositivos reales.
