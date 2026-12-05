# Spark 0.2.0

## Novas funcionalidades

- Os **papéis de parede web** do Wallpaper Engine agora rodam no fundo da nova guia, com as configurações padrão deles, pausando enquanto a nova guia está escondida e reagindo aos níveis do Equalizador de áudio. Papéis de parede de vídeo em **MOV** e **MKV** também tocam, e as **cenas** mostram a prévia animada quando têm uma, em vez de uma imagem parada.
- **Música de fundo** na nova guia (*Personalizar nova guia → Papel de parede → Equalizador de áudio*): toque um arquivo de áudio do computador, uma página em uma guia (cole um link, que abre em uma guia em segundo plano, ou escolha uma guia aberta) ou o som do vídeo de fundo. Ela toca só enquanto uma nova guia estiver aparecendo ou continua tocando, como você escolher, com volume próprio, e o Equalizador de áudio a segue.
- Novo widget **Uso do PC** na nova guia (*Personalizar nova guia → Uso do PC*, desligado por padrão): o processador e a placa de vídeo em barras, a memória em um anel e o disco e a rede em pequenos gráficos do último minuto, com o espaço livre da unidade do sistema e a memória da placa de vídeo. Ele atualiza a cada 2 segundos (a cada 5 no Ultra desempenho) e só enquanto a guia está visível; nada sai do computador.
- O painel **Recursos** ganhou um controle **Modo desempenho** e um interruptor **Modo jogo**. O nível **Desempenho** para as animações e transições, tira o desfoque e deixa o fundo da nova guia parado (vídeos, imagens animadas e o fundo personalizado), com o efeito de som desligado. O **Ultra desempenho** também deixa todas as superfícies sólidas, mostra a nova guia sem fundo, limita o processador a 25% e a memória a 1 GB, e atualiza menos o relógio, as barras de progresso das mídias e o painel. O **Modo jogo** percebe quando um jogo está aberto (em tela cheia, ou aberto pela Steam, Epic, GOG, Riot ou Xbox) e, enquanto ele estiver, sobe o nível para pelo menos Desempenho, limita o processador a 25% e a memória a 1 GB e baixa a prioridade do navegador no Windows; tudo volta quando o jogo fecha.
- O fundo da nova guia agora pode seguir a área de trabalho: em *Personalizar nova guia → Plano de fundo → Mídia de fundo*, **Seguir papel de parede do sistema** mostra o que a área de trabalho mostra (o Wallpaper Engine quando ele está em execução, senão o papel de parede do Windows ou do Linux) e se atualiza sozinho quando ele muda. **Wallpaper Engine** lista os papéis de parede instalados nele, com pesquisa, para escolher um. Vídeos tocam como são; cenas mostram a imagem de prévia, em baixa resolução.
- Extensões instaladas pela Chrome Web Store agora se atualizam sozinhas, como no Chrome: o Spark procura versões novas um minuto depois de abrir e a cada cinco horas, e as instala mantendo os dados de cada extensão e se ela estava ligada ou desligada.
- Extensões com configurações agora têm um botão **Opções** no painel de Extensões, que abre a página de opções delas numa nova aba. Páginas de extensões instaladas (`chrome-extension://…`) também podem ser abertas pela barra de endereços e por links.
- Adicionado suporte para definir o Spark como navegador padrão no Windows e no Linux: o Spark agora se registra para links `http` e `https` (via hooks NSIS / registro `HKCU` no Windows e `.desktop` / `xdg-settings` no Linux), abre links externos recebidos pela linha de comando em uma nova aba (inclusive encaminhando a partir do seletor de perfis) e adiciona o controle **Navegador padrão** em *Configurações → Pesquisa e Navegação*.
- Agora é possível reportar erros sem conta no GitHub: **Enviar erro** oferece um **Formulário** anônimo que vai para o desenvolvedor, além de abrir uma issue pública no **GitHub**. Os dois abrem com o relato preenchido para você revisar antes de enviar.
- Envio automático de erros opcional, desligado por padrão: ative pelo convite mostrado junto do primeiro erro ou em *Configurações → Privacidade e segurança → Diagnóstico*. Endereços e e-mails são removidos antes do envio, e janelas privadas nunca enviam.

## Melhorias

- Um download cancelado agora aparece em Downloads com um **X vermelho**, em vez de um X cinza igual ao do botão de cancelar.
- As barras de rolagem de *Personalizar nova guia* agora são finas e arredondadas, sem botões de seta, e acompanham os temas claro e escuro.
- Extensões da Chrome Web Store agora vêm na versão mais nova que funciona com o motor do Spark, em vez de uma versão feita para um Chrome mais antigo. Uma extensão que exige um motor mais novo é recusada com uma mensagem pedindo para atualizar o Microsoft Edge WebView2 Runtime, em vez de instalar e não funcionar.
- A confirmação ao fechar ficou mais clara e compacta: os downloads de páginas que seriam perdidos aparecem pelo nome do arquivo, as transferências que só pausam são resumidas em uma linha curta, e **Não perguntar de novo** fica ao lado dos botões e só aparece quando realmente vale.

## Correções

