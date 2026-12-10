# Atalhos de teclado entre abas

**Ctrl + L** edita a URL atual na barra de endereço compartilhada, inclusive na página local de nova guia; **Ctrl + E** também foca esse campo. **Ctrl + K** abre a Command Bar flutuante. Atalhos já salvos mantêm seus IDs de ação e essas combinações continuam configuráveis.

**Ctrl+Tab** e **Ctrl+Shift+Tab** selecionam a próxima aba ou a anterior, circulando no grupo focado da divisão ou no workspace inteiro fora da divisão. A seleção por número (Ctrl+1–9, com 9 selecionando a última aba), novas abas (Ctrl+T) e a reordenação também usam o grupo focado. Selecionar uma aba na lista vertical unificada dá foco ao seu painel proprietário. Veja [visualização dividida](split-view.md).

Mantenha **Ctrl** pressionado e pressione/solte **W** repetidamente para fechar abas ativas consecutivas. Cada novo pressionamento de W fecha uma aba; segurar W não fecha páginas repetidamente. **Ctrl + Shift + T** reabre abas fechadas recentemente. As combinações continuam configuráveis nas Configurações.

**Ctrl + Shift + Q** sai do Spark com todas as janelas ainda abertas, para todas voltarem na próxima abertura (veja [várias janelas](windows.md)). Ele não faz nada em uma janela privada, que é um navegador à parte. Pode ser alterado nas Configurações.

No cabeçalho compacto da divisão horizontal, dê foco a **Mais** e pressione Enter, Espaço ou Seta para baixo para abrir o menu. As setas para cima/baixo percorrem as ações, Home/End selecionam a primeira/última ação e Enter/Espaço a ativam. Escape ou Tab fecha o menu e devolve o foco a Mais. Diálogos abertos pelo menu também devolvem o foco a esse botão ao fechar.

No Windows, os aceleradores nativos das WebViews consultam o estado atual dos modificadores independentemente da fila de mensagens da página anterior. O fechamento por atalho transfere o foco do teclado à página selecionada após reconciliar as WebViews. A transferência é ignorada quando há overlay ou preparação de encerramento, a seleção já mudou ou a janela está minimizada. Fechamentos em segundo plano e reconciliações comuns de layout/resize não solicitam foco.

O cenário nativo Windows `keyboard` envia teclas reais ao executável de teste com identidade verificada, fecha três abas mantendo Ctrl, confere foco e bloqueio de repetição, reabre três abas mantendo Ctrl+Shift e fecha pela interface. O helper verifica o executável em primeiro plano antes de enviar pressionamentos e libera as teclas injetadas em `finally`. Mantenha o desktop de teste disponível durante esse cenário. Nenhum comando do aplicativo ou permissão ACL adicional é criado para testes.
