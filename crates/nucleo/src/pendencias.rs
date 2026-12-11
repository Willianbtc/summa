//! PENDÊNCIAS (D-063): o que você ainda não mostrou que sabe.
//!
//! Questão **errada**, deixada **em branco**, acertada **no chute** ou acertada **com dicas da
//! IA** vira pendência. Ela fica aberta até você acertar a PRÓPRIA questão **com certeza**, num
//! **dia seguinte** ao da última falha e **sem dicas**. Regras, cada uma com o seu porquê:
//! * acerto no chute não prova nada: abre (ou mantém) a pendência;
//! * acerto com dúvida não quita: ainda falta saber (o FSRS já dá a ela um intervalo maior);
//! * no mesmo dia da falha, o acerto pode ser memória do gabarito que você acabou de ver:
//!   só vale num outro dia (depois de uma noite de sono, o teste mede o que ficou);
//! * com dicas da IA antes de responder, a resposta não é só sua: não quita.
//!
//! O FSRS continua decidindo QUANDO rever (errou: no dia seguinte; chutou: ~1 dia). O que muda é
//! QUAL questão volta: a pendência volta como ela mesma, não como irmã (D-044), e na frente das
//! outras revisões, logo depois dos erros com certeza. Quitada, as revisões seguintes do cartão
//! voltam como irmãs inéditas, para provar que a ideia vale em questão nova.

use crate::analise::{fim_do_dia, Resp};
use crate::banco::{Banco, ItemInfo};
use anyhow::Result;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use summa_motor::fsrs::ItemAgenda;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Pendencia {
    pub questao: String,
    /// A última falha: "erro", "branco", "chute" ou "ajuda".
    pub motivo: &'static str,
    /// Primeira falha da pendência aberta (ms).
    pub desde: i64,
    /// Última falha (ms).
    pub ultimo: i64,
    /// Falhas desde que abriu.
    pub falhas: u32,
    /// Acertos que ainda não quitaram (com dúvida, no mesmo dia ou sem marcar a certeza).
    pub quase: u32,
}

/// O que uma resposta fez com a pendência da questão.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Efeito {
    /// A questão não tinha pendência e continua sem.
    Nenhum,
    /// Abriu uma pendência.
    Abriu,
    /// Falhou de novo numa pendência aberta.
    Falhou,
    /// Acertou, mas com dúvida (ou sem marcar a certeza).
    Duvida,
    /// Acertou com certeza, mas no mesmo dia da última falha.
    MesmoDia,
    /// Quitou: acertou com certeza num outro dia, sem dicas.
    Quitou,
}

/// Uma resposta, com o que importa para a pendência.
#[derive(Debug, Clone)]
pub struct Evento<'a> {
    pub questao: &'a str,
    pub t: i64,
    pub y: Option<f64>,
    pub certeza: Option<u8>,
    /// Pediu dicas à IA antes de responder (D-060).
    pub ajuda: bool,
}

/// A resposta é uma falha? Qual?
pub fn falha(y: Option<f64>, certeza: Option<u8>, ajuda: bool) -> Option<&'static str> {
    match y {
        None => Some("branco"),
        Some(v) if v < 0.5 => Some("erro"),
        Some(_) if ajuda => Some("ajuda"),
        Some(_) if certeza == Some(0) => Some("chute"),
        Some(_) => None,
    }
}

/// Aplica uma resposta ao estado das pendências. `dia` identifica o dia local de um instante
/// (dois instantes no mesmo dia dão o mesmo número).
pub fn aplicar(estado: &mut HashMap<String, Pendencia>, e: &Evento, dia: impl Fn(i64) -> i64) -> Efeito {
    if let Some(motivo) = falha(e.y, e.certeza, e.ajuda) {
        return match estado.get_mut(e.questao) {
            Some(p) => {
                p.motivo = motivo;
                p.ultimo = e.t;
                p.falhas += 1;
                Efeito::Falhou
            }
            None => {
                estado.insert(e.questao.to_string(), Pendencia { questao: e.questao.to_string(), motivo, desde: e.t, ultimo: e.t, falhas: 1, quase: 0 });
                Efeito::Abriu
            }
        };
    }
    let Some(p) = estado.get_mut(e.questao) else { return Efeito::Nenhum };
    if e.certeza != Some(2) {
        p.quase += 1;
        return Efeito::Duvida;
    }
    if dia(e.t) <= dia(p.ultimo) {
        p.quase += 1;
        return Efeito::MesmoDia;
    }
    estado.remove(e.questao);
    Efeito::Quitou
}

