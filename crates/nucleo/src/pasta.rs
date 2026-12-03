//! A PASTA DO ATLETA: tudo do estudante num lugar só, legível por humanos e pela IA.
//!
//! ```text
//! Summa/                      (padrão: %USERPROFILE%\Summa; escolhida no 1º uso)
//!   summa.db                  banco: usuários, questões, respostas, sessões
//!   CLAUDE.md                 manual para a IA do estudante (Claude Code)
//!   .claude/skills/           habilidades prontas da IA (gerar questões, corrigir, aula…)
//!   entrada/                  a IA (ou você) solta pacotes .json aqui; o Summa importa
//!   entrada/importados/       arquivos já importados
//!   entrada/com-erro/         arquivos recusados + o motivo
//!   saida/                    o Summa escreve aqui o desempenho para a IA ler
//!   concursos/                specs de concursos (o edital como dado)
//!   aulas/                    aulas, animações e simulações feitas pela IA
//!   editais/                  PDFs de editais e provas
//!   midia/                    imagens das questões
//!   backups/                  cópias automáticas do banco
//! ```

use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

/// Arquivos-modelo embutidos no programa (vêm de `modelos/pasta-do-atleta/`).
const MODELOS: &[(&str, &str)] = &[
    ("CLAUDE.md", include_str!("../../../modelos/pasta-do-atleta/CLAUDE.md")),
    ("LEIA-ME.md", include_str!("../../../modelos/pasta-do-atleta/LEIA-ME.md")),
    ("entrada/LEIA-ME.md", include_str!("../../../modelos/pasta-do-atleta/entrada/LEIA-ME.md")),
    (
        ".claude/skills/summa-gerar-questoes/SKILL.md",
        include_str!("../../../modelos/pasta-do-atleta/.claude/skills/summa-gerar-questoes/SKILL.md"),
    ),
    (
        ".claude/skills/summa-corrigir/SKILL.md",
        include_str!("../../../modelos/pasta-do-atleta/.claude/skills/summa-corrigir/SKILL.md"),
    ),
    (
        ".claude/skills/summa-treinador/SKILL.md",
        include_str!("../../../modelos/pasta-do-atleta/.claude/skills/summa-treinador/SKILL.md"),
    ),
    (
        ".claude/skills/summa-aula/SKILL.md",
        include_str!("../../../modelos/pasta-do-atleta/.claude/skills/summa-aula/SKILL.md"),
    ),
    (
        ".claude/skills/summa-novo-concurso/SKILL.md",
        include_str!("../../../modelos/pasta-do-atleta/.claude/skills/summa-novo-concurso/SKILL.md"),
    ),
    (
        ".claude/skills/summa-dificuldade/SKILL.md",
        include_str!("../../../modelos/pasta-do-atleta/.claude/skills/summa-dificuldade/SKILL.md"),
    ),
    (
        ".claude/skills/summa-aula/modelo.html",
        include_str!("../../../modelos/pasta-do-atleta/.claude/skills/summa-aula/modelo.html"),
    ),
    ("FORMATOS.md", include_str!("../../../docs/FORMATOS.md")),
];

const SUBPASTAS: &[&str] = &[
    "entrada",
    "entrada/importados",
    "entrada/com-erro",
    "saida",
    "concursos",
    "aulas",
    "editais",
    "midia",
    "backups",
];

/// Onde fica o arquivo que lembra qual é a pasta do atleta.
pub fn arquivo_config() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Summa").join("config.json")
}

/// Pasta padrão quando nada foi escolhido.
pub fn pasta_padrao() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Summa")
}

/// Pasta do atleta em uso: variável SUMMA_PASTA > config.json > None (primeiro uso).
pub fn pasta_configurada() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("SUMMA_PASTA") {
        return Some(PathBuf::from(p));
    }
    let txt = fs::read_to_string(arquivo_config()).ok()?;
    let v: serde_json::Value = serde_json::from_str(&txt).ok()?;
    v.get("pasta").and_then(|p| p.as_str()).map(PathBuf::from)
}

pub fn lembrar_pasta(p: &Path) -> Result<()> {
    let cfg = arquivo_config();
    if let Some(dir) = cfg.parent() {
        fs::create_dir_all(dir)?;
    }
    let v = serde_json::json!({ "pasta": p.to_string_lossy() });
    fs::write(&cfg, serde_json::to_string_pretty(&v)?)?;
    Ok(())
}

