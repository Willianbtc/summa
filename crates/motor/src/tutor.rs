//! 9. TUTOR — o que estudar AGORA: chance de aprovação ganha por hora de estudo (D-049).
//!
//! O resto do motor MEDE (quanto você sabe), PREVÊ (a prova) e AGENDA (quando rever). O tutor
//! DECIDE: entre todos os assuntos do edital, qual a próxima questão que mais aproxima você da
//! aprovação por minuto gasto. É uma conta só, com quatro ingredientes, todos à vista:
//!
//! ```text
//! índice(a) = melhor_k  w_a · [P(θ_a + Γ(n_a, k)) − P(θ_a)] / k      pontos por questão no lote ótimo
//!           × espaçamento(a)                                          praticou agora há pouco? rende menos
//!           × 60 / minutos_por_questão(disciplina)                    o SEU tempo em cada disciplina
//!           × valor_do_ponto(disciplina)                              1 ponto ali vale quanto de aprovação?
//! ```
//!
//! * `P(θ)` = chance de acertar uma questão média do banco do assunto (TRI do modelo, integrada
//!   na incerteza); `w_a` = peso do assunto na prova (questões esperadas × peso da disciplina).
//! * **Aprendizagem** `Γ(n, k) = teto · [(n+k)/(n+k+K) − n/(n+K)]`: cada assunto melhora até um
//!   teto (2,5 logits), quase em linha reta no começo, com retorno decrescente depois (K = 30
//!   questões para chegar à metade). `n` = prática que você já tem no assunto (decai com o tempo):
//!   a 1ª questão de um assunto novo ensina mais que a 200ª. É a curva de aprendizagem do modelo
//!   de fatores aditivos (Cen, Koedinger & Junker 2006) com saturação; a lei de potência
//!   (Newell & Rosenbloom 1981) também está implementada (`Curva::Potencia`) e no laboratório
//!   dá a mesma ordem.
//! * **Lote ótimo**: num assunto em que você está muito fraco, UMA questão quase não vira ponto
//!   (a curva de pontos tem forma de S), mas algumas vinham. O índice é a melhor MÉDIA de pontos
//!   por questão entre os lotes que cabem até a prova (até 25% do estudo que falta num assunto),
//!   para o tutor não abandonar um assunto fraco e pesado só porque a primeira questão rende
//!   pouco. É o raciocínio do índice de alocação para retornos em S (como o de Gittins). Na
//!   prática pesa pouco: só muda a ordem nos assuntos bem abaixo do seu nível.
//! * **Espaçamento**: a mesma prática rende mais espaçada do que em bloco (Cepeda et al. 2006;
//!   modelo de ativação de Pavlik & Anderson 2005). Praticar o mesmo assunto do edital minutos depois rende
//!   ~40%; horas depois, quase tudo. Daí sai a intercalação dos assuntos (Rohrer & Taylor 2007;
//!   metanálise de Brunmair & Richter 2019) sem regra escrita à mão.
//! * **Valor do ponto**: um ponto não vale o mesmo em toda disciplina. Onde há mínimo
//!   eliminatório perto de você, ou portão, o ponto vale mais. Sai do Monte Carlo da prova
//!   (`previsao.rs`): melhora hipotética em cada disciplina, com números aleatórios comuns, e a
//!   razão Δaprovação/Δpontos. Assim o tutor fala na moeda que importa: **pontos percentuais de
//!   chance de aprovação por hora**.
//!
//! Validação: `laboratorio.rs` cria atletas sintéticos com habilidade e aprendizagem
//! verdadeiras (num modelo de aprendizagem DIFERENTE deste, para a conta não se confirmar
//! sozinha), deixa cada política estudar o mesmo tempo e mede a nota verdadeira no fim. O
//! tutor tem de vencer o sorteio pelo edital, o "estude seus pontos fracos" e a ordem antiga
//! (D-026) com folga estatística, em vários cenários (teste `tutor_vence_no_laboratorio`).
//!
//! Resultado do laboratório (06/12/2026, 10 cenários): o tutor ganha de todas as políticas em
//! todos os cenários e EMPATA com um oráculo que sabe a habilidade e a aprendizagem verdadeiras
//! (diferença de 0 a 0,2 questão em 60). O "estude seus pontos fracos" perde de 6 a 15 questões.
//!
//! Limite honesto: a velocidade de aprender é suposição informada, igual para todos os
//! assuntos. O laboratório mostra que a ORDEM que o tutor escolhe não muda com ela (γ de 0,15 a
//! 0,8, curva de potência ou de saturação); o valor absoluto "por hora" é estimativa e a tela o
//! chama assim.