/// Conta para pendência? Só questão objetiva e válida.
fn conta(it: &ItemInfo) -> bool {
    !it.anulada && (it.tipo == "me" || it.tipo == "ce")
}

fn evento<'a>(r: &'a Resp, itens: &HashMap<String, ItemInfo>, ajudadas: &HashSet<(i64, String)>) -> Option<Evento<'a>> {
    if !itens.get(&r.questao).map_or(false, conta) {
        return None;
    }
    let ajuda = r.modo.as_deref() == Some("ajuda") || r.sessao.map_or(false, |s| ajudadas.contains(&(s, r.questao.clone())));
    Some(Evento { questao: &r.questao, t: r.t, y: r.y, certeza: r.certeza, ajuda })
}

/// As pendências abertas, a partir das respostas válidas em ordem de tempo.
pub fn pendencias_de(resps: &[Resp], itens: &HashMap<String, ItemInfo>, ajudadas: &HashSet<(i64, String)>) -> HashMap<String, Pendencia> {
    let mut est = HashMap::new();
    for r in resps {
        if let Some(e) = evento(r, itens, ajudadas) {
            aplicar(&mut est, &e, fim_do_dia);
        }
    }
    est
}

/// Fila de revisão na ordem do treinador: erros com certeza, depois as pendências, depois o
/// resto (cada grupo na ordem do FSRS: a menor chance de lembrar primeiro).
pub fn priorizar(fila: &mut [ItemAgenda], pend: &HashMap<String, Pendencia>) {
    fila.sort_by_key(|x| (!x.importante, !pend.contains_key(&x.q)));
}

/// Como contar a falha numa frase ("você errou", "acertou no chute"…).
pub fn verbo(motivo: &str) -> &'static str {
    match motivo {
        "branco" => "deixou em branco",
        "chute" => "acertou no chute",
        "ajuda" => "acertou com dicas da IA",
        _ => "errou",
    }
}

/// O que a tela diz depois de uma resposta, conforme o efeito na pendência.
pub fn texto_do_efeito(ef: Efeito, p: Option<&Pendencia>) -> Option<Value> {
    let motivo = p.map(|p| p.motivo).unwrap_or("erro");
    let (efeito, texto) = match ef {
        Efeito::Nenhum => return None,
        Efeito::Abriu => (
            "abriu",
            match motivo {
                "chute" => "Acertou no chute: conta como pendência. Esta questão volta, ela mesma, até você acertar com certeza num outro dia.".to_string(),
                "ajuda" => "Acertou com dicas da IA: vira pendência. Ela volta outro dia para você acertar sozinho, com certeza.".to_string(),
                _ => "Virou pendência: esta questão volta, ela mesma, a partir de amanhã, até você acertar com certeza. Sem tempo de entender agora? Tudo bem: ela fica na lista de pendências (Revisão).".to_string(),
            },
        ),
        Efeito::Falhou => (
            "continua",
            format!(
                "A pendência continua ({} {}). Vale entender o erro antes de ela voltar: \"Engenharia reversa com a IA\".",
                p.map_or(1, |p| p.falhas),
                if p.map_or(1, |p| p.falhas) == 1 { "falha" } else { "falhas" }
            ),
        ),
        Efeito::Duvida => ("continua", "Acertou, mas sem certeza: a pendência continua até você acertar sabendo (com certeza), num outro dia.".to_string()),
        Efeito::MesmoDia => (
            "continua",
            "Acertou com certeza, mas no mesmo dia da última falha: ainda pode ser memória do gabarito. Ela volta outro dia para o teste valer.".to_string(),
        ),
        Efeito::Quitou => (
            "quitou",
            "Pendência quitada: você acertou com certeza, num outro dia. As próximas revisões desta ideia vêm como questões irmãs, para provar que vale em questão nova.".to_string(),
        ),
    };
    Some(json!({"efeito": efeito, "motivo": motivo, "texto": texto}))
}

