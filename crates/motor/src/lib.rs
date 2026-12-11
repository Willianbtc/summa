//! # summa-motor
//!
//! O motor científico do Summa. Só matemática: nenhuma leitura de arquivo, nenhum banco de
//! dados, nenhuma tela. Por isso é fácil de testar, de auditar e de reaproveitar (o app, a
//! linha de comando da IA e qualquer outro programa usam o MESMO motor).
//!
//! | Módulo | O que faz |
//! |---|---|
//! | [`spec`] | o concurso como dado (edital, pesos, pontuação da banca, regras) |
//! | [`medida`] | TRI + filtro de Kalman: quanto a pessoa sabe de cada nó, com incerteza |
//! | [`liga`] | rating ranqueado justo (visual de liga, régua fixa como no xadrez) |
//! | [`regras`] | pontuação da banca, mínimos, eliminatórias, redação |
//! | [`previsao`] | Monte Carlo da prova: aprovação, vagas imediatas, 1º lugar, nota máxima |
//! | [`estudo`] | onde o estudo rende mais, dificuldade-alvo, data da prova, projeção |
//! | [`fsrs`] | FSRS-6: quando rever cada questão (com o dia D) |
//! | [`meta`] | metacognição (certeza × acerto), ritmo e curva de cansaço |
//! | [`estrategia`] | redação, regra de responder/deixar em branco onde a errada desconta, meta conservadora |
//! | [`tutor`] | o que estudar AGORA: chance de aprovação ganha por hora em cada assunto (D-049) |
//! | [`laboratorio`] | atletas sintéticos: prova, em simulação, qual política de estudo rende mais |
//! | [`rotina`] | tempo de estudo sem contar duas vezes, trechos, episódios e o que funciona para você (D-054) |
//!
//! Documentação completa em `docs/` (ARQUITETURA.md, RANQUEADO.md, pesquisa/).

pub mod estrategia;
pub mod estudo;
pub mod fsrs;
pub mod laboratorio;
pub mod liga;
pub mod medida;
pub mod meta;
pub mod num;
pub mod previsao;
pub mod regras;
pub mod rotina;
pub mod spec;
pub mod tutor;

pub use medida::{Evento, Modelo};
pub use spec::{Chave, Concurso, Spec};

/// Versão do modelo (sobe quando a matemática muda de um jeito que altera números exibidos).
pub const VERSAO_MODELO: u32 = 10; // 2: detector de mudança de nível (D-027) · 3: não alcançadas e auditoria só com inéditas (D-028) · 4: redação, portão e regra do certo/errado na previsão (D-032) · 5: "já vista" só com gabarito visto, devolvidas fora das contas (D-034) · 6: questão de aula fora do rating e dificuldade de IA mais incerta (D-042) · 7: dificuldade classificada pela IA com protocolo (D-046) e incidência incerta por prova simulada (D-047) · 8: tutor (pontos por minuto, curva de aprendizagem, espaçamento, valor do ponto) na ordem de estudo, no plano e no Fluxo (D-049) · 9: evidência escolhida (foco, treino por filtro, caderno, aula) mede só a disciplina e o nó, com carga no geral; rating da disciplina com a conta da prova (D-059) · 10: chance de cada concurso só com as respostas dos assuntos do edital dele (D-062)
