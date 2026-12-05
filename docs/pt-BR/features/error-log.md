# Registro de erros e notificações de erro

[English](../../en/features/error-log.md)

O Spark avisa o usuário quando algo dá errado e mantém um registro local, para que bugs possam ser reportados já com os detalhes coletados. A menos que o usuário ative o [envio automático](#envio-automático), o Spark não envia nada sozinho: quem escolhe enviar o erro é o usuário.

## Notificação

Quando um erro acontece, um cartão aparece no **canto inferior direito** da janela do navegador (até três por vez, os demais esperam). Ele fica até ser dispensado e tem dois botões:

As páginas são desenhadas por cima da interface, então o cartão é uma pequena web view própria, uma por janela do navegador, do tamanho do conteúdo: o resto da página continua clicável. Ele fica oculto enquanto uma página está em tela cheia.

- **Ver erro** mostra os detalhes dentro do cartão.
- **Enviar erro** mostra duas opções. Cada uma abre uma nova aba do Spark com o relato já preenchido (versão do Spark, sistema, horário, nível, tipo, resumo e detalhes, cortados para caber no limite do endereço); o usuário revisa e envia por lá. Se a página não puder ser aberta, o cartão avisa.
  - **Formulário (sem conta)**: um [formulário do Google Forms](https://docs.google.com/forms/d/e/1FAIpQLSdObtVRgOG6HM3iXVc5Q9uFnTQlOjRU75Gv6JZzND-BpcPptQ/viewform) que qualquer pessoa envia anonimamente. A primeira linha é o tipo e o resumo. Os envios vão para o desenvolvedor, não para a lista pública de issues.
  - **GitHub (requer conta)**: a página de **nova issue** do projeto (`https://github.com/BadTonho/SparkBrowser/issues/new`). A issue é pública.

Erros ocorridos antes de a interface estar escutando (até cinco) são guardados, e a interface os pede assim que inicia (`get_unseen_errors`).

O mesmo erro aparece no máximo uma vez por minuto e no máximo cinco cartões aparecem por minuto, então um laço não consegue inundar a tela.

## Envio automático

**Configurações → Privacidade e segurança → Diagnóstico → Enviar relatórios de erro automaticamente** vem **desligado**. Enquanto a pergunta não for respondida, o cartão de erro mostra um convite abaixo dos erros, com **Ativar** e **Agora não**; qualquer resposta encerra o convite. Ativar também envia os erros já mostrados naquela execução.

- **O que é enviado:** cada aviso de nível `error` e `critical`: tipo, resumo, versão do Spark, sistema, horário, nível e detalhes, postados no mesmo formulário do Google do envio manual, marcados com `Sent: automatically`. Avisos (`warning`) nunca são enviados.
- **Redação:** além da redação do log, endereços inteiros viram `[address]` e e-mails `[email]`. Nomes de arquivos, caminhos fora da pasta do usuário e domínios escritos sem esquema podem permanecer.
- **Limites:** o mesmo erro (ignorando números) uma vez por versão, no máximo 10 relatos por dia, lembrados em `logs/auto-report.json`. O texto é cortado em 6.000 caracteres.
- **Falhas:** um relato que não pode ser enviado (sem internet, formulário indisponível) é registrado como `warning` e não fica na fila; o mesmo erro é tentado de novo se voltar a acontecer. O endereço de envio do formulário não é uma API oficial do Google.
- **Nunca enviam:** janelas privadas, builds de desenvolvimento e o aplicativo de testes nativos (os dois últimos só aceitam um endereço local `http://127.0.0.1` em `SPARK_AUTO_REPORT_URL`).
- A escolha é de cada perfil e não entra nos backups. A requisição não usa a configuração de DNS sobre HTTPS.

## Níveis

Toda entrada tem um de quatro níveis. Só os dois sérios interrompem o usuário com um cartão; os outros dois apenas vão para o registro.

| Nível | Significado | Exemplos | Cartão |
| --- | --- | --- | --- |
| `info` | Eventos relevantes que não são problemas | início, fechamento normal | não |
| `warning` | Uma falha que o Spark ignorou e da qual se recuperou | um `Result` descartado no Rust, um `.catch` vazio na interface, o início de um travamento | não |
| `error` | Algo falhou e o usuário pode notar | erros nativos, erros de script | sim |
| `critical` | O próprio app está com problema | um panic, um travamento que terminou, uma execução que não fechou normalmente | sim, em vermelho mais forte |

## O que conta como erro

| Tipo | Origem |
| --- | --- |
| `panic` | Um erro interno inesperado no código Rust (em qualquer thread) |
| `hang` | A thread principal não respondeu a um vigia por 10 segundos; é reportado quando ela volta a responder, com a duração |
| `native` | Qualquer erro que o Spark já mostrava pelo evento `browser-error` (downloads, privacidade, operações de abas etc.). Bloqueios do escudo ("Navigation blocked") são intencionais e não são reportados |
| `interface` | Erro de script ou rejeição não tratada na interface do navegador (shell, configurações, ferramentas, downloads) |
| `new-tab` | Erro de script ou rejeição não tratada na página de nova guia (até 3 por carregamento) |
| `shutdown` | Falha ao salvar ou fechar o Spark (erro de gravação, instalador ou reinício). O log tem a falha exata, o motivo e a fase; o diálogo de fechamento mostra só uma mensagem amigável |
| `unclean-exit` | A execução anterior deixou o marcador `session.running`: uma queda, um travamento fechado à força ou falta de energia. Aparece alguns segundos depois de iniciar |
| `startup` | Uma abertura que o Spark recusou antes de abrir o perfil: o perfil já está em uso, ou um argumento de linha de comando (`--profile`, `--erase-profile`, os da janela privada) é inválido. O Spark registra e fecha em vez de travar com um erro interno |

### Contexto de um travamento

Um travamento não tem mensagem de erro, então a entrada `hang` traz um **rastro**: as últimas 40 coisas que o app foi mandado fazer (cada comando da interface e cada abertura ou fechamento de popover), cada uma com hora e thread. A última linha é a causa mais provável. O rastro também guarda as fases da inicialização (abrir o banco de dados do perfil, restaurar a sessão, esperar as listas de filtros, abrir a view das páginas, ficar pronto para comandos) e cada vez que a página de uma interface começa ou termina de carregar, porque uma interface que para de responder logo depois de carregar ainda não enviou nenhum comando. O aviso de uma interface que parou de responder diz quanto tempo antes a página dela terminou de carregar e, quando o rastro está vazio, diz isso por extenso: a interface travou antes de executar o primeiro comando.

**Quadros longos.** Cada página de interface (a janela principal, seus painéis e as Configurações) observa os próprios quadros desde que abre, incluindo os anteriores ao início da observação. Um quadro que executa scripts por **1 segundo ou mais** sem desenhar é gravado como aviso `interface`, *The interface was busy for N ms without drawing or answering*, com até cinco dos scripts que rodaram nele, do mais longo ao mais curto: o que os iniciou, a função, o arquivo da interface e a posição nele. Isso aponta o código por trás de um travamento, o que o rastro de um aviso `hang` não consegue. Usa as entradas `long-animation-frame` do WebView2, ou entradas `longtask` (sem os scripts) num motor que só tenha essas; o WebKitGTK não tem nenhuma das duas, então no Linux nada é gravado. O código está em [`src/lib/services/long-frames.js`](../../../src/lib/services/long-frames.js). No Windows a entrada também lista **onde cada thread está esperando** (a pilha de chamadas), o que mostra um deadlock diretamente: duas threads esperando cada uma algo que a outra segura. Os nomes das funções aparecem quando o arquivo `.pdb` está ao lado do executável (builds de desenvolvimento); um build de lançamento mostra deslocamentos do módulo. O código está em [`src-tauri/src/hang_stack.rs`](../../../src-tauri/src/hang_stack.rs).

### Comandos que falham e o console

Todo comando da interface que falha é registrado como `warning` (`Command "nome" failed: …`), mesmo quando quem chamou trata a falha. Tudo que a interface imprime com `console.error` também vira `warning`.

### Falhas que eram ignoradas

O código que antes jogava o erro fora agora o registra como `warning`, com o local que o ignorou:

- No Rust, `let _ = resultado;` virou `crate::error_log::ignored(resultado);`, que registra o erro com o arquivo e a linha. Use-o para todo novo `Result` ignorado de propósito.
- No Rust, use `crate::sync::Mutex` e `crate::sync::RwLock` no lugar dos de `std::sync` (só o `error_log` mantém os locks de `std::sync`, porque a recuperação escreve no log). Eles nunca ficam envenenados: quando um panic envenenou um lock, o próximo `lock()`, `read()` ou `write()` mantém o estado que o panic deixou, limpa o sinal de envenenamento e registra um `warning` com o arquivo e a linha. Antes, um lock envenenado fazia uma função parar em silêncio (`let Ok(..) = lock() else { return }`) ou dar panic em todas as chamadas seguintes (`.expect()`). O `lock()` mantém a assinatura `Result` de `std::sync`, mas é sempre `Ok`; `mutex.guard()` e `crate::error_log::lock(&mutex)` devolvem o guard direto.
- Na interface, um `.catch(() => {})` vazio virou `.catch(logIgnored)` (`src/lib/services/ignored-error.ts`). Filas de promessas que só mantêm a cadeia viva mantêm o catch vazio, porque o erro pertence a quem chamou.

Tudo que antes só era impresso no console (`eprintln!`) agora também vai para o log como `warning` (`crate::error_log::warn`), e a página de nova guia registra suas falhas ignoradas por `window.__sparkLogIgnored`. Ainda não coberto: o código Rust que só compila no Linux foi convertido sem ser compilado aqui, os scripts injetados em páginas do Google Drive (`gdrive_bridge.js`) ainda têm catches vazios de melhor esforço, e alguns pontos do Rust transformam um erro em um "falhou" simples sem guardar o texto.

## Arquivo de registro

`logs/spark-errors.log` dentro da pasta de dados do Spark (no Windows, `%APPDATA%\org.spark.browser\logs`). Cada entrada, cada início e cada fechamento normal são acrescentados ali, uma linha por entrada com o nível (`[INFO]`, `[WARN]`, `[ERROR]`, `[CRITICAL]`). A mesma entrada é escrita no máximo uma vez a cada 10 segundos, exceto `critical`; a próxima entrada gravada para ela informa quantas repetições foram ignoradas (`repeated N more times since the last entry`). Em 512 KB ele é renomeado para `spark-errors.log.old`, então nunca usa mais de cerca de 1 MB. Janelas privadas não escrevem nele nem mostram esses cartões.

## Ver o log no aplicativo

**Configurações → Diagnósticos locais** lista as últimas entradas do log (até 150, da mais nova para a mais antiga, lidas do fim do `spark-errors.log`), cada uma com o nível, a hora (UTC) e o texto completo com os detalhes. Um filtro escolhe um nível, **Copiar** coloca as entradas listadas na área de transferência para colar em um relatório, e o caminho do arquivo de log aparece no fim. Esta tela não envia nada. Os contadores internos de desempenho (tempos das operações e dos comandos da interface) ficam em um bloco recolhido, "Desempenho interno", logo abaixo. O comando `get_recent_errors` está em [`src-tauri/src/commands/error_report.rs`](../../../src-tauri/src/commands/error_report.rs).

## Privacidade

Os relatos são redigidos antes de serem registrados ou mostrados: a pasta do usuário vira `~` e qualquer endereço `http(s)://` é cortado depois do host (`https://example.test/…`), então nomes de sites visitados podem permanecer. Resumos são limitados a 300 caracteres e detalhes a 16.000.

Abrir qualquer uma das opções já envia o texto preenchido ao site correspondente (Google ou GitHub), mesmo antes de confirmar o envio. Revise antes de enviar.

## Código

- [`src-tauri/src/error_log.rs`](../../../src-tauri/src/error_log.rs): registro, redação, limite de frequência, panic hook, vigia de travamento e marcador de execução. `install` roda em `run()` antes de qualquer janela abrir, `watch` no `setup` do aplicativo e `clean_exit` em `RunEvent::Exit`.
- [`src-tauri/src/commands/error_report.rs`](../../../src-tauri/src/commands/error_report.rs): o comando `report_frontend_error` usado pela interface.
- [`src-tauri/src/window/new_tab/bridge.js`](../../../src-tauri/src/window/new_tab/bridge.js): envia erros da página de nova guia pelo caminho autenticado `/error` da ponte.
- [`src/lib/components/status/ErrorReportToast.svelte`](../../../src/lib/components/status/ErrorReportToast.svelte): decide o que o cartão mostra e executa os botões.
- [`src-tauri/src/window/error_card/`](../../../src-tauri/src/window/error_card/mod.rs) e [`public/overlays/error-card.js`](../../../public/overlays/error-card.js): a web view nativa do cartão e a página dela.
- [`src/lib/services/error-report.js`](../../../src/lib/services/error-report.js): os endereços da issue e do formulário. O endereço e o identificador do campo precisam ser atualizados juntos se o formulário for recriado.
- [`src-tauri/src/auto_report.rs`](../../../src-tauri/src/auto_report.rs): o envio automático. Repete o endereço e o campo do formulário de `error-report.js`; um teste mantém os dois iguais.
