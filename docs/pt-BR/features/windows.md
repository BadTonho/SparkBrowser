# Várias janelas do navegador

Abra outra janela com **Ctrl+N** ou pelo menu **⋯ Mais** → **Nova janela**. Cada janela tem a sua barra de abas, barra de endereço, aba selecionada, workspace selecionado e divisão de tela, então dá para deixar uma em cada monitor. Cookies, logins, favoritos, histórico, downloads, configurações e workspaces são compartilhados por todas as janelas.

Isto é diferente de uma [janela privada](./private-window.md): ela é outro processo e não guarda nada. As janelas normais compartilham um único perfil.

Abrir o Spark de novo (pelo atalho, pela barra de tarefas ou pelo executável) enquanto ele já está em execução não inicia um segundo navegador: o que está aberto cria uma nova janela e a traz para a frente. Só um processo pode usar o perfil, então é assim que se abre uma janela em cada monitor a partir de fora do navegador.

## Mover abas entre janelas

Arraste uma guia horizontal ao longo da barra para mudar sua posição. A prévia se encaixa onde a guia vai ficar ao soltar e permanece ali durante pequenos movimentos do cursor. Puxe a guia para longe da barra para movê-la livremente ou aproxime-a de novo para voltar a encaixá-la. Pressione **Esc** para cancelar.

Arraste uma aba para fora da janela e solte sobre a **barra de abas de outra janela do Spark** (horizontal ou vertical, inclusive em outro monitor) para mover a aba para aquela janela e trazê-la para a frente. Se era a única aba da janela de origem, a janela de origem continua aberta com uma página de nova aba. Solte em qualquer outro lugar fora da janela para abri-la em uma **nova janela** posicionada no ponto onde soltou (a única aba de uma janela fica onde está quando solta fora de outras barras de abas). Ou clique com o botão direito em uma aba e escolha **Mover para a janela N** ou **Mover para uma nova janela**. A aba passa a ser a selecionada no destino; a janela de onde ela saiu seleciona uma vizinha (ou uma página de nova aba, se era a última). A página recarrega na nova janela.

No **Wayland**, o compositor não expõe a posição global das janelas, então soltar sobre outra barra de abas abre uma nova janela; use o menu de contexto da aba (**Mover para a janela N**) nesse caso.

## Fechar

- Fechar uma janela enquanto há outras abertas fecha **só essa janela**. As abas dela nunca são apagadas: vão para as [abas fechadas recentemente](./closed-tabs.md), de onde podem ser reabertas.
- Fechar a **última janela** fecha o navegador, com a revisão de [encerramento protegido](./shutdown.md) de sempre.
- Para sair com **todas as janelas ainda abertas**, use **⋯ Mais** → **Sair do Spark** ou **Ctrl+Shift+Q**. Isso fecha o navegador inteiro, com a mesma revisão, e todas as janelas voltam na próxima abertura. As abas de uma janela fechada antes ficam nas abas fechadas recentemente, não na sessão restaurada. Uma janela privada não tem *Sair do Spark*: ela é um navegador à parte, fechado pelo botão de fechar.
- Boa parte do Spark vive na primeira janela, então ela nunca some de fato: fechada com outra janela aberta, ela assume o lugar, o tamanho, as abas e a seleção da outra janela mais nova, e essa janela desaparece. As páginas assumidas recarregam.
- Fechar a última aba de uma janela deixa uma página de nova aba, como na primeira janela.

## O que volta na próxima abertura

O Spark grava cada janela com as suas abas, a aba e o workspace que estavam selecionados, e onde ela estava na tela (tamanho, posição, maximizada e monitor). Na próxima abertura **todas as janelas reabrem**, também depois de uma queda ou de o processo ser morto à força. Isso protege as abas que ficam em uma janela que não é a primeira.

- No Windows e no Linux com X11, cada janela volta ao monitor salvo. O Spark mantém a posição anterior quando possível. Se você moveu uma janela maximizada e a posição dela em tamanho normal ainda aponta para outra tela, o Spark a centraliza no monitor salvo antes de maximizá-la.
- Se o monitor estiver desconectado ou não puder ser identificado, o Spark só usa a posição salva se ela ainda estiver visível. No **Wayland**, o compositor escolhe a tela e a posição. O Spark restaura as abas, o tamanho e o estado maximizado.
- Se uma janela não conseguir reabrir, as abas dela vão para as abas fechadas recentemente e o navegador mostra o erro. Nada some em silêncio.

## Painéis e menus

Os popovers (ferramentas, downloads, configurações, histórico, privacidade, permissões, zoom e mídia), o seletor de workspace e o menu de favoritos abrem dentro da janela que os pediu. O vídeo em tela cheia ocupa só a própria janela.

## Testes

```
node tools/testing/native-smoke.mjs --case browser-windows
node tools/testing/native-smoke.mjs --case window-restore
cargo test --manifest-path src-tauri/Cargo.toml --test window_restore -- --ignored
```

O teste em Rust abre duas janelas nativas temporárias no Windows com duas telas em modo estendido. Ele verifica se cada janela maximiza em uma tela diferente mesmo quando as posições salvas em tamanho normal são idênticas.

`browser-windows` abre uma segunda janela, confere que as abas continuam separadas, move uma aba, prepara os painéis nas duas janelas e fecha a janela. `window-restore` reinicia o app, primeiro matando o processo e depois com **Sair do Spark**, e confere que as duas janelas voltam com as suas abas. `close-first-window` fecha a primeira janela com outra aberta e confere que só ela fecha.
