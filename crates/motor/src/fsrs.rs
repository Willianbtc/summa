//! 6. REVISÃO ESPAÇADA POR QUESTÃO — FSRS-6.
//!
//! Papéis separados: a TRI + Kalman mede o quanto a pessoa sabe e prevê a aprovação; o FSRS
//! decide QUANDO rever cada questão já respondida.
//!
//! Modelo de memória com 3 variáveis por questão (Ye, Su & Cao 2022; FSRS-6, projeto
//! open-spaced-repetition, parâmetros padrão treinados em milhares de coleções):
//!
//! ```text
//! R(t) = (1 + F·t/S)^(−w20)      chance de lembrar t dias depois
//! S = estabilidade (dias até R cair a 90%);  D = dificuldade (1 a 10)
//! ```
//!
//! Nota de cada resposta (vem da certeza; nada novo a perguntar):
//! erro ou "não sei" = 1 · acerto no chute = 2 · acerto com dúvida = 3 · acerto com certeza = 4.
//!
//! Ajustes do Summa (explicados na tela):
//! * **erro com certeza** (ideia errada fixada; hipercorreção, Butterfield & Metcalfe 2001):
//!   retenção-alvo 95% e prioridade máxima na fila;
//! * **dia D**: na prova, a exigência sobe para 95%. Se a próxima revisão cairia depois de
//!   2 dias antes da prova e a chance de lembrar NA PROVA ficaria abaixo disso, a revisão é
//!   puxada para 2 dias antes (véspera é descanso).

use crate::num::{clamp, DIA_MS};
use serde::Serialize;
use std::collections::HashMap;

pub const FSRS_W: [f64; 21] = [
    0.212, 1.2931, 2.3065, 8.2956, 6.4133, 0.8334, 3.0194, 0.001, 1.8722, 0.1666, 0.796, 1.4835, 0.0614, 0.2629, 1.6483,
    0.6014, 1.8729, 0.5425, 0.0912, 0.0658, 0.1542,
];
const S_MIN: f64 = 0.001;
const S_MAX: f64 = 36500.0;

fn decay(w: &[f64; 21]) -> f64 {
    -w[20]
}
fn factor(w: &[f64; 21]) -> f64 {
    0.9f64.powf(1.0 / decay(w)) - 1.0
}

/// Chance de lembrar depois de t dias com estabilidade S.
pub fn retrievability(t: f64, s: f64, w: &[f64; 21]) -> f64 {
    (1.0 + factor(w) * t.max(0.0) / s).powf(decay(w))
}

/// Intervalo (dias) para a chance de lembrar cair até `r`.
pub fn intervalo(s: f64, r: f64, w: &[f64; 21]) -> f64 {
    s / factor(w) * (r.powf(1.0 / decay(w)) - 1.0)
}

