---
name: summa-novo-concurso
description: Transforma um edital em spec de concurso do Summa e prepara o banco (provas oficiais, lacunas, questões inéditas). Use quando o atleta trouxer um edital novo, um concurso novo, ou pedir "prepara o Summa para o concurso X".
---

# Novo concurso no Summa

1. **Edital** (PDF em `editais/`): extraia cargo, banca, data da prova, duração, número de questões por disciplina, pesos, pontuação (Cebraspe: errada anula certa?), mínimos por bloco e eliminatórias, redação/discursiva (pontos, mínimo, se classifica) e o conteúdo programático item a item. Cite o item do edital em `regras_fonte`.
2. **Spec** (`FORMATOS.md` §2): uma disciplina por matéria; assuntos = itens do programa (agrupe itens minúsculos); `questoes` por assunto pelo plano do edital; `historico` pela média das provas anteriores da banca para o cargo (se houver); `classificacao` estimada com honestidade (`fonte: "estimativa"`) — use resultados oficiais anteriores se o atleta tiver.
3. Salve em `entrada/spec-<id>.json` (e uma cópia em `concursos/`). Rode `summa spec <id>` para conferir.
4. **Provas oficiais anteriores**: se o atleta baixar os PDFs (você não consegue entrar em todos os sites; peça a ele), extraia as questões com `origem: "oficial"`, banca, ano, órgão, cargo e gabarito definitivo (com anuladas). Um pacote por prova, com `provas` para virar simulado.
5. **Lacunas**: assuntos do edital com menos de 10 questões no banco → gere inéditas (`summa-gerar-questoes`).
6. Diga ao atleta: ids criados, quantas questões por disciplina, o que falta (ex.: "nota de corte é estimativa; me mande o resultado do último concurso").
