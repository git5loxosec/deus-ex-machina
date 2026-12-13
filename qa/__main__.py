"""DEM v2.0.0. Pruebas locales de aceptación con Python 3.9 o posterior.
Ejecutar directamente el ZIP con python o, una vez extraído, python __main__.py.
Solo usa copias temporales y el binario local indicado. No conecta proveedores.
"""
import argparse
import datetime
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path
import visuales

VERSION = 'DEM v2.0.0'
LEMA = 'Deus Ex Machina - Autonomous Cognitive Presence'
CASOS = []
def caso(titulo):
    def registrar(f):
        CASOS.append((titulo, f))
        return f
    return registrar

def comprobar(bien, detalle):
    if not bien:
        raise AssertionError(detalle)

class Entorno:
    def __init__(self, ejecutable, ruta):
        self.exe, self.ruta = ejecutable, Path(ruta)
        self.ruta.mkdir(exist_ok=True)
        self.base = self.ruta / 'trabajo'
        self.proyectos = self.base / 'projects'
        self.principal = self.proyectos / 'principal'
        self.studio = self.proyectos / 'dem-studio'
        self.core = self.proyectos / 'dem-core'
        self.env = {k: os.environ[k] for k in (
            'PATH','LANG','LC_ALL','TZ','PREFIX','LD_LIBRARY_PATH','LD_PRELOAD',
            'TERMUX_VERSION','ANDROID_ROOT','ANDROID_DATA') if k in os.environ}
        self.env.update(HOME=str(self.ruta),TMPDIR=str(self.ruta),DEM_BIN_DIR=str(self.ruta/'bin'),
                        XDG_CONFIG_HOME=str(self.ruta/'cfg'),DEM_WORKSPACE=str(self.base))

    def consulta(self, frase, proyecto='principal', exito=True):
        args = [self.exe, '--project', proyecto,'-q', frase] if frase!='--version' else [self.exe, frase]
        p = subprocess.run(args, cwd=self.ruta, env=self.env, capture_output=True, text=True,
                           encoding='utf-8', timeout=25)
        comprobar((p.returncode==0)==exito, 'Salida inesperada en '+frase.split()[0]+' (código '+str(p.returncode)+')')
        return p.stdout+p.stderr

    def ui(self, proyecto='principal'):
        texto=self.consulta(':ui',proyecto)
        return json.JSONDecoder().raw_decode(texto[texto.index('{'):])[0]

    def ver(self, proyecto='principal'):
        return self.ui(proyecto)['apariencia']

    def aprobar(self, salida, proyecto='principal', aceptar=True):
        m=re.search(r':approve ([a-zA-Z0-9]+)',salida)
        comprobar(m and '[pending]' in salida,'Falta la propuesta pendiente')
        return self.consulta((':approve ' if aceptar else ':reject ')+m[1],proyecto)

@caso('Ejecutable, estado y código fuente coinciden')
def version(t):
    comprobar(t.consulta('--version').strip()==VERSION and VERSION in t.consulta(':status'), 'La versión de la terminal no coincide')
    t.consulta(':source')
    comprobar('version = "2.0.0"' in (t.core/'Cargo.toml').read_text(),'El proyecto de Rust es de otra versión')

@caso('Identidad de la bienvenida en Studio y DEM Core')
def identidad(t):
    t.consulta(':source')
    for p in [t.studio/'index.html', t.core/'studio/index.html']:
        texto=p.read_text()
        comprobar(texto.count(LEMA)==1 and not re.search(r'Presencia activa\s*·\s*v?\d',texto),'La bienvenida contiene una etiqueta antigua')

@caso('Saludo sin pregunta pendiente')
def saludo(t):
    comprobar('[done]' in t.consulta('Hola') and 'waiting' not in t.consulta(':objetivos'),'Saludo pendiente')

@caso('Wallpaper de galaxia en el chat, sin editar la web')
def wallpaper(t):
    t.consulta(':projects')
    web=t.principal/'index.html'
    web.write_text('<p>TEST_01</p>')
    s=t.consulta('¿Puedes agregar un wallpaper al fondo?')
    comprobar('Sin confirmación' in s and t.ver()['scene']['wallpaper']=='cosmos','Fondo o estado de verificación incorrecto')
    comprobar(web.read_text()=='<p>TEST_01</p>' and not (t.principal/'style.css').exists(),'Se modificó el proyecto')

