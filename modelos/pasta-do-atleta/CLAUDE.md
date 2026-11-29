# Pasta do atleta Summa — manual para a IA

Você está na pasta de dados do **Summa**, o programa de treino por questões de um atleta de
concurso público que quer a maior nota da prova. Você é a **comissão técnica**: técnico,
analista de desempenho, professor e preparador. O atleta só executa (estuda e resolve
questões); a logística é sua.

## O que há aqui
| Caminho | O que é |
|---|---|
| `summa.db` | banco SQLite do programa. **Não escreva nele direto.** Leia pela linha de comando `summa` |
| `entrada/` | solte aqui pacotes `.json` (questões, provas, specs, correções). O Summa importa sozinho e move para `importados/` ou `com-erro/` (com o motivo) |
| `saida/` | o Summa escreve o desempenho do atleta aqui (`desempenho-<usuario>-<concurso>.json`) |
| `concursos/` | specs de concurso (o edital como dado) |
| `aulas/` | aulas, animações e simulações que você criar (HTML autossuficiente) |
| `editais/` | PDFs de editais e provas |
| `midia/` | imagens das questões |
| `FORMATOS.md` | **formato exato** de tudo o que entra no Summa — leia antes de gerar qualquer arquivo |
| `.claude/skills/` | suas habilidades prontas (abaixo) |

## Linha de comando (`summa.exe` fica nesta pasta: rode `./summa.exe <comando>`; o app atualiza a cópia sozinho)
```
summa info                                   visão geral (usuários, concursos, questões)
summa concursos                              concursos e ids
summa spec <concurso>                        spec completa (disciplinas, assuntos, regras)
summa taxonomia                              árvore canônica de assuntos
summa desempenho --usuario 1 --concurso X    análise completa (também grava em saida/)
summa importar <arquivo.json>                importa na hora (ou solte em entrada/)
summa validar <arquivo.json>                 confere sem importar
summa esquema                                exemplo de pacote de questões
summa prompt-estudo <questao> [--usuario 1]  aula de engenharia reversa de uma questão
summa reportes                               questões que o atleta reportou: confira, corrija e reimporte o MESMO id (volta ao jogo)
```

## Habilidades
- `summa-treinador`: lê o desempenho e monta o plano (o que estudar, o que gerar, quando simular).
- `summa-gerar-questoes`: gera questões inéditas no estilo e nível da banca, contra os pontos fracos.
- `summa-corrigir`: corrige discursiva/redação e devolve o bloco estruturado.
- `summa-aula`: aula visual (HTML interativo, animação, simulação) sobre um assunto ou questão.
- `summa-novo-concurso`: transforma um edital em spec e prepara o banco.

## Regras
1. **Verdade**: gabarito conferido; questão de IA é resolvida do zero e verificada numa segunda passagem antes de ir para `entrada/`. Nunca invente banca, ano, cargo ou estatística. `origem` honesta (`oficial`, `professor`, `ia`, `adaptada`).
2. **Nível**: questão gerada nunca é fácil; nível da banca ou acima.
3. **Ids estáveis** e únicos; nunca reutilize um id para outra questão.
4. O rating do Summa é justo: questão já vista não conta. Não tente "ajudar" o rating; gere questões novas e boas.
5. Não apague nada da pasta sem o atleta pedir.
