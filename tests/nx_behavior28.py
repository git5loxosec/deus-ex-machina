"""Formatting, direction, number and safety regressions. Never part of the held-out set."""
import nx_routes23 as run
from nx_behavior26 import run as previous
run.cases=list(previous.cases)+[
 ('percent_spaces','El consumo bajó un 12,5 % este año.','El consumo bajó un 12,5% este año.','Sí,'),
 ('percent_order','El consumo bajó un 12,5% este año.','El consumo bajó un 12,5 % este año.','Sí,'),
 ('ordinal','Terminó en el 3.º puesto del torneo.','Terminó en el 3º puesto del torneo.','Sí,'),
 ('ordinal_diff','Terminó en el 3.º puesto del torneo.','Terminó en el 4º puesto del torneo.','!Sí,'),
 ('percent_diff','El consumo bajó un 12,5 % este año.','El consumo bajó un 1,25% este año.','!Sí,'),
 ('filename','Edita el archivo `datos.3º`.','Edita el archivo `datos.3.º`.','!Sí,'),
 ('roles','Sofía miró a Enrique.','Enrique miró a Sofía.','No,'),
 ('distinct','Una niña recoge fruta de la huerta.','El autobús cambió de horario esta tarde.','No,'),
 ('distinct_reversed','El autobús cambió de horario esta tarde.','Una niña recoge fruta de la huerta.','No,'),
]
if __name__=='__main__':run.main()
