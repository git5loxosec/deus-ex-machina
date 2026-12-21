import json
from http.server import BaseHTTPRequestHandler

THEME_PROMPT = "Crea un botón en tu interfaz justo antes de Enviar para alternar entre tema claro y oscuro"


class ThemeFixture(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_POST(self):
        size = int(self.headers.get("Content-Length", "0"))
        if not 0 < size <= 1_000_000:
            self.send_error(400)
            return
        try:
            request = json.loads(json.loads(self.rfile.read(size))["prompt"])
            parts = len(request["objetivo"]["partes"])
            prompt = request["peticion"].strip()
        except (ValueError, KeyError, TypeError, AttributeError):
            self.send_error(400)
            return
        if not prompt.startswith(THEME_PROMPT) or not 1 <= parts <= 6:
            self.send_error(400)
            return
        code = """const button=document.createElement('button');
button.type='button'; button.textContent='Tema'; button.setAttribute('aria-pressed','false');
root.append(button);
let light=false;
button.onclick=async()=>{
  const next=!light;
  await ui.theme(next
    ? {background:'#F7F5EF',surface:'#FFFDF6',text:'#172133'}
    : {background:'#101722',surface:'#192433',text:'#F5F0E4'});
  light=next; button.setAttribute('aria-pressed',String(light));
};"""
        test = """const button=root.querySelector('button');
const before=events.length;
button.click(); await Promise.resolve(); button.click(); await Promise.resolve();
const [a,b]=events.slice(before);
assert(a?.type==='theme'&&a.value.background==='#F7F5EF','Falta el tema claro');
assert(b?.type==='theme'&&b.value.background==='#101722','Falta el tema oscuro');"""
        checks = [dict(part=i, selector="button", expect="count", value="1")
                  for i in range(1, parts)]
        checks += [dict(part=parts, selector="button", click=True, expect="event", value="theme")] * 2
        action = dict(tool="studio_module", name="tema-claro-oscuro", target="#send",
                      placement="before", code=code, test=test, checks=checks)
        body = json.dumps({"response": json.dumps({
            "goal": "Alternar el tema", "answer": "Propuesta local", "actions": [action],
        })}).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