- No Linux, uma configuração mudada logo antes de fechar o Spark não se perde mais. O Spark agora esconde as janelas e espera um segundo para as páginas terminarem de salvar antes de encerrar.
- O histórico agora mostra o título real das páginas visitadas. No Linux ele mostrava muitas vezes "Nova guia", porque o título chegava depois que a visita já tinha sido gravada.
- No Linux, o **Equalizador de áudio** da nova guia agora reage ao som que toca numa guia. Antes, ele ficava vazio.
- No Linux com KDE, **Seguir papel de parede do sistema** agora mostra o papel de parede padrão do tema quando nenhum papel de parede foi escolhido, em vez de nada.
- No Linux, frames que as páginas montam com o próprio conteúdo (`srcdoc`) ou deixam em branco não são mais bloqueados, então páginas que os usam para comentários, players ou conteúdo incorporado carregam inteiras.
- Arquivos baixados ficam com o nome que o site deu, inclusive espaços e letras acentuadas, com um número quando já existe um arquivo com esse nome. Antes, eram salvos com nomes como `download-<código longo>-download-arquivo.rpm`.
- Um download novo agora aparece no topo da lista de Downloads, em vez de em uma posição aleatória no meio.
- No Linux, arquivos baixados de uma página agora aparecem em Downloads e seguem as configurações e as verificações de segurança, inclusive **Perguntar onde salvar cada download**. Antes, eram salvos direto na pasta Downloads, sem registro e sem verificação.
- Extensões com nome traduzido agora mostram o nome e a descrição de verdade, no idioma da interface quando a extensão o tem, em vez de códigos como `__MSG_extName__`.
- Ícones de extensão em JPEG, WebP, GIF, ICO ou BMP, ou em tamanhos como 38 ou 96 pixels, agora aparecem no painel de Extensões, nítidos e no maior tamanho, em vez de uma imagem quebrada ou da peça de quebra-cabeça genérica.
- Ligar, desligar ou remover uma extensão agora vale para todos os perfis abertos (workspaces isolados, contêineres de conta e abas privadas), não só para a aba em que você estava. Abas novas não carregam mais extensões que foram desligadas ou removidas.
- Os popups das extensões agora funcionam: abrem numa janela própria abaixo do botão de Extensões, com acesso à extensão e aos dados salvos dela, no tamanho do conteúdo, e fecham quando você clica em outro lugar. Antes, o popup era carregado como um arquivo comum, sem os recursos da extensão, e a maioria não mostrava nada ou não funcionava.
- Extensões instaladas pela Chrome Web Store agora mantêm o ID da loja. Sites e logins que conversam com uma extensão, como gerenciadores de senha e extensões que entram com a conta Google, funcionam como no Chrome. Uma extensão instalada antes desta mudança recebe o ID da loja quando é instalada de novo, o que pode zerar as configurações dela uma vez.
- Instalar de novo um `.zip` ou uma pasta de extensão agora substitui a cópia e mantém os dados, em vez de criar uma segunda cópia.
- O painel de Extensões agora avisa quando uma extensão só funciona em parte no Spark, e o que não vai funcionar: opções no menu do botão direito, atalhos de teclado, painel lateral, botão na barra de ferramentas que responde a cliques, entrar pela conta do navegador ou um programa parceiro no computador.
- Páginas de extensão agora podem abrir abas sozinhas, como no Chrome: páginas de boas-vindas depois da instalação, links que uma extensão abre com `chrome.tabs.create` ou `window.open` e afins não são mais barrados pelo bloqueador de pop-ups.
- Uma aba numa página de extensão agora mostra o endereço da página da extensão, em vez do endereço da página anterior, e reabre nela depois de reiniciar.
- Substituir uma extensão instalada (numa atualização ou ao instalar de novo) não corre mais o risco de deixá-la quebrada: os arquivos novos só entram no lugar quando estão completos, e a cópia antiga volta se a troca falhar.
- Fechar o navegador não pergunta mais sobre downloads de páginas que sobraram de uma sessão anterior. Eles já tinham parado, então nada era perdido, mas faziam a confirmação ao fechar voltar mesmo com **Não perguntar de novo** ativado.
- O painel **Ferramentas** agora é legível em Vidro e Vidro Líquido: a página atrás dele fica desfocada, como no painel de Downloads, em vez de o texto dela aparecer nítido por trás. Campos, botões e cartões do painel também se destacam mais do vidro.

- O cartão de aviso de erro agora aparece por cima da página, no canto inferior direito. Antes a página era desenhada sobre ele, e os erros podiam passar despercebidos.
- Erros ocorridos enquanto o Spark ainda abria, como o aviso de que ele não fechou normalmente, não se perdem mais.
- No Linux, uma abertura lenta não é mais confundida com uma interface travada, o que registrava um aviso falso e podia recarregar uma interface que estava funcionando.
- No Linux, abrir o Spark não registra mais um aviso sobre extensões, e o painel de Extensões explica que elas ainda não estão disponíveis, com os controles de instalação desabilitados, em vez de mostrar um erro.
- No Linux com Wayland, arrastar uma guia agora funciona: a prévia de divisão não toma mais o foco nem cancela o arraste.
- No Linux, o Spark não fecha mais sozinho quando o mouse para sobre uma guia, como no caminho para fechá-la, ou quando uma guia é arrastada para dividir a tela.
- No Linux com Wayland, o cartão de prévia da guia agora aparece ao lado da guia, em vez de no meio da tela.
- O cartão de prévia da guia não tem mais uma borda em forma de caixa em volta, causada pela sombra cortada.