use crate::medida::{p_int, Modelo};
use crate::num::DIA_MS;
use crate::previsao::{prever, OpcoesPrevisao};
use crate::spec::Concurso;
use serde::Serialize;
use std::collections::HashMap;

pub mod param {
    /// Ganho de habilidade por prática, em logits: Γ(n → n+k) = GAMA · ln((1+n+k)/(1+n)).
    /// 0,4 → 20 questões num assunto novo ≈ +1,2 logit (de 50% para ~77% de saber).
    pub const GAMA: f64 = 0.4;
    /// Espaçamento: fator = 1 − MASSADO · e^(−horas/TAU_H) desde a última prática no nó.
    pub const MASSADO: f64 = 0.6;
    pub const TAU_H: f64 = 6.0;
    /// Meia-vida da contagem de prática (dias): o que se praticou há meses conta menos.
    pub const MEIA_VIDA_PRATICA: f64 = 150.0;
    /// Maior fatia do estudo que falta que um assunto pode levar (define o lote máximo).
    pub const COTA_MAX: f64 = 0.25;
    pub const LOTE_MAX: f64 = 300.0;
    /// Questões por dia supostas sem histórico.
    pub const QDIA_PADRAO: f64 = 30.0;
    /// Minutos por questão supostos sem histórico nem passo da prova.
    pub const MIN_Q_PADRAO: f64 = 3.0;
    /// Bônus de incerteza (valor da informação): assunto pouco medido pode estar pior do que
    /// parece. Multiplica por 1 + BONUS·max(0, σ − 0,5). Escolhido no laboratório.
    pub const BONUS_INCERTEZA: f64 = 0.3;
    /// Melhora hipotética (logits) usada para medir o valor do ponto de cada disciplina.
    pub const PASSO_VALOR_PONTO: f64 = 0.4;
    /// Lotes testados (questões no assunto até a prova).
    pub const LOTES: [f64; 13] = [1.0, 2.0, 3.0, 5.0, 8.0, 13.0, 21.0, 34.0, 55.0, 89.0, 144.0, 233.0, 300.0];
}

/// Curva usada pelo programa (escolhida no laboratório).
pub const CURVA_PADRAO: Curva = Curva::Saturacao { teto: 2.5, k: 30.0 };

/// Quanto 1 ponto numa disciplina vale em chance de aprovação.
#[derive(Debug, Clone, Copy, Serialize, Default)]
pub struct ValorPonto {
    /// Δ(aprovação + ½·eliminação evitada) por ponto (fração por ponto). Pode ser 0 (chance travada).
    pub bruto: f64,
    /// O mesmo com piso (nunca zero): é o que ordena quando a chance está travada em 0 ou 100%.
    pub ordem: f64,
}

/// Tudo o que o tutor sabe do atleta além do modelo de conhecimento.
#[derive(Debug, Clone)]
pub struct Contexto {
    pub t: i64,
    /// Dias até a prova (oficial ou fictícia conservadora).
    pub dias: f64,
    /// Questões por dia do atleta (média recente).
    pub q_dia: f64,
    /// Minutos por questão em cada disciplina da spec (id) — o tempo DELE.
    pub min_q: HashMap<String, f64>,
    /// Prática acumulada (com esquecimento) e instante da última prática, por ASSUNTO do edital
    /// (o que o tutor escolhe; o núcleo registra cada resposta no assunto que a questão treina).
    pub pratica: HashMap<String, (f64, i64)>,
    /// Valor do ponto por disciplina (id); vazio = ordenar só por pontos.
    pub valor_ponto: HashMap<String, ValorPonto>,
    pub gama: f64,
    pub bonus_incerteza: f64,
    /// Fator de pontos por acerto (certa − errada): 1 na Cesgranrio, 2 no Cebraspe.
    pub fator_pontos: f64,
    /// Forma da curva de aprendizagem suposta.
    pub curva: Curva,
}

/// Forma da curva de aprendizagem (ganho de habilidade com k práticas a partir de n).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub enum Curva {
    /// Γ = γ · ln((1+n+k)/(1+n)): lei de potência da prática (muito ganho logo no início).
    Potencia,
    /// Γ = teto · [(n+k)/(n+k+K) − n/(n+K)]: quase linear no começo e satura num teto (K =
    /// questões para chegar à metade do teto). Dá a curva em S de pontos num assunto fraco.
    Saturacao { teto: f64, k: f64 },
}

