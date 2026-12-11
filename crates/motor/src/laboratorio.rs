//! 10. LABORATÓRIO — atletas sintéticos para testar políticas de estudo (D-049).
//!
//! Medir se um jeito de escolher questões é melhor exige saber a VERDADE (quanto o atleta sabe
//! e quanto aprendeu), e isso só existe numa simulação. O laboratório cria atletas com
//! habilidade verdadeira por assunto, deixa cada política estudar exatamente o mesmo tempo,
//! com o mesmo modelo de medida do programa (TRI + Kalman, vendo só acertos e erros), e no fim
//! mede a nota VERDADEIRA esperada na prova. Mesmo atleta (mesma semente) em todas as políticas:
//! a comparação é pareada.
//!
//! A verdade usa um modelo de aprendizagem DIFERENTE do que o tutor supõe (para a conta não se
//! confirmar sozinha):
//! * cada prática com correção leva o assunto uma fração `taxa` (variável por assunto, lognormal)
//!   do caminho até um teto (curva exponencial, não a lei de potência do tutor);
//! * prática em bloco rende menos (`massado`, constante de 4 h; o tutor supõe 6 h);
//! * parte do ganho transfere para os outros assuntos da disciplina;
//! * o ganho se esquece com meia-vida em dias;
//! * a dificuldade que o modelo vê de cada questão tem erro (σ 0,35 logit), como na vida real.
//!
//! Políticas comparadas: `aleatoria` (assunto sorteado), `edital` (sorteio pelo peso na prova,
//! como a ranqueada), `fraqueza` (sempre o assunto de menor domínio estimado: o "estude seus
//! pontos fracos" dos cursinhos), `antiga` (a ordem de estudo até a 0.7: derivada da nota
//! esperada com retorno de 0,7 por questão do mesmo assunto no dia) e `tutor` (D-049).
//!
//! `summa laboratorio` roda os cenários e imprime a tabela; o teste `tutor_vence_no_laboratorio`
//! trava a regressão.

use crate::estudo::ganho_marginal;
use crate::medida::{p_int, Evento, Modelo};
use crate::num::{sig, Rng, DIA_MS};
use crate::spec::{Chave, Concurso, Spec};
use crate::tutor::{self, Contexto};
use serde::Serialize;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Politica {
    Aleatoria,
    Edital,
    Fraqueza,
    Antiga,
    Tutor,
    /// Teto de referência: sabe a habilidade e a aprendizagem VERDADEIRAS e escolhe o maior
    /// ganho imediato de nota por minuto (não existe na vida real).
    Oraculo,
}

impl Politica {
    pub const TODAS: [Politica; 6] = [Politica::Aleatoria, Politica::Edital, Politica::Fraqueza, Politica::Antiga, Politica::Tutor, Politica::Oraculo];
    pub fn nome(&self) -> &'static str {
        match self {
            Politica::Aleatoria => "aleatória",
            Politica::Edital => "edital (como a ranqueada)",
            Politica::Fraqueza => "pontos fracos",
            Politica::Antiga => "ordem antiga (0.7)",
            Politica::Tutor => "tutor (1.0)",
            Politica::Oraculo => "oráculo (sabe a verdade)",
        }
    }
}

/// Um cenário: o atleta verdadeiro e o tempo de estudo.
#[derive(Clone, Debug, Serialize)]
pub struct Cenario {
    pub nome: String,
    pub dias: usize,
    /// Minutos de questões por dia.
    pub min_dia: f64,
    pub alunos: usize,
    pub semente: u64,
    /// VERDADE: fração do caminho até o teto que cada prática percorre (média).
    pub taxa: f64,
    /// VERDADE: ganho máximo possível por assunto (logits).
    pub teto: f64,
    /// VERDADE: fração do ganho que passa para os outros assuntos da disciplina.
    pub transferencia: f64,
    /// VERDADE: perda da prática em bloco (0 = espaçar não importa).
    pub massado: f64,
    /// VERDADE: meia-vida do ganho (dias).
    pub meia_vida: f64,
    /// SUPOSIÇÃO do tutor: γ.
    pub gama_tutor: f64,
    pub bonus_tutor: f64,
    pub curva_tutor: tutor::Curva,
}

