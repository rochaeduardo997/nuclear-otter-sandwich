# 0001. Repositório SQL de Project com sqlx async e schema normalizado

## Status

Superseded by [0002](0002-diesel-instead-of-sqlx.md) (ORM: sqlx → Diesel)

## Context

O domínio de Project hoje expõe `IProjectRepository` síncrono, coberto por um fake in-memory. Os use cases (`create`, `update`, `find_by_id`) e o fluxo de execução no sandbox (`SProcessExecutionJobUseCase`) assumem um aggregate `SProject` com a árvore completa de pastas e arquivos (`folders: Vec<SFolder>`).

Precisamos de persistência SQL real, com estes requisitos:

1. Rodar testes de integração sem depender de Postgres (SQLite).
2. Em produção, usar Postgres, alternando automaticamente conforme a configuração.
3. A UI de browse deve carregar conteúdo de forma granular (pasta a pasta, arquivo sob demanda), não o projeto inteiro de uma vez.
4. O sandbox continua precisando da árvore completa no momento da execução.

Duas abordagens de modelagem foram consideradas para a árvore de pastas/arquivos:

- **JSON em coluna** no registro de `projects` (simples, 1 round-trip no aggregate completo).
- **Tabelas normalizadas** (`projects` / `folders` / `files`) com carregamento lazy.

Também foi considerado manter o trait síncrono (Diesel/rusqlite) versus alinhar ao stack async já previsto (`axum`).

## Decision

Adotamos a seguinte combinação:

### Stack

- **sqlx + async** (`async-trait` no `IProjectRepository` e nos use cases que o consomem).
- Pool escolhido em runtime pelo scheme de `DATABASE_URL`:
  - testes: `sqlite://...` / `sqlite::memory:`
  - produção: `postgres://...`
- Migrações via `sqlx::migrate!`, com SQL portátil o suficiente para os dois backends (UUIDs como `TEXT`).

### Schema

Tabelas normalizadas:

```text
projects (id, session_id, user_id?, name, language, created_at, updated_at)
folders  (id, project_id, parent_id?, name, path)   -- parent_id NULL = raiz
files    (id, project_id, folder_id, name, path, size, content)
```

Índices em `(project_id, parent_id)` e `(project_id, folder_id)`.

### API do repositório

Separar os padrões de acesso:

| Método | Uso |
|---|---|
| `create` / `update` | Persistência do aggregate (meta + árvore) em transação |
| `find_meta_by_id` | Abrir projeto (sem pastas/arquivos) |
| `list_children` | Browse: filhos diretos de uma pasta; arquivos **sem** `content` |
| `get_file` | Abrir um arquivo (com `content`) |
| `find_by_id` | Árvore completa — reservado ao sandbox / execução |

Tipos de suporte no domínio: `SProjectMeta` e `SFolderListing` (metadata de pastas/arquivos sem conteúdo).

### Organização de código

- Trait e tipos de domínio permanecem em `src/domain/project/`.
- Implementação SQL fica em `src/infra/` (`db` + `SqlProjectRepository`).
- Fake in-memory continua para testes unitários dos use cases; testes de integração do SQL repo usam SQLite in-memory.

## Consequences

### Positivas

- Browse escala com o que o usuário abre, sem transferir megabytes de código desnecessários.
- Alinha persistência ao modelo async do `axum`.
- Mesmo código de repositório cobre testes (SQLite) e produção (Postgres) via `DATABASE_URL`.
- `find_by_id` full preserva o contrato atual do sandbox sem forçar a UI a carregar tudo.
- Constraints e índices por projeto/pasta ficam disponíveis no SQL.

### Negativas / custos

- Maior complexidade que JSON: hydrate da árvore, writes estruturais em transação (no MVP, update = replace da árvore).
- Trait async exige ripple nos use cases, mocks e callers (ex.: `process_execution_job`).
- SQL precisa permanecer portátil entre SQLite e Postgres, ou ramificar queries pontuais por dialeto.
- `find_by_id` full em projetos muito grandes continua caro — aceitável por ser caminho raro (execução), não o browse.

### Não faremos agora

- Normalizar o repositório de Execution.
- Update incremental fino de um único arquivo via API de write dedicada (pode vir depois reutilizando `files`).
- `sqlx::Any` como abstração única de pool (tipagem fraca demais para o nosso uso).
