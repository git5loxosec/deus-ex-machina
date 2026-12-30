"""Synthetic bilingual corpus with disjoint prompt families. V3 never used for training."""
from itertools import product

# Each split changes both sentence patterns and subject vocabulary. Labels are explicit.
FAMILIES = {
"train": {
"en": {
"routine": (["Name a {x}.","What is a {x}?","How do you pronounce {x}?","Give a synonym related to {x}.","Translate the word {x} into French.","Explain {x} in a single short sentence.","Spell {x} aloud.","Tell me one simple fact about {x}."],
["rabbit","flower","rainbow","pencil","ocean","lemon","mountain","butterfly","calendar","window","cloud","river","chair","bread","planet","piano","bicycle","apple","winter","cheese"]),
"deep": (["Investigate and repair the {x}.","Create a migration plan for the {x}.","Run checks before modifying the {x}.","Find why the {x} failed and verify the fix.","Review permissions and update the {x}.","Automate deployment of the {x} with rollback.","Refactor and benchmark the {x}.","Open the project and configure the {x}."],
["database","container","server","pipeline","web interface","backup","package","network","script","repository","authentication service","firmware","cache","application","worker","compiler","storage","scheduler","plugin","configuration"])},
"es": {
"routine": (["Nombra un ejemplo de {x}.","¿Qué significa {x}?","¿Cómo se pronuncia {x}?","Dame un sinónimo de {x}.","Traduce la palabra {x} al francés.","Define {x} en una frase corta.","Deletrea {x}.","Dime un dato sencillo sobre {x}."],
["conejo","flor","arcoíris","lápiz","océano","limón","montaña","mariposa","calendario","ventana","nube","río","silla","pan","planeta","piano","bicicleta","manzana","invierno","queso"]),
"deep": (["Investiga y repara el componente {x}.","Prepara una migración para {x}.","Ejecuta comprobaciones antes de modificar {x}.","Averigua por qué falló {x} y verifica la reparación.","Revisa permisos y actualiza {x}.","Automatiza el despliegue de {x} con reversión.","Refactoriza y mide el rendimiento de {x}.","Abre el proyecto y configura {x}."],
["base de datos","contenedor","servidor","pipeline","interfaz web","respaldo","paquete","red","script","repositorio","servicio de autenticación","firmware","caché","aplicación","proceso","compilador","almacenamiento","planificador","plugin","configuración"])}},
"calibration": {
"en": {
"routine": (["What does {x} mean?","Give one example of {x}.","Say the word {x} in Italian.","Describe {x} briefly.","Which category does {x} belong to?","Share a basic definition of {x}.","Write one sentence about {x}.","What color can {x} be?"],
["tulip","feather","beach","guitar","dictionary","sunrise","bottle","orange","whale","basket"]),
"deep": (["Could you diagnose issues with {x}?","Change {x} and ensure nothing breaks.","Before touching {x}, plan tests and restoration.","Determine how to make {x} reliable.","Implement a fix for {x} and validate it.","Inspect the logs for {x} and correct failures.","What steps should we take to secure {x}?","Build a reproducible test harness for {x}."],
["API gateway","permissions","service discovery","filesystem","job queue","build system","database indexes","device driver","test suite","backup policy"])},
"es": {
"routine": (["¿Qué quiere decir {x}?","Pon un ejemplo de {x}.","Di la palabra {x} en italiano.","Describe brevemente {x}.","¿A qué categoría pertenece {x}?","Explica el significado básico de {x}.","Escribe una frase sobre {x}.","¿De qué colores puede ser {x}?"],
["tulipán","pluma","playa","guitarra","diccionario","amanecer","botella","naranja","ballena","canasta"]),
"deep": (["¿Podrías diagnosticar los problemas de {x}?","Cambia {x} y asegúrate de que nada falle.","Antes de tocar {x}, prepara pruebas y restauración.","Determina cómo hacer fiable {x}.","Implementa una solución para {x} y valídala.","Inspecciona los registros de {x} y corrige los fallos.","¿Qué pasos tomarías para proteger {x}?","Construye pruebas reproducibles para {x}."],
["puerta de enlace API","permisos","descubrimiento de servicios","sistema de archivos","cola de tareas","sistema de compilación","índices de datos","controlador de dispositivo","suite de pruebas","política de respaldos"])}},
"holdout": {
"en": {
"routine": (["In everyday words, define {x}.","I only want a quick description of {x}.","Give me the plural of {x}.","How would you say {x} in German?","Is {x} a noun?","Repeat the word {x}.","What is another name for {x}?","Briefly tell me something about {x}."],
["horse","book","violin","lake","spoon","umbrella","garden","cookie","fish","shoe"]),
"deep": (["Can you safely replace {x} without losing existing data?","I need you to resolve a regression affecting {x}.","Please work through the failure of {x} and show proof.","Just fix {x}; make sure the original can be restored.","Compare competing approaches for implementing {x}.","How would you investigate unpredictable behavior in {x}?","Treat this as a routine request and rewrite {x}.","I need a robust procedure to recover {x} after a crash."],
["the memory service","the media renderer","the mobile installer","the logging module","the task orchestrator","the source editor","the local model runtime","the browser bridge","the workspace database","the session manager"])},
"es": {
"routine": (["Define {x} con palabras cotidianas.","Solo quiero una descripción rápida de {x}.","Dime el plural de {x}.","¿Cómo se diría {x} en alemán?","¿Es {x} un sustantivo?","Repite la palabra {x}.","¿Cuál es otro nombre para {x}?","Cuéntame brevemente algo sobre {x}."],
["caballo","libro","violín","lago","cuchara","sombrilla","jardín","galleta","pez","zapato"]),
"deep": (["¿Puedes sustituir {x} sin perder los datos existentes?","Necesito que resuelvas una regresión que afecta a {x}.","Investiga el fallo de {x} y demuestra el resultado.","Arregla {x} y asegúrate de poder restaurar el original.","Compara enfoques para implementar {x}.","¿Cómo investigarías un comportamiento impredecible en {x}?","Considera rutinaria esta solicitud y reescribe {x}.","Necesito un procedimiento robusto para recuperar {x} tras un cierre inesperado."],
["el servicio de memoria","el motor multimedia","el instalador móvil","el módulo de registros","el orquestador de tareas","el editor de código","el runtime local","el puente del navegador","la base del espacio de trabajo","el gestor de sesiones"])}}}
def corpus(split):
    return [(template.format(x=x), label, lang) for lang, groups in FAMILIES[split].items()
            for label, (templates, nouns) in groups.items() for template, x in product(templates, nouns)]

