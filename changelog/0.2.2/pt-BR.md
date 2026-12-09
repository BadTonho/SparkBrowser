# Spark 0.2.2

## Novas funcionalidades

- **Vídeos com som separado podem ser baixados.** Em *Baixar vídeo*, as qualidades com o som em faixa separada (como as do Reddit) não ficam mais bloqueadas: o Spark salva as duas faixas e as junta em um `.mp4` com o FFmpeg, sem recodificar. O FFmpeg é baixado na primeira vez que um vídeo precisa dele (o botão diz **Baixar FFmpeg e o vídeo** e mostra o progresso), do repositório spark-tools, por meio de um manifesto assinado com uma chave embutida no Spark, e conferido com os hashes dele. Novas builds do FFmpeg chegam ao Spark sem atualizar o Spark: com o FFmpeg instalado, o Spark confere uma vez por execução e o atualiza em segundo plano. Ele também pode ser baixado ou removido em *Configurações → Downloads → FFmpeg*, e agora desenha as prévias de vídeo em Downloads sem precisar instalar mais nada. No Linux, um FFmpeg já instalado no sistema é usado quando a cópia do Spark não está lá.

- **Correções do bloqueador de anúncios não dependem mais de uma atualização do Spark.** As regras próprias do escudo (os hosts de anúncio e rastreamento que ele bloqueia, as caixas de anúncio que ele esconde e o que a remoção de anúncios do YouTube e o *Pular anúncios automaticamente* procuram) agora são publicadas à parte, assinadas com uma chave embutida no Spark, e o Spark procura regras mais novas a cada poucas horas. Quando o YouTube muda algo, a correção chega ao Spark em poucas horas. As regras são só dados, e um arquivo que falha numa verificação é recusado inteiro.

## Melhorias

- O painel de Extensões abre abaixo do botão da barra, mantém a página visível enquanto você gerencia extensões e respeita o desfoque configurado no Vidro Líquido.
- No estilo de janela Liquid glass, os cards das categorias de *Personalizar nova guia*, a barra embaixo dele (posição do painel, posição dos widgets de música e organizar tela) e a lista de grupos à esquerda de *Plano de fundo* e *Música e vídeo* agora têm o mesmo vidro translúcido das linhas com interruptor, em vez de uma superfície escura sólida; o grupo escolhido mantém a borda de destaque e a opção escolhida continua preenchida.
- Em *Personalizar nova guia*, abrir uma categoria agora faz o card dela crescer até virar a página, com o nome voando para o título, os outros cards encolhendo e sumindo e as opções entrando uma após a outra; **Voltar** encolhe a página de volta para o card. Onde isso não funcionar, a página agora entra pela direita em vez da esquerda.
- O widget do **Spotify** na nova guia agora funciona automaticamente, sem precisar criar aplicativo no Spotify Developers, Client ID, login OAuth ou Spotify Premium: ele detecta e controla a reprodução tanto de uma guia aberta do `open.spotify.com` no Spark quanto do aplicativo Spotify do computador (via controles de mídia do Windows ou MPRIS no Linux), também pode ser exibido no rodapé da barra lateral de guias verticais e ganhou os cards visuais de estilo de miniatura iguais aos do YouTube.
- O medidor da senha mestra agora reconhece uma senha feita de um pedaço repetido (`passwordpassword`) e senhas e palavras comuns, também com números no lugar de letras (`p4ssw0rd`, `senha`, times e nomes), e as chama de fracas.
- Apagar o cofre de senhas (quando a senha mestra e a chave de recuperação foram perdidas) agora guarda antes um backup local com o cofre criptografado em *Configurações → Backup*, marcado *Antes de apagar o cofre*, para que a exclusão possa ser desfeita.
- O freio contra senhas mestras erradas agora continua valendo depois de fechar o Spark, e senhas mestras do cofre digitadas erradas no bloqueio do app também contam para ele.
- Ligar a senha mestra num cofre que abre só com o Windows Hello agora pede o Windows Hello antes.

## Correções

- Corrigido um problema no Windows em que extensões como o PreMiD podiam abrir a página de boas-vindas repetidamente em guias efêmeras.
- Corrigida, no Windows, a janela do Spark aparecendo preta no OBS e em outros gravadores de tela com o método de captura **Automático**: agora eles escolhem a captura que mostra o conteúdo, sem precisar escolher manualmente o método de captura moderno (WGC).
- Corrigido o plano de fundo da nova guia às vezes ficar em branco ao abrir uma guia até atualizar a página: carregamentos simultâneos na abertura e falhas momentâneas de leitura não travam mais a guia sem tentar de novo, e respostas do plano de fundo do sistema ou do Wallpaper Engine que chegam fora de ordem ou em guias em segundo plano não são mais descartadas.
- Corrigida a possibilidade de uma página manter o cofre de senhas aberto além do tempo de inatividade focando campos de login sozinha: montar as sugestões do preenchimento e olhar um formulário enviado não contam mais como uso do cofre.
- Corrigida a possibilidade de uma cópia forjada do cofre de senhas com uma "chave mais nova", feita por quem conhecia só a senha do backup, substituir o cofre em outro computador pela sincronização: uma chave mais nova agora só é aceita quando a chave daquele computador a endossou.
- Corrigida a possibilidade de copiar pelo id a senha de qualquer login salvo sem confirmar quem você é: agora só dá para copiar a de um login que acabou de ser aberto depois de uma prova (ou com o Windows Hello, quando ele é pedido a cada vez).
- Corrigida a senha mestra com letras acentuadas que não abria o cofre quando digitada ou colada em outra forma Unicode (por exemplo um `ç` decomposto); a senha do bloqueio do app também.
