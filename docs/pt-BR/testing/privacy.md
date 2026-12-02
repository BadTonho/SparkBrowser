# Testes: privacidade e segurança

[English](../../en/testing/privacy.md) · [Índice, marcas e ambientes](README.md)

| Funcionalidade | Windows | Linux |
|---|---|---|
| [Proteção contra impressão digital em quadros](#proteção-contra-impressão-digital-em-quadros) | ✅ 0.1.9 | ⬜ |
| [Mudança de proteção na aba já aberta](#mudança-de-proteção-na-aba-já-aberta) | ✅ 0.1.9 | ⬜ |
| [Mudança de proteção sem perder as outras abas](#mudança-de-proteção-sem-perder-as-outras-abas) | ✅ 0.1.9 | ⬜ |
| [Global Privacy Control](#global-privacy-control) | 🟡 0.1.9 | ⬜ |
| [Limpeza de parâmetros de rastreamento](#cenários-de-regressão) | 🟡 0.1.9 | ⬜ |
| [Painel de privacidade](#cenários-de-regressão) | 🟡 0.1.9 | ⬜ |
| [Limites de segurança entre páginas e o app](#cenários-de-regressão) | 🟡 0.1.9 | ⬜ |
| [Permissões de sites](#cenários-de-regressão) | 🟡 0.1.9 | ⬜ |
| [Auto skip ads do YouTube](#auto-skip-ads-do-youtube) | 🟡 0.1.9 | ⬜ |
| [Endurecimento do cofre de senhas e autofill](#endurecimento-do-cofre-de-senhas-e-autofill) | 🟡 0.1.9 | ⬜ |

## Proteção contra impressão digital em quadros

- **Como testar:** cenário `fingerprint-frames`.
- **Windows:** 2026-12-01, 0.1.9, commit `4e2394b`, W-nativo. Página e quadros com endereço da mesma origem, `srcdoc`, `blob:`, em branco, de outro site, com `sandbox` e `data:`, com e sem exceção. Canvas, WebGL e áudio foram conferidos pela substituição das funções, sem comparar o que retornam.
- **Limite conhecido:** workers não são cobertos.

## Mudança de proteção na aba já aberta

- **Como testar:** cenário `site-protection-open-tab`; no app, usar os interruptores do painel Proteção.
- **Windows:** 2026-12-01, 0.1.9, commit `4e2394b`, W-nativo. Impressão digital, rastreadores, escudo do site e botão geral (após recarregar), com o histórico mantido. O cenário chama o comando; **os cliques no painel não foram testados**.
- **Linux:** as páginas são recriadas, então perder histórico e estado é esperado. O cenário pula o botão geral e o histórico. Com formulário editado, mídia ou download, a mudança deve ser recusada; conferir se a mensagem, que vem do Rust em inglês, aparece de forma compreensível nos dois idiomas.

## Mudança de proteção sem perder as outras abas

- **Como testar:** cenário `site-protection-other-tabs`.
- **Windows:** 2026-12-01, 0.1.9, commit `4e2394b`, W-nativo. Texto de formulário e dados em memória mantidos após mudar cookies e impressão digital e trocar de aba. Outra aba do mesmo site recebeu a regra de impressão digital ao recarregar. Mídia tocando, downloads e tela dividida não foram testados especificamente.
- **Linux:** o cenário espera que mudar cookies mantenha as abas e que mudar a impressão digital com formulário editado seja recusado.

## Global Privacy Control

- **Como testar:** cenários `gpc` e `gpc-contexts`.
- **Windows:** 2026-12-01, 0.1.9, commit `6ff76d5`, W-nativo: `gpc` passou.
- **Falta:** `gpc-contexts` não foi rodado. Pela leitura do código, pode haver falha em quadros da mesma origem; não testado.

## Cenários de regressão

Cada cenário passou, mas **o que ele cobre não foi comparado com a funcionalidade inteira**, por isso 🟡. W-nativo, 2026-12-01, 0.1.9.

| Funcionalidade | Cenários | Commit |
|---|---|---|
| Limpeza de parâmetros de rastreamento | `tracking-cleaning`, `tracking-clicks` | `6ff76d5` |
| Painel de privacidade | `privacy` | `4e2394b` |
| Limites de segurança entre páginas e o app | `security-boundaries` | `4e2394b` |
| Permissões de sites | `permissions` | `6ff76d5` |

## Auto skip ads do YouTube

- **Como testar:** `node --test tests/auto-skip.test.mjs`, cenário nativo `privacy` e uma página de vídeo no YouTube com as proteções do site desativadas.
- **Windows:** 2026-12-02, 0.1.9, alterações locais sobre `ba777c1`. Os testes unitários (`tests/auto-skip.test.mjs`, 5/5) e os testes de isolamento/prevenção de travamento (11/11) passaram, cobrindo anúncios sequenciais e coordenadas autenticadas do botão de pular para cliques nativos confiáveis. A verificação nativa no WebView2 e no YouTube real com proteções do site desligadas ainda está pendente.
- **Linux:** ainda não testado.

## Endurecimento do cofre de senhas e autofill

- **Como testar:** testes unitários Rust (`vault::`, `backup::`, `autofill::`, `security::sequence`), testes JS (`password-vault.test.mjs`, `vault-model.test.mjs`, `autofill-hardening.test.mjs`, `autofill-roles.test.mjs`, `isolation.test.mjs`, `freeze-prevention.test.mjs`), `npm run check` e cenários nativos `autofill` / `vault-totp`.
- **Windows:** 2026-12-02, 0.1.9, commits `87e9fee`..`a411fd3` + atualização de testes. Todos os testes unitários Rust (`vault::`, `backup::`, `autofill::`, `security::sequence`), todos os testes JS de cofre/autofill/isolamento e o `svelte-check` passaram. A reexecução nativa E2E no WebView2 ainda está pendente.
- **Linux:** ainda não testado.
