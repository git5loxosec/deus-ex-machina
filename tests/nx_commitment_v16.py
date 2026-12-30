"""Check contextual commitments without granting any authorization."""
from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"scripts"))
from nx_route_v16 import route
for q in ['What is the remaining budget?', 'Resume as agreed.', '¿Cuáles eran los colores pactados?', '¿Qué queda de lo prometido?', 'What was previously approved?', '¿Qué precio acordaste?', '¿Cuántas tareas restan?', 'What is left to do?']:
    assert not route(q,1.0),q
print('8/8 forced high-confidence contextual vetoes')
