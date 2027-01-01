# DEM · Deus Ex Machina

<p align="center">
  <img src="docs/media/dem.svg" alt="Deus Ex Machina · Autonomous Cognitive Presence" width="100%">
  <br>
  <a href="https://hits.dwyl.com/git5loxosec/deus-ex-machina"><img src="https://hits.dwyl.com/git5loxosec/deus-ex-machina.svg" alt="Visitas al repositorio"></a>
</p>

**[DEM V42 · Beta pública 1](https://github.com/git5loxosec/deus-ex-machina/releases/tag/v42-beta.1)** · [Descargar Android ARM64 · 455 MB](https://github.com/git5loxosec/deus-ex-machina/releases/download/v42-beta.1/DEM42-Beta-Privada-1.zip) · [Estable v2.0.0](https://github.com/git5loxosec/deus-ex-machina/releases/tag/v2.0.0)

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

DEM admite proveedores locales y remotos configurables: OpenRouter, Hugging Face, NVIDIA NIM y Google AI Studio (Gemini). Las rutas gratuitas, el consentimiento para compartir contexto y la política de costes se verifican por separado; consulta la [guía de configuración](docs/GUIA.md#conectar-un-modelo) antes de habilitar una API.

## Instalar V42 en Termux

Usa Android ARM64 sin root, Termux y Termux:API del mismo origen y unos 1,4 GB libres. El comando descarga la beta pública, comprueba su SHA-256 y abre Studio. Conserva el nombre original del ZIP para que el instalador lo encuentre. Usa un proyecto de prueba y mantén privada la URL de sesión.

```bash
cd "$HOME" && pkg install -y curl unzip python termux-api && curl -fL --retry 3 -o DEM42-Beta-Privada-1.zip https://github.com/git5loxosec/deus-ex-machina/releases/download/v42-beta.1/DEM42-Beta-Privada-1.zip && echo "45f65a08ef7188b5e37e33da87f72834cc1a1f15301f5a1ebbd82485e074efbd  DEM42-Beta-Privada-1.zip" | sha256sum -c - && unzip -p DEM42-Beta-Privada-1.zip iniciar.sh | bash
```

Para reabrir usa `bash ~/DEM42/abrir.sh`. Los proyectos anteriores no se importan automáticamente.

En un teléfono, 51 de 60 respuestas tardaron menos de 500 ms. Mejoró la mediana y empeoró el percentil 95. [Condiciones y límites del ensayo](docs/V42.md).

[Instalación de v2.0.0, compilación en Linux y videos](GUIA-v2.md) · [Arquitectura](docs/ARQUITECTURA.md) · [Seguridad](SECURITY.md) · [Contribuir](CONTRIBUTING.md)

[PolyForm Noncommercial 1.0.0](LICENSE) · [Third-party notices / Avisos de terceros](THIRD_PARTY_NOTICES.txt)
