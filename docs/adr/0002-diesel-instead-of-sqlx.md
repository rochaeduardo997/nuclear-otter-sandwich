# 0002. Trocar sqlx por Diesel no repositório SQL de Project

## Status

Accepted

## Context

A ADR 0001 adotou sqlx async com schema normalizado, API granular e switch SQLite/Postgres via `DATABASE_URL`. A organização em `infra/<orm>/{db,entities,repositories}` já estava definida.

Optamos por migrar a implementação de persistência para **Diesel**, mantendo o mesmo contrato de domínio (`IProjectRepository` async), o mesmo schema e o mesmo critério de ambiente (SQLite nos testes, Postgres em produção).

## Decision

- Substituir sqlx por **Diesel 2** com `#[derive(MultiConnection)]` (`Postgresql` + `Sqlite`) para um único caminho de query DSL.
- Manter a pasta `src/infra/diesel/` no mesmo formato: `db.rs`, `schema.rs`, `entities/<domain>/`, `repositories/<domain>.rs`.
- Migrações via `diesel_migrations::embed_migrations!` (formato `migrations/<timestamp>_<name>/{up,down}.sql`).
- `DATABASE_URL` continua sendo a chave de switch (`sqlite::memory:` / `sqlite://path` → SQLite; `postgres://` → Postgres).
- O trait e os use cases permanecem async; a conexão Diesel é sincronizada atrás de `DbPool` (`Mutex<AnyConnection>`), adequado ao SQLite in-memory (uma conexão) e ao MVP.

## Consequences

### Positivas

- Query DSL tipado do Diesel e models `Insertable`/`Queryable` alinhados às entities.
- Um código de repositório para os dois backends (sem duplicar SQL `?` vs `$1`).
- Estrutura de infra e comportamento funcional equivalentes à ADR 0001.

### Negativas / custos

- Chamadas Diesel são sync sob mutex (não usamos diesel-async neste passo).
- Conflito de nome do módulo `infra::diesel` com o crate exige paths `::diesel::` dentro da pasta.
- ADR 0001 fica supersedida no que diz respeito ao ORM (sqlx → Diesel).