impl Cenario {
    pub fn base() -> Self {
        Cenario {
            nome: "base: 30 dias, 90 min/dia".into(),
            dias: 30,
            min_dia: 90.0,
            alunos: 40,
            semente: 2026,
            taxa: 0.035,
            teto: 2.5,
            transferencia: 0.2,
            massado: 0.5,
            meia_vida: 120.0,
            gama_tutor: tutor::param::GAMA,
            bonus_tutor: tutor::param::BONUS_INCERTEZA,
            curva_tutor: tutor::CURVA_PADRAO,
        }
    }
}

/// Cenários do `summa laboratorio` (robustez: a política tem de ganhar em todos).
pub fn cenarios_padrao() -> Vec<Cenario> {
    let b = Cenario::base();
    vec![
        b.clone(),
        Cenario { nome: "semana da prova: 7 dias".into(), dias: 7, ..b.clone() },
        Cenario { nome: "longo: 90 dias, 60 min/dia".into(), dias: 90, min_dia: 60.0, alunos: 20, ..b.clone() },
        Cenario { nome: "aprende devagar (taxa 0,015)".into(), taxa: 0.015, ..b.clone() },
        Cenario { nome: "aprende rápido (taxa 0,08)".into(), taxa: 0.08, ..b.clone() },
        Cenario { nome: "espaçar não importa".into(), massado: 0.0, ..b.clone() },
        Cenario { nome: "sem transferência".into(), transferencia: 0.0, ..b.clone() },
        Cenario { nome: "tutor com γ errado (0,15)".into(), gama_tutor: 0.15, ..b.clone() },
        Cenario { nome: "tutor com γ errado (0,8)".into(), gama_tutor: 0.8, ..b.clone() },
        Cenario { nome: "tutor com a curva de potência".into(), curva_tutor: tutor::Curva::Potencia, ..b },
    ]
}

#[derive(Clone, Debug, Serialize)]
pub struct Resultado {
    pub politica: &'static str,
    /// Nota verdadeira esperada (questões certas em 60) antes e depois.
    pub inicial: f64,
    pub final_: f64,
    pub ganho: f64,
    /// Diferença pareada para o tutor (positivo = o tutor ganhou) e o erro padrão dela.
    pub tutor_menos_esta: f64,
    pub ep: f64,
}

