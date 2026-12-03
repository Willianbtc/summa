//! 1. MEDIDA — Teoria de Resposta ao Item + filtro de Kalman estendido.
//!
//! Cada resposta é um duelo entre a pessoa e o item:
//!
//! ```text
//! P(acerto) = c + (1 − c) · σ(θ_geral + δ_disciplina + δ_nó − b_item)
//! ```
//!
//! * `c` = chance de acertar sem saber (1/k na múltipla escolha, ½ no certo/errado, 0 na discursiva);
//! * `b` = dificuldade do item (logits).
//!
//! É o modelo logístico de 3 parâmetros com discriminação 1 e chute fixo. A habilidade é
//! estimada on-line por um filtro de Kalman estendido (a versão bayesiana do Elo, como o
//! Glicko): cada camada tem média e variância; a variância cresce com o tempo sem praticar
//! (esquecimento e incerteza) e encolhe a cada resposta. Um detector de mudança de nível
//! (D-027, parecido com a volatilidade do Glicko-2) devolve incerteza à habilidade geral
//! quando as respostas recentes caem sempre do mesmo lado da previsão: quem melhorou rápido
//! não fica preso ao passado ruim (nem quem piorou, ao passado bom).
//!
//! Diferença do site Órbita: as camadas não são os assuntos de UM concurso, e sim os nós
//! da taxonomia canônica (ou chaves locais quando a questão não tem taxonomia). Assim, o
//! que você aprende de crase no simulado do BB já vale para a crase do INSS.
//!
//! Referências: Rasch (1960); Birnbaum (1968); Glickman (1999); Klinkenberg et al. (2011);
//! Pelánek (2016); MacKay (1992, aproximação probit).

use crate::num::{clamp, sig, DIA_MS};
use crate::spec::Concurso;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Parâmetros do modelo (mesmos do site, validados com alunos sintéticos).
pub mod param {
    /// Habilidade inicial (logits): candidato médio.
    pub const MU0: f64 = 0.0;
    /// Incerteza inicial da habilidade geral.
    pub const V0: f64 = 1.0;
    /// Incerteza inicial de cada disciplina (desvio em relação ao geral).
    pub const VD: f64 = 0.30;
    /// Incerteza inicial de cada nó (desvio em relação à disciplina).
    pub const VA: f64 = 0.45;
    /// Crescimento diário da variância: geral, disciplina, nó (o nó é o que mais se esquece).
    pub const QG: f64 = 0.0004;
    pub const QD: f64 = 0.0010;
    pub const QA: f64 = 0.0030;
    /// Dias para o desvio de um nó não praticado voltar pela metade à média da disciplina.
    pub const MEIA_VIDA: f64 = 150.0;
    /// Piso de variância (o modelo nunca fica "certo demais").
    pub const VMIN: f64 = 0.004;
    /// Peso de um ACERTO: no chute, com dúvida, com certeza.
    pub const W_CERTEZA: [f64; 3] = [0.25, 0.7, 1.0];
    /// Em branco / "não sei": sinal de que não sabia, com peso menor.
    pub const W_BRANCO: f64 = 0.7;
    /// Incerteza da dificuldade de item não calibrado.
    pub const VB: f64 = 0.35;
    /// Incerteza da dificuldade de questão de IA não calibrada (D-042): o nível é o que a
    /// própria IA disse, e ela pode errar um nível inteiro (1 logit, de "média" a "difícil").
    pub const VB_IA: f64 = 1.0;
    /// Dificuldade classificada pela IA COM PROTOCOLO (D-046): a IA resolve a questão, conta
    /// passos, conteúdos e armadilhas e compara com a régua e com as oficiais do mesmo nó. Um
    /// nível vale `PASSO_NIVEL` logit (nível 3 = 0, a questão média; 1 = −1,2; 5 = +1,2). Para
    /// um candidato médio numa múltipla escolha de 5 alternativas: 82%, 72%, 60%, 48%, 38%.
    pub const PASSO_NIVEL: f64 = 0.6;
    /// Incerteza da dificuldade classificada com protocolo: a mesma de uma oficial não calibrada
    /// (a classificação não é medida; a auditoria com × sem diz se ela ajuda).
    pub const VB_PROTOCOLO: f64 = 0.35;
    /// DETECTOR DE MUDANÇA DE NÍVEL (D-027). Média móvel exponencial da surpresa padronizada
    /// (y − p)/√(p(1−p)) das respostas inéditas: memória de ~12 respostas.
    pub const ALFA_SURPRESA: f64 = 0.08;
    /// Quantos desvios da média móvel contam como "o modelo está errando sempre para o mesmo lado".
    pub const LIMIAR_SURPRESA: f64 = 2.0;
    /// Variância extra da habilidade geral por resposta, × (excesso sobre o limiar)².
    pub const Q_SURPRESA: f64 = 0.01;
    /// Teto da variância geral inflada pela surpresa.
    pub const V_SURPRESA_MAX: f64 = 0.5;
}

