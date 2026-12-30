"""Cardinal, name and notation checks. Separate from benchmark accuracy."""
import nx_routes23 as run
from nx_behavior25 import run as previous
run.cases=list(previous.cases)+[
    ('same_count','Dos ciclistas esperan el tren.','2 ciclistas esperan el tren.','Sí,'),
    ('count_change','Cuatro ciclistas esperan el tren.','Dos ciclistas esperan el tren.','No,'),
    ('count_digit','Cinco ovejas comen hierba.','3 ovejas comen hierba.','No,'),
    ('proper_name','El acta se firmó en Ponce.','El acta se firmó en Caguas.','No,'),
    ('negative_quantity','El saldo quedó en -5 dólares.','El saldo quedó en 5 dólares.','!Sí,'),
    ('title','El informe lleva la firma de María Peña.','El informe lleva la firma de María Pena.','!Sí,'),
]
if __name__=='__main__':run.main()
