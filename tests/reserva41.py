"""Historical V40 Spanish regression cases. Not a new holdout."""
import json,sys
from nx_parity41 import probe
pairs="""N|La directora felicitó al guía.|El guía felicitó a la directora.
N|La tienda abre a las 7.|La tienda abre a las 9.
N|Los paquetes pesan 56 kilos.|Los paquetes pesan 65 kilos.
N|Los corredores cruzaron el puente.|Los corredores no cruzaron el puente.
N|El museo exhibe pinturas.|El arroz se cocina en agua.
N|La ley autoriza viajar sin visado.|La ley impide viajar sin visado.
N|Iris examinó la bicicleta.|Iris arregló la bicicleta.
N|La lancha llegó anteayer.|La lancha llega hoy.
N|Una década tiene diez años.|Un siglo tiene diez años.
N|Ángel visitó a Luz en Madrid.|Luz visitó a Ángel en Madrid.
S|Quedan siete semanas.|Faltan siete semanas.
S|Faltan 28 segundos.|Quedan 28 segundos.
S|Los niños regresaron a casa.|Los niños volvieron a casa.
S|La ventana fue abierta por Ana.|Ana abrió la ventana.
S|El autobús salió a las ocho.|A las ocho salió el autobús.
S|Javier terminó la tarea.|Javier acabó la tarea.
S|Ella vive en Roma.|Ella reside en Roma.
S|El río cruza el valle.|El río atraviesa el valle.
S|La caja contiene cinco libros.|Hay cinco libros en la caja.
S|El precio bajó.|El precio disminuyó.""".splitlines()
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
assert results["V40"]["failures"]==[6,9] and results["V41"]["correct"]==20 and not results["V41"]["review"]
