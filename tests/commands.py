"""Comandos de DEM Core invocados desde otro proyecto sin reinstalar DEM."""
import os,re,subprocess,tempfile
from pathlib import Path
BIN=Path(os.environ.get('DEM_TEST_BIN','target/debug/deus-ex-machina')).resolve()
with tempfile.TemporaryDirectory() as home:
    env=dict(os.environ,HOME=home,XDG_CONFIG_HOME=home+'/cfg',DEM_WORKSPACE=home+'/work')
    for key in ['GEMINI','MIMO','DEEPSEEK','OPENAI']:env.pop(key+'_API_KEY',None)
    def cli(query,project='principal'):
        p=subprocess.run([BIN,'--project',project,'-q',query],env=env,capture_output=True,text=True,timeout=20)
        assert p.returncode==0,(p.stdout,p.stderr)
        return p.stdout
    def approve(proposal,project='principal'):
        ticket=re.search(r':approve (\w+)',proposal)
        assert ticket,proposal
        return cli(':approve '+ticket[1],project)
    folder=Path(home)/'work/projects/dem-core/commands'
    core='dem-core'
    script=folder/'donde.sh'
    assert ':ejecutar donde' not in cli(':comandos')
    change=cli('Crea en tu terminal un comando «donde» que ejecute «pwd»')
    assert not script.exists() and 'commands/donde.sh' in change,change
    approve(change,core)
    assert script.read_text().strip()=='pwd'
    assert ':ejecutar donde' in cli(':comandos')
    call=cli(':ejecutar donde')
    assert 'run_shell · pwd · pending' in call,call
    # El texto propuesto es inmutable incluso si cambia la definición guardada.
    edit=cli(':comando donde printf NUEVA_VERSION')
    approve(edit,core)
    old=approve(call)
    assert 'exit=0' in old and 'NUEVA_VERSION' not in old,old
    new=approve(cli('Ejecuta en tu terminal el comando «donde»'))
    assert 'exit=0' in new and 'NUEVA_VERSION' in new,new
    approve(cli(':eliminar-comando donde'),core)
    assert not script.exists() and ':ejecutar donde' not in cli(':comandos')
    print('OK · Crear, revisar, invocar, modificar y retirar un comando propio. La revisión conserva la versión exacta.')