impl Curva {
    pub fn ganho(&self, gama: f64, n: f64, k: f64) -> f64 {
        match *self {
            Curva::Potencia => gama * ((1.0 + n + k) / (1.0 + n)).ln(),
            Curva::Saturacao { teto, k: kk } => {
                let kk = kk * param::GAMA / gama.max(1e-6);
                teto * ((n + k) / (n + k + kk) - n / (n + kk))
            }
        }
    }
}

impl Contexto {
    pub fn novo(t: i64, dias: f64) -> Self {
        Contexto {
            t,
            dias,
            q_dia: param::QDIA_PADRAO,
            min_q: HashMap::new(),
            pratica: HashMap::new(),
            valor_ponto: HashMap::new(),
            gama: param::GAMA,
            bonus_incerteza: param::BONUS_INCERTEZA,
            fator_pontos: 1.0,
            curva: CURVA_PADRAO,
        }
    }

    /// Registra uma prática no assunto (respostas passadas, em ordem de tempo, ou a de agora).
    pub fn praticar(&mut self, no: &str, t: i64, peso: f64) {
        let e = self.pratica.entry(no.to_string()).or_insert((0.0, t));
        let dias = ((t - e.1) as f64 / DIA_MS).max(0.0);
        e.0 = e.0 * 0.5f64.powf(dias / param::MEIA_VIDA_PRATICA) + peso;
        e.1 = e.1.max(t);
    }

    /// Prática efetiva no nó agora (questões, descontado o esquecimento).
    pub fn n_pratica(&self, no: &str) -> f64 {
        self.pratica.get(no).map_or(0.0, |(n, t0)| n * 0.5f64.powf(((self.t - t0) as f64 / DIA_MS).max(0.0) / param::MEIA_VIDA_PRATICA))
    }

    /// Quanto uma prática no nó rende AGORA comparada a uma prática bem espaçada (0,4 a 1).
    pub fn espacamento(&self, no: &str) -> f64 {
        match self.pratica.get(no) {
            None => 1.0,
            Some((_, t0)) => {
                let horas = ((self.t - t0) as f64 / 3_600_000.0).max(0.0);
                1.0 - param::MASSADO * (-horas / param::TAU_H).exp()
            }
        }
    }

    /// Maior lote que cabe num assunto até a prova.
    pub fn lote_maximo(&self) -> f64 {
        (self.q_dia * self.dias.max(0.5) * param::COTA_MAX).clamp(1.0, param::LOTE_MAX)
    }
}

/// O índice de um assunto do edital.
#[derive(Debug, Clone, Serialize)]
pub struct Indice {
    pub a: String,
    pub nome: String,
    /// Disciplina da spec (id).
    pub disc: String,
    /// Chance de acertar uma questão média do banco do assunto (com o acaso).
    pub dominio: f64,
    /// Incerteza da habilidade no assunto (logits).
    pub sd: f64,
    /// Questões esperadas na prova.
    pub esperadas: f64,
    /// Prática efetiva no assunto (questões).
    pub pratica: f64,
    /// Minutos por questão (seu tempo na disciplina).
    pub min_q: f64,
    /// Pontos ganhos na prova por questão, na média do lote ótimo (já com espaçamento).
    pub pontos_q: f64,
    /// Lote ótimo: quantas questões no assunto até a prova dão a melhor média.
    pub lote: f64,
    /// Fator de espaçamento agora (1 = bem espaçado).
    pub espacamento: f64,
    pub pontos_hora: f64,
    /// Chance de aprovação ganha por hora (fração; × 100 = pontos percentuais).
    pub aprov_hora: f64,
    /// A nota que ordena (o tutor serve a maior).
    pub nota: f64,
}

/// Peso (w), acaso (c), disciplina e questões esperadas de cada assunto, na ordem da spec.
fn assuntos_da_prova(cc: &Concurso) -> Vec<(String, usize, f64, f64, f64)> {
    let mut ordem: Vec<String> = Vec::new();
    let mut por: HashMap<String, (usize, f64, f64, f64)> = HashMap::new();
    for v in cc.vagas() {
        let e = por.entry(v.a.clone()).or_insert_with(|| {
            ordem.push(v.a.clone());
            (v.d, 0.0, v.c, 0.0)
        });
        e.1 += v.w;
        e.3 += v.esperadas;
    }
    ordem.into_iter().map(|a| {
        let (d, w, c, esp) = por[&a];
        (a, d, w, c, esp)
    }).collect()
}

