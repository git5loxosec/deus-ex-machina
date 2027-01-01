# Publicar DEM v2.0.0

[Repositorio](https://github.com/git5loxosec/deus-ex-machina) · [Publicación existente](https://github.com/git5loxosec/deus-ex-machina/releases/tag/v2.0.0) · [Pruebas](../VERIFICACION.md)

**Descripción sugerida**

> Entorno local de programación para Termux y Linux. DEM combina una terminal, un editor web y memoria por proyecto para planificar tareas, probar cambios y retomar el trabajo desde el móvil.

**Temas sugeridos**

`rust` · `termux` · `android` · `mobile-first` · `local-first` · `developer-tools` · `sqlite` · `ai-assistant`

## Antes de actualizar la publicación

La etiqueta `v2.0.0` ya existe. La cabecera del README apunta al recurso `DEM-v2.0.0-Termux-Android.zip` de esa publicación. Subir código a la rama principal o guardar un artefacto de Actions no actualiza ese recurso.

La revisión conserva la versión solicitada. Al sustituir un recurso con el mismo nombre, publica la fecha, el identificador del commit que lo generó, su SHA-256 y un resumen de cambios. Así quienes ya descargaron v2.0.0 podrán saber qué compilación tienen. Conserva una copia del ZIP anterior. No muevas la etiqueta para actualizar la documentación.

## Integrar el paquete de fuentes

Usa una rama de trabajo de tu clon. Extrae el ZIP en una carpeta nueva y comprueba su contenido antes de copiar los archivos. El repositorio de destino conserva su historial. Los comandos siguientes se ejecutan desde la raíz de un clon limpio en Termux.

```bash
(
  set -e
  test -z "$(git status --porcelain)" || { echo "Revisa los cambios locales antes de continuar"; exit 1; }
  git switch -c revision/studio-v2
  paquete=/sdcard/Download/DEM-v2.0.0-GitHub.zip
  carpeta=$(mktemp -d "$HOME/dem-revision.XXXXXX")
  unzip -q "$paquete" -d "$carpeta"
  (cd "$carpeta" && sha256sum -c --quiet SHA256SUMS.txt)
  while IFS= read -r ruta; do
    mkdir -p "$(dirname -- "$ruta")"
    cp -p -- "$carpeta/$ruta" "$ruta"
  done < "$carpeta/packaging/archivos.txt"
  if git ls-files --error-unmatch SHA256SUMS.txt >/dev/null 2>&1; then
    cp -- "$carpeta/SHA256SUMS.txt" SHA256SUMS.txt
    sha256sum -c --quiet SHA256SUMS.txt
    git add -- SHA256SUMS.txt
  fi
  git add --pathspec-from-file=packaging/archivos.txt
  git diff --cached --check
  git diff --cached --stat
)
```

Revisa el diff completo. La lista solo copia fuentes, documentación, pruebas y configuración pública. Al integrar cambios sobre una versión anterior, revisa también `git ls-files bin requirements.txt SHA256SUMS.txt`. El binario de una entrega anterior y sus sumas pueden quedar obsoletos. Las dependencias de los ensayos de navegador están en `qa/requirements.txt`. Incluye el archivo `LICENSE` de la revisión que distribuyes y conserva `THIRD_PARTY_NOTICES.txt`. No reemplaces la licencia de paquetes históricos ya publicados.

## Generar y verificar los ZIP

Usa Python 3.11 o posterior para el empaquetador. Con Rust estable, el destino `aarch64-linux-android` y el NDK configurado en `ANDROID_NDK_HOME`, ejecuta estos comandos en Linux.

```bash
python3 -B scripts/probar_paquete.py
bash scripts/build-android.sh
python3 -B scripts/empaquetar.py
sha256sum dist/DEM-v2.0.0-*.zip
git rev-parse HEAD
```

Para validar solo el repositorio y las pruebas puedes usar `python3 -B scripts/empaquetar.py --sin-android`. El flujo **DEM CI** también genera Android al ejecutarlo manualmente o al subir una etiqueta de versión. Los archivos quedan disponibles para revisión en Actions.

## Preparar V42 Beta 2

El flujo manual **DEM V42 Beta 2 · Android ARM64** compila el ejecutable en GitHub Actions, verifica el paquete de fuentes, parte del ZIP publicado de Beta 1 y adjunta las fuentes actuales. El resultado `DEM42-Beta-Privada-2-candidate` es un artefacto temporal de Actions, disponible durante 14 días; no crea una etiqueta ni una publicación de GitHub. Comprueba el ZIP y su archivo `.sha256` antes de considerar una publicación.

Este candidato no se prueba en un dispositivo físico. La instalación, la actualización desde Beta 1 y la conservación de proyectos existentes quedan pendientes de esa prueba; no presentes el artefacto como una versión probada o publicada. Para publicarlo más adelante, usa una nueva etiqueta beta, conserva Beta 1 y v2.0.0, y declara expresamente que falta la validación física.

| Archivo | Contenido |
| --- | --- |
| `DEM-v2.0.0-Termux-Android.zip` | Ejecutable Android ARM64, instalador con respaldo, manual y fuentes integradas |
| `DEM-v2.0.0-GitHub.zip` | Repositorio con documentación, licencia, portada, automatizaciones y pruebas |
| `DEM-v2.0.0-Pruebas.zip` | 72 casos automáticos y 100 manuales con un cuaderno sin conexión |

## Lista de salida

- [ ] Comprobar las pruebas en la rama que se desea publicar y revisar los límites en [VERIFICACION.md](../VERIFICACION.md).
- [ ] Probar el ZIP de Termux en un dispositivo físico, con una instalación limpia y una copia de un proyecto anterior.
- [ ] Verificar que el README muestra la portada, el contador de visitas y el enlace directo. El contador depende de un servicio externo.
- [ ] Mantener la ruta de la descarga de Termux. Comprobar que el archivo descargado desde esa ruta tiene el mismo SHA-256 que el nuevo paquete antes de anunciar la actualización.
- [ ] Registrar qué se comprobó con proveedores reales y qué se probó con respuestas simuladas.