@caso('Repeticiones y preguntas sobre el fondo sin duplicar cambios')
def seguimiento(t):
    frase='¿Puedes agregar un wallpaper al fondo?'
    t.consulta(frase)
    primera=t.ui()
    t.consulta(frase)
    tras_repetir=t.ui()
    comprobar(primera['apariencia']==tras_repetir['apariencia'],'La segunda orden alteró la apariencia')
    for texto in ['Y el wallpaper?', '???','Hablo de este chat']:
        comprobar('Galaxia' in t.consulta(texto),'Perdió el contexto visual')
    actual=t.ui()
    comprobar(tras_repetir['revision']==actual['revision'] and primera['apariencia']==actual['apariencia'],'Una consulta produjo cambios')
    t.consulta(':ui deshacer')
    comprobar(t.ver()['scene']['wallpaper']=='none','Repetir la orden duplicó el historial de deshacer')

@caso('Quitar el cristal conservando el fondo y las estrellas')
def cristal(t):
    t.consulta('Pon un fondo de aurora con estrellas')
    antes=t.ver()['scene']
    t.consulta('Por favor remueve el efecto glass que cubre el wallpaper')
    nuevo=t.ver()
    comprobar(nuevo['clear_chat'] and nuevo['scene']==antes,'Cambió el fondo o permanece el cristal')

@caso('Negación, deshacer y rehacer')
def deshacer(t):
    t.consulta('Pon un fondo de galaxia con estrellas fugaces')
    t.consulta('Quita el glass del chat')
    t.consulta('No quites el fondo')
    comprobar(t.ver()['scene']['wallpaper']=='cosmos','Interpretó una negación como orden')
    t.consulta(':ui deshacer')
    comprobar(not t.ver()['clear_chat'],'No se deshizo el último cambio')
    t.consulta(':ui rehacer')
    comprobar(t.ver()['clear_chat'],'No se recuperó el cambio')

PREGUNTA='Hola dem, puedes cambiar los colores de la UI?'
@caso('Pregunta abierta y respuesta tras reiniciar el proceso')
def paleta(t):
    comprobar('[waiting]' in t.consulta(PREGUNTA),'El turno se cerró antes de responder')
    t.consulta('Cian y violeta')
    c=t.ver()['colors']
    comprobar((c.get('accent'), c.get('secondary'))==('#00E5FF','#8B5CF6'),'Paleta incorrecta')
    comprobar('waiting' not in t.consulta(':objetivos'),'La pregunta sigue abierta')

@caso('Invertir la paleta por referencia')
def revertir(t):
    t.consulta(PREGUNTA)
    t.consulta('Cian y violeta')
    t.consulta('Al revés')
    c=t.ver()['colors']
    comprobar(c.get('accent')=='#8B5CF6' and c.get('secondary')=='#00E5FF','Los dos colores no se intercambiaron')

@caso('Aclaración explícita por ID después de una pausa')
def retomar(t):
    t.consulta(PREGUNTA)
    m=re.search(r'(\w+) · waiting', t.consulta(':objetivos'))
    comprobar(m,'Falta el identificador')
    t.consulta(':remember Nota de prueba')
    t.consulta(':responder '+m[1]+' Cian y violeta')
    comprobar(t.ver()['colors'].get('secondary')=='#8B5CF6','La respuesta se asoció a otra tarea')

@caso('Notas fijadas, lectura y retirada selectiva')
def nota(t):
    t.consulta(':remember Atolón 302')
    t.consulta(':remember Faro 104')
    m=re.search(r'#(\d+) Atolón',t.consulta(':memory'))
    comprobar(m,'No aparece la nota fijada')
    t.consulta(':forget '+m[1])
    s=t.consulta(':memory')
    comprobar('Faro 104' in s and 'Atolón' not in s,'Se retiró la nota equivocada')

@caso('Decisión, resumen, búsqueda sin tilde e historial')
def decision(t):
    t.consulta('Recuerda que el proyecto se llama Brújula 73')
    for q in [':contexto',':recordar brujula',':find brujula',':history']:
        comprobar('Brújula 73' in t.consulta(q),'Falta la decisión en '+q)

@caso('Recuperación de una decisión tras 30 turnos')
def larga(t):
    t.consulta('Recuerda que el proyecto se llama Guayacán 724')
    for _ in range(30):
        t.consulta('Hola')
    comprobar('Guayacán 724' in t.consulta(':recordar guayacan'),'El buscador perdió una decisión antigua')

