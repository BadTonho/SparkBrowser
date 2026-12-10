# Isolamento de falhas

Um problema em uma parte do Spark deve ficar nessa parte. Falhas graves ainda podem fechar o aplicativo; o objetivo é que uma falha comum não faça isso, e que todas fiquem no [log de erros](./error-log.md).

## Erros internos (panic)

Um panic que escapa de qualquer coisa executada pela thread da interface encerra o aplicativo inteiro. Todos esses pontos de entrada passam por uma barreira em [`isolate.rs`](../../../src-tauri/src/isolate.rs): comandos na thread da interface, tarefas enviadas a ela, acesso a WebViews, retornos do motor web, eventos de janela e decisões de navegação, nova janela e download. A ação que falhou não faz nada ou é recusada, um comando responde `internal.error`, e o log registra o panic (Crítico) e onde ele foi contido.

Código novo precisa usar as chamadas protegidas (`run_on_main_thread_isolated`, `with_webview_isolated`, `isolate::com::*`, `isolate::navigation` e as demais); caso contrário, [`isolation.test.mjs`](../../../tests/isolation.test.mjs) falha.

Limites:

- Um panic em um **comando assíncrono** ou em uma thread de segundo plano não fecha o Spark, mas a tarefa se perde: a interface não recebe resposta daquela chamada, e uma thread de segundo plano que entra em panic fica parada até reiniciar. Os dois casos são registrados.
- No Linux, os tratadores de sinais do GTK ainda não têm barreira.
- Violações de acesso à memória e estouros de pilha não são panics: ainda encerram o processo.

## Prevenção de deadlocks

O player de vídeo flutuante já travou a janela inteira: uma thread mantinha um bloqueio enquanto pedia o tamanho da janela, que só a thread da interface responde, e a thread da interface esperava por esse bloqueio. [`freeze-prevention.test.mjs`](../../../tests/freeze-prevention.test.mjs) falha quando:

- um bloqueio é mantido durante uma chamada que espera a thread da interface (a verificação é testada contra o bug original);
- um trabalho enviado a essa thread é aguardado sem limite de tempo;
- um novo ponto espera o bloqueio de operações de abas sem ceder a execução.

Ele lê o código uma função por vez, então um bloqueio passado entre funções não é percebido. Cada exceção do teste explica por que é segura.

## Interface travada

Uma interface pode parar de responder com todos os processos vivos, por exemplo num script que nunca termina. A cada 5 segundos, o lado nativo faz uma pergunta à interface de cada janela ([`interface_watch.rs`](../../../src-tauri/src/webview_runtime/interface_watch.rs)); ele não depende dos temporizadores da interface, que o motor desacelera em janelas minimizadas. Uma interface só passa a ser vigiada depois que a página dela termina de carregar: no Linux, a resposta a uma pergunta enviada antes disso se perde, então uma abertura lenta parecia um travamento.

| Silêncio | O que acontece |
| --- | --- |
| 15 s | Um aviso com o histórico dos comandos recentes. |
| 45 s | A interface é carregada de novo. No Windows, o processo travado é encerrado antes ([`stuck_renderer.rs`](../../../src-tauri/src/webview_runtime/stuck_renderer.rs)): ele não atende a um pedido para recarregar nem para interromper o script. No Linux, apenas o recarregamento é solicitado. |
| 90 s | O Spark reinicia, respeitando o limite de reinícios abaixo. |

O tempo só conta enquanto a thread nativa da interface responde (os travamentos dela são relatados à parte) e é contado em ciclos, então a suspensão do computador não conta. Versões de desenvolvimento (`tauri dev`) apenas registram, porque uma pausa no depurador parece um travamento. Os sites não são vigiados: um site travado afeta apenas a própria aba.

## Processos do motor que caem

As páginas e a interface são desenhadas por processos separados do motor web. Toda WebView é vigiada ([`process_failure.rs`](../../../src-tauri/src/webview_runtime/process_failure.rs)), e só o que se perdeu é reconstruído:

| O que caiu | O que acontece |
| --- | --- |
| O processo que desenha uma aba | A aba mostra a tela de erro do motor. O botão **Atualizar** dela e o botão de recarregar do Spark carregam a página de novo. As outras abas e a interface não são afetadas. |
| O processo que desenha a interface de uma janela | A interface dessa janela é recarregada; os painéis abertos são fechados. |
| O processo que desenha um painel ou menu | O painel é descartado e criado de novo no próximo uso. |
| O motor usado só pelas páginas (pasta de dados separada, como no isolamento de workspaces) | Essas páginas são abertas de novo. |
| O motor da interface | O Spark reinicia e as abas salvas voltam. |
| Qualquer processo do motor encerrado de fora do Spark (Windows: **Finalizar tarefa** no Gerenciador de Tarefas, `taskkill`) | O Spark fecha em vez de reiniciar: alguém pediu para ele parar. As abas salvas voltam na próxima abertura. |

A recuperação não entra em ciclo: depois de 3 recuperações da mesma view em um minuto, uma página fica fechada e uma interface passa a reiniciar o app. Por esse motivo, o Spark reinicia no máximo duas vezes em 10 minutos; depois disso, fecha. O histórico fica no arquivo `engine-restarts`, na pasta de dados.

Sem o isolamento de workspaces, as páginas normalmente compartilham o motor com a interface; então, perder esse motor reinicia o Spark.

No Windows, o Spark diferencia os dois casos pela forma como o processo principal do motor terminou. O WebView2 não informa o motivo (`UNEXPECTED`), então quem decide é o código de saída: um processo encerrado de fora recebe o código escolhido por quem o encerrou, 1 pelo Gerenciador de Tarefas e pelo `taskkill` e -1 pelo PowerShell, enquanto uma queda termina com o código da exceção (como `0xC0000005`). O motivo `TERMINATED` também conta. Falta de memória, falha ao iniciar e qualquer outro código continuam reiniciando o Spark. Cada entrada registra o tipo, o motivo e o código de saída.

As entradas no log têm o tipo `webview-process` e informam a view, nunca o endereço da página.

No Linux, o WebKitGTK informa apenas a perda de um processo web, tratada como acima (aba: estado de erro que pode ser recarregado; interface: recarregada). Ainda não foi testado em uma máquina Linux.