fn d0(g: u8, w: &[f64; 21]) -> f64 {
    clamp(w[4] - (w[5] * (g as f64 - 1.0)).exp() + 1.0, 1.0, 10.0)
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
pub struct Memoria {
    pub s: f64,
    pub d: f64,
}

/// Um passo do FSRS: estado anterior (ou None) + nota G (1–4) depois de t dias.
pub fn passo(est: Option<Memoria>, g: u8, t: f64, w: &[f64; 21]) -> Memoria {
    let g = g.clamp(1, 4);
    let Some(Memoria { s, d }) = est else {
        return Memoria { s: clamp(w[(g - 1) as usize], S_MIN, S_MAX), d: d0(g, w) };
    };
    let gf = g as f64;
    let dd = -w[6] * (gf - 3.0);
    let d1 = d + dd * (10.0 - d) / 9.0;
    let d2 = clamp(w[7] * d0(4, w) + (1.0 - w[7]) * d1, 1.0, 10.0);
    let s2 = if t < 1.0 {
        // mesma sessão / mesmo dia (FSRS-6): efeito de curto prazo
        let mut inc = (w[17] * (gf - 3.0 + w[18])).exp() * s.powf(-w[19]);
        if g >= 3 {
            inc = inc.max(1.0);
        }
        s * inc
    } else {
        let r = retrievability(t, s, w);
        if g == 1 {
            let longo = w[11] * d.powf(-w[12]) * ((s + 1.0).powf(w[13]) - 1.0) * (w[14] * (1.0 - r)).exp();
            longo.min(s / (w[17] * w[18]).exp())
        } else {
            let fator = match g {
                2 => w[15],
                4 => w[16],
                _ => 1.0,
            };
            s * (1.0 + w[8].exp() * (11.0 - d) * s.powf(-w[9]) * ((w[10] * (1.0 - r)).exp() - 1.0) * fator)
        }
    };
    Memoria { s: clamp(s2, S_MIN, S_MAX), d: d2 }
}

/// Nota FSRS de uma resposta (y ≥ 0,5 = acerto; cz = certeza 0/1/2).
pub fn nota(y: Option<f64>, cz: Option<u8>) -> u8 {
    match (y, cz) {
        (Some(v), _) if v < 0.5 => 1,
        (None, _) => 1,
        (_, Some(0)) => 2,
        (_, Some(2)) => 4,
        _ => 3,
    }
}

/// Uma resposta do ponto de vista da memória.
#[derive(Debug, Clone)]
pub struct Revisao {
    pub t: i64,
    pub q: String,
    /// Nó/assunto (para retenção por assunto).
    pub no: String,
    pub y: Option<f64>,
    pub cz: Option<u8>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ItemAgenda {
    pub q: String,
    pub no: String,
    pub s: f64,
    pub d: f64,
    pub ultimo: i64,
    pub vence: i64,
    /// Chance de lembrar agora.
    pub r: f64,
    /// Chance de lembrar no dia da prova.
    pub r_prova: Option<f64>,
    pub n: u32,
    pub lapsos: u32,
    pub importante: bool,
    pub puxada: bool,
}

#[derive(Debug, Clone)]
pub struct OpcoesAgenda {
    pub agora: i64,
    pub prova: Option<i64>,
    pub retencao: f64,
    pub ret_importante: f64,
    pub ret_prova: f64,
    pub w: [f64; 21],
}
impl OpcoesAgenda {
    pub fn em(agora: i64, prova: Option<i64>) -> Self {
        OpcoesAgenda { agora, prova, retencao: 0.9, ret_importante: 0.95, ret_prova: 0.95, w: FSRS_W }
    }
}

/// Agenda de revisão por questão.
pub fn agenda(revs: &[Revisao], o: &OpcoesAgenda) -> Vec<ItemAgenda> {
    let mut por: HashMap<&str, Vec<&Revisao>> = HashMap::new();
    for r in revs {
        por.entry(r.q.as_str()).or_default().push(r);
    }
    let mut out = Vec::with_capacity(por.len());
    for (q, mut lista) in por {
        lista.sort_by_key(|r| r.t);
        let mut est: Option<Memoria> = None;
        let (mut ult, mut lapsos, mut ultima_nota, mut ultimo_erro_certo) = (0i64, 0u32, 0u8, false);
        let mut ja_errou_com_certeza = false;
        for e in &lista {
            let g = nota(e.y, e.cz);
            let t = if est.is_some() { (e.t - ult) as f64 / DIA_MS } else { 0.0 };
            est = Some(passo(est, g, t, &o.w));
            ult = e.t;
            if g == 1 {
                lapsos += 1;
            }
            ultima_nota = g;
            ultimo_erro_certo = g == 1 && e.cz == Some(2);
            if ultimo_erro_certo {
                ja_errou_com_certeza = true;
            }
        }
        let m = est.unwrap();
        let importante = ultimo_erro_certo || (ultima_nota <= 2 && ja_errou_com_certeza);
        let alvo = if importante { o.ret_importante } else { o.retencao };
        let dias = clamp(intervalo(m.s, alvo, &o.w), 1.0, 365.0);
        let mut vence = ult + (dias * DIA_MS) as i64;
        let mut puxada = false;
        let mut r_prova = None;
        if let Some(prova) = o.prova {
            if prova > o.agora {
                let rp = retrievability((prova - ult) as f64 / DIA_MS, m.s, &o.w);
                r_prova = Some(rp);
                let limite = prova - 2 * DIA_MS as i64;
                if vence > limite && rp < alvo.max(o.ret_prova) && limite > ult + DIA_MS as i64 {
                    vence = limite;
                    puxada = true;
                }
            }
        }
        let last = lista.last().unwrap();
        out.push(ItemAgenda {
            q: q.to_string(),
            no: last.no.clone(),
            s: m.s,
            d: m.d,
            ultimo: ult,
            vence,
            r: retrievability((o.agora - ult) as f64 / DIA_MS, m.s, &o.w),
            r_prova,
            n: lista.len() as u32,
            lapsos,
            importante,
            puxada,
        });
    }
    out
}

/// Fila de hoje: vencidas até o fim do dia, importantes primeiro, depois a menor chance de lembrar.
pub fn fila(agenda: &[ItemAgenda], fim_do_dia: i64) -> Vec<ItemAgenda> {
    let mut v: Vec<ItemAgenda> = agenda.iter().filter(|x| x.vence <= fim_do_dia).cloned().collect();
    v.sort_by(|a, b| b.importante.cmp(&a.importante).then(a.r.partial_cmp(&b.r).unwrap()));
    v
}

/// Retenção prevista por nó (média de R das questões já vistas) no instante t.
pub fn retencao_por_no(agenda: &[ItemAgenda], t: i64, w: &[f64; 21]) -> HashMap<String, (f64, u32)> {
    let mut por: HashMap<String, (f64, u32)> = HashMap::new();
    for x in agenda {
        let r = retrievability((t - x.ultimo) as f64 / DIA_MS, x.s, w);
        let e = por.entry(x.no.clone()).or_default();
        e.0 += r;
        e.1 += 1;
    }
    por.into_iter().map(|(k, (s, n))| (k, (s / n as f64, n))).collect()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn estabilidade_inicial_e_r90() {
        let m = passo(None, 3, 0.0, &FSRS_W);
        assert!((m.s - 2.3065).abs() < 1e-9);
        assert!((retrievability(m.s, m.s, &FSRS_W) - 0.9).abs() < 1e-9);
        assert!((intervalo(m.s, 0.9, &FSRS_W) - m.s).abs() < 1e-6);
    }

    #[test]
    fn acerto_aumenta_estabilidade_erro_derruba() {
        let m = passo(None, 3, 0.0, &FSRS_W);
        let bom = passo(Some(m), 3, 3.0, &FSRS_W);
        let erro = passo(Some(m), 1, 3.0, &FSRS_W);
        assert!(bom.s > m.s);
        assert!(erro.s < m.s);
        assert!(erro.d > bom.d);
    }

    #[test]
    fn erro_com_certeza_e_importante_e_vence_antes() {
        let dia = DIA_MS as i64;
        let revs = vec![
            Revisao { t: 0, q: "a".into(), no: "x".into(), y: Some(0.0), cz: Some(2) },
            Revisao { t: 0, q: "b".into(), no: "x".into(), y: Some(0.0), cz: Some(1) },
        ];
        let ag = agenda(&revs, &OpcoesAgenda::em(dia, None));
        let a = ag.iter().find(|x| x.q == "a").unwrap();
        let b = ag.iter().find(|x| x.q == "b").unwrap();
        assert!(a.importante && !b.importante);
        assert!(a.vence <= b.vence);
        let f = fila(&ag, 10 * dia);
        assert_eq!(f[0].q, "a");
    }

    #[test]
    fn dia_d_puxa_revisao() {
        let dia = DIA_MS as i64;
        let revs: Vec<Revisao> = [0, 3]
            .iter()
            .map(|&d| Revisao { t: d * dia, q: "a".into(), no: "x".into(), y: Some(1.0), cz: Some(1) })
            .collect();
        let agora = 4 * dia;
        let prova = 30 * dia;
        let ag = agenda(&revs, &OpcoesAgenda::em(agora, Some(prova)));
        let a = &ag[0];
        assert!(a.vence <= prova - 2 * dia, "revisão tem de cair até 2 dias antes da prova");
    }
}