@caso('Notas privadas por proyecto y apariencia compartida')
def separar(t):
    t.consulta(':new Isla')
    t.consulta(':remember Faro 104')
    t.consulta('Pon un fondo de aurora')
    comprobar('isla' in t.consulta(':projects') and 'Faro' not in t.consulta(':memory','isla'),'Se mezclaron notas')
    comprobar('aurora' in t.consulta(':ui','isla') and 'Faro' in t.consulta(':memory'),'Se perdió el estado')

@caso('Respaldo y recuperación en un espacio vacío')
def respaldo(t):
    t.consulta(':remember Faro 104')
    t.consulta('Recuerda que el proyecto se llama Brújula 73')
    identificador=re.search(r'Respaldo local ([a-f0-9]{16})',t.consulta(':respaldo-memoria'))
    comprobar(identificador,'No hay identificador de copia')
    copia=Entorno(t.exe,t.ruta/'destino')
    copia.consulta(':projects')
    fichero='.presence/historial-'+identificador[1]+'.jsonl'
    (copia.principal/'.presence').mkdir(exist_ok=True)
    shutil.copyfile(t.principal/fichero,copia.principal/fichero)
    copia.consulta(':restaurar-memoria '+identificador[1])
    comprobar('Faro 104' in copia.consulta(':memory') and 'Brújula 73' in copia.consulta(':contexto'),'Recuperación incompleta')
    copia.consulta(':restaurar-memoria '+identificador[1],exito=False)
    comprobar(copia.consulta(':memory').count('Faro 104')==1,'Se duplicó una nota en un espacio ocupado')

@caso('Inventario, lectura y búsqueda de archivos')
def archivos(t):
    t.consulta(':projects')
    (t.principal/'prueba.js').write_text("function saluda(){return 'Dátil 37'}")
    for consulta,datos in [(':files','prueba.js'),(':read prueba.js','Dátil 37'),(':search Dátil','prueba.js')]:
        comprobar(datos in t.consulta(consulta),'No se encuentra el contenido con '+consulta)

@caso('Mapa de símbolos y actualización incremental')
def mapa(t):
    t.consulta(':projects')
    p=t.principal/'prueba.js'
    p.write_text('function faro(){return 3}')
    comprobar('faro' in t.consulta(':mapa faro'),'Falta el primer símbolo')
    p.write_text('function archipielago(){return 41}')
    resultado=t.consulta(':mapa archipielago')
    comprobar('archipielago' in resultado and 'prueba.js' in resultado,'El mapa sigue desactualizado')

@caso('Rutina manual persistente')
def rutina(t):
    t.consulta(':rutina Noche | Pon un fondo de aurora con estrellas')
    comprobar('Noche' in t.consulta(':rutinas'),'Rutina ausente')
    t.consulta(':hacer Noche')
    s=t.ver()['scene']
    comprobar(s['wallpaper']=='aurora' and s['effect']=='stars','La rutina no produjo el estado previsto')


@caso('Descartar una acción antes de ejecutarla')
def rechazar(t):
    prop=t.consulta(':run printf SOLO_PRUEBA')
    comprobar('SOLO_PRUEBA' in t.consulta(':pending') and 'exit=' not in prop,'Falta la revisión')
    comprobar('[rejected]' in t.aprobar(prop,aceptar=False) and 'Sin propuestas' in t.consulta(':pending'),'La propuesta siguió pendiente')

@caso('Aprobar una orden inocua y comprobar su salida')
def aprobar(t):
    prop=t.consulta(':run printf HOLA_DEM')
    comprobar('run_shell · printf HOLA_DEM · pending' in prop,'La orden propuesta cambió')
    resp=t.aprobar(prop)
    comprobar('exit=0' in resp and resp.count('HOLA_DEM')>=2,'No se observó la salida de printf')

@caso('Cambiar de carpeta y regresar al proyecto')
def directorio(t):
    t.consulta(':projects')
    (t.principal/'muestra').mkdir()
    for p,esperado in [('muestra','/principal/muestra'),('@','/projects/principal')]:
        t.aprobar(t.consulta(':cd '+p))
        comprobar(esperado in t.consulta(':status').split('Directorio · ')[-1].splitlines()[0] and (p!='@' or '/principal/muestra' not in t.consulta(':status')),'El directorio no coincide')

