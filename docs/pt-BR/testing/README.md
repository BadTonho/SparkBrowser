# Registro de testes por plataforma

[English](../../en/testing/README.md)

O que já foi testado no **Windows** e no **Linux**, organizado por funcionalidade. É um registro permanente: cada funcionalidade tem uma linha, atualizada ao longo das versões ([Regra 10](../contributing/rules-and-standards.md#regra-10-registro-de-testes-por-plataforma)). Uma funcionalidade que não está aqui tem situação **desconhecida**.

## Áreas

- [Bloqueador de anúncios](ad-blocking.md)
- [Privacidade e segurança](privacy.md)
- [Abas, janelas e sessão](tabs-and-windows.md)
- [Navegação e páginas](browsing.md)
- [Extensões](extensions.md)

Problemas em aberto encontrados nos testes, até serem corrigidos: [a tela dividida pode reabrir com o painel errado em foco](open-issues/split-view-focus-after-restart.md).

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

Cada registro identifica o commit cujo código foi testado.

## Validação automatizada da 0.1.9

Em 2026-12-02, o [GitHub Actions](https://github.com/BadTonho/SparkBrowser/actions/runs/46979175030) passou para o commit `51d15cc`. O checkout ainda informava a versão 0.1.8.

| Windows | Linux |
|---|---|
| `windows-latest`, Node 22 e Rust estável. Passaram os testes JavaScript e Rust, a checagem do Svelte, o build do frontend, o rustfmt, as verificações de arquitetura e segurança do repositório e o Clippy. | `ubuntu-22.04`, Node 22 e Rust estável. Passaram os testes JavaScript e Rust, a checagem do Svelte, o build do frontend, o rustfmt e as verificações de arquitetura e segurança do repositório. |

Na mesma data e no mesmo commit, o Windows 11 local, build 26300 (Node 24.18.0, Cargo 1.100.1), passou em 658 testes JavaScript e 623 testes Rust da suíte padrão, nas checagens do Svelte, no build do frontend, no rustfmt, no Clippy e nas verificações de arquitetura e segurança do repositório. Cinco testes Rust opcionais também passaram, incluindo a verificação de assinaturas das amostras NSIS isoladas existentes. O teste opcional que sobrescreve a área de transferência do Windows continua pendente.

## Regressão nativa no Windows

Em 2026-12-02, para a 0.1.9 em desenvolvimento no commit `51d15cc`, `npm run test:native:build` e `npm run test:native` usaram o app isolado compilado no perfil de lançamento no Windows 11 build 26300 com WebView2 158.0.4370.45. Das 79 entradas do relatório WebDriver, 74 passaram no Windows, três falharam e os dois cenários exclusivos do Linux terminaram sem exercitar suas funcionalidades.

| Cenário | Execução completa | Reexecução isolada |
|---|---|---|
| `autofill` | Expirou ao aguardar o número do cartão após selecionar a sugestão. | Expirou ao aguardar o preenchimento do login. Uma execução diagnóstica passou com 180 ms antes dos cliques do WebDriver, o que indica sensibilidade ao tempo de clique. |
| `downloads-popover` | A janela de teste não recebeu o foco em primeiro plano. | Mesma falha de foco. |
| `tab-docking` | Expirou ao aguardar o encaixe da aba à direita. | Mesmo tempo limite. |

Em 2026-12-02, o build de teste `fast` das alterações locais sobre `51d15cc` rodou nas mesmas versões do Windows e do WebView2. Na reexecução completa, passaram 76 cenários de Windows, incluindo `autofill` e `tab-docking`. Dois cenários são exclusivos do Linux. O `downloads-popover` encontrou uma falha de foco em primeiro plano após minimizar. A versão final desse cenário verificou os estados nativos de minimização e restauração e aguardou os dois painéis indicarem que estavam visíveis. Ela passou em duas execuções isoladas consecutivas no mesmo build. Com as alterações, passaram 659 testes JavaScript e 623 testes Rust da suíte padrão.

## Validação no Linux para a 0.2.0

2026-12-05, 0.2.0 em desenvolvimento, Fedora 45 KDE Plasma no Wayland (a versão nos arquivos ainda é 0.1.9).

- `npm run validate` passou em alterações locais sobre `6c23732` (as correções do Clippy): 711 testes JavaScript e 689 Rust (6 ignorados), checagens do Svelte, rustfmt, Clippy, build da interface e checagem de segurança do repositório.
- No `6c23732`, antes dessas correções (que só adicionam atributos `cfg` e restringem uma visibilidade), `npm run test:native:build` e `npm run test:native:critical` passaram nos sete cenários críticos com o WebKitWebDriver. O resto do conjunto nativo não foi executado.
- As correções do Clippy foram compiladas depois no Windows (veja [Validação no Windows para a 0.2.0](#validação-no-windows-para-a-020)).

## Validação no Windows para a 0.2.0

2026-12-05, 0.2.0 em desenvolvimento (a versão nos arquivos ainda é 0.1.9), alterações locais sobre `d865aff` (o import sem uso abaixo), Windows 11 build 26300, WebView2 158.0.4370.61, Node 24.18.0, Cargo 1.100.1.

- No `d865aff` sem alterações, o Clippy falhou por um import `LogicalSize` sem uso em `tab_hover_card/surface.rs`, arquivo que o Linux não compila. O import foi removido.
- Depois disso, `npm run validate -- --native` passou: 711 testes JavaScript e 702 Rust (10 ignorados), checagens do Svelte, rustfmt, Clippy, build da interface, checagem de segurança do repositório, build isolado no perfil de lançamento e todo o conjunto nativo. Os 82 cenários informaram sucesso; `media-linux` e `keyboard-linux` valem só para o Linux e não exercitam nada aqui.
- `npm run test:native:youtube` passou (cerca de 30 FPS nas duas amostras, sem trocas de fonte).
- `npm run test:native:auto-skip:youtube` rodou, mas nenhum anúncio pulável apareceu: um pulo real **não** foi observado.
- `npm audit` não encontrou vulnerabilidades; `cargo audit --no-fetch` terminou com quatro avisos permitidos.
- **Falta:** verificações manuais, o aplicativo empacotado e o instalador, e `test:updater:build`. As marcas dos arquivos de área não foram revistas a partir desta execução.

## Validação no Windows para a 0.2.2

2026-12-10, 0.2.2 em desenvolvimento (a versão nos arquivos é 0.2.2-beta.1), alterações locais sobre `a4aee95`, Windows 11 build 26300, WebView2 158.0.4370.61, Node 24.18.0.

- No `a4aee95` sem alterações: passaram 836 testes JavaScript e 751 Rust (13 ignorados), checagens do Svelte, rustfmt, Clippy, build da interface, checagens de arquitetura e de segurança do repositório. O build isolado no perfil de lançamento levou cerca de 18 minutos; 81 dos 85 cenários nativos passaram. `new-tab` e `new-tab-widgets` ainda usavam o formulário de Client ID do Spotify, que foi removido; `privacy` não preenchia as regras do escudo no script do Auto skip; e `window-restore` não conseguia sair com duas janelas abertas, porque fechar a primeira janela passou a fechar só ela.
- Uma primeira rodada completa falhou em todos os cenários de uma vez: o harness comparava o caminho do binário de teste com a pasta de trabalho diferenciando maiúsculas, e a pasta começava com `d:\`. Isso foi corrigido em `tests/native/test-binary.mjs`.
- Corrigido na mesma mudança: os testes acima, **Sair do Spark** (para poder manter todas as janelas ao sair), a opção da barra lateral do Spotify que nunca era salva (achada pelo `new-tab-widgets` reescrito) e um build isolado `parallel` (otimizações de lançamento com 16 unidades de codegen, cerca de 7 minutos em vez de 18).
- Com essas mudanças: passaram 844 testes JavaScript e 751 Rust (13 ignorados), checagens do Svelte, rustfmt e Clippy. No build `parallel`, 83 dos 85 cenários nativos passaram na rodada completa; os outros dois, `new-tab` e `new-tab-widgets`, falharam em um passo do novo teste do Spotify e passaram em execuções isoladas no mesmo binário depois que o teste foi corrigido. `media-linux` e `keyboard-linux` valem só para o Linux e não exercitam nada aqui.
- Intermitentes em uma rodada completa e aprovados em execuções isoladas no mesmo binário: `autofill` (esgotou o tempo esperando o número do cartão) e `caret-browsing` (a entrada real do ponteiro não chegou à janela de teste).
- Depois, no build de lançamento (cerca de 20 minutos para compilar): 83 dos 85 cenários nativos passaram na rodada completa. `error-card` (o primeiro cenário; esgotou o tempo abrindo o formulário externo de relatório) passou em uma execução isolada no mesmo binário. `privacy` esgotou o tempo fechando as configurações rápidas, como na rodada completa no build de lançamento sobre `a4aee95`, antes de qualquer mudança; ele passou em três execuções isoladas no mesmo binário. Até agora só falha dentro do conjunto inteiro, e a causa não é conhecida.
- **Falta:** verificações manuais, o aplicativo empacotado e o instalador, e o Linux.

## Pendências da plataforma inteira

### Linux

- [x] `cargo clippy --all-targets` sem erros nem avisos (2026-12-05, veja [Validação no Linux para a 0.2.0](#validação-no-linux-para-a-020)).
- [ ] Executar todo o [conjunto nativo no Linux](../contributing/native-tests.md). O build e os cenários críticos passaram em 2026-12-05. Os cenários de cada funcionalidade estão nas áreas; execute um com `npm run test:native -- --case <nome>`. Se um falhar apenas porque o script presume o comportamento de um motor, registre isso antes de concluir que a funcionalidade falhou.
- [ ] Antes de lançar a 0.2.3, conferir as correções e otimizações que o changelog não restringe ao Windows (incluindo cache de regras de conteúdo WebKit, impressão digital em quadros e abas preservadas). Se não valerem no Linux, corrigir ou indicar a plataforma no texto.

### Windows

- [ ] Testar o aplicativo 0.2.3 empacotado e seu instalador de produção.
