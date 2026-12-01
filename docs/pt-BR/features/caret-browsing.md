# Navegação por cursor de texto

Pressione **F7** para ligar ou desligar a navegação por cursor de texto. Um cursor aparece no conteúdo da página para você percorrer o texto pelo teclado e selecioná-lo. Não há janela de confirmação.

| Teclas | Movimento |
| --- | --- |
| Esquerda, Direita | Um caractere; com **Ctrl**, uma palavra |
| Cima, Baixo | Uma linha; com **Ctrl**, um parágrafo |
| Home, End | Início ou fim da linha; com **Ctrl**, do conteúdo |

Junte **Shift** a qualquer uma delas para selecionar. Clique no texto para levar o cursor até lá. Quando o cursor entra em um link, o link recebe o foco, então **Enter** o abre. As outras teclas, incluindo Page Up, Page Down e Espaço, continuam funcionando como sempre.

O modo começa desligado sempre que o app é aberto e vale para todas as abas de conteúdo durante a sessão. Abas novas e páginas recém-carregadas herdam o estado da sessão. Nada é gravado nas preferências ou nos backups. Se você atribuir o **F7** a outra ação nos atalhos de teclado, o seu atalho vale e a navegação por cursor não é ligada.

## Windows

O WebView2 não reage mais ao próprio atalho **F7** (observado com o runtime 158) e não oferece uma configuração para ligar a navegação por cursor dele, então o Spark faz isso:

- A tecla é capturada no evento de aceleradores do WebView2. Funciona em qualquer quadro da página, e um site não consegue simulá-la. A página não recebe o pressionamento do **F7**.
- `src-tauri/src/window/caret_browsing.js` roda em todos os quadros. Ele move a seleção com o `Selection.modify` do motor e desenha o cursor na cor do texto ao redor. O cursor pisca, a menos que o sistema peça movimento reduzido.
- Só o navegador consegue ligar ou desligar o quadro principal, com o token de um canal próprio. Cada quadro repassa o estado aos quadros filhos em uma mensagem sem segredo. Um site que a falsifique só consegue mudar o cursor dentro dos próprios quadros.

Limites em comparação com a navegação por cursor nativa de um motor:

- O cursor não passa de um quadro para outro. Clique dentro do quadro para ir até ele.
- Campos editáveis e controles que usam as setas (listas, controles deslizantes, menus e semelhantes) mantêm o comportamento normal. Um site que trate uma seta por conta própria, e a cancele, também fica com ela.
- Dentro de alguns componentes web (shadow DOM), e em páginas com layouts ou transformações incomuns, o cursor pode ficar oculto ou deslocado, mesmo com a seleção funcionando.
- Quadros que não executam scripts (em sandbox sem `allow-scripts`) e o leitor de PDF embutido não são cobertos.

## Linux

No Linux, é usada a configuração nativa `enable-caret-browsing` do WebKitGTK. Nele, o Spark não desenha cursor nem adiciona script de seleção. O movimento e o foco exatos seguem o motor instalado.

## Testes

`tests/caret-browsing.test.mjs` verifica quem pode ligar o modo e como o estado chega aos quadros. Execute `npm run test:native:build:fast` e depois `npm run test:native -- --case caret-browsing` para verificar F7, movimento do cursor, seleção, links, um quadro incorporado, campos editáveis e o estado compartilhado entre abas existentes e novas.