@caso('Crear, invocar, actualizar y retirar un comando propio')
def comando(t):
    for etiqueta in ('SALIDA_A','SALIDA_B'):
        s=t.consulta(':comando testlocal printf '+etiqueta)
        t.aprobar(s,'dem-core')
        comprobar(':ejecutar testlocal' in t.consulta(':comandos'),'Comando ausente')
        p=t.consulta(':ejecutar testlocal')
        comprobar('run_shell · printf '+etiqueta+' · pending' in p,'Revisión incorrecta')
        salida=t.aprobar(p)
        comprobar('exit=0' in salida and salida.count(etiqueta)>=2,'Salida incorrecta')
    t.aprobar(t.consulta(':eliminar-comando testlocal'),'dem-core')
    comprobar(':ejecutar testlocal' not in t.consulta(':comandos'),'Sigue registrado')

@caso('Borrador de contador, movimiento y retirada')
def contador(t):
    p=t.consulta('Crea un botón «Pulso» antes de Enviar que cuente los toques y al llegar a diez muestre «Meta alcanzada»')
    archivo=t.studio/'modules/pulso.js'
    comprobar(not archivo.exists(),'El borrador cambió antes de aprobar')
    t.aprobar(p,'dem-studio')
    codigo=archivo.read_text()
    comprobar('Meta alcanzada' in codigo and 'total === 10' in codigo and '#send' in codigo,'Plan incompleto')
    t.aprobar(t.consulta('Mueve el botón «Pulso» a la derecha del logo','dem-studio'),'dem-studio')
    comprobar('#brand' in archivo.read_text() and 'after' in archivo.read_text(),'Anclaje incorrecto')
    t.aprobar(t.consulta(':quitar pulso','dem-studio'),'dem-studio')
    comprobar(not archivo.exists(),'El módulo sigue en disco')

@caso('Crear y retirar un menú en el borrador de Studio')
def menu(t):
    prop=t.consulta('Crea un menú «Atajos» en la cabecera con Terminal y Memoria')
    t.aprobar(prop,'dem-studio')
    p=t.studio/'modules/atajos.js'
    comprobar('memory' in p.read_text() and 'terminal' in p.read_text(),'Faltan destinos')
    t.aprobar(t.consulta('Quita el menú «Atajos»','dem-studio'),'dem-studio')
    comprobar(not p.exists(),'El menú no se retiró')

@caso('Añadir, editar y retirar un bloque de CSS')
def css(t):
    for consulta, esperado in [(':css borde #brand { border-bottom: 3px solid #21ffbb; }','3px solid #21ffbb'),(':editar studio.css 3px solid #21ffbb => 5px solid #21ffbb','5px solid #21ffbb'),(':quitar borde',None)]:
        t.aprobar(t.consulta(consulta),'dem-studio')
        s=(t.studio/'studio.css').read_text()
        comprobar(esperado in s if esperado else 'DEM:borde' not in s,'CSS diferente al pedido')

@caso('Propuesta HTML sin afectar los archivos de Principal')
def html(t):
    t.aprobar(t.consulta(':html aviso <div id="localNote">Prueba local</div>'),'dem-studio')
    comprobar('localNote' in (t.studio/'index.html').read_text() and not (t.principal/'index.html').exists(),'Destino incorrecto')
    t.aprobar(t.consulta(':quitar aviso'),'dem-studio')
    comprobar('localNote' not in (t.studio/'index.html').read_text(),'Quedó el HTML')

@caso('Preparar la verificación del núcleo y cancelarla')
def nucleo(t):
    t.consulta(':source')
    p=t.consulta(':core check','dem-core')
    comprobar('cargo check --locked' in p,'La propuesta de Cargo no coincide')
    comprobar('[rejected]' in t.aprobar(p,'dem-core',False),'No se canceló')
    comprobar(not (t.core/'target').exists(),'Se inició la compilación')

@caso('Protección y recuperación manual solo en el espacio temporal')
def proteccion(t):
    t.consulta(':remember Faro 104')
    t.consulta(':proteger')
    comprobar('En contención' in t.consulta(':defensa'),'No se activó la pausa')
    t.consulta(':recuperar CONFIRMAR')
    comprobar('Activa' in t.consulta(':defensa') and 'Faro 104' in t.consulta(':memory'),'No se recuperó el estado esperado')

@caso('Restaurar la apariencia en el espacio temporal')
def reset(t):
    t.consulta('Pon un fondo de aurora con estrellas')
    t.consulta(':reset-ui')
    s=t.ver()['scene']
    comprobar(s['wallpaper']=='none' and s['effect']=='none','Quedaron efectos activos')

