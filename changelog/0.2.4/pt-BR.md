# Spark 0.2.4

## Novas funcionalidades

- A **Barra de Comandos** (Ctrl + K) agora permite explorar ações e configurações, mudar preferências simples na própria barra e abrir opções avançadas. Experimente `tema claro` ou `desativar sombras`.

- **Lumen atualizado sem um Spark novo:** o motor opcional Lumen agora é baixado quando você o ativa, e as novas versões chegam sozinhas. Escolha o canal Estável ou Beta em *Configurações → Diagnósticos locais*. O Lumen ainda não tem uma versão estável, então escolha o Beta para experimentar.

## Melhorias

- A guia horizontal que você arrasta desliza e se encaixa na posição em que vai ficar ao soltar. Puxe a guia para longe da barra para movê-la livremente ou solte-a fora da janela para abri-la em outra.

- Abrir a Barra de Comandos, as configurações ou outros pop-ups mantém o brilho da página e o desfoque configurado.

- **Sombras das janelas** agora vale para a pesquisa de guias, configurações, histórico, downloads e outros pop-ups e menus do Spark. A opção mantém a escolha anterior do vídeo flutuante.

- O motor opcional Lumen agora oferece suporte a layouts com CSS Grid e à exibição de imagens SVG nas páginas.
- Agora é possível digitar nas páginas abertas com o motor opcional Lumen, inclusive com acentos e texto colado. Os timers e as animações das páginas também funcionam.
- As páginas abertas com o motor opcional Lumen agora rodam em processos separados. Se uma página travar, o erro fica na visualização do Lumen e suas abas normais continuam funcionando.

- **Escolher o perfil inicial nas Configurações:** adicionado o botão **Abrir ao iniciar** nos cartões de perfil em *Configurações → Perfis* para definir qualquer perfil (incluindo o **Padrão** ou o perfil em uso) como o perfil que abre automaticamente ao iniciar o Spark, sem precisar passar pela janela de escolha.

## Correções

- No Windows, desligar o bloqueio de anúncios para um site agora inclui o conteúdo incorporado de outros domínios, como os quadros de publicidade do YouTube.
- Desligar o bloqueio de anúncios no YouTube também pausa o Auto skip ads. No Windows, as guias abertas agora recebem as exceções do site imediatamente.
- Ao reabrir o Spark, a tela dividida seleciona o painel que estava selecionado antes de fechar, em vez de às vezes trocar de lado. Clicar ou digitar em um painel continua a selecioná-lo.
- A Barra de Comandos e outros pop-ups agora ocultam a página em 100% de opacidade, inclusive com Vidro líquido. O desfoque das janelas também funciona dentro da barra quando o desfoque atrás de diálogos está desligado.

- Corrigidas as falhas repetidas em backups locais e sincronização de backup (`backup.invalid_selection`) quando havia mais de uma janela aberta: os snapshots de backup agora normalizam a seleção para uma única aba ativa (priorizando a aba ativa da janela principal).
- Corrigido um panic em segundo plano no registro de erros no Windows (`os error 232`) ao escrever avisos diagnósticos quando o pipe de `stderr` já estava fechado após um reinício ou fechamento do terminal.
- Corrigido o aviso `NO_DOCUMENT_LOADED` registrado toda vez que uma nova aba era aberta no motor web secundário **Lumen**, evitando redimensionar sessões vazias antes do primeiro carregamento.
- Corrigidos falsos positivos de timeout na captura de prévia ao passar o mouse na aba e nos relatórios de mídia do WebView2 quando a aba deixa de ficar visível, é fechada ou navega durante a operação.
