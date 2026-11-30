# Isolamento de falhas

Um problema em uma parte do Spark deve ficar nessa parte. Falhas graves ainda podem fechar o aplicativo; o objetivo é que uma falha comum não faça isso, e que todas fiquem no [log de erros](./error-log.md).

## Interface travada

Uma interface pode parar de responder com todos os processos vivos, por exemplo num script que nunca termina. A cada 5 segundos, o lado nativo faz uma pergunta à interface de cada janela ([`interface_watch.rs`](../../../src-tauri/src/webview_runtime/interface_watch.rs)); ele não depende dos temporizadores da interface, que o motor desacelera em janelas minimizadas.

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

A recuperação não entra em ciclo: depois de 3 recuperações da mesma view em um minuto, uma página fica fechada e uma interface passa a reiniciar o app. Por esse motivo, o Spark reinicia no máximo duas vezes em 10 minutos; depois disso, fecha. O histórico fica no arquivo `engine-restarts`, na pasta de dados.

Sem o isolamento de workspaces, as páginas normalmente compartilham o motor com a interface; então, perder esse motor reinicia o Spark.

As entradas no log têm o tipo `webview-process` e informam a view, nunca o endereço da página.

No Linux, o WebKitGTK informa apenas a perda de um processo web, tratada como acima (aba: estado de erro que pode ser recarregado; interface: recarregada). Ainda não foi testado em uma máquina Linux.