@caso('Manifestación y dos respuestas breves sin tocar la página')
def retrato(t):
    t.consulta(':projects')
    p=t.principal/'index.html'
    p.write_text('<p>Isla</p>')
    for frase in ['Puedes manifestarte en de forma virtual? Me refiero a mostrar una imagen de como te sientes que eres?', 'Eso me gustaría','Eso me gustaría','Ahora en dorado']:
        r=t.consulta(frase)
        comprobar('[done]' in r and 'Autorretrato' in r and 'PNG' in r, 'No se generó el autorretrato local')
    comprobar(p.read_text()=='<p>Isla</p>' and not (t.principal/'style.css').exists(),'La imagen terminó en el proyecto')

@caso('Una aceptación sin referente no toca el proyecto')
def referencia(t):
    t.consulta('Hola')
    r=t.consulta('Eso me gustaría')
    comprobar('[waiting]' in r and 'Autorretrato' not in r and 'list_dir' not in r,'Interpretó una respuesta ambigua como una acción')
    comprobar('Sin propuestas' in t.consulta(':pending'),'Hay una propuesta de código inesperada')

@caso('Agenda por proyecto, sin contaminación al cambiar')
def agenda_proyectos(t):
    t.consulta('Crea un proyecto llamado Brisa')
    t.consulta('Añade una tarea Preparar el índice')
    t.consulta('Añade una tarea Terminar la maqueta','brisa')
    lista=t.consulta('¿Cómo van mis proyectos?')
    comprobar('Preparar el índice' in lista and 'Terminar la maqueta' in lista,'La vista global está incompleta')
    comprobar('Preparar el índice' not in t.consulta('Retoma el proyecto Brisa'),'Se mezclaron proyectos')

@caso('Prioridad, bloqueo y desbloqueo de tareas')
def agenda_orden(t):
    t.consulta(':tarea Portada')
    t.consulta(':tarea Texto')
    t.consulta('Prioriza la tarea 2')
    comprobar('Siguiente paso · #2' in t.consulta('¿Qué sigue?'),'La prioridad no se aplicó')
    t.consulta('Bloquea la tarea 2 por falta de datos')
    comprobar('Siguiente paso · #1' in t.consulta(':tareas'),'Se eligió un paso bloqueado')
    comprobar('Siguiente paso · #2' in t.consulta(':reabrir 2'),'No se reabrió el paso')

@caso('Recordatorio persistente y cambio de fecha')
def agenda_fechas(t):
    t.consulta('Recuérdame revisar el informe mañana a las 10:30')
    comprobar('10:30' in t.consulta(':tareas'),'Se perdió la hora')
    t.consulta(':vence 1 2020-01-01 09:00')
    comprobar('vencida' in t.consulta(':tareas'),'Falta el aviso')
    t.consulta(':vence 1 en 1 hora')
    comprobar('Vencimientos 0' in t.consulta(':agenda').splitlines()[0],'El aviso no se pospuso')

@caso('Plan sin proveedor, autorización y archivo verificado')
def agenda_propuesta(t):
    t.consulta('Planifica crear el archivo nota.txt con el texto Hola DEM')
    t.consulta(':paso 2',exito=False)
    t.consulta('Ejecuta el siguiente paso')
    proposal=t.consulta(':paso')
    file=t.principal/'nota.txt'
    comprobar(not file.exists(),'Se escribió antes de aprobar')
    out=t.aprobar(proposal)
    comprobar('Texto comprobado' in out and file.read_text()=='Hola DEM','El archivo no coincide')
    t.consulta(':paso')
    comprobar('3 de 3' in t.consulta('Retoma donde lo dejamos'),'El plan quedó abierto')
    file.write_text('Se añadió texto a Hola DEM',encoding='utf-8')
    comprobar('El contenido cambió' in t.consulta(':verifica 2'),'Se aceptó una coincidencia parcial en una nota literal')
    comprobar('1 de 3' in t.consulta(':tareas'),'El paso dependiente siguió verificado')

@caso('La cancelación mantiene el archivo intacto')
def agenda_rechazo(t):
    t.consulta('Planifica crear el archivo carta.txt con el texto Faro')
    t.consulta(':paso')
    t.aprobar(t.consulta(':paso'),aceptar=False)
    comprobar(not (t.principal/'carta.txt').exists() and 'Siguiente paso · #2' in t.consulta(':tareas'),'Se consumió una tarea rechazada')