/// Pontos por questão no melhor lote: (média, lote).
pub fn melhor_lote(m: f64, v: f64, mu: f64, vb: f64, c: f64, w: f64, n: f64, gama: f64, curva: Curva, lote_max: f64) -> (f64, f64) {
    let p0 = p_int(m, v, mu, vb, c);
    let mut melhor = (0.0, 1.0);
    let mut testar = |k: f64| {
        let g = curva.ganho(gama, n, k);
        let r = w * (p_int(m + g, v, mu, vb, c) - p0) / k;
        if r > melhor.0 {
            melhor = (r, k);
        }
    };
    for &k in param::LOTES.iter().filter(|&&k| k <= lote_max) {
        testar(k);
    }
    testar(lote_max);
    melhor
}

/// Índice de cada assunto do edital, do que mais rende para o que menos rende.
pub fn indices(m: &Modelo, cc: &Concurso, ctx: &Contexto) -> Vec<Indice> {
    let lote_max = ctx.lote_maximo();
    let mut out = Vec::new();
    for (a, d, w, c, esperadas) in assuntos_da_prova(cc) {
        if w <= 0.0 {
            continue;
        }
        let h = m.habilidade(cc, &a, ctx.t);
        let (mu, sd_b) = cc.banco_de(&a);
        let n = ctx.n_pratica(&a);
        let esp = ctx.espacamento(&a);
        let (r, lote) = melhor_lote(h.m, h.v, mu, sd_b * sd_b, c, w * ctx.fator_pontos, n, ctx.gama, ctx.curva, lote_max);
        let sd = h.v.sqrt();
        let bonus = 1.0 + ctx.bonus_incerteza * (sd - 0.5).max(0.0);
        let pontos_q = r * esp * bonus;
        let disc = cc.disc[d].id.clone();
        let min_q = ctx.min_q.get(&disc).copied().unwrap_or(param::MIN_Q_PADRAO).max(0.2);
        let pontos_hora = pontos_q * 60.0 / min_q;
        let vp = ctx.valor_ponto.get(&disc).copied();
        let aprov_hora = vp.map_or(0.0, |v| pontos_hora * v.bruto);
        let nota = if ctx.valor_ponto.is_empty() { pontos_hora } else { pontos_hora * vp.map_or(0.0, |v| v.ordem) };
        out.push(Indice {
            nome: cc.nome_assunto(&a),
            dominio: p_int(h.m, h.v, mu, sd_b * sd_b, c),
            sd,
            esperadas,
            pratica: n,
            min_q,
            pontos_q,
            lote,
            espacamento: esp,
            pontos_hora,
            aprov_hora,
            nota,
            a,
            disc,
        });
    }
    out.sort_by(|x, y| y.nota.partial_cmp(&x.nota).unwrap_or(std::cmp::Ordering::Equal));
    out
}

/// Valor de 1 ponto em cada disciplina, em chance de aprovação (Monte Carlo com números
/// aleatórios comuns: a prova base e uma prova com a disciplina melhorada).
pub fn valor_do_ponto(m: &Modelo, cc: &Concurso, o: &OpcoesPrevisao) -> HashMap<String, ValorPonto> {
    let base = prever(m, cc, o);
    let mut brutos: Vec<(String, f64)> = Vec::new();
    for x in &cc.comp {
        let mut oa = o.clone();
        for (a, _) in &x.assuntos {
            *oa.ajuste.entry(a.clone()).or_default() += param::PASSO_VALOR_PONTO;
        }
        let p = prever(m, cc, &oa);
        let dp = p.esperado - base.esperado;
        let da = (p.p_aprov - base.p_aprov) + 0.5 * (base.p_elim - p.p_elim);
        let v = if dp > 1e-9 { (da / dp).max(0.0) } else { 0.0 };
        brutos.push((cc.disc[x.d].id.clone(), v));
    }
    let media = if brutos.is_empty() { 0.0 } else { brutos.iter().map(|x| x.1).sum::<f64>() / brutos.len() as f64 };
    let piso = 0.1 * media + 1e-4 / base.max.max(1.0);
    brutos.into_iter().map(|(id, v)| (id, ValorPonto { bruto: v, ordem: v + piso })).collect()
}

/// Uma frase que explica por que o tutor escolheu este assunto (vai para a tela e para a IA).
pub fn porque(ix: &Indice, valor_ponto_ativo: bool) -> String {
    let rende = if valor_ponto_ativo && ix.aprov_hora > 1e-5 {
        format!("rende ~{} p.p. de aprovação por hora", fmt(ix.aprov_hora * 100.0, 2))
    } else {
        format!("rende ~{} ponto(s) na prova por hora", fmt(ix.pontos_hora, 2))
    };
    let lote = if ix.lote >= 2.0 { format!("; vale um investimento de ~{} questões até a prova", ix.lote.round()) } else { String::new() };
    let esp = if ix.espacamento < 0.8 { "; você praticou há pouco (rende menos agora)" } else { "" };
    format!(
        "{}: {}. Você acerta ~{}% aqui, {} questão(ões) esperada(s) na prova{}{}.",
        ix.nome,
        rende,
        (ix.dominio * 100.0).round(),
        fmt(ix.esperadas, 1),
        lote,
        esp
    )
}

