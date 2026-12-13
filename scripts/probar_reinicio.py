"""Prueba la continuidad de un plan local mientras Studio sale y vuelve a abrirse."""
from contextlib import contextmanager
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile


def simulate(binary, root):
    env = {k: os.environ[k] for k in ('PATH', 'LANG', 'TZ', 'LD_LIBRARY_PATH', 'PREFIX') if k in os.environ}
    env.update(HOME=root, XDG_CONFIG_HOME=root+'/cfg', DEM_WORKSPACE=root+'/work')
    note = Path(root)/'work/projects/principal/paso.txt'

    def cli(query):
        proc = subprocess.run([binary, '-q', query], env=env, timeout=20, text=True, capture_output=True)
        assert proc.returncode == 0, 'Falló una consulta en el entorno de prueba'
        return proc.stdout

    @contextmanager
    def studio():
        proc = subprocess.Popen([binary, '--serve', '-w', '0'], env=env, stdin=subprocess.DEVNULL,
                                stdout=subprocess.PIPE, text=True)
        try:
            # El enlace pertenece únicamente a este proceso. No se imprime en el informe.
            for _ in range(3):
                line = proc.stdout.readline()
            assert line.startswith('http://127.0.0.1:')
            yield
            assert proc.poll() is None
        finally:
            proc.terminate()
            proc.wait(8)
            proc.stdout.close()

    with studio():
        cli(':remember Faro azul')
        cli('Planifica crear el archivo paso.txt con el texto Guardado')
        cli(':paso')
        proposal = cli(':paso')
        assert '[pending]' in proposal and not note.exists()

    with studio():
        pending = cli(':pending')
        assert 'paso.txt' in pending and not note.exists()
        print('Pendiente recuperado sin ejecutar la escritura')
        approval = re.search(r':approve (\w+)', pending)
        assert approval and approval.group(0) in proposal
        cli(approval.group(0))
        assert note.read_text() == 'Guardado' and '2 de 3' in cli(':tareas')

    with studio():
        assert note.read_text() == 'Guardado' and '2 de 3' in cli(':tareas')
        cli(':paso')
        assert '3 de 3' in cli(':tareas') and 'Faro azul' in cli(':memory')
        print('Dos reinicios, nota intacta y tres pasos completados')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory() as root:
        simulate(Path(sys.argv[1] if len(sys.argv) > 1 else 'target/debug/deus-ex-machina').resolve(), root)