@caso('Verificación literal, pérdida de evidencia y dependencias')
def agenda_cambios(t):
    t.consulta(':plan Lanzamiento | Escribe la portada => pagina.txt :: Sol | Revisar el diseño')
    file=t.principal/'pagina.txt'
    file.write_text('Sol')
    t.consulta(':verifica 1')
    t.consulta(':hecha 2')
    file.write_text('Luna')
    comprobar('Falta el texto' in t.consulta('Verifica la tarea 1'),'Falso positivo al cambiar el archivo')
    comprobar('0 de 2' in t.consulta(':tareas'),'Los pasos dependientes siguieron como hechos')
    t.consulta(':hecha 2',exito=False)

@caso('Una confirmación manual no sustituye la comprobación de archivo')
def agenda_verificacion(t):
    t.consulta(':tarea Entrega => prueba.txt :: Referencia')
    comprobar('bloqueada' in t.consulta(':hecha 1'),'Se marcó como entregado un archivo ausente')
    (t.principal/'prueba.txt').write_text('')
    comprobar('Archivo vacío' in t.consulta(':verifica 1'),'Se aceptó un archivo vacío')

@caso('Respaldo y restauración de la agenda con fechas')
def agenda_recuperar(t):
    t.consulta(':tarea Reunión | alta | mañana a las 16:40')
    t.consulta('Bloquea la tarea 1 por datos del cliente')
    key=re.search(r'Respaldo local ([a-f0-9]{16})',t.consulta(':respaldo-memoria'))[1]
    copia=Entorno(t.exe,t.ruta/'destino')
    copia.consulta(':projects')
    file='.presence/historial-'+key+'.jsonl'
    (copia.principal/'.presence').mkdir(exist_ok=True)
    shutil.copyfile(t.principal/file,copia.principal/file)
    copia.consulta(':restaurar-memoria '+key)
    out=copia.consulta(':tareas')
    comprobar(all(s in out for s in ['Reunión','alta','16:40','datos del cliente','bloqueada']),'Respaldo incompleto')

@caso('Entradas inválidas sin tareas a medio crear')
def agenda_errores(t):
    t.consulta('Recuérdame el informe | 2023-02-29 25:00',exito=False)
    t.consulta(':plan Título | Revisar inicio | :status',exito=False)
    comprobar('0 de 0' in t.consulta(':tareas'),'Se guardó un plan inválido')



@caso('Retomar una pregunta después de una cortesía y una consulta')
def paleta_interrumpida(t):
    for frase in [PREGUNTA,'Muchas gracias','¿Qué tengo pendiente?','Me gustaría que fueran cian y violeta']:
        t.consulta(frase)
    c=t.ver()['colors']
    comprobar((c.get('accent'),c.get('secondary'))==('#00E5FF','#8B5CF6'),'Se olvidó la pregunta original')

@caso('Cambio exclusivo del acento secundario')
def secundario(t):
    for frase in [PREGUNTA,'Cian y violeta','Solo cambia el secundario a rosa']:
        t.consulta(frase)
    c=t.ver()['colors']
    comprobar((c.get('accent'),c.get('secondary'))==('#00E5FF','#FF85AE'),'Se perdió el color principal o falló el secundario')

@caso('Aplicar una petición de tres partes a la misma interfaz')
def composicion(t):
    t.consulta('Crea un proyecto llamado Faro')
    for proyecto in ['principal','faro']:
        t.consulta('Cambia la UI a cian y violeta y pon un fondo de galaxia sin glass',proyecto)
        a=t.ver(proyecto)
        comprobar(a['scene']['wallpaper']=='cosmos' and a['clear_chat'] and a['colors'].get('accent')=='#00E5FF' and a['colors'].get('secondary')=='#8B5CF6','Solo se aplicó parte de la petición')
        t.consulta('Solo cambia el secundario a rosa',proyecto)
        t.consulta('Agrega estrellas al fondo',proyecto)
        t.consulta('Baja la intensidad a 20%',proyecto)
        a=t.ver(proyecto)
        comprobar(a['scene']['effect']=='stars' and a['scene']['intensity']==20,'Se perdió la escena en '+proyecto)
        t.consulta('Quita solo las estrellas del fondo',proyecto)
        a=t.ver(proyecto)
        comprobar(a['scene']['wallpaper']=='cosmos' and a['scene']['effect']=='none' and a['clear_chat'] and a['colors'].get('accent')=='#00E5FF' and a['colors'].get('secondary')=='#FF85AE','Se perdió el contexto en '+proyecto)

