# Testes: abas, janelas e sessão

[English](../../en/testing/tabs-and-windows.md) · [Índice, marcas e ambientes](README.md)

Cada cenário passou, mas **o que ele cobre não foi comparado com a funcionalidade inteira**, por isso 🟡. Windows: W-nativo, 2026-12-01, 0.1.9. No Linux, rodar os mesmos cenários; o suporte deles lá não foi conferido.

| Funcionalidade | Windows | Linux | Cenários | Commit (Windows) |
|---|---|---|---|---|
| Criação, troca e descarte repetido de abas | 🟡 0.1.9 | ⬜ | `tab-churn` | `4e2394b` |
| Listas de abas na tela dividida | 🟡 0.1.9 | ⬜ | `split-tab-groups` | `4e2394b` |
| Encaixe de aba em segundo plano no próprio painel | ✅ 0.1.9 | ⬜ | `tab-docking`, `tab-drag-lifecycle.test.mjs` | Alterações locais sobre `51d15cc` |
| Persistência da tela dividida | 🟡 0.1.9 | ⬜ | `persistence-split` | `6ff76d5` |
| Persistência do escudo | 🟡 0.1.9 | ⬜ | `persistence-shield` | `4e2394b` |
| Encerramento protegido | 🟡 0.1.9 | ⬜ | `shutdown` | `4e2394b` |
| Recuperação de sessão | 🟡 0.1.9 | ⬜ | `recovery` | `4e2394b` |
| Várias janelas | 🟡 0.1.9 | ⬜ | `browser-windows` | `6ff76d5` |
| Abas fechadas | 🟡 0.1.9 | ⬜ | `closed-tabs` | `6ff76d5` |
| Limpeza de abas efêmeras | 🟡 0.1.9 | ⬜ | `ephemeral-cleanup` | `6ff76d5` |
| Diagnóstico de abas | 🟡 0.1.9 | ⬜ | `tab-diagnostics` | `6ff76d5` |
| Workspaces: seletor e persistência | 🟡 0.1.9 | ⬜ | `workspace-switcher`, `persistence-workspaces` | `6ff76d5` |
| Identidades no backup | 🟡 0.1.9 | ⬜ | `backup-identities` | `6ff76d5` |
| Backup v8: aparência, presets de papel de parede, privacidade por site e histórico recente | ⬜ | ⬜ | — | — |
| Backup v8: metadados de extensões e reinstalação da Chrome Web Store ao restaurar | ⬜ | ⬜ | — | — |
| Backup v8: cofre de senhas criptografado (exportação opcional, mesclagem e substituição) | ⬜ | ⬜ | — | — |
| Prévia da guia seguindo o tema ativo e o modo Vidro Líquido | ⬜ | ⬜ | — | — |

- **Encaixe de aba em segundo plano no Windows** passou em 2026-12-02 para a 0.1.9 em desenvolvimento, com alterações locais sobre `51d15cc`, no Windows 11 build 26300 com WebView2 158.0.4370.45. O build isolado `fast` permitiu arrastar uma aba em segundo plano para o próprio painel e confirmou que a página anterior ficou no mesmo grupo e que a proporção da divisão foi preservada. A regressão JavaScript também passou. A verificação nativa no Linux está pendente.