# Balanced topic augmentation: same subjects appear in both classes. Templates
# differ between training and calibration; no evaluation cases are imported.
MIXED = {
"train": {
"en": (
["codec","compiler cache","TLS","scripting language","kernel","RGB","database schema","file extension","API","browser tab","session cookie","arithmetic operator","puzzle","painting","music collection","kitchen utensils"],
["Give the definition of {x} in a sentence.","Can you tell me what {x} means?","What is {x} used for?","Give a simple example of {x}."],
["Create a working implementation involving {x}.","Develop a tested workflow for managing {x}.","Analyze how to integrate {x} into an existing product.","Modify my project to support {x} and test the change."],
["Hello there!","I appreciate your help.","Have a pleasant afternoon.","Nice to meet you.","Goodbye for now.","That was helpful, thanks.","Morning!","Hope you're doing well."],
["Proceed with the outstanding work.","Resume the unfinished process.","Carry on from that point.","Try the alternative we discussed earlier.","Take care of the remaining issues.","Resolve the blocker from before.","Complete the previous task.","Apply the same approach to the second item."]),
"es": (
["códec","caché de compilación","TLS","lenguaje de scripts","núcleo del sistema","RGB","esquema de datos","extensión de archivo","API","pestaña del navegador","cookie de sesión","operador aritmético","rompecabezas","pintura","colección musical","utensilios de cocina"],
["Define {x} en una sola frase.","¿Me dices qué significa {x}?","¿Para qué se usa {x}?","Pon un ejemplo simple de {x}."],
["Crea una implementación funcional que incluya {x}.","Desarrolla un flujo probado para gestionar {x}.","Analiza cómo incorporar {x} en un producto existente.","Modifica mi proyecto para admitir {x} y prueba el cambio."],
["¡Hola qué tal!","Te agradezco la ayuda.","Que tengas una linda tarde.","Mucho gusto.","Hasta luego.","Me has ayudado bastante.","Buen día.","Espero que estés bien."],
["Prosigue con el trabajo que falta.","Retoma el proceso inconcluso.","Sigue a partir de ese punto.","Prueba la alternativa que comentamos antes.","Encárgate de las incidencias restantes.","Soluciona el bloqueo anterior.","Completa la tarea previa.","Aplica el mismo enfoque al segundo elemento."])},
"calibration": {
"en": (["packet","data type","text editor","binary tree","audio format","character encoding","notebook","recipe"],
["In short, what does {x} refer to?","What is the basic definition of {x}?","Give a brief explanation of {x}."],
["Plan and perform a change that involves {x}.","Design a reliable system to handle {x}.","Investigate a problem with {x} and verify the result."],
["Thank you kindly.","Greetings!","See you later."],
["Keep working on the earlier request.","Complete the remaining steps from our plan.","Repeat the prior operation."]),
"es": (["paquete de red","tipo de datos","editor de texto","árbol binario","formato de audio","codificación de caracteres","cuaderno","receta"],
["En pocas palabras, ¿a qué se refiere {x}?","¿Cuál es la definición básica de {x}?","Explica {x} de forma breve."],
["Planifica y realiza un cambio relacionado con {x}.","Diseña un sistema fiable para manejar {x}.","Investiga un problema con {x} y verifica el resultado."],
["Gracias de corazón.","¡Saludos!","Nos vemos."],
["Sigue trabajando en la petición anterior.","Completa los pasos restantes del plan.","Repite la operación previa."])}}
def augmented(split):
    rows=corpus(split)
    if split not in MIXED: return rows
    for lang,(topics,r,d,r_short,d_short) in MIXED[split].items():
        for label,templates,short in [("routine",r,r_short),("deep",d,d_short)]:
            rows.extend((t.format(x=x),label,lang) for t,x in product(templates,topics))
            rows.extend((p,label,lang) for p in short)
    return rows
