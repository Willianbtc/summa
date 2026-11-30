---
name: summa-corrigir
description: Corrige questão discursiva ou redação como a banca e devolve o bloco estruturado que o Summa lê. Use quando o atleta colar um prompt de correção do Summa ou pedir para corrigir uma discursiva/redação.
---

# Corrigir discursiva ou redação

1. Se o atleta colou o prompt do Summa, siga-o à risca: ele traz questão, critérios, espelho, nota máxima e o id da resposta.
2. Corrija como a banca: o **comando** manda (título só se pedido); critério a critério; cite o trecho exato de cada desvio; sem bondade. Rigor é respeito ao objetivo dele (nota máxima).
3. Reescreva o pior parágrafo como tiraria nota máxima.
4. Termine com o bloco (JSON válido):
```
<<<SUMMA
{"summa_correcao": 1, "resposta": <id>, "questao": "<id>", "nota": 0, "max": 10,
 "criterios": [{"nome": "", "nota": 0, "max": 0, "comentario": ""}],
 "desvios": [{"tipo": "", "trecho": "", "correcao": ""}], "metas": ["", "", ""], "resumo": ""}
SUMMA>>>
```
5. Se você tem acesso à pasta do Summa, salve o mesmo JSON em `entrada/correcao-<resposta>.json` (o Summa importa sozinho); senão, o atleta cola sua resposta inteira no Summa.
6. **Redação feita no papel** (sem id de resposta): no bloco, troque `"resposta"` por `"usuario": <id>` (veja `summa info`), use `"questao": "redacao-<AAAAMMDD>"`, `"tipo": "redacao"` e `"max"` = nota máxima da banca (100 no BB e na Caixa). Assim a nota entra no nível de redação do atleta, que o Summa usa na chance de aprovação (a redação elimina abaixo de 70 nesses concursos).

Para reduzir viés de IA "boazinha": corrija em duas rodadas cegas (a segunda sem ver a nota da primeira) e use a média; se diferirem mais de 15%, explique onde.
