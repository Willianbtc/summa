//! 2. RATING RANQUEADO — visual de liga, justiça de xadrez.
//!
//! **Princípio:** o número mede a habilidade real, e nada mais. Não existe MMR escondido,
//! série de promoção, bônus de vitórias seguidas, perda amortecida para "não desanimar"
//! nem qualquer mecânica feita para prender a pessoa. A faixa (Ferro … Summa) é só um
//! nome para um intervalo de rating; os PDL são o rating escrito de outro jeito.
//!
//! * **θ equivalente na prova**: a habilidade uniforme que daria a mesma nota esperada no
//!   edital inteiro (ver `Modelo::theta_prova`).
//! * **Rating exibido = θ − 1 desvio** (limite inferior com ~84% de confiança, como o
//!   TrueSkill da Microsoft): sorte de principiante não sobe ninguém; medida firme sobe.
//! * **Faixas ancoradas em desempenho real**, não em porcentagem de jogadores: Ouro 1000 =
//!   acerta 60% das questões médias de 5 alternativas; Desafiante 2200 = 95%; Summa 2400 =
//!   98% (a nota máxima). Assim um Diamante de hoje vale o mesmo que um Diamante do ano que
//!   vem, e ninguém precisa "derrubar" outra pessoa para subir.
//! * **Só a primeira resposta a cada questão conta para o rating** (como o rating de
//!   problemas do chess.com): rever uma questão já vista mede memória do gabarito, não
//!   habilidade. Revisões e treino alimentam o modelo de conhecimento, não o rating.
//! * **Em classificação** enquanto a incerteza é alta (desvio > 0,42) ou há menos de 30
//!   respostas ranqueadas.
//! * **Inatividade**: a incerteza cresce e o rating conservador cai devagar; Mestre ou acima
//!   exige um simulado completo nos últimos 21 dias (uma prova real é longa; o rating de
//!   elite precisa ter sido medido em condição de prova).

use crate::medida::{Modelo, ThetaProva};
use crate::num::{clamp, logit, sig};
use crate::spec::Concurso;
use serde::Serialize;

/// Acerto em questão média de 5 alternativas que ancora cada faixa (400, 600, …, 2400).
pub const ACERTO_FAIXA: [f64; 11] = [0.28, 0.36, 0.48, 0.60, 0.68, 0.75, 0.82, 0.88, 0.92, 0.95, 0.98];
pub const NOMES_FAIXA: [&str; 11] = [
    "Ferro", "Bronze", "Prata", "Ouro", "Platina", "Esmeralda", "Diamante", "Mestre", "Grão-Mestre", "Desafiante",
    "Summa",
];
/// Faixas com divisões IV a I (50 pontos cada).
const COM_DIVISOES: usize = 7;

pub const PLACEMENT_SD: f64 = 0.42;
pub const MIN_RESPOSTAS_RANQUEADAS: u32 = 30;
pub const FAIXA_ATIVIDADE: f64 = 1800.0;
pub const DIAS_ATIVIDADE: i64 = 21;

fn nos() -> [(f64, f64); 11] {
    let mut out = [(0.0, 0.0); 11];
    for (i, p) in ACERTO_FAIXA.iter().enumerate() {
        out[i] = (logit((p - 0.2) / 0.8), 400.0 + 200.0 * i as f64);
    }
    out
}

/// θ (logits) → rating. Linear por partes entre os nós; abaixo do Ferro, cauda exponencial
/// (contínua, nunca negativa); acima do topo, reta com a última inclinação.
pub fn rating_de_theta(th: f64) -> f64 {
    let n = nos();
    if th <= n[0].0 {
        let k = (n[1].1 - n[0].1) / (n[1].0 - n[0].0);
        return n[0].1 * (k * (th - n[0].0) / n[0].1).exp();
    }
    for i in 1..n.len() {
        if th <= n[i].0 {
            let (x0, y0) = n[i - 1];
            let (x1, y1) = n[i];
            return y0 + (th - x0) * (y1 - y0) / (x1 - x0);
        }
    }
    let l = n.len() - 1;
    n[l].1 + (th - n[l].0) * ((n[l].1 - n[l - 1].1) / (n[l].0 - n[l - 1].0))
}