@caso('Retirar el efecto sin perder el fondo')
def quitar_lluvia(t):
    t.consulta('Cambia el fondo a un océano con lluvia')
    comprobar(t.ver()['scene']['effect']=='rain','Falta la lluvia inicial')
    t.consulta('Y quita la lluvia, deja el fondo como está')
    s=t.ver()['scene']
    comprobar(s['wallpaper']=='ocean' and s['effect']=='none','Se alteró el fondo o quedaron efectos')

@caso('Añadir estrellas y ajustar la intensidad por separado')
def modificar_estrellas(t):
    for frase in ['Pon un fondo de aurora','Agrega estrellas al fondo','Baja la intensidad a 20%']:
        t.consulta(frase)
    s=t.ver()['scene']
    comprobar((s['wallpaper'],s['effect'],s['intensity'])==('aurora','stars',20),'La escena no respeta las tres instrucciones')

@caso('Texto literal con vista previa y protección de archivo existente')
def texto_directo(t):
    archivo=t.principal/'nota.txt'
    propuesta=t.consulta('Crea el archivo nota.txt con el texto Hola DEM')
    comprobar(not archivo.exists(),'Escribió antes de la aprobación')
    t.aprobar(propuesta)
    comprobar(archivo.read_text()=='Hola DEM','Texto incorrecto al aprobar')
    t.consulta('Crea el archivo nota.txt con el texto Distinto',exito=False)
    comprobar(archivo.read_text()=='Hola DEM','Se sobrescribió el original')

@caso('Prioridad y cierre por número estable de tarea')
def referencias_ordinales(t):
    for frase in [':tarea Portada',':tarea Texto','Dale prioridad alta a la segunda','Marca la primera como completada']:
        t.consulta(frase)
    resumen=t.consulta(':tareas')
    comprobar('Siguiente paso · #2' in resumen and '1 de 2' in resumen and 'alta' in resumen,'Cambió el paso equivocado')

@caso('Distinguir una consulta de memoria de un aviso futuro')
def aviso_separado(t):
    t.consulta('Recuérdame qué hicimos ayer')
    comprobar('0 de 0' in t.consulta(':tareas'),'La pregunta de memoria creó una tarea')
    t.consulta('Recuérdame revisar la web mañana')
    resumen=t.consulta(':tareas')
    comprobar('0 de 1' in resumen and 'Siguiente paso · #1' not in resumen,'Un recordatorio se volvió una orden')
    t.consulta(':paso 1',exito=False)
    t.consulta('Recuérdame mañana a las 26:90 llamar a Ana',exito=False)
    t.consulta('Recuérdame mañana a las 4 pm llamar a Ana')
    resumen=t.consulta(':tareas')
    comprobar('0 de 2' in resumen and '16:00' in resumen and 'pm llamar' not in resumen,'Se guardó una hora incorrecta')


@caso('Continuar un rediseño del chat al reiniciar el ejecutable')
def hilo_visual(t):
    for text in ['Genera otra UI','En este chat','Con arcoiris y estrellas, tema rainbow',
                 'Wallpaper de rainbow','Quita el glass','Wallpaper de arcoiris por favor']:
        r=t.consulta(text)
        comprobar('[done]' in r and 'Elegir destino' not in r, 'Interrupción en '+text)
    a=t.ver()
    comprobar(a['scene']['wallpaper']=='rainbow' and a['scene']['effect']=='stars' and a['clear_chat'],
             'Faltó el arcoíris, las estrellas o la transparencia')
    comprobar(not (t.principal/'index.html').exists(), 'Cambió el proyecto')

@caso('Conservar controles e intensidad al cambiar solo el fondo')
def solo_fondo(t):
    for text in ['Pon el botón de enviar a rojo','Pon una aurora con estrellas','Baja la intensidad al 35%']:
        t.consulta(text)
    a=t.ver()
    t.consulta('Wallpaper de arco iris')
    a['scene']['wallpaper']='rainbow'
    comprobar(a==t.ver() and a['scene']['intensity']==35,'Se alteró un valor ajeno al fondo')

