# Pacote inicial do instalador (semente)

Esta pasta vai dentro do instalador, ao lado do `Summa.exe`. Pasta do atleta nova nasce com o
que estiver aqui (questões, provas, concursos, imagens usadas e aulas), sem nenhum dado de usuário.

Só este LEIA-ME fica no Git. O resto é gerado na hora de publicar (ver `docs/PUBLICAR-VERSAO.md`):

```powershell
C:\summa-ferramentas\alvo\release\summa.exe gerar-semente app\src-tauri\semente --pasta "<pasta do atleta do projeto>"
```

Sem `summa.db` aqui, o Summa abre como antes: pasta nova vazia, questões por importação.