/// Onde o Summa anota o que ele mesmo escreveu (caminho → hash), para saber depois se o
/// estudante mexeu no arquivo.
const MANIFESTO: &str = ".claude/summa-modelos.json";

/// Hash de todas as versões dos modelos já distribuídas antes do manifesto existir (tiradas do
/// histórico do Git). Arquivo igual a uma delas não foi editado: pode receber a versão nova.
const VERSOES_ANTIGAS: &[&str] = &[
    "a2d0fc2c02f7e91f4286a874068170978edeaae520930b3834e784bae4e3cb70",
    "d602794cf3bfffe6c0e4fc2c0651affb17687a35a3b6628c95720f37c7ea978f",
    "74af0a4d4653bb5c7d721a5a23e54cbf4e14a5141f51faa7c67c3d0a33682f15",
    "3ea4037f720e3c52058053565e4fc704112b0d8e9432196a1a5ca2c202b61f17",
    "33dceb18f094d3cf997b32d5dd6f8351e40e8c2a005b4f1c0e31f94dd8a9d08c",
    "d9616d0fa807687bc1c4f11ad81a4c319faa30c2591b566b7bf371162965e057",
    "211244140f77a67636b77be7e20e7d0af9da4bea250fe55e932c2a618943bbcf",
    "5295a2073695218757fb7c5b190bf84211e3cd4f20f91d24f485ccb6cdcbd060",
    "55d47c4fbadc0a56099ffe64895226e96915beb899d4940d5d4234c49797a3e7",
    "cb7edea5fd3cbb1531cb9dcba4bc7e6eb2cf1ebd38f046ea763b07923125a16e",
    "84176c23b87650c44d689d7fc56bab8d4296d7119559646be4ee4a399f9573ba",
    "cbed586097b8617394c1c4f07a736a8e9e9b2a4f929e883899953bf7b46cce45",
    "18183a09eba0d1c99955650ecd81c8613e188bbd67872cf8c278c2e2c0558166",
];

/// Hash do texto com fim de linha normalizado (o Git do Windows pode trocar LF por CRLF).
fn hash_modelo(t: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(t.replace("\r\n", "\n").as_bytes()).iter().map(|x| format!("{x:02x}")).collect()
}

