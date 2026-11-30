"""Copia app/ui/js/lib/mat.js para dentro do modelo de aula (entre MAT:INICIO e MAT:FIM).

A aula é um arquivo só, sem internet: o desenhista de fórmulas vai embutido nela.
Rode depois de mexer em mat.js:  python -X utf8 ferramentas/sincronizar-mat.py
(o teste `modelo_de_aula_tem_o_mat_atual` em crates/nucleo/src/pasta.rs avisa se esquecer).
"""
import pathlib, re

raiz = pathlib.Path(__file__).resolve().parent.parent
mat = (raiz / "app/ui/js/lib/mat.js").read_text(encoding="utf-8")
corpo = re.sub(r"^export ", "", mat, flags=re.M).strip()
modelo_p = raiz / "modelos/pasta-do-atleta/.claude/skills/summa-aula/modelo.html"
modelo = modelo_p.read_text(encoding="utf-8")
ini = "/* MAT:INICIO (copiado de app/ui/js/lib/mat.js pelo próprio Summa; não edite aqui) */"
fim = "/* MAT:FIM */"
a, b = modelo.index(ini) + len(ini), modelo.index(fim)
modelo = modelo[:a] + "\n" + corpo + "\n" + modelo[b:]
modelo_p.write_text(modelo, encoding="utf-8", newline="\n")
print("modelo.html atualizado com", len(corpo), "caracteres de mat.js")
