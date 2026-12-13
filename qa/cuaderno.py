"""Genera el cuaderno estático y una copia de lectura para Termux."""
import json
from pathlib import Path
from casos import C, G, V

HERE = Path(__file__).resolve().parent
TAGS = {'@': 'Presencia', '!': 'DEM ›', '$': 'Bash $', '=': 'Editor o campo'}


def build():
    assert len(C) == 100 and sum(case['r'] for case in C) == 20
    data = json.dumps(dict(groups=G, tests=C), ensure_ascii=False).replace('</', '<\\/')
    html = (HERE/'plantilla.html').read_text(encoding='utf8').replace('DATAHERE', data)
    text = [f'DEM v{V} · PRUEBAS DE ACEPTACIÓN', '',
            'Abre PRUEBAS.html en un navegador o sigue esta guía en orden.',
            'Para medir el comportamiento del teléfono abre ANDROID.html. Hay doce comprobaciones adicionales.',
            'Para las conexiones abre PLUGINS.md. Prueba :plugins y :maps San Juan dentro de DEM antes de vincular una cuenta.',
            'Para poner a prueba los libros, abre ESTUDIO.md. Con el paquete extraído, usa python lecturas.py en Termux.',
            'Prueba combinada · en la carpeta extraída ejecuta python flujo.py --cli. Crea proyectos temporales separados de tus datos.',
            'Reacciones adicionales · prueba «Muchas gracias», «Jajaja» y «Perfecto, quita el glass». Los dos primeros deben mostrar un emoji y el tercero debe quitar el filtro.',
            'Los 20 casos esenciales tienen un asterisco. Hay 100 en total.',
            'Comprueba A01 y prepara A02 en una sesión nueva de Termux.',
            'Copia solo el texto debajo de cada etiqueta. Espera cada respuesta.',
            'Usa datos ficticios. Nunca compartas claves, enlaces de sesión ni registros privados.',
            'Un rechazo previsto es un éxito si el resultado coincide. Si falta un modelo o un dispositivo, marca el caso como bloqueado.',
            'La carpeta del laboratorio separa tus datos de prueba. Los comandos conservan los permisos de Termux.',
            '', '72 PRUEBAS AUTOMÁTICAS', '',
            'En Bash, con DEM v2.0.0 instalado. Si falta Python usa pkg install python.',
            f'python /sdcard/Download/DEM-v{V}-Pruebas.zip --salida /sdcard/Download',
            'O desde la carpeta ya extraída, ejecuta solo lo siguiente.',
            'python __main__.py --salida /sdcard/Download',
            'Abre el JSON resultante en la sección de pruebas automáticas del cuaderno.',
            'El informe de texto incluye las notas y los resultados importados. Revísalo antes de compartirlo.', '']
    for group in G:
        text.extend(['', '─'*38, group['k']+' · '+group['n'].upper(), group['nota'], ''])
        for c in C:
            if c['g'] != group['k']:
                continue
            text.append(('★ ' if c['r'] else '  ')+c['id']+' · '+c['n'])
            for step in c['pasos']:
                if step[0] in TAGS:
                    text.extend(['', '['+TAGS[step[0]]+']', step[1:]])
                else:
                    text.extend(['',step])
            text.extend(['', 'Resultado esperado', c['ok'], '[ ] Pasó   [ ] Falló   [ ] Bloqueada', ''])
    return {'AUDITORIA.md':(HERE.parent/'docs/AUDITORIA.md').read_bytes(), 'flujo.py':(HERE.parent/'tests/flow.py').read_bytes(),
            'PLUGINS.md':(HERE.parent/'docs/PLUGINS.md').read_bytes(),
            'ESTUDIO.md':(HERE.parent/'docs/ESTUDIO.md').read_bytes(), 'lecturas.py':(HERE.parent/'tests/lecturas.py').read_bytes(),
            'ANDROID.html':(HERE/'ANDROID.html').read_bytes(), 'PRUEBAS.html':html.encode(), 'GUIA.txt':'\n'.join(text).encode(),
            '__main__.py':(HERE/'__main__.py').read_bytes(),
            'visuales.py':(HERE/'visuales.py').read_bytes()}


if __name__ == '__main__':
    folder = HERE.parent/'dist'/'cuaderno'
    folder.mkdir(exist_ok=True, parents=True)
    for name, data in build().items():
        (folder/name).write_bytes(data)
    print(folder/'PRUEBAS.html')