/// A prova sintética: 60 questões, 4 disciplinas com tempos diferentes, 23 assuntos de pesos
/// desiguais, dificuldade do banco variando por assunto.
pub fn concurso_sintetico() -> (Concurso, HashMap<String, f64>) {
    let discs: [(&str, f64, &[f64]); 4] = [
        ("port", 1.5, &[4.0, 3.0, 3.0, 2.0, 2.0, 1.0]),
        ("mat", 4.0, &[3.0, 3.0, 2.0, 1.0, 1.0]),
        ("info", 1.5, &[3.0, 2.0, 2.0, 2.0, 1.0]),
        ("esp", 2.5, &[6.0, 5.0, 4.0, 4.0, 3.0, 2.0, 1.0]),
    ];
    let mut js = String::from(r#"{"id":"lab","nome":"Prova sintética","classificacao":{"corte":0.6,"corte_sd":0.03},"disciplinas":["#);
    for (i, (d, _, qs)) in discs.iter().enumerate() {
        if i > 0 {
            js.push(',');
        }
        let n: f64 = qs.iter().sum();
        js.push_str(&format!(r#"{{"id":"{d}","nome":"{d}","questoes":{n},"assuntos":["#));
        for (j, q) in qs.iter().enumerate() {
            if j > 0 {
                js.push(',');
            }
            js.push_str(&format!(r#"{{"id":"{d}{j}","nome":"{d} {j}","questoes":{q}}}"#));
        }
        js.push_str("]}");
    }
    js.push_str("]}");
    let spec: Spec = serde_json::from_str(&js).expect("spec sintética");
    let mut cc = Concurso::novo(spec);
    let mut r = Rng::new(77);
    let mut min_q = HashMap::new();
    for (d, mq, qs) in discs {
        min_q.insert(d.to_string(), mq);
        for j in 0..qs.len() {
            let a = format!("{d}{j}");
            cc.mapa.insert(a.clone(), vec![Chave { disc: d.into(), no: a.clone(), peso: 1.0 }]);
            cc.banco.insert(a, (-0.8 + 1.6 * r.u(), 0.6));
        }
    }
    (cc, min_q)
}

struct Verdade {
    theta0: HashMap<String, f64>,
    taxa: HashMap<String, f64>,
    ganho: HashMap<String, f64>,
    ultima: HashMap<String, i64>,
}

/// Nota verdadeira esperada (questões certas) com a habilidade verdadeira.
fn nota_verdadeira(cc: &Concurso, v: &Verdade) -> f64 {
    cc.vagas()
        .iter()
        .map(|x| {
            let (mu, sd) = cc.banco_de(&x.a);
            x.w * p_int(v.theta0[&x.a] + v.ganho[&x.a], 0.0, mu, sd * sd, x.c)
        })
        .sum()
}

/// Um atleta estudando com uma política. Devolve (nota inicial, nota final) verdadeiras.
pub fn rodar_aluno(c: &Cenario, pol: Politica, aluno: u64, cc: &Concurso, min_q: &HashMap<String, f64>) -> (f64, f64) {
    let mut rv = Rng::new(c.semente.wrapping_mul(1_000_003) ^ aluno);
    let assuntos: Vec<(String, String, f64, f64)> = {
        let mut v: Vec<(String, String, f64, f64)> = Vec::new();
        for x in cc.vagas() {
            if !v.iter().any(|y| y.0 == x.a) {
                v.push((x.a.clone(), cc.disc[x.d].id.clone(), x.w, x.c));
            }
        }
        v
    };
    // verdade do atleta
    let g = -0.3 + 0.5 * rv.n();
    let mut dd: HashMap<String, f64> = HashMap::new();
    for d in &cc.disc {
        dd.insert(d.id.clone(), 0.5 * rv.n());
    }
    let mut v = Verdade { theta0: HashMap::new(), taxa: HashMap::new(), ganho: HashMap::new(), ultima: HashMap::new() };
    for (a, d, _, _) in &assuntos {
        v.theta0.insert(a.clone(), g + dd[d] + 0.7 * rv.n());
        v.taxa.insert(a.clone(), c.taxa * (0.5 * rv.n()).exp());
        v.ganho.insert(a.clone(), 0.0);
    }
    let inicial = nota_verdadeira(cc, &v);
    // o estudo (respostas sorteadas num fluxo próprio, igual para todas as políticas no início)
    let mut ry = Rng::new(c.semente ^ aluno.wrapping_mul(0x9E37_79B9));
    let mut rp = Rng::new(c.semente ^ aluno ^ 0xBADC0DE);
    let mut m = Modelo::novo();
    let mut ctx = Contexto::novo(0, c.dias as f64);
    ctx.gama = c.gama_tutor;
    ctx.bonus_incerteza = c.bonus_tutor;
    ctx.curva = c.curva_tutor;
    ctx.min_q = min_q.clone();
    let media_min: f64 = assuntos.iter().map(|x| min_q[&x.1] * x.2).sum::<f64>() / assuntos.iter().map(|x| x.2).sum::<f64>();
    ctx.q_dia = c.min_dia / media_min;
    let peso_total: f64 = assuntos.iter().map(|x| x.2).sum();
    for dia in 0..c.dias {
        // esquecimento do dia
        let f = 0.5f64.powf(1.0 / c.meia_vida);
        for gv in v.ganho.values_mut() {
            *gv *= f;
        }
        let mut t = (dia as f64 * DIA_MS) as i64 + 8 * 3_600_000;
        let mut resta = c.min_dia;
        let mut hoje: HashMap<String, i32> = HashMap::new();
        loop {
            ctx.t = t;
            ctx.dias = (c.dias as f64 - dia as f64 - (t as f64 / DIA_MS).fract()).max(0.1);
            let a = match pol {
                Politica::Aleatoria => assuntos[(rp.u() * assuntos.len() as f64) as usize % assuntos.len()].0.clone(),
                Politica::Edital => {
                    let u = rp.u() * peso_total;
                    let mut acc = 0.0;
                    let mut esc = assuntos.last().unwrap().0.clone();
                    for x in &assuntos {
                        acc += x.2;
                        if u <= acc {
                            esc = x.0.clone();
                            break;
                        }
                    }
                    esc
                }
                Politica::Fraqueza => assuntos
                    .iter()
                    .map(|x| (m.dominio(cc, &x.0, t).p, &x.0))
                    .min_by(|p, q| p.0.partial_cmp(&q.0).unwrap())
                    .unwrap()
                    .1
                    .clone(),
                Politica::Antiga => {
                    let gm = ganho_marginal(&m, cc, t);
                    let gmax = gm.values().copied().fold(0.0, f64::max).max(1e-12);
                    assuntos
                        .iter()
                        .map(|x| ((0.05 + 0.95 * gm.get(&x.0).copied().unwrap_or(0.0) / gmax) * 0.7f64.powi(*hoje.get(&x.0).unwrap_or(&0)), &x.0))
                        .max_by(|p, q| p.0.partial_cmp(&q.0).unwrap())
                        .unwrap()
                        .1
                        .clone()
                }
                Politica::Tutor => tutor::indices(&m, cc, &ctx)[0].a.clone(),
                Politica::Oraculo => {
                    // ganho verdadeiro imediato por minuto (com transferência e espaçamento)
                    let mut melhor = (f64::MIN, String::new());
                    for (a, d, w, cq) in &assuntos {
                        let horas = v.ultima.get(a).map_or(1e9, |&u| (t - u) as f64 / 3_600_000.0);
                        let esp = 1.0 - c.massado * (-horas / 4.0).exp();
                        let dg = v.taxa[a] * (c.teto - v.ganho[a]).max(0.0) * esp;
                        let (mu, sd) = cc.banco_de(a);
                        let pv = |x: &str, extra: f64| {
                            let (mu2, sd2) = cc.banco_de(x);
                            let _ = (mu, sd);
                            p_int(v.theta0[x] + v.ganho[x] + extra, 0.0, mu2, sd2 * sd2, *cq)
                        };
                        let mut ganho = w * (pv(a, dg) - pv(a, 0.0));
                        let irmaos: Vec<&(String, String, f64, f64)> = assuntos.iter().filter(|x| &x.1 == d && &x.0 != a).collect();
                        let k = irmaos.len().max(1) as f64;
                        for x in irmaos {
                            ganho += x.2 * (pv(&x.0, c.transferencia * dg / k) - pv(&x.0, 0.0));
                        }
                        let g = ganho / min_q[d];
                        if g > melhor.0 {
                            melhor = (g, a.clone());
                        }
                    }
                    melhor.1
                }
            };
            let (_, d, _, cq) = assuntos.iter().find(|x| x.0 == a).unwrap().clone();
            let custo = min_q[&d];
            if custo > resta {
                break;
            }
            resta -= custo;
            // a questão: dificuldade verdadeira sorteada do banco; o modelo a vê com erro
            let (mu, sd) = cc.banco_de(&a);
            let b = mu + sd * ry.n();
            let theta = v.theta0[&a] + v.ganho[&a];
            let y = if ry.u() < cq + (1.0 - cq) * sig(theta - b) { 1.0 } else { 0.0 };
            let b_visto = b + 0.35 * ry.n();
            m.observar(&Evento { t, disc: d.clone(), no: a.clone(), y: Some(y), cz: None, c: cq, b: b_visto, vb: 0.35, w: 1.0, foco: false });
            // aprendizagem verdadeira (com correção: aprende acertando ou errando)
            let horas = v.ultima.get(&a).map_or(1e9, |&u| (t - u) as f64 / 3_600_000.0);
            let esp = 1.0 - c.massado * (-horas / 4.0).exp();
            let ganho = v.taxa[&a] * (c.teto - v.ganho[&a]).max(0.0) * esp;
            *v.ganho.get_mut(&a).unwrap() += ganho;
            if c.transferencia > 0.0 {
                let irmaos: Vec<String> = assuntos.iter().filter(|x| x.1 == d && x.0 != a).map(|x| x.0.clone()).collect();
                let k = irmaos.len().max(1) as f64;
                for i in irmaos {
                    let gi = v.ganho.get_mut(&i).unwrap();
                    *gi = (*gi + c.transferencia * ganho / k).min(c.teto);
                }
            }
            v.ultima.insert(a.clone(), t);
            ctx.praticar(&a, t, 1.0);
            *hoje.entry(a).or_default() += 1;
            t += (custo * 60_000.0) as i64;
        }
    }
    (inicial, nota_verdadeira(cc, &v))
}

/// Roda todas as políticas no cenário (mesmos atletas) e compara com o tutor.
pub fn comparar(c: &Cenario) -> Vec<Resultado> {
    let (cc, min_q) = concurso_sintetico();
    let mut finais: HashMap<&'static str, Vec<f64>> = HashMap::new();
    let mut iniciais: Vec<f64> = Vec::new();
    for pol in Politica::TODAS {
        let mut v = Vec::with_capacity(c.alunos);
        for aluno in 0..c.alunos as u64 {
            let (ini, fim) = rodar_aluno(c, pol, aluno, &cc, &min_q);
            if pol == Politica::Tutor {
                iniciais.push(ini);
            }
            v.push(fim);
        }
        finais.insert(pol.nome(), v);
    }
    let n = c.alunos as f64;
    let ini = iniciais.iter().sum::<f64>() / n;
    let tut = finais[Politica::Tutor.nome()].clone();
    Politica::TODAS
        .iter()
        .map(|pol| {
            let f = &finais[pol.nome()];
            let media = f.iter().sum::<f64>() / n;
            let difs: Vec<f64> = tut.iter().zip(f).map(|(a, b)| a - b).collect();
            let md = difs.iter().sum::<f64>() / n;
            let var = difs.iter().map(|d| (d - md).powi(2)).sum::<f64>() / (n - 1.0).max(1.0);
            Resultado { politica: pol.nome(), inicial: ini, final_: media, ganho: media - ini, tutor_menos_esta: md, ep: (var / n).sqrt() }
        })
        .collect()
}

#[cfg(test)]
mod testes {
    use super::*;

    fn achar<'a>(r: &'a [Resultado], p: Politica) -> &'a Resultado {
        r.iter().find(|x| x.politica == p.nome()).unwrap()
    }

    /// O tutor tem de estudar melhor que as alternativas, com folga estatística (pareada).
    #[test]
    fn tutor_vence_no_laboratorio() {
        let c = Cenario { dias: 20, min_dia: 60.0, alunos: 24, ..Cenario::base() };
        let r = comparar(&c);
        let tutor = achar(&r, Politica::Tutor);
        assert!(tutor.ganho > 0.0);
        for p in [Politica::Aleatoria, Politica::Edital, Politica::Fraqueza] {
            let x = achar(&r, p);
            assert!(x.tutor_menos_esta > 2.0 * x.ep, "{}: tutor − esta = {:.2} ± {:.2}", x.politica, x.tutor_menos_esta, x.ep);
        }
        let antiga = achar(&r, Politica::Antiga);
        assert!(antiga.tutor_menos_esta > 0.0, "ordem antiga: tutor − esta = {:.2} ± {:.2}", antiga.tutor_menos_esta, antiga.ep);
    }

    /// EXPERIMENTO (rodar com --ignored --nocapture): todos os cenários.
    #[test]
    #[ignore]
    fn experimento_laboratorio() {
        for c in cenarios_padrao() {
            println!("\n== {} ==", c.nome);
            for x in comparar(&c) {
                println!("{:26} inicial {:5.2}  final {:5.2}  ganho {:+5.2}  tutor−esta {:+5.2} ± {:.2}", x.politica, x.inicial, x.final_, x.ganho, x.tutor_menos_esta, x.ep);
            }
        }
    }
}
