# 🛡️ Regras e Padrões do Projeto

> 🌍 **Idioma:** [English (Main)](../../en/contributing/rules-and-standards.md) | **Português (pt-BR)**

Para manter um projeto open-source seguro, escalável e impecável, todos os contribuidores e agentes devem seguir estas onze regras fundamentais:

---

## Regra 1: Zero Arquivos Sensíveis no GitHub
- **Nunca subir ou commitar arquivos sensíveis** no GitHub (incluindo `.env`, chaves de API, chaves privadas, certificados, credenciais ou bancos de dados locais `.db`/`.sqlite`).
- **Verificação Obrigatória no Final do Processo:** Ao final de toda tarefa ou antes de qualquer commit/push, verificar `git status`, `git diff` e o `.gitignore` para garantir que nenhum dado sensível seja exposto.

## Regra 2: Organização Impecável do Projeto
- Manter a árvore de diretórios limpa, modular e intuitiva o tempo todo.
- Sempre criar pastas dedicadas e dividir arquivos quando necessário para que cada módulo tenha uma responsabilidade única e clara.

## Regra 3: Documentação Modular e Bem Organizada
- Nunca concentrar toda a documentação em um único arquivo gigante.
- Dividir a documentação em subpastas lógicas (`architecture/`, `features/`, `roadmap/`, `contributing/`) mantendo cada tópico conciso e atualizado.

## Regra 4: Documentação Bilíngue (Inglês Principal + Tradução em Português)
- **Inglês (`docs/en/` e `README.md` da raiz)** é o idioma principal da documentação.
- **Português (`docs/pt-BR/`)** deve ser mantido sempre sincronizado em paralelo, espelhando exatamente a mesma estrutura de pastas e arquivos de `docs/en/`.

## Regra 5: Autorização Estrita do Usuário (Nunca Fazer Nada Sem Pedido Explícito)
- **Nunca comece a programar, modificar arquivos ou executar ações sem que o usuário peça explicitamente.**
- Quando o usuário fizer uma pergunta, tirar uma dúvida ou discutir uma ideia, **apenas responda ou discuta**. Jamais edite o código antecipadamente sem que o usuário ordene explicitamente a execução da mudança.

## Regra 6: Suporte Multiplataforma (Windows e Linux)
- O aplicativo deve funcionar perfeitamente tanto no **Windows** quanto no **Linux**.
- Implementações de funcionalidades e decisões de arquitetura devem preservar a compatibilidade multiplataforma em ambos os sistemas operacionais (usando compilação condicional `#[cfg(...)]` ou abstrações de plataforma quando necessário).
- **A plataforma nunca impede o desenvolvimento:** uma funcionalidade ou correção pode ser planejada, desenvolvida, ter commit e ser mesclada sem ter sido compilada ou testada no outro sistema operacional, e pode funcionar primeiro em um deles. O que é específico de uma plataforma não pode impedir a outra de compilar ou executar.
- **Flexibilidade nos Testes:** Não é obrigatório executar os testes automatizados/nativos em ambos os sistemas operacionais simultaneamente em cada ciclo de desenvolvimento ou ambiente.
- **Registrar o que está pendente:** o que não foi verificado ou ainda falta em uma plataforma vai para o registro de testes por plataforma ([Regra 10](#regra-10-registro-de-testes-por-plataforma)). Nunca apresentar isso como testado.

## Regra 7: Changelog em Toda Versão
- A versão **0.1.0** é o lançamento inicial e **não tem changelog**. Toda versão posterior deve ter um.
- Os changelogs ficam na pasta `changelog/` na raiz, com **uma subpasta por versão**, nomeada exatamente como a versão (por exemplo `changelog/0.2.0/`). Cada subpasta contém um arquivo por idioma: `en.md` (inglês) e `pt-BR.md` (português), mantidos sincronizados.
- Todo changelog é dividido em três categorias, nesta ordem: **Novas funcionalidades**, **Melhorias** e **Correções** (`New features`, `Improvements` e `Fixes` em inglês). Omita a categoria que não tiver itens.
- **Mantenha o changelog atualizado durante o trabalho:** qualquer mudança que o usuário possa perceber (comportamento novo, comportamento melhor ou correção de bug) deve adicionar um item ao changelog da versão em andamento, nos dois idiomas, na mesma alteração. Changelogs de versões já lançadas nunca são reescritos.
- O formato, as orientações de escrita e um exemplo estão no [guia de changelog](./changelog.md).

## Regra 8: Registro de Erros com Quatro Níveis (Nada Falha em Silêncio)
- Toda falha, em Rust e na interface, deve ser gravada no registro local de erros (`logs/spark-errors.log` na pasta de dados) com um dos quatro níveis: **Critical**, **Error**, **Warning**, **Info**.
- Nunca descarte um erro em silêncio: use `crate::error_log::ignored(result)` em vez de `let _ = result;` em Rust, e `logIgnored` em vez de `.catch(() => {})` vazio na interface.
- Os detalhes estão em [registro de erros](../features/error-log.md).

## Regra 9: Isolamento de Falhas (Uma Função Não Pode Derrubar o App)
- A falha de uma função deve ficar nessa função. Falhas graves ainda podem fechar o aplicativo; falhas comuns não podem travá-lo nem derrubá-lo.
- Tudo o que a thread da interface executa passa por `src-tauri/src/isolate.rs`; nunca chame as versões sem proteção.
- **Nunca mantenha um bloqueio enquanto espera a thread da interface** (consultas a janelas e WebViews, e a criação delas). A espera por trabalho enviado a essa thread sempre tem limite de tempo.
- `tests/isolation.test.mjs` e `tests/freeze-prevention.test.mjs` garantem essas regras e não devem ser enfraquecidos; uma nova exceção exige um motivo escrito.
- Os detalhes estão em [isolamento de falhas](../features/failure-isolation.md).

## Regra 10: Registro de Testes por Plataforma
- Toda **funcionalidade nova, melhoria ou correção** registra, na mesma mudança e nos dois idiomas, onde foi testada: **Windows** e **Linux**, lado a lado, em [`docs/pt-BR/testing/`](../testing/README.md). O registro é permanente e organizado por funcionalidade, não por versão: uma linha por funcionalidade, atualizada ao longo do tempo. Mudanças que não afetam o comportamento não precisam de linha.
- Marcas: ✅ testado, 🟡 parcial (dizer o que falta), ❌ falhou, ⬜ não testado, ➖ não se aplica (nunca para algo que apenas falta fazer). Ao lado da marca vai a versão do último teste, e cada teste registrado informa data, versão, commit, ambiente e como foi feito.
- **Nunca marcar como testado sem um resultado observado.** Compilar não é testar, e um teste simulado ou parcial vale no máximo 🟡.
- Quando o código muda, a marca de um sistema afetado em que a mudança não foi testada volta para ⬜ ou 🟡. Um teste feito depois atualiza a marca, mesmo sem mudança no código.

## Regra 11: O Lumen Fica Fora do Spark
- O motor web secundário **Lumen** (`TonhoStudios/lumen`) é um programa separado que o Spark baixa de seus lançamentos assinados no GitHub. Nunca adicione um crate `lumen-*` em `src-tauri/Cargo.toml` ou `Cargo.lock`, e nunca inclua o Lumen nos instaladores.
- WebView2 (Windows) e WebKitGTK (Linux) continuam sendo os motores principais e devem funcionar normalmente sem o Lumen.
- Os detalhes estão em [motor Lumen](../features/lumen-engine.md).
