from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'scripts'))
from nx_fact_guard import review
cases=[
('El teatro está en Madrid.','El teatro está en Lima.',[],True),
('Madrid es la sede','Lima es la sede',['Madrid','Lima'],True),
('Entraron 15 personas.','Entraron 51 personas.',[],True),
('El valor era -7','El valor era 7',[],True),
('Su puerto es 8000','Su puerto es 8000',[],False),
('Hoy llueve.','Hoy llueve.',[],False),
('Abre nota.txt','Abre otra.txt',['nota.txt'],True),
('El vuelo a París','El vuelo a Pari\u0301s',[],False),
('Lee el archivo ahora','Lee ahora el archivo',[],False),
('El ratio cambió al 5%','El ratio cambió al 5',[],True)]
for a,b,keep,expected in cases:
    x=review(a,b,keep,{'answer':'Sí','actions':[]})
    assert x['requires_review']==expected and (x['answer'] is None)==expected and not x['actions'],x
print(len(cases),'passed')
