//! Esquema do banco SQLite (`summa.db` na pasta do atleta).
//!
//! Regras que não se quebram:
//! 1. Migração **só por acréscimo** (tabela ou coluna nova; nunca apagar ou renomear).
//! 2. Id de questão nunca muda depois de importado (é a chave das respostas).
//! 3. Questão não se apaga: marca-se `anulada`, `desatualizada` ou `suspensa`.

use anyhow::Result;
use rusqlite::Connection;

/// Cada item é uma migração; o índice + 1 é a versão (`PRAGMA user_version`).
const MIGRACOES: &[&str] = &[
    // v1 — base
    r#"
    CREATE TABLE meta (chave TEXT PRIMARY KEY, valor TEXT);

    CREATE TABLE usuarios (
        id INTEGER PRIMARY KEY,
        nome TEXT NOT NULL,
        cor TEXT,
        criado INTEGER NOT NULL,
        concurso_ativo TEXT,
        config TEXT NOT NULL DEFAULT '{}'
    );

    CREATE TABLE concursos (
        id TEXT PRIMARY KEY,
        spec TEXT NOT NULL,
        nome TEXT,
        banca TEXT,
        data_prova TEXT,
        atualizado INTEGER
    );

    CREATE TABLE taxon (
        id TEXT PRIMARY KEY,
        pai TEXT,
        nome TEXT NOT NULL,
        nivel INTEGER NOT NULL
    );

    CREATE TABLE textos (
        id TEXT PRIMARY KEY,
        titulo TEXT,
        conteudo TEXT NOT NULL,
        fonte TEXT
    );

    CREATE TABLE questoes (
        id TEXT PRIMARY KEY,
        concurso TEXT,
        disciplina TEXT,
        assunto TEXT,
        taxon TEXT,
        tipo TEXT NOT NULL DEFAULT 'me',
        enunciado TEXT NOT NULL,
        alternativas TEXT,
        correta TEXT,
        comentario TEXT,
        base TEXT,
        texto_id TEXT,
        origem TEXT,
        autor TEXT,
        banca TEXT,
        ano INTEGER,
        orgao TEXT,
        cargo TEXT,
        prova TEXT,
        dificuldade TEXT,
        b0 REAL,
        b REAL,
        b_n INTEGER NOT NULL DEFAULT 0,
        anulada INTEGER NOT NULL DEFAULT 0,
        desatualizada TEXT,
        suspensa INTEGER NOT NULL DEFAULT 0,
        hash TEXT,
        dup_de TEXT,
        pacote TEXT,
        extra TEXT,
        criado INTEGER NOT NULL
    );
    CREATE INDEX questoes_concurso ON questoes(concurso, disciplina, assunto);
    CREATE INDEX questoes_taxon ON questoes(taxon);
    CREATE INDEX questoes_hash ON questoes(hash);

    CREATE TABLE provas (
        id TEXT PRIMARY KEY,
        concurso TEXT,
        titulo TEXT,
        descricao TEXT,
        tipo TEXT NOT NULL DEFAULT 'prova',
        duracao_min REAL,
        ordem INTEGER,
        pacote TEXT,
        extra TEXT
    );
    CREATE TABLE prova_itens (
        prova TEXT NOT NULL,
        numero INTEGER NOT NULL,
        questao TEXT NOT NULL,
        PRIMARY KEY (prova, numero)
    );

    CREATE TABLE sessoes (
        id INTEGER PRIMARY KEY,
        usuario INTEGER NOT NULL,
        modo TEXT NOT NULL,
        concurso TEXT,
        prova TEXT,
        ranqueada INTEGER NOT NULL DEFAULT 0,
        inicio INTEGER NOT NULL,
        fim INTEGER,
        duracao_min REAL,
        estado TEXT NOT NULL DEFAULT 'aberta',
        nota TEXT,
        rating_antes REAL,
        rating_depois REAL,
        desempenho REAL,
        redacao_nota REAL,
        extra TEXT
    );
    CREATE INDEX sessoes_usuario ON sessoes(usuario, inicio);
    CREATE TABLE sessao_itens (
        sessao INTEGER NOT NULL,
        ordem INTEGER NOT NULL,
        questao TEXT NOT NULL,
        PRIMARY KEY (sessao, ordem)
    );

    CREATE TABLE respostas (
        id INTEGER PRIMARY KEY,
        usuario INTEGER NOT NULL,
        sessao INTEGER,
        questao TEXT NOT NULL,
        resposta TEXT,
        y REAL,
        certeza INTEGER,
        causa TEXT,
        ms INTEGER,
        t INTEGER NOT NULL,
        ordem INTEGER,
        ranqueada INTEGER NOT NULL DEFAULT 0,
        primeira INTEGER NOT NULL DEFAULT 0,
        modo TEXT
    );
    CREATE INDEX respostas_usuario ON respostas(usuario, t);
    CREATE INDEX respostas_questao ON respostas(usuario, questao);
    CREATE INDEX respostas_sessao ON respostas(sessao);

    CREATE TABLE correcoes (
        id INTEGER PRIMARY KEY,
        usuario INTEGER NOT NULL,
        resposta INTEGER,
        questao TEXT,
        nota REAL,
        max REAL,
        dados TEXT NOT NULL,
        t INTEGER NOT NULL
    );

    CREATE TABLE historico_rating (
        usuario INTEGER NOT NULL,
        concurso TEXT NOT NULL,
        t INTEGER NOT NULL,
        rating REAL NOT NULL,
        theta REAL,
        sd REAL,
        sessao INTEGER
    );
    CREATE INDEX historico_rating_u ON historico_rating(usuario, concurso, t);

    CREATE TABLE cadernos (
        id INTEGER PRIMARY KEY,
        usuario INTEGER NOT NULL,
        nome TEXT NOT NULL,
        filtro TEXT,
        criado INTEGER NOT NULL
    );
    CREATE TABLE caderno_itens (
        caderno INTEGER NOT NULL,
        questao TEXT NOT NULL,
        ordem INTEGER,
        PRIMARY KEY (caderno, questao)
    );

    CREATE TABLE marcacoes (
        usuario INTEGER NOT NULL,
        questao TEXT NOT NULL,
        tipo TEXT NOT NULL,
        texto TEXT,
        t INTEGER NOT NULL,
        PRIMARY KEY (usuario, questao, tipo)
    );

    CREATE TABLE foco (
        id INTEGER PRIMARY KEY,
        usuario INTEGER NOT NULL,
        tipo TEXT NOT NULL,
        inicio INTEGER NOT NULL,
        minutos REAL NOT NULL
    );

    CREATE TABLE importacoes (
        id INTEGER PRIMARY KEY,
        arquivo TEXT,
        hash TEXT,
        t INTEGER NOT NULL,
        resumo TEXT
    );
    "#,
    // v2 — reportes de questão (gabarito errado, desatualizada, enunciado, classificação)
    r#"
    CREATE TABLE reportes (
        id INTEGER PRIMARY KEY,
        usuario INTEGER NOT NULL,
        questao TEXT NOT NULL,
        motivo TEXT NOT NULL,
        texto TEXT,
        suspendeu INTEGER NOT NULL DEFAULT 0,
        estado TEXT NOT NULL DEFAULT 'aberto',
        t INTEGER NOT NULL
    );
    CREATE INDEX reportes_estado ON reportes(estado, t);
    "#,
    // v3 — índice das aulas (`aulas/*.html`). É só um cache dos metadados que a própria aula
    // traz (bloco `<script id="summa-aula">`); a fonte da verdade é o arquivo. Relido quando
    // o tamanho ou a data de modificação mudam.
    r#"
    CREATE TABLE aulas (
        arquivo TEXT PRIMARY KEY,
        mtime INTEGER NOT NULL,
        tamanho INTEGER NOT NULL,
        titulo TEXT,
        meta TEXT,
        erro TEXT,
        indexado INTEGER NOT NULL
    );
    "#,
    // v4 — partidas descartadas (D-027): o atleta tira do histórico o que não fez a sério
    // (simulado aberto e largado, sessão aberta sem querer). Nada se apaga: a partida fica
    // marcada e sai de todas as contas; dá para restaurar.
    // `respostas_validas` = o que entra nos modelos, revisão e estatísticas.
    // `respostas_vistas` = o que torna a questão "já vista" (rating justo): resposta de verdade
    // numa partida descartada continua vista; em branco de partida descartada, não.
    r#"
    ALTER TABLE sessoes ADD COLUMN descartada INTEGER;
    CREATE VIEW respostas_validas AS
        SELECT r.* FROM respostas r
        WHERE r.sessao IS NULL OR NOT EXISTS (SELECT 1 FROM sessoes s WHERE s.id = r.sessao AND s.descartada IS NOT NULL);
    CREATE VIEW respostas_vistas AS
        SELECT r.* FROM respostas r
        WHERE r.resposta IS NOT NULL OR r.sessao IS NULL
           OR NOT EXISTS (SELECT 1 FROM sessoes s WHERE s.id = r.sessao AND s.descartada IS NOT NULL);
    "#,
];