pub fn theta_de_rating(r: f64) -> f64 {
    let (mut lo, mut hi) = (-12.0, 12.0);
    for _ in 0..80 {
        let m = (lo + hi) / 2.0;
        if rating_de_theta(m) < r {
            lo = m;
        } else {
            hi = m;
        }
    }
    (lo + hi) / 2.0
}

#[derive(Debug, Clone, Serialize)]
pub struct Faixa {
    /// Índice 0 (Ferro) a 10 (Summa).
    pub nivel: usize,
    pub nome: &'static str,
    /// "IV", "III", "II", "I" ou "" (faixas de elite).
    pub divisao: &'static str,
    /// Pontos de liga (0–99) dentro da divisão: o rating escrito de outro jeito.
    pub pdl: u32,
    pub min: f64,
    pub max: Option<f64>,
    /// Rótulo completo, ex.: "Ouro II".
    pub rotulo: String,
}

pub fn faixa_de_rating(r: f64) -> Faixa {
    let r = r.max(0.0);
    let nivel = if r < 600.0 { 0 } else { (((r - 400.0) / 200.0).floor() as usize).min(10) };
    let base = 400.0 + 200.0 * nivel as f64;
    let (divisao, pdl, min, max) = if nivel < COM_DIVISOES {
        let piso = if nivel == 0 { 400.0 } else { base };
        let k = if r < piso { 0 } else { (((r - piso) / 50.0).floor() as usize).min(3) };
        let d = ["IV", "III", "II", "I"][k];
        let ini = piso + 50.0 * k as f64;
        let pdl = clamp(((r - ini) / 50.0 * 100.0).floor(), 0.0, 99.0) as u32;
        (d, pdl, ini, Some(ini + 50.0))
    } else {
        let max = if nivel < 10 { Some(base + 200.0) } else { None };
        let pdl = clamp((r - base).floor(), 0.0, 9999.0) as u32;
        ("", pdl, base, max)
    };
    let nome = NOMES_FAIXA[nivel];
    let rotulo = if divisao.is_empty() { nome.to_string() } else { format!("{nome} {divisao}") };
    Faixa { nivel, nome, divisao, pdl, min, max, rotulo }
}

/// O que cada faixa significa num formato: acerto numa questão média (com o acaso) e
/// chance de saber (sem o acaso).
#[derive(Debug, Clone, Serialize)]
pub struct SignificadoFaixa {
    pub nome: &'static str,
    pub min: f64,
    pub acerto: f64,
    pub saber: f64,
}
pub fn significado_faixas(c: f64) -> Vec<SignificadoFaixa> {
    nos()
        .iter()
        .enumerate()
        .map(|(i, (th, r))| SignificadoFaixa { nome: NOMES_FAIXA[i], min: *r, acerto: c + (1.0 - c) * sig(*th), saber: sig(*th) })
        .collect()
}

#[derive(Debug, Clone, Serialize)]
pub struct Rating {
    /// Rating oficial (conservador): θ − 1 desvio.
    pub r: f64,
    /// Estimativa central (θ), em rating.
    pub central: f64,
    /// Incerteza em pontos de rating (aprox. ±1 desvio).
    pub mais_menos: f64,
    pub theta: f64,
    pub sd: f64,
    pub esperado: f64,
    pub provisorio: bool,
    pub travado: bool,
    pub faixa: Faixa,
    pub respostas: u32,
}

/// Rating ranqueado de um concurso a partir do modelo ranqueado.
/// `ativo` = fez simulado completo nos últimos 21 dias.
pub fn rating(m: &Modelo, cc: &Concurso, ativo: bool, t: i64) -> Rating {
    let ThetaProva { theta, sd, esperado } = m.theta_prova(cc, t);
    rating_de(theta, sd, esperado, m.n, ativo)
}

/// Rating a partir de θ e desvio (serve também para disciplina isolada).
pub fn rating_de(theta: f64, sd: f64, esperado: f64, respostas: u32, ativo: bool) -> Rating {
    let mut r = rating_de_theta(theta - sd).round();
    let travado = !ativo && r >= FAIXA_ATIVIDADE;
    if travado {
        r = FAIXA_ATIVIDADE - 1.0;
    }
    let central = rating_de_theta(theta).round();
    Rating {
        r,
        central,
        mais_menos: (rating_de_theta(theta + sd) - rating_de_theta(theta - sd)).abs() / 2.0,
        theta,
        sd,
        esperado,
        provisorio: sd > PLACEMENT_SD || respostas < MIN_RESPOSTAS_RANQUEADAS,
        travado,
        faixa: faixa_de_rating(r),
        respostas,
    }
}

