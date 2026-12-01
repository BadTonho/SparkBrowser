# Registro de testes por plataforma

[English](../../en/testing/README.md)

O que já foi testado no **Windows** e no **Linux**, organizado por funcionalidade. É um registro permanente: cada funcionalidade tem uma linha, atualizada ao longo das versões ([Regra 10](../contributing/rules-and-standards.md#regra-10-registro-de-testes-por-plataforma)). Uma funcionalidade que não está aqui tem situação **desconhecida**.

## Áreas

- [Bloqueador de anúncios](ad-blocking.md)
- [Privacidade e segurança](privacy.md)
- [Abas, janelas e sessão](tabs-and-windows.md)
- [Navegação e páginas](browsing.md)

A lista de testes do Linux da versão 0.1.7 continua como histórico em [`testes-linux.md`](../../../testes-linux.md). O que ela cobre ainda não foi trazido para este registro.

## Marcas

| Marca | Significado |
|---|---|
| ✅ | **Testado:** o comportamento descrito na linha foi verificado naquele sistema |
| 🟡 | **Parcial:** só parte foi verificada; os detalhes dizem o que falta |
| ❌ | **Falhou:** foi testado e não funcionou |
| ⬜ | **Não testado** |
| ➖ | **Não se aplica:** a funcionalidade não existe nesse sistema por natureza. Algo que apenas falta fazer não é ➖ |

A versão ao lado da marca é a do último teste. Para um teste feito durante o desenvolvimento, é a versão em andamento no [changelog](../../../changelog/README.md).

## Como atualizar

1. **Funcionalidade nova:** criar uma linha na área dela.
2. **Melhoria ou correção:** atualizar a linha da funcionalidade. Criar outra só se não existir.
3. **Na mesma mudança do código,** nos dois idiomas.
4. **Código alterado:** nos sistemas afetados em que a mudança não foi testada, a marca volta para ⬜ ou 🟡. O resultado anterior fica no histórico do Git.
5. **Teste feito depois:** atualizar a marca, mesmo sem mudança no código.
6. **Sem resultado observado, não marcar como testado.** Compilar não é testar, e um teste que simula o sistema ou só uma parte vale no máximo 🟡.

Cada teste registrado nos detalhes informa **data, versão, commit e ambiente**, e como foi feito.

## Ambientes usados

| Nome | Descrição |
|---|---|
| **W-nativo** | Windows 11 Pro 10.0.26300, aplicativo isolado de testes nativos (build `fast`, menos otimizado que o de lançamento) no WebView2 real. A versão do WebView2 não foi registrada pelas execuções; a instalada na máquina em 1º de dezembro de 2026 era 158.0.4370.45. O instalador não foi testado. |
| **W-auto** | Testes Rust (`cargo test --lib`) e JavaScript (`npm test`) no mesmo Windows, sem abrir o aplicativo |

O commit informado é aquele cujo código foi testado; a execução foi feita logo antes de ele ser criado.

## Pendências da plataforma inteira

### Linux

**Nada da branch `feat/adblock-independent-updates` foi compilado no Linux** (registrado em 2026-12-01).

- [ ] Em `src-tauri`, `cargo clippy --all-targets` sem erros nem avisos. Código que o Windows não compila e que mudou ou depende do que mudou: `commands/privacy.rs` (recusa e recriação das páginas em `set_site_protection`), `window/content_factory.rs` (registro dos scripts do escudo e de impressão digital), `window/shield_policy.rs` (módulo vazio fora do Windows) e `privacy/filter_lists.rs` (`import` usado só no Linux, regras do WebKit e aviso após atualizar as listas).
- [ ] `cargo test --lib` e, na raiz, `npm test`.
- [ ] Compilar o app de testes com `npm run test:native:build`. A execução do [conjunto nativo no Linux](../contributing/native-tests.md) ainda não foi validada. Os cenários de cada funcionalidade estão nas áreas; rodar com `npm run test:native -- --case <nome>`. Se um falhar só porque o roteiro supõe o comportamento de um motor, registrar isso antes de concluir que a funcionalidade falhou.
- [ ] Antes de lançar a 0.1.9, conferir as correções que o changelog não restringe ao Windows (impressão digital em quadros e outras abas preservadas). Se não valerem no Linux, corrigir ou indicar a plataforma no texto.

### Windows

- [ ] O trabalho da 0.1.9 não foi testado no build de lançamento nem no instalador.
