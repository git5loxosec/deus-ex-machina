"""Historical V40 Spanish regression cases. Not a new holdout."""
import json,sys
from nx_parity41 import probe
pairs="""N|Julia prestó el dron a Joel.|Joel prestó el dron a Julia.
N|La beca cubre 14 créditos.|La beca cubre 41 créditos.
N|La panadería abre los jueves.|La panadería cierra los jueves.
N|Lina autorizó el pago.|Lina no autorizó el pago.
N|El equipo reparó el motor.|El equipo revisó el motor.
N|Carmen llegó antes que Eva.|Eva llegó antes que Carmen.
N|La copia se guardó en Ponce.|La copia se guardó en Caguas.
N|La grúa levantó la viga.|Una iguana duerme al sol.
N|Se permite entrar con mascotas.|Se prohíbe entrar con mascotas.
N|El ferry zarpa mañana.|El ferry zarpó ayer.
S|La carta fue firmada por Nora.|Nora firmó la carta.
S|El tren llegó tarde.|El tren llegó con retraso.
S|Faltan dos minutos.|Quedan dos minutos.
S|El barco volvió al puerto.|El barco regresó al puerto.
S|Cerraron la piscina por la lluvia.|Por la lluvia cerraron la piscina.
S|Marta compró un automóvil.|Marta compró un coche.
S|El perro está dormido.|El perro duerme.
S|El pago ya se realizó.|Ya se efectuó el pago.
S|Héctor vio a Sara en el parque.|En el parque Héctor vio a Sara.
S|El recibo cuesta 18 dólares.|El recibo cuesta 18 dólares.""".splitlines()
items=[];gold=[]
for line in pairs:
 label,a,b=line.split('|')
 items.append(dict(language='es',mode='selective',review_facts=True,a=a,b=b))
 gold.append('Sí' if label=='S' else 'No')
results={}
for name,path in zip(['V40','V41'],sys.argv[1:3]):
 rows,_=probe(path,sys.argv[3],items)
 ans=[r.get('answer') for r in rows]
 results[name]=dict(correct=sum(x==y for x,y in zip(ans,gold)),total=len(ans),answers=ans,review=[i+1 for i,r in enumerate(rows) if r.get('requires_review')],failures=[i+1 for i,(x,y) in enumerate(zip(ans,gold)) if x!=y])
print(json.dumps(results,ensure_ascii=False))
assert results["V41"]["correct"]==results["V40"]["correct"]==20 and not results["V41"]["review"]
