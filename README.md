# DEM · Deus Ex Machina

<p align="center">
  <img src="docs/media/dem.svg" alt="Deus Ex Machina · Autonomous Cognitive Presence" width="100%">
  <br>
  <a href="https://hits.dwyl.com/git5loxosec/deus-ex-machina"><img src="https://hits.dwyl.com/git5loxosec/deus-ex-machina.svg" alt="Visitas al repositorio"></a>
</p>

**Español** · [English](README.en.md)

# Presencia Cognitiva Autónoma

DEM reúne un motor en Rust, una terminal y Studio, una interfaz web para Android con Termux y para Linux. Cada proyecto conserva en SQLite su historial, sus decisiones y sus tareas pendientes.

## La idea

Un proyecto puede durar cientos de conversaciones. Si hoy falla una compilación, mañana lo importante es saber qué comprobación falló y qué cambió desde entonces. DEM busca retomar el trabajo justo ahí.

* **Presencia** significa continuidad. Cada proyecto conserva su contexto entre sesiones, incluso si Android detiene el proceso.
* **Cognitiva** describe cómo DEM debe relacionar la intención, las restricciones y la evidencia. Interpreta la petición, planifica, ejecuta, comprueba el resultado y registra lo aprendido.
* **Autónoma** significa avanzar hacia un objetivo autorizado, detectar cuándo falta información y detenerse cuando los permisos o la evidencia sean insuficientes.

**Misión** — Ayudar a las personas a completar y verificar trabajo real desde el teléfono, conservando el control de sus archivos, decisiones y herramientas.

**Visión** — Un entorno local persistente que adapte su interfaz, sus herramientas y su razonamiento a cada proyecto, aprenda de los errores y explique sus acciones.

**Objetivo** — Poder reabrir un proyecto, recuperar el último estado verificado, completar el siguiente paso autorizado y revisar o revertir los cambios compatibles. Medimos el avance por tareas resueltas, recuperación segura, precisión en casos nuevos y latencia bajo carga.

## Qué puedes probar

Inspecciona archivos, organiza tareas y ejecuta comandos con los permisos del proceso. Modifica componentes de Studio y recupera una revisión anterior. Indexa libros en la [biblioteca de estudio](docs/ESTUDIO.md). Prueba el [cliente MCP experimental](docs/MCP.md) con un servidor local de archivos configurado. Los [plugins externos](docs/PLUGINS.md) requieren configuración y pueden usar la red. La actividad continua en segundo plano y la mejora autónoma general siguen siendo metas de investigación.

## Beta privada 1 · V42

Esta copia de las fuentes excluye el paquete de ejecución privado. La [versión pública](https://github.com/git5loxosec/deus-ex-machina/releases/tag/v2.0.0) es una compilación independiente. Para la beta usa Android ARM64, Termux y Termux:API del mismo origen, Python 3.11 o posterior, unzip, el paquete termux-api y unos 850 MB libres además del ZIP. Guarda el paquete verificado en Descargas. Usa un proyecto de prueba y mantén privada la URL de sesión de Studio.

```bash
cd /sdcard/Download && unzip -p DEM42-Beta-Privada-1.zip iniciar.sh | bash
```

Para reabrir usa `bash ~/DEM42/abrir.sh`. Los proyectos anteriores no se importan automáticamente.

En un teléfono, 51 de 60 respuestas tardaron menos de 500 ms. Mejoró la mediana y empeoró el percentil 95. [Condiciones y límites del ensayo](docs/V42.md).

[Instalación pública, compilación en Linux y videos](GUIA-v2.md) · [Arquitectura](docs/ARQUITECTURA.md) · [Seguridad](SECURITY.md) · [Contribuir](CONTRIBUTING.md)

[PolyForm Noncommercial 1.0.0](LICENSE) · [Third-party notices / Avisos de terceros](THIRD_PARTY_NOTICES.txt)