fn fmt(x: f64, casas: usize) -> String {
    format!("{x:.casas$}").replace('.', ",")
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::spec::{Chave, Spec};

    fn concurso() -> Concurso {
        let s: Spec = serde_json::from_str(
            r#"{"id":"t","disciplinas":[
                {"id":"lp","questoes":10,"assuntos":[{"id":"crase","questoes":5},{"id":"regencia","questoes":5}]},
                {"id":"mat","questoes":10,"assuntos":[{"id":"juros","questoes":9},{"id":"raro","questoes":1}]}],
              "classificacao":{"corte":0.6}}"#,
        )
        .unwrap();
        let mut cc = Concurso::novo(s);
        for (a, d) in [("crase", "lp"), ("regencia", "lp"), ("juros", "mat"), ("raro", "mat")] {
            cc.mapa.insert(a.into(), vec![Chave { disc: d.into(), no: a.into(), peso: 1.0 }]);
            cc.banco.insert(a.into(), (0.0, 0.5));
        }
        cc
    }

    #[test]
    fn peso_da_prova_manda_quando_nada_foi_medido() {
        let cc = concurso();
        let ix = indices(&Modelo::novo(), &cc, &Contexto::novo(0, 60.0));
        assert_eq!(ix[0].a, "juros", "{:?}", ix.iter().map(|x| &x.a).collect::<Vec<_>>());
        assert_eq!(ix.last().unwrap().a, "raro");
    }

    #[test]
    fn tempo_da_disciplina_entra_na_conta() {
        let cc = concurso();
        let mut ctx = Contexto::novo(0, 60.0);
        // matemática custa 10 min por questão, português 1 min: crase passa à frente de juros
        ctx.min_q.insert("mat".into(), 10.0);
        ctx.min_q.insert("lp".into(), 1.0);
        let ix = indices(&Modelo::novo(), &cc, &ctx);
        assert!(ix[0].disc == "lp", "{:?}", ix.iter().map(|x| (&x.a, x.nota)).collect::<Vec<_>>());
    }

    #[test]
    fn pratica_recente_rende_menos_e_intercala() {
        let cc = concurso();
        let mut ctx = Contexto::novo(10 * 3_600_000, 60.0);
        let antes = indices(&Modelo::novo(), &cc, &ctx);
        let topo = antes[0].a.clone();
        ctx.praticar(&topo, ctx.t, 1.0);
        let depois = indices(&Modelo::novo(), &cc, &ctx);
        let novo = depois.iter().find(|x| x.a == topo).unwrap();
        assert!(novo.espacamento < 0.5);
        assert_ne!(depois[0].a, topo, "praticou agora: outro assunto passa à frente");
        // horas depois, volta a render
        ctx.t += 24 * 3_600_000;
        let dia = indices(&Modelo::novo(), &cc, &ctx);
        assert!(dia.iter().find(|x| x.a == topo).unwrap().espacamento > 0.95);
    }

    #[test]
    fn assunto_fraco_vale_pelo_lote_e_o_medio_rende_mais() {
        // assunto muito fraco (θ − b = −3): uma questão quase não vira ponto; um lote vira
        let (m, v, mu, c, w) = (-3.0, 0.05, 0.0, 0.2, 5.0);
        let so_uma = melhor_lote(m, v, mu, 0.0, c, w, 0.0, param::GAMA, CURVA_PADRAO, 1.0);
        let lote = melhor_lote(m, v, mu, 0.0, c, w, 0.0, param::GAMA, CURVA_PADRAO, 300.0);
        assert!(lote.1 > 1.0 && lote.0 > so_uma.0, "{lote:?} × {so_uma:?}");
        // e o assunto perto de 50% rende muito mais por questão
        let medio = melhor_lote(0.0, v, mu, 0.0, c, w, 0.0, param::GAMA, CURVA_PADRAO, 300.0);
        assert!(medio.0 > lote.0 * 3.0);
    }

    #[test]
    fn porque_fala_em_portugues() {
        let cc = concurso();
        let ix = indices(&Modelo::novo(), &cc, &Contexto::novo(0, 60.0));
        let f = porque(&ix[0], false);
        assert!(f.contains("ponto") && f.contains("%"), "{f}");
    }
}