@caso('Responder a una queja repetida sin ejecutar ediciones')
def queja(t):
    t.consulta('Wallpaper de arcoíris')
    t.consulta('Quita el glass')
    a=t.ver()
    for _ in range(2):
        r=t.consulta('Dije wallpaper de arcoiris 3 veces, como es posible que vuelvas a preguntar?')
        comprobar('[done]' in r and 'Arcoíris' in r and t.ver()==a,'Faltó la referencia o se editó la escena')

@caso('Una aclaración en un proyecto con nombre')
def destino_visual(t):
    t.consulta('Crea un proyecto llamado Lienzo')
    r=t.consulta('Genera otra UI','lienzo')
    comprobar('[waiting]' in r,'Faltó distinguir la interfaz del proyecto y el chat')
    for text in ['En este chat','Con arcoíris y estrellas','Ahora con lluvia','Fondo de océano']:
        comprobar('[done]' in t.consulta(text,'lienzo'),'Destino perdido en '+text)
    s=t.ver('lienzo')['scene']
    comprobar((s['wallpaper'],s['effect'])==('ocean','rain'),'La segunda petición borró la primera')


def ejecutar():
    parser=argparse.ArgumentParser(description='DEM v2.0.0 · Aceptación local sin modelos ni datos reales')
    parser.add_argument('--dem', default='dem', help='Ruta de DEM o comando en PATH')
    parser.add_argument('--salida', default='.', help='Carpeta existente para el informe JSON')
    opciones=parser.parse_args()
    ruta=shutil.which(opciones.dem)
    if not ruta:
        parser.error('Falta DEM. Instala v2.0.0 o indica la ruta con --dem.')
    ruta=str(Path(ruta).resolve())
    carpeta=Path(opciones.salida).expanduser().resolve()
    if not carpeta.is_dir() or not os.access(carpeta,os.W_OK):
        parser.error('Elige una carpeta con permiso de escritura para el informe.')
    with tempfile.TemporaryDirectory(prefix='demqa-') as d:
        actual=Entorno(ruta,d).consulta('--version').strip()
    if actual!=VERSION:
        parser.error('Se esperaba '+VERSION+' y se encontró '+actual[:65]+'. No se ejecutaron las pruebas. Revisa command -v dem.')
    lista=[]
    for ordenes,esperado in visuales.CASOS:
        def visual(t,ordenes=ordenes,esperado=esperado):
            for q in ordenes:
                comprobar('[done]' in t.consulta(q),'El turno quedó incompleto')
            obtenido=visuales.extraer(t.ver())
            diferentes=[k for k,v in esperado.items() if obtenido.get(k)!=v]
            comprobar(not diferentes,'Estado diferente en '+', '.join(diferentes))
        lista.append((' / '.join(ordenes).replace('\n',' '),visual))
    lista.extend(CASOS)
    fecha=datetime.datetime.now().astimezone()
    informe={'tipo':'dem-local-v1','version':actual,'fecha':fecha.isoformat(timespec='seconds'),'resultados':[]}
    print(actual,'·',len(lista),'casos locales en carpetas temporales independientes')
    for n,(titulo,prueba) in enumerate(lista,1):
        inicio=time.perf_counter()
        resultado={'id':f'L{n:02}','titulo':titulo,'estado':'ok','detalle':''}
        try:
            with tempfile.TemporaryDirectory(prefix='demqa-') as d:
                prueba(Entorno(ruta,d))
        except AssertionError as exc:
            resultado.update(estado='fallo',detalle=str(exc)[:155])
        except Exception as exc:
            resultado.update(estado='fallo',detalle='No se pudo completar la comprobación ('+type(exc).__name__+').')
        resultado['ms']=round((time.perf_counter()-inicio)*1000)
        informe['resultados'].append(resultado)
        print(resultado['id'], resultado['estado'].upper(),titulo,resultado['detalle'],flush=True)
    aciertos=sum(r['estado']=='ok' for r in informe['resultados'])
    archivo=carpeta/('DEM-resultados-'+fecha.strftime('%Y%m%d-%H%M%S-%f')+'.json')
    with archivo.open('x',encoding='utf8') as f:
        json.dump(informe,f,ensure_ascii=False,indent=2)
    print(aciertos,'de',len(lista),'pruebas superadas ·',archivo)
    print('Faltan las comprobaciones de pantalla, los dispositivos y los proveedores reales. Usa el cuaderno de pruebas.')
    return int(aciertos!=len(lista))

if __name__=='__main__':
    sys.exit(ejecutar())
