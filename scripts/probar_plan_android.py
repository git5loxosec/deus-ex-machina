"""Comprueba el plan documentado en una agenda temporal, sin permisos de Android."""
import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory


def validate(binary: Path) -> None:
    guide = Path(__file__).resolve().parents[1] / 'docs/PLAN-ANDROID.md'
    text = guide.read_text(encoding='utf-8')
    plan, = re.findall(r'^:plan .+$', text, re.MULTILINE)
    names = re.findall(r'`(termux-[a-z-]+)`', text.split('## Cobertura de Termux:API')[1].split('## Puntos')[0])
    assert len(names) == len(set(names)) == 57
    steps = plan.split(' | ')[1:]
    assert len(steps) == len(re.findall(r'^### \d\d · ', text, re.MULTILINE)) == 12
    print('Inventario de referencia · 57 clientes distintos')
    with TemporaryDirectory() as folder:
        env = {k: os.environ[k] for k in ('PATH', 'LANG', 'LD_LIBRARY_PATH', 'TZ', 'PREFIX') if k in os.environ}
        env.update(HOME=folder, DEM_WORKSPACE=folder + '/work', XDG_CONFIG_HOME=folder + '/cfg')

        def query(command, ok=True):
            result = subprocess.run([str(binary), '-q', command], cwd=folder,
                                    env=env, text=True, capture_output=True, timeout=20)
            assert (result.returncode == 0) == ok, (command, result.stderr[:180])
            return result.stdout + result.stderr

        assert 'Plan con tus pasos' in query(plan)
        board = query(':tareas')
        assert '0 de 12' in board and 'Siguiente paso · #1 ·' in board
        assert all(f'#{n} · pendiente · normal · {title}' in board for n, title in enumerate(steps, 1))
        assert 'Primero completa' in query(':paso 2', ok=False)
        query(':bloquear 1 por falta de dispositivo')
        assert 'Siguiente paso ·' not in query(':tareas')
        query(':reabrir 1')
        for n in range(1, len(steps)+1):
            assert f'Siguiente paso · #{n} ·' in query(':tareas')
            query(f':hecha {n}')
        assert '12 de 12' in query(':tareas')
        query(':reabrir 3')
        check = query(':tareas')
        assert '2 de 12' in check and 'Siguiente paso · #3 ·' in check
        print('Agenda temporal · 12 pasos, dependencias, bloqueo, reapertura y recuperación correctos')


if __name__ == '__main__':
    validate(Path(sys.argv[1] if len(sys.argv) > 1 else 'target/debug/deus-ex-machina').resolve())