/// Dificuldade em logits de um nível do protocolo (1 muito fácil … 5 muito difícil; aceita a
/// média de várias classificações, como 3,5).
pub fn b_do_nivel(nivel: f64) -> f64 {
    (nivel.clamp(1.0, 5.0) - 3.0) * param::PASSO_NIVEL
}

/// Dificuldade inicial do item pelo rótulo do autor.
pub fn b_do_rotulo(rotulo: &str) -> f64 {
    match rotulo {
        "facil" | "fácil" => -1.0,
        "dificil" | "difícil" => 1.0,
        _ => 0.0,
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Comp {
    pub m: f64,
    pub v: f64,
    pub t: Option<i64>,
}
impl Comp {
    fn novo(m: f64, v: f64) -> Self {
        Comp { m, v, t: None }
    }
    /// Leva o componente até o instante t: variância cresce; desvio volta devagar à média.
    fn avancar(&mut self, t: i64, q: f64, vmax: f64, meia_vida: f64) {
        if let Some(t0) = self.t {
            if t > t0 {
                let dias = (t - t0) as f64 / DIA_MS;
                self.v = (self.v + q * dias).min(vmax);
                if meia_vida > 0.0 {
                    self.m *= 0.5f64.powf(dias / meia_vida);
                }
            }
        }
        if self.t.map_or(true, |t0| t > t0) {
            self.t = Some(t);
        }
    }
    /// Valor no instante t sem alterar o componente.
    fn em(&self, t: i64, q: f64, vmax: f64, meia_vida: f64) -> (f64, f64) {
        let dias = self.t.map_or(0.0, |t0| ((t - t0) as f64 / DIA_MS).max(0.0));
        let m = if meia_vida > 0.0 { self.m * 0.5f64.powf(dias / meia_vida) } else { self.m };
        (m, (self.v + q * dias).min(vmax))
    }
}

/// Uma resposta, do ponto de vista do modelo.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Evento {
    /// Instante (ms desde 1970).
    pub t: i64,
    /// Disciplina-mãe do nó (chave do modelo).
    pub disc: String,
    /// Nó da taxonomia ou chave local.
    pub no: String,
    /// 1 acerto · 0 erro · fração (discursiva corrigida 0–1) · None = em branco / "não sei".
    pub y: Option<f64>,
    /// Certeza declarada: 0 chute · 1 dúvida · 2 certeza · None = não perguntada.
    pub cz: Option<u8>,
    /// Chance de acerto ao acaso do formato.
    pub c: f64,
    /// Dificuldade do item e sua incerteza.
    pub b: f64,
    pub vb: f64,
    /// Multiplicador do peso da observação (questão repetida pesa menos: a pessoa pode
    /// lembrar do gabarito em vez de saber o conteúdo).
    pub w: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Prequencial {
    pub n: u32,
    pub brier: f64,
    pub logloss: f64,
    /// 10 faixas de probabilidade prevista: [n, acertos].
    pub faixas: [[f64; 2]; 10],
}

/// Habilidade num nó/assunto: média e variância totais, e as três camadas.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Hab {
    pub m: f64,
    pub v: f64,
    pub g: (f64, f64),
    pub d: (f64, f64),
    pub a: (f64, f64),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Modelo {
    pub g: Comp,
    pub d: HashMap<String, Comp>,
    pub a: HashMap<String, Comp>,
    pub n: u32,
    pub t0: Option<i64>,
    pub t: Option<i64>,
    pub preq: Prequencial,
    /// Média móvel da surpresa padronizada (detector de mudança de nível, D-027).
    #[serde(default)]
    pub surpresa: f64,
}

impl Default for Modelo {
    fn default() -> Self {
        Self::novo()
    }
}

/// Probabilidade de acerto integrada na incerteza (aproximação probit de MacKay).
#[inline]
pub fn p_int(m: f64, v: f64, b: f64, vb: f64, c: f64) -> f64 {
    c + (1.0 - c) * sig((m - b) / (1.0 + std::f64::consts::PI * (v + vb) / 8.0).sqrt())
}

impl Modelo {
    pub fn novo() -> Self {
        Modelo {
            g: Comp::novo(param::MU0, param::V0),
            d: HashMap::new(),
            a: HashMap::new(),
            n: 0,
            t0: None,
            t: None,
            preq: Prequencial::default(),
            surpresa: 0.0,
        }
    }

    /// Previsão de acerto para um evento, sem aprender.
    pub fn prever_evento(&self, ev: &Evento) -> f64 {
        let h = self.habilidade_no(&ev.disc, &ev.no, ev.t);
        p_int(h.m, h.v, ev.b, ev.vb, ev.c)
    }

    /// Atualiza o modelo com uma resposta. Devolve a previsão feita ANTES de ver a resposta.
    pub fn observar(&mut self, ev: &Evento) -> f64 {
        let t = ev.t;
        if self.t0.is_none() {
            self.t0 = Some(t);
        }
        self.t = Some(self.t.map_or(t, |x| x.max(t)));
        let mut g = self.g;
        let mut d = *self.d.get(&ev.disc).unwrap_or(&Comp::novo(0.0, param::VD));
        let mut a = *self.a.get(&ev.no).unwrap_or(&Comp::novo(0.0, param::VA));
        g.avancar(t, param::QG, param::V0, 0.0);
        d.avancar(t, param::QD, param::VD, param::MEIA_VIDA);
        a.avancar(t, param::QA, param::VA, param::MEIA_VIDA);

        let branco = ev.y.is_none();
        let c = if branco { 0.0 } else { ev.c };
        let prev = p_int(g.m + d.m + a.m, g.v + d.v + a.v, ev.b, ev.vb, ev.c);
        // Avaliação prequencial (prevê, depois aprende): só respostas dadas, binárias e
        // INÉDITAS (D-028). A repetida mede memória do gabarito e deixava a auditoria bonita
        // demais: o modelo "acertava" que a pessoa ia acertar a questão que já tinha visto.
        if let Some(y) = ev.y {
            if (y == 0.0 || y == 1.0) && ev.w >= 0.999 {
                let p = &mut self.preq;
                p.n += 1;
                p.brier += (prev - y).powi(2);
                p.logloss -= clamp(if y > 0.5 { prev } else { 1.0 - prev }, 1e-6, 1.0).ln();
                let k = ((prev * 10.0).floor() as usize).min(9);
                p.faixas[k][0] += 1.0;
                p.faixas[k][1] += y;
            }
        }
        // Mudança de nível (D-027): se as respostas inéditas vêm caindo sempre do mesmo lado da
        // previsão (melhorou ou piorou de verdade), a habilidade geral ganha incerteza e o
        // modelo passa a ouvir mais o que é recente. Estável, nada muda (o limiar segura o ruído).
        if let Some(y) = ev.y {
            if (y == 0.0 || y == 1.0) && ev.w >= 0.999 {
                let e = (y - prev) / (prev * (1.0 - prev)).max(1e-4).sqrt();
                let al = param::ALFA_SURPRESA;
                self.surpresa = (1.0 - al) * self.surpresa + al * e;
                let zs = self.surpresa.abs() / (al / (2.0 - al)).sqrt();
                if zs > param::LIMIAR_SURPRESA {
                    let extra = param::Q_SURPRESA * (zs - param::LIMIAR_SURPRESA).powi(2);
                    g.v = (g.v + extra).min(param::V_SURPRESA_MAX.max(g.v));
                }
            }
        }
        let z = g.m + d.m + a.m - ev.b;
        let s = sig(z);
        let y = ev.y.unwrap_or(0.0);
        let w_base = if branco {
            param::W_BRANCO
        } else if y >= 0.5 {
            // acerto: pesa conforme a certeza (acerto no chute quase não prova nada)
            ev.cz.map(|k| param::W_CERTEZA[(k as usize).min(2)]).unwrap_or(1.0)
        } else {
            1.0 // erro pesa inteiro; erro com certeza é o sinal mais importante
        };
        let w = (w_base * ev.w).max(1e-3);
        let pp = c + (1.0 - c) * s;
        let dp = (1.0 - c) * s * (1.0 - s);
        let r = (pp * (1.0 - pp)).max(1e-4) / w;
        let ss = dp * dp * (g.v + d.v + a.v + ev.vb) + r;
        for k in [&mut g, &mut d, &mut a] {
            let kk = k.v * dp / ss;
            k.m += kk * (y - pp);
            k.v = (k.v - k.v * k.v * dp * dp / ss).max(param::VMIN);
        }
        self.g = g;
        self.d.insert(ev.disc.clone(), d);
        self.a.insert(ev.no.clone(), a);
        self.n += 1;
        prev
    }

    /// Repassa todos os eventos em ordem de tempo.
    pub fn replay(eventos: &[Evento]) -> Modelo {
        let mut m = Modelo::novo();
        let mut evs: Vec<&Evento> = eventos.iter().collect();
        evs.sort_by_key(|e| e.t);
        for e in evs {
            m.observar(e);
        }
        m
    }

    /// Habilidade num nó agora (sem alterar o modelo).
    pub fn habilidade_no(&self, disc: &str, no: &str, t: i64) -> Hab {
        let g = self.g.em(t, param::QG, param::V0, 0.0);
        let d = self.d.get(disc).map_or((0.0, param::VD), |c| c.em(t, param::QD, param::VD, param::MEIA_VIDA));
        let a = self.a.get(no).map_or((0.0, param::VA), |c| c.em(t, param::QA, param::VA, param::MEIA_VIDA));
        Hab { m: g.0 + d.0 + a.0, v: g.1 + d.1 + a.1, g, d, a }
    }

    /// Habilidade num assunto de uma spec (combina os nós mapeados, com peso).
    /// Variâncias somadas como se os nós fossem perfeitamente correlacionados (conservador).
    pub fn habilidade(&self, cc: &Concurso, assunto: &str, t: i64) -> Hab {
        let chaves = cc.chaves(assunto);
        let tot: f64 = chaves.iter().map(|k| k.peso).sum::<f64>().max(1e-12);
        let g = self.g.em(t, param::QG, param::V0, 0.0);
        let (mut dm, mut dv, mut am, mut av) = (0.0, 0.0, 0.0, 0.0);
        for k in &chaves {
            let w = k.peso / tot;
            let h = self.habilidade_no(&k.disc, &k.no, t);
            dm += w * h.d.0;
            dv += w * h.d.1;
            am += w * h.a.0;
            av += w * h.a.1;
        }
        Hab { m: g.0 + dm + am, v: g.1 + dv + av, g, d: (dm, dv), a: (am, av) }
    }

    /// Chance de acertar um item médio do banco deste assunto (integrada na incerteza).
    pub fn dominio(&self, cc: &Concurso, assunto: &str, t: i64) -> Dominio {
        let c = cc.ass.get(assunto).map_or(0.2, |a| a.c);
        let h = self.habilidade(cc, assunto, t);
        let (mu, sd) = cc.banco_de(assunto);
        Dominio {
            p: p_int(h.m, h.v, mu, sd * sd, c),
            saber: p_int(h.m, h.v, mu, sd * sd, 0.0),
            m: h.m,
            sd: h.v.sqrt(),
        }
    }

    /// θ equivalente na prova: a habilidade uniforme que daria a mesma nota esperada no
    /// edital inteiro, com o peso de cada assunto.
    pub fn theta_prova(&self, cc: &Concurso, t: i64) -> ThetaProva {
        let vagas = cc.vagas();
        if vagas.is_empty() {
            return ThetaProva { theta: self.g.m, sd: self.g.v.sqrt(), esperado: 0.0 };
        }
        let peso_tot: f64 = vagas.iter().map(|x| x.w).sum::<f64>().max(1e-12);
        let mut e = 0.0;
        let mut w_d: HashMap<String, f64> = HashMap::new();
        let mut w_a: HashMap<String, f64> = HashMap::new();
        let mut v = self.g.em(t, param::QG, param::V0, 0.0).1;
        for x in &vagas {
            let h = self.habilidade(cc, &x.a, t);
            let mu = cc.banco_de(&x.a).0;
            e += x.w * p_int(h.m, h.v, mu, 0.0, x.c);
            for k in cc.chaves(&x.a) {
                *w_d.entry(k.disc.clone()).or_default() += x.w / peso_tot;
                *w_a.entry(k.no.clone()).or_default() += x.w / peso_tot;
            }
        }
        e /= peso_tot;
        let (mut lo, mut hi) = (-8.0, 8.0);
        for _ in 0..50 {
            let th = (lo + hi) / 2.0;
            let mut s = 0.0;
            for x in &vagas {
                let mu = cc.banco_de(&x.a).0;
                s += x.w * (x.c + (1.0 - x.c) * sig(th - mu));
            }
            if s / peso_tot < e {
                lo = th;
            } else {
                hi = th;
            }
        }
        // Variância da média ponderada de componentes independentes.
        for (dk, w) in &w_d {
            let dv = self.d.get(dk).map_or(param::VD, |c| c.em(t, param::QD, param::VD, param::MEIA_VIDA).1);
            v += w * w * dv;
        }
        for (ak, w) in &w_a {
            let av = self.a.get(ak).map_or(param::VA, |c| c.em(t, param::QA, param::VA, param::MEIA_VIDA).1);
            v += w * w * av;
        }
        ThetaProva { theta: (lo + hi) / 2.0, sd: v.sqrt(), esperado: e }
    }
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Dominio {
    /// Chance de acertar uma questão média do banco (com o acaso do formato).
    pub p: f64,
    /// Chance de SABER (sem o acaso).
    pub saber: f64,
    pub m: f64,
    pub sd: f64,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct ThetaProva {
    pub theta: f64,
    pub sd: f64,
    /// Fração esperada de acerto na prova.
    pub esperado: f64,
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::num::Rng;

    fn ev(t: i64, no: &str, y: Option<f64>, b: f64) -> Evento {
        Evento { t, disc: "lp".into(), no: no.into(), y, cz: None, c: 0.2, b, vb: param::VB, w: 1.0 }
    }

    #[test]
    fn acerto_sobe_erro_desce() {
        let mut m = Modelo::novo();
        m.observar(&ev(0, "crase", Some(1.0), 0.0));
        let h1 = m.habilidade_no("lp", "crase", 0).m;
        assert!(h1 > 0.0);
        let mut m2 = Modelo::novo();
        m2.observar(&ev(0, "crase", Some(0.0), 0.0));
        assert!(m2.habilidade_no("lp", "crase", 0).m < 0.0);
    }

    #[test]
    fn acerto_no_chute_vale_menos() {
        let mut a = Modelo::novo();
        let mut e = ev(0, "x", Some(1.0), 0.0);
        e.cz = Some(0);
        a.observar(&e);
        let mut b = Modelo::novo();
        e.cz = Some(2);
        b.observar(&e);
        assert!(a.habilidade_no("lp", "x", 0).m < b.habilidade_no("lp", "x", 0).m);
    }

    #[test]
    fn esquecimento_aumenta_incerteza() {
        let mut m = Modelo::novo();
        for i in 0..20 {
            m.observar(&ev(i * 1000, "x", Some(1.0), 0.0));
        }
        let agora = m.habilidade_no("lp", "x", 20_000).v;
        let depois = m.habilidade_no("lp", "x", 20_000 + (90.0 * DIA_MS) as i64).v;
        assert!(depois > agora);
    }

    /// Recuperação de parâmetros: 300 alunos sintéticos com habilidade conhecida.
    #[test]
    fn recupera_habilidade_de_alunos_sinteticos() {
        let mut r = Rng::new(11);
        let n_alunos = 300;
        let (mut sx, mut sy, mut sxx, mut syy, mut sxy) = (0.0, 0.0, 0.0, 0.0, 0.0);
        let mut cobertos = 0;
        for _ in 0..n_alunos {
            let theta = r.n();
            let mut m = Modelo::novo();
            for i in 0..360 {
                let b = r.n() * 0.8;
                let p = 0.2 + 0.8 * sig(theta - b);
                let y = if r.u() < p { 1.0 } else { 0.0 };
                let no = format!("n{}", i % 6);
                let t = (i as f64 * DIA_MS / 6.0) as i64;
                m.observar(&Evento { t, disc: "d".into(), no, y: Some(y), cz: None, c: 0.2, b, vb: 0.0, w: 1.0 });
            }
            let tfim = (360.0 * DIA_MS / 6.0) as i64;
            // média dos nós
            let mut est = 0.0;
            let mut var = 0.0;
            for k in 0..6 {
                let h = m.habilidade_no("d", &format!("n{k}"), tfim);
                est += h.m / 6.0;
                var += h.v / 6.0;
            }
            if (est - theta).abs() <= var.sqrt() * 1.0 + 0.15 {
                cobertos += 1;
            }
            sx += theta;
            sy += est;
            sxx += theta * theta;
            syy += est * est;
            sxy += theta * est;
        }
        let n = n_alunos as f64;
        let cov = sxy / n - sx / n * sy / n;
        let corr = cov / ((sxx / n - (sx / n).powi(2)).sqrt() * (syy / n - (sy / n).powi(2)).sqrt());
        assert!(corr > 0.93, "correlação {corr}");
        assert!(cobertos as f64 / n > 0.6, "cobertura {}", cobertos as f64 / n);
    }

    /// D-027: quem melhora (ou piora) de verdade é acompanhado em dias, não em semanas;
    /// quem está estável não fica mais nervoso.
    #[test]
    fn acompanha_mudanca_de_nivel_sem_ficar_nervoso() {
        let rodar = |antes: f64, depois: f64, semente: u64| -> f64 {
            let mut r = Rng::new(semente);
            let mut m = Modelo::novo();
            for dia in 0..35 {
                let theta = if dia < 30 { antes } else { depois };
                for j in 0..30 {
                    let b = r.n() * 0.8;
                    let y = if r.u() < 0.2 + 0.8 * sig(theta - b) { 1.0 } else { 0.0 };
                    let t = ((dia as f64 + j as f64 / 30.0) * DIA_MS) as i64;
                    m.observar(&Evento { t, disc: "d".into(), no: format!("n{}", j % 6), y: Some(y), cz: None, c: 0.2, b, vb: 0.0, w: 1.0 });
                }
            }
            let tf = (35.0 * DIA_MS) as i64;
            (0..6).map(|k| m.habilidade_no("d", &format!("n{k}"), tf).m).sum::<f64>() / 6.0
        };
        let sobe: f64 = (0..12).map(|s| rodar(-1.5, 1.0, 900 + s)).sum::<f64>() / 12.0;
        let desce: f64 = (0..12).map(|s| rodar(1.0, -1.5, 950 + s)).sum::<f64>() / 12.0;
        assert!(sobe > 0.6, "5 dias depois de subir de −1,5 para 1,0 o modelo diz {sobe}");
        assert!(desce < -1.1, "5 dias depois de cair de 1,0 para −1,5 o modelo diz {desce}");
        let erro: f64 = ((0..12).map(|s| (rodar(0.5, 0.5, 990 + s) - 0.5).powi(2)).sum::<f64>() / 12.0).sqrt();
        assert!(erro < 0.2, "aluno estável: erro {erro}");
    }

    /// EXPERIMENTO (rodar com --ignored --nocapture): aluno que muda de nível de repente.
    #[test]
    #[ignore]
    fn experimento_mudanca_de_nivel() {
        let rodar = |antes: f64, depois: f64, dias_antes: usize, dias_depois: usize, semente: u64| -> Vec<f64> {
            let mut r = Rng::new(semente);
            let mut m = Modelo::novo();
            let por_dia = 30;
            let mut serie = Vec::new();
            let total = dias_antes + dias_depois;
            for dia in 0..total {
                let theta = if dia < dias_antes { antes } else { depois };
                for j in 0..por_dia {
                    let b = r.n() * 0.8;
                    let p = 0.2 + 0.8 * sig(theta - b);
                    let y = if r.u() < p { 1.0 } else { 0.0 };
                    let t = ((dia as f64 + j as f64 / por_dia as f64) * DIA_MS) as i64;
                    m.observar(&Evento { t, disc: "d".into(), no: format!("n{}", j % 6), y: Some(y), cz: None, c: 0.2, b, vb: 0.0, w: 1.0 });
                }
                let tf = ((dia + 1) as f64 * DIA_MS) as i64;
                let est: f64 = (0..6).map(|k| m.habilidade_no("d", &format!("n{k}"), tf).m).sum::<f64>() / 6.0;
                serie.push(est);
            }
            serie
        };
        for (a, b) in [(-1.5, 1.0), (1.0, -1.5), (0.0, 0.8), (0.0, 0.0)] {
            let mut media = vec![0.0; 35];
            for s in 0..40 {
                for (i, x) in rodar(a, b, 30, 5, 100 + s).iter().enumerate() {
                    media[i] += x / 40.0;
                }
            }
            println!("θ {a} -> {b}: dia30 {:.2} dia31 {:.2} dia33 {:.2} dia35 {:.2}", media[29], media[30], media[32], media[34]);
        }
        // ruído do aluno estável: desvio do estimado em torno do verdadeiro (dias 20–35)
        let mut ss = 0.0;
        let mut n = 0.0;
        for s in 0..40 {
            for x in &rodar(0.5, 0.5, 30, 5, 500 + s)[19..] {
                ss += (x - 0.5).powi(2);
                n += 1.0;
            }
        }
        println!("estável θ 0.5: erro quadrático médio {:.3}", (ss / n).sqrt());
    }

    #[test]
    fn prequencial_registra() {
        let mut m = Modelo::novo();
        for i in 0..10 {
            m.observar(&ev(i, "x", Some((i % 2) as f64), 0.0));
        }
        assert_eq!(m.preq.n, 10);
        assert!(m.preq.brier > 0.0);
    }
}