/// Cria (ou completa) a estrutura da pasta e mantém atualizados os arquivos do programa
/// (habilidades da IA, manual, modelo de aula): quem atualiza o Summa recebe as versões novas.
/// Nunca sobrescreve um arquivo que o estudante ou a IA editou: só troca o que ainda é uma
/// versão escrita pelo próprio Summa (manifesto ou histórico). `FORMATOS.md` é sempre do programa.
pub fn preparar(p: &Path) -> Result<()> {
    fs::create_dir_all(p).with_context(|| format!("não consegui criar {}", p.display()))?;
    for s in SUBPASTAS {
        fs::create_dir_all(p.join(s))?;
    }
    let caminho_manifesto = p.join(MANIFESTO);
    let mut manifesto: serde_json::Map<String, serde_json::Value> = fs::read_to_string(&caminho_manifesto)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let antes = manifesto.clone();
    for (rel, conteudo) in MODELOS {
        let destino = p.join(rel);
        if let Some(dir) = destino.parent() {
            fs::create_dir_all(dir)?;
        }
        let novo = hash_modelo(conteudo);
        let escrever = match fs::read_to_string(&destino) {
            Err(_) => !destino.exists(), // ilegível mas existe: não mexe
            Ok(atual) => {
                let h = hash_modelo(&atual);
                if h == novo {
                    false
                } else {
                    rel.ends_with("FORMATOS.md")
                        || manifesto.get(*rel).and_then(|v| v.as_str()) == Some(h.as_str())
                        || VERSOES_ANTIGAS.contains(&h.as_str())
                }
            }
        };
        if escrever {
            fs::write(&destino, conteudo)?;
        }
        if escrever || fs::read_to_string(&destino).map(|t| hash_modelo(&t) == novo).unwrap_or(false) {
            manifesto.insert(rel.to_string(), serde_json::Value::String(novo));
        }
    }
    if manifesto != antes {
        fs::write(&caminho_manifesto, serde_json::to_string_pretty(&manifesto)?)?;
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    fn pasta_temp(nome: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("summa-teste-{nome}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn modelos_se_atualizam_sem_pisar_no_que_o_estudante_editou() {
        let d = pasta_temp("modelos");
        preparar(&d).unwrap();
        let aula = d.join(".claude/skills/summa-aula/SKILL.md");
        let treinador = d.join(".claude/skills/summa-treinador/SKILL.md");
        // versão antiga (escrita pelo Summa) → é trocada pela nova
        fs::write(&aula, "versão velha").unwrap();
        let mut m: serde_json::Value = serde_json::from_str(&fs::read_to_string(d.join(MANIFESTO)).unwrap()).unwrap();
        m[".claude/skills/summa-aula/SKILL.md"] = serde_json::json!(hash_modelo("versão velha"));
        fs::write(d.join(MANIFESTO), m.to_string()).unwrap();
        // editada pelo estudante (hash desconhecido) → fica como está
        fs::write(&treinador, "meu treinador do meu jeito").unwrap();
        preparar(&d).unwrap();
        assert!(fs::read_to_string(&aula).unwrap().contains("Padrão visual"));
        assert_eq!(fs::read_to_string(&treinador).unwrap(), "meu treinador do meu jeito");
        // o modelo de aula novo chega a quem já tinha a pasta
        assert!(d.join(".claude/skills/summa-aula/modelo.html").exists());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn modelo_de_aula_tem_o_mat_atual() {
        // a aula é um arquivo só: o desenhista de fórmulas vai copiado dentro do modelo
        let mat = include_str!("../../../app/ui/js/lib/mat.js").replace("\r\n", "\n").replace("\nexport ", "\n");
        let modelo = include_str!("../../../modelos/pasta-do-atleta/.claude/skills/summa-aula/modelo.html").replace("\r\n", "\n");
        assert!(modelo.contains(mat.trim()), "rode: python -X utf8 ferramentas/sincronizar-mat.py");
    }

    #[test]
    fn modelo_de_aula_tem_o_mol_atual() {
        // o desenhista de moléculas também vai copiado dentro do modelo (num escopo próprio)
        let mol = include_str!("../../../app/ui/js/lib/mol.js").replace("\r\n", "\n").replace("\nexport ", "\n");
        let modelo = include_str!("../../../modelos/pasta-do-atleta/.claude/skills/summa-aula/modelo.html").replace("\r\n", "\n");
        assert!(modelo.contains(mol.trim()), "rode: python -X utf8 ferramentas/sincronizar-mat.py");
    }
}

/// Cópia do banco logo antes de apagar algo de verdade (usuário, partida excluída). Entra no
/// mesmo rodízio dos backups diários (`summa-…`, ficam os 14 mais recentes): o que foi apagado
/// some do app na hora e dos backups depois de alguns dias.
pub fn backup_antes_de_apagar(p: &Path) -> Result<Option<PathBuf>> {
    let db = p.join("summa.db");
    if !db.exists() {
        return Ok(None);
    }
    let dir = p.join("backups");
    fs::create_dir_all(&dir)?;
    let agora = chrono::Local::now();
    let destino = dir.join(format!("summa-{}-antes-de-apagar-{}.db", agora.format("%Y-%m-%d"), agora.format("%H%M%S%3f")));
    let c = rusqlite::Connection::open(&db)?;
    c.execute("VACUUM INTO ?1", [destino.to_string_lossy().to_string()])?;
    Ok(Some(destino))
}

/// Copia o banco para `backups/` (no máximo um por dia; mantém os 14 mais recentes).
pub fn backup_diario(p: &Path) -> Result<Option<PathBuf>> {
    let db = p.join("summa.db");
    if !db.exists() {
        return Ok(None);
    }
    let dir = p.join("backups");
    fs::create_dir_all(&dir)?;
    let hoje = chrono::Local::now().format("%Y-%m-%d").to_string();
    let destino = dir.join(format!("summa-{hoje}.db"));
    if destino.exists() {
        return Ok(None);
    }
    // VACUUM INTO gera uma cópia consistente mesmo com o banco aberto.
    let c = rusqlite::Connection::open(&db)?;
    c.execute("VACUUM INTO ?1", [destino.to_string_lossy().to_string()])?;
    let mut todos: Vec<_> = fs::read_dir(&dir)?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|x| x.file_name().map_or(false, |n| n.to_string_lossy().starts_with("summa-")))
        .collect();
    todos.sort();
    while todos.len() > 14 {
        let _ = fs::remove_file(todos.remove(0));
    }
    Ok(Some(destino))
}