/// Resposta usada no rating de desempenho de uma partida.
#[derive(Debug, Clone, Copy)]
pub struct RespostaPartida {
    pub y: Option<f64>,
    pub c: f64,
    pub b: f64,
}

/// Rating de desempenho de uma partida (só as respostas dela): máxima verossimilhança
/// com prior fraco N(θ0, 1,5²) — o "performance rating" de um torneio de xadrez.
pub fn desempenho(resps: &[RespostaPartida], th0: f64) -> Option<(f64, f64)> {
    if resps.is_empty() {
        return None;
    }
    let mut th = th0;
    for _ in 0..40 {
        let mut g = -(th - th0) / 2.25;
        let mut h = -1.0 / 2.25;
        for e in resps {
            let c = if e.y.is_none() { 0.0 } else { e.c };
            let y = e.y.unwrap_or(0.0);
            let s = sig(th - e.b);
            let p = c + (1.0 - c) * s;
            let dp = (1.0 - c) * s * (1.0 - s);
            let den = (p * (1.0 - p)).max(1e-9);
            g += (y - p) * dp / den;
            h -= dp * dp / den;
        }
        let passo = clamp(g / -h, -1.0, 1.0);
        th += passo;
        if passo.abs() < 1e-6 {
            break;
        }
    }
    Some((th, rating_de_theta(th).round()))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn nos_sao_respeitados() {
        for (i, p) in ACERTO_FAIXA.iter().enumerate() {
            let th = logit((p - 0.2) / 0.8);
            let r = rating_de_theta(th);
            assert!((r - (400.0 + 200.0 * i as f64)).abs() < 1e-6);
        }
    }

    #[test]
    fn monotono_e_inversivel() {
        let mut ant = -1.0;
        let mut th = -6.0;
        while th < 6.0 {
            let r = rating_de_theta(th);
            assert!(r > ant, "não monótono em {th}");
            assert!(r >= 0.0);
            assert!((theta_de_rating(r) - th).abs() < 1e-6);
            ant = r;
            th += 0.05;
        }
    }

    #[test]
    fn faixas_e_divisoes() {
        assert_eq!(faixa_de_rating(1000.0).rotulo, "Ouro IV");
        assert_eq!(faixa_de_rating(1149.0).rotulo, "Ouro II");
        assert_eq!(faixa_de_rating(1150.0).rotulo, "Ouro I");
        assert_eq!(faixa_de_rating(1125.0).pdl, 50);
        assert_eq!(faixa_de_rating(1850.0).rotulo, "Mestre");
        assert_eq!(faixa_de_rating(2250.0).rotulo, "Desafiante");
        assert_eq!(faixa_de_rating(2500.0).rotulo, "Summa");
        assert_eq!(faixa_de_rating(120.0).rotulo, "Ferro IV");
    }

    #[test]
    fn conservador_e_provisorio() {
        let novo = rating_de(0.0, 1.0, 0.6, 0, true);
        let firme = rating_de(0.0, 0.2, 0.6, 200, true);
        assert!(novo.r < firme.r, "incerteza alta tem de dar rating menor");
        assert!(novo.provisorio && !firme.provisorio);
        let parado = rating_de(4.0, 0.1, 0.95, 500, false);
        assert!(parado.travado && parado.r < FAIXA_ATIVIDADE);
    }

    #[test]
    fn desempenho_perfeito_e_alto() {
        let tudo_certo: Vec<_> = (0..60).map(|_| RespostaPartida { y: Some(1.0), c: 0.2, b: 0.0 }).collect();
        let metade: Vec<_> = (0..60).map(|i| RespostaPartida { y: Some((i % 2) as f64), c: 0.2, b: 0.0 }).collect();
        let a = desempenho(&tudo_certo, 0.0).unwrap();
        let b = desempenho(&metade, 0.0).unwrap();
        assert!(a.1 > b.1 + 400.0);
    }
}
