<p align="center"><img src="marca/png/summa-logo-horizontal-1600.png" alt="Summa" width="560"></p>

# Summa — treino por questões para concurso público

O Summa trata o estudante como um **atleta de elite**: ele resolve questões, revisa e simula; a
comissão técnica (o Summa + a IA do próprio estudante) cuida do resto — medir, prever,
agendar, gerar questões, corrigir discursivas e dar aula.

> **Novo: Summa 2.0**, app da web para PC e celular, sem instalar e funcionando sem internet:
> **https://willianbtc.github.io/summa/** — um botão (o Summa decide o que estudar) e um número
> (a nota na prova se fosse hoje, com a faixa de incerteza). Código e motivos em [`v2/`](v2/README.md).
> Quem usa a versão de Windows traz o histórico com `v2/ferramentas/migrar_v1.py`.

- **Ranqueado justo**: visual de liga (Ferro → Desafiante → **Summa**), régua fixa como a do xadrez. Rating = limite inferior de 84% de confiança; só a 1ª resposta a cada questão conta. [Detalhes](docs/RANQUEADO.md)
- **Medida científica**: Teoria de Resposta ao Item + filtro de Kalman por nó de uma taxonomia canônica — o que você aprende num concurso vale nos outros.
- **Chance de aprovação**: Monte Carlo da prova pela regra da banca (mínimos, eliminatórias, errada anula certa): eliminado / habilitado / reserva / vaga imediata, 1º lugar, gabaritar. Hoje e no dia da prova.
- **Onde o estudo rende mais**: cada assunto ordenado pelo ganho na chance de aprovação.
- **FSRS-6** por questão, com o dia da prova como alvo (e data fictícia conservadora quando não há data).
- **Modos**: questão ranqueada adaptativa, simulado, sob medida, pontos fracos, revisão, treino com super filtro, cadernos.
- **Qualquer questão**: múltipla escolha, certo/errado, discursiva, redação (correção pela sua IA com retorno estruturado).
- **Já vem com o banco**: o instalador traz mais de 6.500 questões (INSS Técnico, Banco do Brasil Escriturário, Caixa Técnico Bancário, Transpetro 2026), 68 provas e simulados, os editais como dado e aulas prontas. Você só cria o seu usuário.
- **Qualquer concurso**: o edital é um JSON (spec). Concurso novo entra por pacotes JSON (a sua IA gera) ou pelo importador do site Órbita.
- **Funciona com qualquer IA**: com a **IA gratuita** (ChatGPT, Gemini, Claude, Copilot), o botão *Estudar com a IA* copia uma aula completa para colar na conversa, com didática para iniciante total; com o **Claude Code**, a pasta do atleta traz `CLAUDE.md`, formatos, 5 habilidades prontas e a linha de comando `summa` (a IA cria aulas visuais e questões novas direto no Summa).
- **Foco**: pomodoro, respiração (suspiro cíclico, quadrada, 4-7-8), meditação, tela cheia.
- **Local e privado**: tudo num SQLite na sua pasta, com backup diário. Vários usuários no mesmo computador.

## Baixar e começar (Windows 10 e 11)
1. Abra a [última versão](https://github.com/Willianbtc/summa/releases/latest) e, em **Assets**, clique em **`Summa_x.y.z_x64-setup.exe`**.
2. Abra o arquivo baixado. Se o Windows mostrar "O Windows protegeu o computador", clique em **Mais informações → Executar assim mesmo** (o instalador ainda não tem certificado pago; o código está todo aqui).
3. No Summa, toque em **Usar esta pasta** e crie o seu usuário. Pronto: as questões, as provas e as aulas já estão lá.
4. Para estudar com IA: em **IA e pasta**, escolha **IA gratuita** (ChatGPT, Gemini, Claude…) ou **Claude Code**. Depois de responder uma questão, **Estudar com a IA** copia a aula; cole na sua IA.

O Summa se atualiza sozinho (aviso "Summa X disponível"). Quem já tinha o Summa traz as questões e aulas novas em **IA e pasta → Pacote do Summa**. Mais pacotes de questões: [simulados do site Órbita](https://wmec.willian300801.workers.dev/simulados.html#summa) (*IA e pasta → Importar arquivo .json*).

## Começar (código)
```powershell
cargo run --release -p summa-app          # o app
cargo run --release -p summa-cli -- ajuda # a linha de comando
cargo test -p summa-motor -p summa-nucleo # os testes
```
Requisitos: Rust (MSVC) e o WebView2 (já vem no Windows 11).

## Documentação
| | |
|---|---|
| [Como funciona](docs/COMO-FUNCIONA.md) | o programa inteiro, algoritmo por algoritmo (comece por aqui) |
| [Visão e princípios](docs/VISAO.md) | o objetivo e o que não se quebra |
| [Arquitetura](docs/ARQUITETURA.md) | camadas, fluxos, como acrescentar |
| [Ranqueado](docs/RANQUEADO.md) | por que o rating é justo |
| [Ciência](docs/pesquisa/CIENCIA.md) | a evidência por trás de cada recurso |
| [Avaliação](docs/pesquisa/AVALIACAO.md) | o que está bom, o que falta e em que ordem fazer |
| [Formatos](docs/FORMATOS.md) | o que entra no Summa (para humanos e IA) |
| [Roteiro](docs/ROTEIRO.md) | o que está feito e o que vem |
| [Decisões](docs/decisoes/DECISOES.md) | cada escolha e o porquê |
| [Marca](marca/MARCA.md) | nome, símbolo, cores |

## Licença
[AGPL-3.0-or-later](LICENSE): use, estude, modifique e redistribua à vontade; versões modificadas (inclusive oferecidas como serviço na internet) precisam continuar abertas. Concebido e dirigido por Willian Wallace.
