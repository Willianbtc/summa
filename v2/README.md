# Summa 2.0

Treino de questões para concurso público que decide por você o que estudar, medido em **pontos na
prova**. Um botão: o Summa escolhe o assunto, a questão, a dificuldade, as revisões, a hora do
simulado e da redação. O número que aparece é a nota que você tiraria se a prova fosse hoje, com a
faixa de incerteza honesta, a nota de corte e o 1º lugar do lado.

Roda no navegador do PC e do celular (app instalável, funciona sem internet), sem conta, sem
servidor e sem IA paga: tudo fica no aparelho. A IA do estudante entra por copiar e colar.

Por que a 2.0 existe e o que mudou da 1.x: [docs/VISAO-2.md](docs/VISAO-2.md).
A matemática, com fórmulas e onde está cada coisa: [docs/MOTOR-2.md](docs/MOTOR-2.md).

## Usar

- **No PC, local:** (abre o navegador em `http://localhost:8792`)
  ```
  python -X utf8 ferramentas/servir.py
  ```
  Só em `127.0.0.1`, com os tipos de arquivo certos (no Windows, o registro às vezes diz que `.js`
  é texto e os módulos não carregam). Em `localhost` o modo sem internet fica desligado para não
  servir arquivo velho durante o desenvolvimento; para testar o modo sem internet, abra com `?sw=1`.
- **No celular (ou em qualquer navegador):** abra **https://willianbtc.github.io/summa/** e use
  "Adicionar à tela inicial" (no iPhone, pelo Safari: Compartilhar → Adicionar à Tela de Início).
  Depois da primeira abertura funciona sem internet. Os dados ficam no aparelho.
- **Levar o progresso de um aparelho para outro:** Ajustes → Backup → Exportar, e Importar no
  outro. A importação junta por id: dá para trocar o arquivo nos dois sentidos sem duplicar nada.
- **Vindo da 1.x:**
  ```
  python -X utf8 ferramentas/migrar_v1.py "<pasta do atleta>/summa.db"
  ```
  O banco da 1.x é só lido. Sai um arquivo de backup para importar em Ajustes → Backup.

## Estrutura

| Caminho | O que é |
|---|---|
| `app/index.html`, `app/js/app.js` | casca: rotas, menu, service worker |
| `app/js/motor/` | matemática pura, sem tela e sem armazenamento (testada no Node) |
| `app/js/dados/` | IndexedDB (eventos), conteúdo por fatias, backup, prompts para a IA |
| `app/js/loja.js` | estado do app: eventos → replay → previsão (no Worker) |
| `app/js/telas/` | Início, Hoje, Treino, Simulado, Dossiê, Assuntos, Ajustes |
| `app/js/ui/` | peças de tela, texto com fórmulas e figuras, gráficos em SVG |
| `app/conteudo/` | banco de questões gerado (não editar à mão) |
| `app/sw.js` | gerado por `ferramentas/montar_sw.py` (lista e SHA-256 de cada arquivo da casca) |
| `ferramentas/` | servir no PC, gerar o conteúdo, montar o service worker, conferir o site no ar, migrar da 1.x |
| `testes/` | `node --test testes/` |

## Desenvolver

```
node --test testes/
python -X utf8 ferramentas/montar_sw.py
python -X utf8 ferramentas/gerar_conteudo.py
```

- Mexeu em qualquer arquivo de `app/`: rode `montar_sw.py` (o teste `sw.test.mjs` falha se esquecer;
  é assim que o aparelho do estudante percebe a versão nova).
- Conteúdo novo ou corrigido: na semente da 1.x (`app/src-tauri/semente/`), depois `gerar_conteudo.py`. A versão
  do banco muda sozinha; a correção chega a todos na próxima abertura e vale para o passado (o estado
  é recalculado dos eventos).
- Sem build, sem dependências, sem CDN: o app roda offline e a CSP só permite `'self'`.
- **Publicar:** todo envio ao `main` que mexe em `app/` ou `testes/` roda os testes e, se passarem,
  publica `app/` no GitHub Pages (`.github/workflows/pages.yml`). Quem está com o app aberto vê
  "Versão nova" e atualiza com um toque.

Licença: AGPL-3.0, como a 1.x.