impl Banco {
    /// (partida, questão) em que o atleta pediu dicas à IA antes de responder (D-060, também
    /// fora da ranqueada: na pendência, D-063).
    pub(crate) fn ajudadas(&self, usuario: i64) -> Result<HashSet<(i64, String)>> {
        let mut st = self.c.prepare("SELECT id, extra FROM sessoes WHERE usuario = ?1 AND extra LIKE '%ajudadas%'")?;
        let linhas = st.query_map([usuario], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
        let mut out = HashSet::new();
        for (sid, e) in linhas {
            if let Ok(v) = serde_json::from_str::<Value>(&e) {
                for q in v["ajudadas"].as_array().into_iter().flatten().filter_map(|x| x.as_str()) {
                    out.insert((sid, q.to_string()));
                }
            }
        }
        Ok(out)
    }

    /// As pendências abertas do atleta.
    pub fn pendencias(&self, usuario: i64) -> Result<HashMap<String, Pendencia>> {
        let itens = self.itens()?;
        let resps = self.respostas_usuario(usuario)?;
        Ok(pendencias_de(&resps, &itens, &self.ajudadas(usuario)?))
    }

    /// O efeito da resposta `rid` na pendência da questão dela (a última resposta do atleta).
    pub(crate) fn efeito_da_resposta(&self, usuario: i64, rid: i64) -> Result<Option<Value>> {
        let itens = self.itens()?;
        let resps = self.respostas_usuario(usuario)?;
        let aj = self.ajudadas(usuario)?;
        let Some(r) = resps.iter().find(|r| r.id == rid) else { return Ok(None) };
        let Some(e) = evento(r, &itens, &aj) else { return Ok(None) };
        let antes: Vec<Resp> = resps.iter().filter(|x| x.questao == r.questao && x.id != rid && x.t <= r.t).cloned().collect();
        let mut est = pendencias_de(&antes, &itens, &aj);
        let ef = aplicar(&mut est, &e, fim_do_dia);
        Ok(texto_do_efeito(ef, est.get(&r.questao)))
    }

    /// A lista de pendências para a tela (Revisão): quando cada uma volta, o assunto e o
    /// começo do enunciado, a que volta primeiro no topo.
    pub fn lista_pendencias(&self, usuario: i64, concurso: Option<&str>) -> Result<Value> {
        let pend = self.pendencias(usuario)?;
        let prova = match concurso {
            Some(c) => {
                let cc = self.concurso(c)?;
                Some(self.horizonte(usuario, &cc)?.prova)
            }
            None => None,
        };
        let ag = self.agenda_revisao(usuario, prova)?;
        let vence: HashMap<&str, i64> = ag.iter().map(|x| (x.q.as_str(), x.vence)).collect();
        let fim_hoje = fim_do_dia(crate::importar::agora());
        let itens = self.itens()?;
        // nomes legíveis: os do concurso da própria questão (a spec dele dá disciplina e assunto)
        let nomes = |it: Option<&crate::banco::ItemInfo>| -> (Option<String>, Option<String>) {
            let Some(it) = it else { return (None, None) };
            let (Some(c), Some(a)) = (it.concurso.as_ref(), it.assunto.as_ref()) else { return (it.disciplina.clone(), it.assunto.clone()) };
            match self.concurso(c).ok().and_then(|cc| cc.ass.get(a).map(|ai| (cc.disc[ai.disc].nome.clone(), ai.nome.clone()))) {
                Some((d, n)) => (Some(d), Some(n)),
                None => (it.disciplina.clone(), it.assunto.clone()),
            }
        };
        let mut lista: Vec<Value> = pend
            .values()
            .map(|p| {
                let it = itens.get(&p.questao);
                let (disc_nome, ass_nome) = nomes(it);
                let enun: String = self.c.query_row("SELECT enunciado FROM questoes WHERE id = ?1", [&p.questao], |r| r.get::<_, String>(0)).unwrap_or_default();
                let trecho: String = enun.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(160).collect();
                let v = vence.get(p.questao.as_str()).copied();
                json!({"questao": p.questao, "motivo": p.motivo, "verbo": verbo(p.motivo), "desde": p.desde, "ultimo": p.ultimo,
                       "falhas": p.falhas, "quase": p.quase, "vence": v, "hoje": v.map_or(false, |v| v <= fim_hoje),
                       "disciplina": disc_nome, "assunto": ass_nome, "trecho": trecho})
            })
            .collect();
        lista.sort_by_key(|x| (x["vence"].as_i64().unwrap_or(i64::MAX), x["questao"].as_str().unwrap_or("").to_string()));
        let conta_motivo = |m: &str| pend.values().filter(|p| p.motivo == m).count();
        Ok(json!({
            "total": pend.len(),
            "hoje": lista.iter().filter(|x| x["hoje"] == true).count(),
            "por_motivo": {"erro": conta_motivo("erro"), "branco": conta_motivo("branco"), "chute": conta_motivo("chute"), "ajuda": conta_motivo("ajuda")},
            "itens": lista,
        }))
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    const DIA: i64 = 86_400_000;
    fn dia(t: i64) -> i64 {
        t.div_euclid(DIA)
    }
    fn ev(t: i64, y: Option<f64>, cz: Option<u8>) -> Evento<'static> {
        Evento { questao: "q", t, y, certeza: cz, ajuda: false }
    }

    #[test]
    fn erro_e_chute_abrem_e_so_acerto_com_certeza_noutro_dia_quita() {
        let mut e = HashMap::new();
        // acerto com certeza sem pendência: nada
        assert_eq!(aplicar(&mut e, &ev(10, Some(1.0), Some(2)), dia), Efeito::Nenhum);
        // erro abre
        assert_eq!(aplicar(&mut e, &ev(20, Some(0.0), Some(1)), dia), Efeito::Abriu);
        assert_eq!(e["q"].motivo, "erro");
        // no mesmo dia, nem com certeza
        assert_eq!(aplicar(&mut e, &ev(30, Some(1.0), Some(2)), dia), Efeito::MesmoDia);
        // no dia seguinte, com dúvida: continua
        assert_eq!(aplicar(&mut e, &ev(DIA + 5, Some(1.0), Some(1)), dia), Efeito::Duvida);
        // no chute: a falha vira "chute" e reinicia a contagem do dia
        assert_eq!(aplicar(&mut e, &ev(2 * DIA + 5, Some(1.0), Some(0)), dia), Efeito::Falhou);
        assert_eq!(e["q"].motivo, "chute");
        assert_eq!(e["q"].falhas, 2);
        assert_eq!(e["q"].quase, 2);
        assert_eq!(aplicar(&mut e, &ev(2 * DIA + 9, Some(1.0), Some(2)), dia), Efeito::MesmoDia);
        // com certeza no dia seguinte ao chute: quita
        assert_eq!(aplicar(&mut e, &ev(3 * DIA + 1, Some(1.0), Some(2)), dia), Efeito::Quitou);
        assert!(e.is_empty());
        // acerto no chute sem pendência abre; em branco também
        assert_eq!(aplicar(&mut e, &ev(4 * DIA, Some(1.0), Some(0)), dia), Efeito::Abriu);
        assert_eq!(falha(None, None, false), Some("branco"));
        // simulado: acerto sem marcar a certeza não quita
        assert_eq!(aplicar(&mut e, &ev(6 * DIA, Some(1.0), None), dia), Efeito::Duvida);
    }

    #[test]
    fn dica_da_ia_antes_de_responder_nao_quita() {
        let mut e = HashMap::new();
        aplicar(&mut e, &ev(0, Some(0.0), Some(1)), dia);
        let com_ajuda = Evento { ajuda: true, ..ev(2 * DIA, Some(1.0), Some(2)) };
        assert_eq!(aplicar(&mut e, &com_ajuda, dia), Efeito::Falhou);
        assert_eq!(e["q"].motivo, "ajuda");
        // e o erro com ajuda continua erro
        assert_eq!(falha(Some(0.0), Some(2), true), Some("erro"));
    }
}