pub fn migrar(c: &Connection) -> Result<u32> {
    c.pragma_update(None, "journal_mode", "WAL")?;
    c.pragma_update(None, "foreign_keys", "ON")?;
    c.pragma_update(None, "synchronous", "NORMAL")?;
    let v: u32 = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    for (i, sql) in MIGRACOES.iter().enumerate() {
        let alvo = i as u32 + 1;
        if v < alvo {
            c.execute_batch(&format!("BEGIN; {sql}; PRAGMA user_version = {alvo}; COMMIT;"))?;
        }
    }
    Ok(MIGRACOES.len() as u32)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn migracao_v3_acrescenta_aulas_sem_perder_dados() {
        // banco "antigo" (v2) com um reporte gravado
        let c = Connection::open_in_memory().unwrap();
        for (i, sql) in MIGRACOES[..2].iter().enumerate() {
            c.execute_batch(&format!("BEGIN; {sql}; PRAGMA user_version = {}; COMMIT;", i + 1)).unwrap();
        }
        c.execute("INSERT INTO reportes (usuario, questao, motivo, t) VALUES (1, 'q1', 'gabarito', 0)", []).unwrap();
        assert_eq!(migrar(&c).unwrap(), MIGRACOES.len() as u32);
        let v: u32 = c.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert!(v >= 3);
        let n: i64 = c.query_row("SELECT COUNT(*) FROM reportes", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 1, "dados antigos intactos");
        c.execute("INSERT INTO aulas (arquivo, mtime, tamanho, indexado) VALUES ('a.html', 1, 2, 3)", []).unwrap();
        // rodar de novo não refaz nada
        assert_eq!(migrar(&c).unwrap(), MIGRACOES.len() as u32);
    }
}
